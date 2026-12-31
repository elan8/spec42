//! Assembly of the published element-inspection answer.
//!
//! Every field is read from a typed fact this crate already owns. Nothing is recovered by
//! re-reading authored text, and nothing is defaulted: a fact the parser cannot express is absent,
//! and a fact resolution could not settle keeps its own outcome.

use crate::evaluate::EvaluationFact;
use crate::index::documents::leaf_ranges_containing;
use crate::index::documents::record_visited_index_entries;
use crate::index::types;
use crate::lower::facts::ParameterDirection;
use crate::lower::storage::SemanticModelStorage;
use crate::model::element_kind;
use crate::model::render as writer;
use crate::model::resolver::SemanticModel;
use crate::model::span::document_range;
use crate::model::AuthoredReferenceId;
use crate::model::DeclarationId;
use crate::model::DocumentIdx;
use crate::model::ReferenceKind;
use crate::model::SymbolPathId;
use crate::resolve::names::EffectiveVisibility;
use crate::resolve::results::ResolutionError;
use crate::resolve::results::ResolutionResults;
use crate::resolve::results::ResolutionStatus;
use crate::ElementKind;
use crate::ElementSearch;
use crate::ElementSource;
use crate::EvaluationState;
use crate::MembershipId;
use crate::MembershipRole;
use crate::OccurrenceRole;
use crate::QueryAnswer;
use crate::QueryOutcome;
use crate::SourceLocation;
use crate::StateSubactionKind;
use crate::SymbolId;
use crate::TextPosition;
use source_identity::SourceRole;
use std::collections::HashMap;

use crate::inspection::{
    AnnotationForm, AuthoredValue, Documentation, ElementInspection, ElementInspectionAt,
    ElementModifier, ElementRelationship, FeatureDirection, MembershipFacts, MembershipKind,
    MembershipRelationship, MultiplicityBound, MultiplicityFacts, PortionKind, PublishedElement,
    ReferenceAt, RelationshipProvenance, RelationshipTarget, SymbolEntry, ValueKind, Visibility,
    VisibilityProvenance,
};

/// Per-declaration ranges into the record tables, so a per-element question never scans them all.
///
/// Each table is sorted by declaration at publication time, and the ranges are the contiguous run
/// belonging to each declaration -- the same shape the sibling compiler's CSR edge index uses.
#[derive(Debug, Default)]
pub(crate) struct ElementFactIndex {
    /// Per-declaration ranges into `documentation_order`, not into the storage table directly:
    /// the ranges are computed for the *ordered* view, so slicing anything else would rest on the
    /// lowering happening to emit records already grouped by declaration.
    pub(crate) documentation: Box<[u32]>,
    pub(crate) documentation_order: Box<[u32]>,
    pub(crate) feature_values: Box<[u32]>,
    pub(crate) feature_value_order: Box<[u32]>,
    pub(crate) references: Box<[u32]>,
    /// Reference ids ordered by source declaration, then by canonical reference order.
    pub(crate) reference_order: Box<[AuthoredReferenceId]>,
    /// Implied relationships ordered by source declaration.
    pub(crate) implied: Box<[u32]>,
    pub(crate) implied_order: Box<[u32]>,
    /// Implied relationships ordered by *target* declaration.
    ///
    /// The authored direction already has [`crate::index::reverse_references::ReverseReferenceIndex`]; without this one, the
    /// relationships the resolver synthesized would be visible only from their source, so an
    /// element would be told nothing points at it when something does.
    pub(crate) incoming_implied: Box<[u32]>,
    pub(crate) incoming_implied_order: Box<[u32]>,
    pub(crate) authored_relationships: Box<[u32]>,
    pub(crate) authored_relationship_order: Box<[u32]>,
    pub(crate) incoming_authored_relationships: Box<[u32]>,
    pub(crate) incoming_authored_relationship_order: Box<[u32]>,
    /// Per-declaration ranges into `child_order`: the declarations each one owns.
    ///
    /// Prebuilt because the alternative is a scan of every declaration in the publication per
    /// element, which makes one element's inherited-feature answer cost the size of the model.
    pub(crate) children: Box<[u32]>,
    /// Child declaration ids, ordered by owner and then by source position within the owner.
    pub(crate) child_order: Box<[DeclarationId]>,
    /// Each declaration's evaluation fact, as an index into the publication's evaluation table.
    ///
    /// Dense rather than a range, because a declaration has at most one evaluation outcome; the
    /// alternative was a linear search of the evaluation table per inspected element, which made
    /// inspecting one element cost the size of the model.
    pub(crate) evaluation: Box<[Option<u32>]>,
    /// The Expression that gives each declaration its value
    /// ([`SemanticModelStorage::value_expressions`]), indexed by declaration.
    pub(crate) value_expressions: Box<[Option<DeclarationId>]>,
}

/// Builds the contiguous per-declaration ranges of an ordered view of a record table.
///
/// `owners` must be the owning declaration of each entry **in the order the view will be sliced**;
/// the returned ranges index that view, not the underlying table. Declaration `i`'s range is
/// `starts[i]..starts[i + 1]`.
pub(crate) fn ranges_by_declaration(
    declarations: usize,
    owners: impl Iterator<Item = DeclarationId>,
) -> Box<[u32]> {
    let mut counts = vec![0u32; declarations];
    for owner in owners {
        if let Some(slot) = counts.get_mut(owner.index()) {
            *slot += 1;
        }
    }
    let mut starts = Vec::with_capacity(declarations + 1);
    let mut start = 0u32;
    starts.push(start);
    for count in counts {
        start += count;
        starts.push(start);
    }
    starts.into_boxed_slice()
}

/// What makes one effective feature shadow another: the authored name, or -- for an anonymous
/// member, which no name can shadow -- the member's own handle.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum ShadowKey {
    Named(Box<str>),
    Anonymous(SymbolId),
}

impl ElementFactIndex {
    pub(crate) fn build(
        storage: &SemanticModelStorage,
        resolution: &ResolutionResults,
        evaluation: &[EvaluationFact],
    ) -> Result<Self, ResolutionError> {
        let declarations = storage.declarations.len();

        // Each record table gets an explicit declaration-ordered view, and the ranges below index
        // that view. Nothing here assumes the lowering emitted records already grouped by
        // declaration -- it does today, but that would be an invariant of the producer rather than
        // of this index, and slicing the raw table on ranges computed for a sorted order would be
        // silently wrong the moment it stopped holding.
        // `Element::documentation` / owned comments: each record under the namespace that owns its
        // annotating element. Every lowered annotating element has an owner.
        let documentation_owner = |index: u32| -> Result<DeclarationId, ResolutionError> {
            storage
                .declaration(storage.documentation[index as usize].element)
                .and_then(|element| element.owner)
                .ok_or(ResolutionError::InvalidStorage)
        };
        let mut documentation_order = (0..storage.documentation.len() as u32)
            .map(|index| documentation_owner(index).map(|owner| (owner, index)))
            .collect::<Result<Vec<_>, _>>()?;
        documentation_order.sort_by_key(|(owner, index)| (owner.index(), *index));
        let documentation_owners = documentation_order
            .iter()
            .map(|(owner, _)| *owner)
            .collect::<Vec<_>>();
        let documentation_order = documentation_order
            .into_iter()
            .map(|(_, index)| index)
            .collect::<Vec<_>>();
        let mut feature_value_order: Vec<u32> = (0..storage.feature_values.len() as u32).collect();
        feature_value_order
            .sort_by_key(|index| storage.feature_values[*index as usize].declaration.index());

        let mut reference_order: Vec<AuthoredReferenceId> = (0..storage.references.len())
            .filter_map(|index| AuthoredReferenceId::from_index(index).ok())
            .collect();
        reference_order.sort_by_key(|id| {
            let reference = &storage.references[id.index()];
            (reference.source.index(), reference.kind, reference.ordinal)
        });

        let mut implied_order: Vec<u32> =
            (0..resolution.implied_relationships.len() as u32).collect();
        implied_order.sort_by_key(|index| {
            resolution.implied_relationships[*index as usize]
                .source
                .index()
        });

        let mut incoming_implied_order: Vec<u32> =
            (0..resolution.implied_relationships.len() as u32).collect();
        incoming_implied_order.sort_by_key(|index| {
            resolution.implied_relationships[*index as usize]
                .target
                .index()
        });
        let mut authored_relationship_order: Vec<u32> =
            (0..resolution.authored_relationships.len() as u32).collect();
        authored_relationship_order.sort_by_key(|index| {
            resolution.authored_relationships[*index as usize]
                .source
                .index()
        });
        let mut incoming_authored_relationship_order = authored_relationship_order.clone();
        incoming_authored_relationship_order.sort_by_key(|index| {
            resolution.authored_relationships[*index as usize]
                .target
                .index()
        });

        // Source order within an owner, so an inherited-feature list reads the way the author
        // wrote the type rather than the way lowering happened to visit it.
        let mut child_order: Vec<DeclarationId> = (0..declarations)
            .filter_map(|index| DeclarationId::from_index(index).ok())
            .filter(|id| {
                storage
                    .declaration(*id)
                    .is_some_and(|declaration| declaration.owner.is_some())
            })
            .collect();
        child_order.sort_by_key(|id| {
            let declaration = storage.declaration(*id);
            (
                declaration
                    .and_then(|declaration| declaration.owner)
                    .map(|owner| owner.index())
                    .unwrap_or_default(),
                declaration
                    .map(|declaration| declaration.document.0)
                    .unwrap_or_default(),
                declaration
                    .map(|declaration| declaration.span.offset)
                    .unwrap_or_default(),
                id.index(),
            )
        });

        let mut evaluation_by_declaration = vec![None; declarations];
        for (index, fact) in evaluation.iter().enumerate() {
            if let Some(slot) = evaluation_by_declaration.get_mut(fact.declaration.index()) {
                // A declaration publishes at most one evaluation outcome; keeping the first is
                // deterministic if that ever stops holding.
                slot.get_or_insert(index as u32);
            }
        }

        Ok(Self {
            value_expressions: storage.value_expressions(),
            documentation: ranges_by_declaration(declarations, documentation_owners.into_iter()),
            documentation_order: documentation_order.into_boxed_slice(),
            feature_values: ranges_by_declaration(
                declarations,
                feature_value_order
                    .iter()
                    .map(|index| storage.feature_values[*index as usize].declaration),
            ),
            feature_value_order: feature_value_order.into_boxed_slice(),
            references: ranges_by_declaration(
                declarations,
                reference_order
                    .iter()
                    .map(|id| storage.references[id.index()].source),
            ),
            reference_order: reference_order.into_boxed_slice(),
            implied: ranges_by_declaration(
                declarations,
                implied_order
                    .iter()
                    .map(|index| resolution.implied_relationships[*index as usize].source),
            ),
            implied_order: implied_order.into_boxed_slice(),
            incoming_implied: ranges_by_declaration(
                declarations,
                incoming_implied_order
                    .iter()
                    .map(|index| resolution.implied_relationships[*index as usize].target),
            ),
            incoming_implied_order: incoming_implied_order.into_boxed_slice(),
            authored_relationships: ranges_by_declaration(
                declarations,
                authored_relationship_order
                    .iter()
                    .map(|index| resolution.authored_relationships[*index as usize].source),
            ),
            authored_relationship_order: authored_relationship_order.into_boxed_slice(),
            incoming_authored_relationships: ranges_by_declaration(
                declarations,
                incoming_authored_relationship_order
                    .iter()
                    .map(|index| resolution.authored_relationships[*index as usize].target),
            ),
            incoming_authored_relationship_order: incoming_authored_relationship_order
                .into_boxed_slice(),
            children: ranges_by_declaration(
                declarations,
                child_order.iter().filter_map(|id| {
                    storage
                        .declaration(*id)
                        .and_then(|declaration| declaration.owner)
                }),
            ),
            child_order: child_order.into_boxed_slice(),
            evaluation: evaluation_by_declaration.into_boxed_slice(),
        })
    }
}

pub(crate) fn slice_range<'a, T>(
    entries: &'a [T],
    starts: &[u32],
    declaration: DeclarationId,
) -> &'a [T] {
    match crate::resolve::names::row_bounds(starts, declaration.index()) {
        Some(row) => {
            let slice = &entries[row];
            // The range lookup plus the entries the caller will read: this declaration's own
            // facts, and never another's.
            record_visited_index_entries(1 + slice.len());
            slice
        }
        None => {
            record_visited_index_entries(1);
            &[]
        }
    }
}

impl<D> SemanticModel<D> {
    /// The `::`-joined owner path of a declaration, borrowed from the settled blob.
    ///
    /// A display convenience, not an identity: an anonymous ancestor contributes an empty
    /// segment, so two elements can share a qualified name. `symbol_id` is the identity.
    ///
    /// The path is written once at the barrier by `QualifiedNameIndex`, so this is a slice, not
    /// the owner-chain walk and `join` it used to be on every element of every result.
    pub(crate) fn qualified_name(&self, id: DeclarationId) -> &str {
        self.qualified_names.qualified_name(id).unwrap_or_default()
    }

    pub(crate) fn source_location(&self, id: DeclarationId) -> Option<SourceLocation> {
        let declaration = self.storage.declaration(id)?;
        let document = self.document_handle(declaration.document)?;
        // The settled identifier range, not a text scan: the publication no longer owns the source
        // this used to re-read. A named declaration whose identifier the barrier could not settle
        // has no location, exactly as the failed search had none; only an unnamed one falls back to
        // its whole span.
        let range = match declaration.name.resolved() {
            Some(_) => self.documents.declaration_identifier(id)?,
            None => document_range(&self.storage, declaration.document, &declaration.span).ok()?,
        };
        Some(SourceLocation {
            document,
            range,
            role: OccurrenceRole::Declaration,
        })
    }

    pub(crate) fn membership_facts(&self, id: DeclarationId) -> Option<MembershipFacts> {
        let membership = self.memberships.get(id)?;
        Some(MembershipFacts {
            kind: match membership.kind {
                crate::model::MembershipKind::Owning => MembershipKind::Owning,
                crate::model::MembershipKind::Feature => MembershipKind::Feature,
                crate::model::MembershipKind::Import => MembershipKind::Import,
                crate::model::MembershipKind::Alias => MembershipKind::Alias,
            },
            visibility: match membership.visibility {
                EffectiveVisibility::Public => Visibility::Public,
                EffectiveVisibility::Private => Visibility::Private,
                EffectiveVisibility::Protected => Visibility::Protected,
            },
            provenance: if membership.authored {
                VisibilityProvenance::Authored
            } else {
                VisibilityProvenance::Default
            },
        })
    }

    pub(crate) fn effective_membership_role(&self, id: DeclarationId) -> Option<MembershipRole> {
        let membership = self.memberships.get(id)?;
        membership.role.or_else(|| {
            let declaration = self.storage.declaration(id)?;
            let facts = self.storage.declaration_facts(id)?;
            element_kind::membership_role_with_trigger(declaration.kind, facts.is_trigger_action)
        })
    }

    pub(crate) fn membership(
        &self,
        identity: MembershipId,
    ) -> QueryOutcome<MembershipRelationship> {
        let Ok(member) = DeclarationId::from_index(identity.index()) else {
            return self.query_outcome(QueryAnswer::Unresolved);
        };
        let Some(declaration) = self.storage.declaration(member) else {
            return self.query_outcome(QueryAnswer::Unresolved);
        };
        let Some(facts) = self.membership_facts(member) else {
            return self.query_outcome(QueryAnswer::Unresolved);
        };
        self.resolved_outcome(MembershipRelationship {
            identity,
            owning_namespace: declaration.owner.and_then(|owner| self.symbol_id(owner)),
            member: self
                .symbol_id(member)
                .expect("a membership member ranks in its own publication"),
            facts,
            role: self.effective_membership_role(member),
        })
    }

    pub(crate) fn documentation(&self, id: DeclarationId) -> Box<[Documentation]> {
        slice_range(
            &self.facts.documentation_order,
            &self.facts.documentation,
            id,
        )
        .iter()
        .map(|index| &self.storage.documentation[*index as usize])
        .filter_map(|record| {
            let body_source = (|| {
                let declaration = self.storage.declaration(record.element)?;
                let document = self.document_handle(declaration.document)?;
                let range =
                    document_range(&self.storage, declaration.document, &record.body_span).ok()?;
                Some(SourceLocation {
                    document,
                    range,
                    role: OccurrenceRole::Declaration,
                })
            })();
            Some(Documentation {
                form: match record.form {
                    crate::lower::facts::AnnotationForm::Documentation => {
                        AnnotationForm::Documentation
                    }
                    crate::lower::facts::AnnotationForm::Comment => AnnotationForm::Comment,
                    crate::lower::facts::AnnotationForm::TextualRepresentation => {
                        AnnotationForm::TextualRepresentation
                    }
                },
                locale: record
                    .locale
                    .and_then(|id| self.storage.symbol(id))
                    .map(Into::into),
                language: record
                    .language
                    .and_then(|id| self.storage.symbol(id))
                    .map(Into::into),
                text: crate::TextId::from_index(record.text.index())?,
                body_source,
            })
        })
        .collect()
    }

    pub(crate) fn authored_value(&self, id: DeclarationId) -> Option<AuthoredValue> {
        self.feature_value_record(id).map(|record| AuthoredValue {
            kind: match record.kind {
                crate::lower::facts::FeatureValueKind::Bind => ValueKind::Bind,
                crate::lower::facts::FeatureValueKind::Assign => ValueKind::Assign,
            },
            is_default: record.is_default,
            has_operator: record.has_operator,
        })
    }

    pub(crate) fn feature_value_record(
        &self,
        id: DeclarationId,
    ) -> Option<&crate::lower::facts::FeatureValueRecord> {
        slice_range(
            &self.facts.feature_value_order,
            &self.facts.feature_values,
            id,
        )
        .first()
        .map(|index| &self.storage.feature_values[*index as usize])
    }

    /// The authored multiplicity of the single declaration of `symbol`, or `Absent`.
    pub(crate) fn symbol_multiplicity(&self, symbol: SymbolId) -> MultiplicityFacts {
        self.declaration_of(symbol)
            .map_or(MultiplicityFacts::Absent, |id| self.multiplicity(id))
    }

    pub(crate) fn multiplicity(&self, id: DeclarationId) -> MultiplicityFacts {
        let Some(facts) = self.storage.declaration_facts(id) else {
            return MultiplicityFacts::Absent;
        };
        let Some(multiplicity) = &facts.multiplicity else {
            return MultiplicityFacts::Absent;
        };
        let bound = |value: crate::lower::facts::MultiplicityBound| match value {
            crate::lower::facts::MultiplicityBound::Unbounded => MultiplicityBound::Unbounded,
            crate::lower::facts::MultiplicityBound::Literal(value) => {
                MultiplicityBound::Literal(value)
            }
            crate::lower::facts::MultiplicityBound::NonIntegerLiteral => {
                MultiplicityBound::NonIntegerLiteral
            }
            crate::lower::facts::MultiplicityBound::Expression => MultiplicityBound::Expression,
        };
        MultiplicityFacts::Declared {
            lower: bound(multiplicity.lower),
            upper: bound(multiplicity.upper),
            ordered: facts.modifiers.ordered,
            nonunique: facts.modifiers.nonunique,
        }
    }

    pub(crate) fn modifiers(&self, id: DeclarationId) -> Box<[ElementModifier]> {
        let Some(facts) = self.storage.declaration_facts(id) else {
            return Box::default();
        };
        let modifiers = &facts.modifiers;
        [
            (modifiers.is_abstract, ElementModifier::Abstract),
            (modifiers.variation, ElementModifier::Variation),
            (modifiers.individual, ElementModifier::Individual),
            (modifiers.derived, ElementModifier::Derived),
            (modifiers.end, ElementModifier::End),
            (modifiers.reference, ElementModifier::Reference),
            (modifiers.constant, ElementModifier::Constant),
            (modifiers.event, ElementModifier::Event),
            (modifiers.standard, ElementModifier::Standard),
            (modifiers.all, ElementModifier::All),
            (modifiers.composite, ElementModifier::Composite),
            (modifiers.portion, ElementModifier::Portion),
            (modifiers.var, ElementModifier::Var),
            (modifiers.member, ElementModifier::Member),
            (modifiers.parallel, ElementModifier::Parallel),
            (modifiers.ordered, ElementModifier::Ordered),
            (modifiers.nonunique, ElementModifier::Nonunique),
        ]
        .into_iter()
        .filter_map(|(present, modifier)| present.then_some(modifier))
        .collect()
    }

    pub(crate) fn relationships(&self, id: DeclarationId) -> Box<[ElementRelationship]> {
        self.relationships_matching(id, |_| true)
    }

    /// A typed subset of this declaration's canonical authored and implied relationship facts.
    ///
    /// The predicate is evaluated against the private `ReferenceKind`, before presentation turns
    /// it into a rendered name. Derived-property consumers therefore cannot reclassify a
    /// relationship from text or accidentally omit an unresolved target.
    pub(crate) fn relationships_of_kinds(
        &self,
        id: DeclarationId,
        kinds: &[ReferenceKind],
    ) -> Box<[ElementRelationship]> {
        self.relationships_matching(id, |kind| kinds.contains(&kind))
    }

    pub(crate) fn relationships_matching(
        &self,
        id: DeclarationId,
        accepts: impl Fn(ReferenceKind) -> bool,
    ) -> Box<[ElementRelationship]> {
        let mut relationships = Vec::new();
        for reference_id in slice_range(&self.facts.reference_order, &self.facts.references, id) {
            let reference = &self.storage.references[reference_id.index()];
            if !accepts(reference.kind) {
                continue;
            }
            let Ok(range) = document_range(
                &self.storage,
                self.storage
                    .declaration(reference.source)
                    .map(|source| source.document)
                    .unwrap_or(DocumentIdx(0)),
                &reference.span,
            ) else {
                continue;
            };
            let Some(document) = self
                .storage
                .declaration(reference.source)
                .and_then(|source| self.document_handle(source.document))
            else {
                continue;
            };
            let target = match self.resolution.outcome(*reference_id) {
                Some(ResolutionStatus::Resolved(target)) => match self.symbol_id(target) {
                    Some(identity) => RelationshipTarget::Resolved(identity),
                    None => RelationshipTarget::Unresolved,
                },
                Some(ResolutionStatus::Ambiguous(candidates)) => RelationshipTarget::Ambiguous(
                    self.resolution
                        .ambiguous_candidates(candidates)
                        .iter()
                        .filter_map(|candidate| self.symbol_id(*candidate))
                        .collect(),
                ),
                Some(ResolutionStatus::Unsupported) => RelationshipTarget::Unsupported,
                Some(ResolutionStatus::Unresolved)
                | Some(ResolutionStatus::NonConverged)
                | None => RelationshipTarget::Unresolved,
            };
            relationships.push(ElementRelationship {
                kind: writer::reference_kind(reference.kind),
                provenance: if reference.flags.implied {
                    RelationshipProvenance::Implied
                } else {
                    RelationshipProvenance::Authored
                },
                authored: Some(self.authored_path(reference.path).into()),
                target,
                location: Some(SourceLocation {
                    document,
                    range,
                    role: OccurrenceRole::Reference,
                }),
            });
        }

        // Relationships the resolver synthesized carry no authored text and no source range, so
        // both are absent rather than fabricated from the rule that produced them.
        for index in slice_range(&self.facts.implied_order, &self.facts.implied, id) {
            let implied = &self.resolution.implied_relationships[*index as usize];
            if !accepts(implied.kind) {
                continue;
            }
            let Some(target) = self.symbol_id(implied.target) else {
                continue;
            };
            relationships.push(ElementRelationship {
                kind: writer::reference_kind(implied.kind),
                provenance: RelationshipProvenance::Implied,
                authored: None,
                target: RelationshipTarget::Resolved(target),
                location: None,
            });
        }
        relationships.into_boxed_slice()
    }

    /// The authored path text of a reference, as written.
    pub(crate) fn authored_path(&self, path: SymbolPathId) -> String {
        let Some((segments, rooted)) = self.storage.paths.get(path) else {
            return String::new();
        };
        let mut text = String::new();
        if rooted {
            text.push_str("$::");
        }
        for (index, segment) in segments.iter().enumerate() {
            if index != 0 {
                text.push_str("::");
            }
            text.push_str(self.storage.symbol(*segment).unwrap_or_default());
        }
        text
    }

    /// The published evaluation state of one declaration.
    ///
    /// One indexed lookup, not a search of the evaluation table: an inspector renders many
    /// elements, and a scan here would make each one cost the size of the model.
    pub(crate) fn evaluation_for(&self, id: DeclarationId) -> EvaluationState {
        self.evaluation_fact(id)
            .map(|fact| fact.state.clone())
            .unwrap_or(EvaluationState::NotApplicable)
    }

    pub(crate) fn evaluation_fact(&self, id: DeclarationId) -> Option<&EvaluationFact> {
        record_visited_index_entries(2);
        let evaluated = self
            .facts
            .evaluation
            .get(id.index())
            .copied()
            .flatten()
            .or_else(|| {
                self.value_expression(id).and_then(|expression| {
                    self.facts
                        .evaluation
                        .get(expression.index())
                        .copied()
                        .flatten()
                })
            });
        self.evaluation.get(evaluated? as usize)
    }

    pub(crate) fn evaluation_units_for(
        &self,
        id: DeclarationId,
    ) -> &[crate::index::expressions::SettledUnit] {
        self.expressions
            .units(self.value_expression(id).unwrap_or(id))
    }

    /// The Expression that gives `id` its value: its FeatureValue's value Expression or its
    /// result expression ([`SemanticModelStorage::value_expressions`]).
    pub(crate) fn value_expression(&self, id: DeclarationId) -> Option<DeclarationId> {
        self.facts
            .value_expressions
            .get(id.index())
            .copied()
            .flatten()
    }

    /// The authored and implied references this declaration is the source of, in canonical order.
    pub(crate) fn outgoing_reference_ids(&self, id: DeclarationId) -> &[AuthoredReferenceId] {
        slice_range(&self.facts.reference_order, &self.facts.references, id)
    }

    /// Indices into the publication's implied relationships that this declaration is the source of.
    pub(crate) fn outgoing_implied_indices(&self, id: DeclarationId) -> &[u32] {
        slice_range(&self.facts.implied_order, &self.facts.implied, id)
    }

    /// Indices into the publication's implied relationships that target this declaration.
    pub(crate) fn incoming_implied_indices(&self, id: DeclarationId) -> &[u32] {
        slice_range(
            &self.facts.incoming_implied_order,
            &self.facts.incoming_implied,
            id,
        )
    }

    pub(crate) fn outgoing_authored_relationship_indices(&self, id: DeclarationId) -> &[u32] {
        slice_range(
            &self.facts.authored_relationship_order,
            &self.facts.authored_relationships,
            id,
        )
    }

    pub(crate) fn incoming_authored_relationship_indices(&self, id: DeclarationId) -> &[u32] {
        slice_range(
            &self.facts.incoming_authored_relationship_order,
            &self.facts.incoming_authored_relationships,
            id,
        )
    }

    /// The declarations this one owns, in source order.
    pub(crate) fn child_declarations(&self, id: DeclarationId) -> &[DeclarationId] {
        slice_range(&self.facts.child_order, &self.facts.children, id)
    }

    /// The full inspection answer for one declaration.
    pub(crate) fn inspection(&self, id: DeclarationId) -> Option<ElementInspection> {
        let declaration = self.storage.declaration(id)?;
        let facts = self.storage.declaration_facts(id)?;
        Some(ElementInspection {
            identity: self.symbol_id(id)?,
            kind: element_kind::element_kind(declaration.kind),
            role: self.effective_membership_role(id),
            trigger_kind: facts.trigger_kind,
            name: declaration
                .name
                .resolved()
                .and_then(|name| self.storage.symbol(name))
                .map(Into::into),
            short_name: facts
                .short_name
                .resolved()
                .and_then(|name| self.storage.symbol(name))
                .map(Into::into),
            location: self.source_location(id)?,
            declaration_range: document_range(
                &self.storage,
                declaration.document,
                &declaration.span,
            )
            .ok()?,
            owner: declaration.owner.and_then(|owner| self.symbol_id(owner)),
            membership: self.membership_facts(id)?,
            documentation: self.documentation(id),
            multiplicity: self.multiplicity(id),
            modifiers: self.modifiers(id),
            implied_modifiers: [
                (
                    facts.modifiers.implied_abstract(declaration.kind),
                    ElementModifier::Abstract,
                ),
                (
                    facts.modifiers.implied_variation(declaration.kind),
                    ElementModifier::Variation,
                ),
            ]
            .into_iter()
            .filter_map(|(implied, modifier)| implied.then_some(modifier))
            .collect(),
            portion_kind: facts.portion_kind.map(|kind| match kind {
                crate::lower::facts::PortionKind::Snapshot => PortionKind::Snapshot,
                crate::lower::facts::PortionKind::Timeslice => PortionKind::Timeslice,
            }),
            direction: facts.direction.map(|direction| match direction {
                ParameterDirection::In => FeatureDirection::In,
                ParameterDirection::Out => FeatureDirection::Out,
                ParameterDirection::InOut => FeatureDirection::InOut,
            }),
            value: self.authored_value(id),
            evaluation: self.evaluation_for(id),
            relationships: self.relationships(id),
        })
    }

    /// A port's authored direction and typing conjugation, keyed by [`SymbolId`] for a consumer
    /// (the diagram projection) that only carries occurrence identities, not [`DeclarationId`]s.
    ///
    /// `direction` mirrors [`Self::inspection`]'s own field; `conjugated` is
    /// [`Self::port_is_conjugated`], settled the same way the "ports mirror direction" diagnostic
    /// reads it -- from the conjugation flag on the port's authored `FeatureTyping`, never from
    /// the spelling of a name. `None` when the symbol is not a known declaration.
    pub(crate) fn port_direction_and_conjugation(
        &self,
        symbol: SymbolId,
    ) -> Option<(Option<FeatureDirection>, bool)> {
        let id = self.declaration_of(symbol)?;
        let facts = self.storage.declaration_facts(id)?;
        let direction = facts.direction.map(|direction| match direction {
            ParameterDirection::In => FeatureDirection::In,
            ParameterDirection::Out => FeatureDirection::Out,
            ParameterDirection::InOut => FeatureDirection::InOut,
        });
        Some((direction, self.port_is_conjugated(id)))
    }

    /// The direction a port's directed features give it, keyed by [`SymbolId`]. Derived, and
    /// kept apart from the authored direction of [`Self::port_direction_and_conjugation`].
    /// See [`Self::port_feature_direction`].
    pub(crate) fn port_feature_direction_of(&self, symbol: SymbolId) -> Option<FeatureDirection> {
        let id = self.declaration_of(symbol)?;
        Some(match self.port_feature_direction(id)? {
            ParameterDirection::In => FeatureDirection::In,
            ParameterDirection::Out => FeatureDirection::Out,
            ParameterDirection::InOut => FeatureDirection::InOut,
        })
    }

    /// Whether an element is the entry, do or exit action of the state that owns it, keyed by
    /// [`SymbolId`] like [`Self::port_direction_and_conjugation`]. The three are action usages;
    /// only their membership tells them apart. `None` for every other element.
    pub(crate) fn state_subaction_kind(&self, symbol: SymbolId) -> Option<StateSubactionKind> {
        match self.effective_membership_role(self.declaration_of(symbol)?)? {
            MembershipRole::StateSubaction(kind) => Some(kind),
            _ => None,
        }
    }

    /// The accepting feature carried by a transition's canonical trigger action.
    pub(crate) fn owned_transition_trigger(
        &self,
        symbol: SymbolId,
    ) -> crate::diagram_query::DiagramTransitionFeature {
        use crate::diagram_query::DiagramTransitionFeature as Feature;
        let Some(transition) = self.declaration_of(symbol) else {
            return Feature::Unresolved;
        };
        let Some(action) = self
            .child_declarations(transition)
            .iter()
            .copied()
            .find(|child| {
                self.effective_membership_role(*child)
                    == Some(MembershipRole::TransitionTriggerAction)
            })
        else {
            return Feature::Absent;
        };
        for child in self.child_declarations(action) {
            let Some(facts) = self.storage.declaration_facts(*child) else {
                continue;
            };
            if let Some(kind) = facts.trigger_kind {
                let Some(argument) = &facts.rare().trigger_argument_text else {
                    return Feature::Unsupported;
                };
                let Some(inspection) = self.inspection(*child) else {
                    return Feature::Unresolved;
                };
                return Feature::Resolved {
                    label: format!("{} {argument}", kind.as_str()).into(),
                    target: inspection.identity,
                    source: inspection.location,
                };
            }
            if facts.is_trigger_payload_parameter {
                let Some(payload) = self.inspection(*child) else {
                    return Feature::Unresolved;
                };
                for reference in self.outgoing_reference_ids(*child) {
                    if self.storage.references[reference.index()].kind
                        != ReferenceKind::FeatureTyping
                    {
                        continue;
                    }
                    return match self.resolution.outcome(*reference) {
                        Some(ResolutionStatus::Resolved(target)) => match self.inspection(target) {
                            Some(inspection) => Feature::Resolved {
                                label: self
                                    .symbol_name(inspection.identity)
                                    .unwrap_or_default()
                                    .into(),
                                target: inspection.identity,
                                source: payload.location,
                            },
                            None => Feature::Unresolved,
                        },
                        Some(ResolutionStatus::Ambiguous(_)) => Feature::Ambiguous,
                        Some(ResolutionStatus::Unsupported) => Feature::Unsupported,
                        _ => Feature::Unresolved,
                    };
                }
            }
        }
        Feature::Unsupported
    }

    /// When a conditional succession is taken: its guard as written, or `else`. `None` for
    /// every other element. Settled where the succession is lowered.
    pub(crate) fn succession_guard(
        &self,
        symbol: SymbolId,
    ) -> Option<crate::diagram_query::DiagramSuccessionGuard> {
        use crate::diagram_query::DiagramSuccessionGuard;
        use crate::lower::facts::SuccessionGuard;
        let id = self.declaration_of(symbol)?;
        Some(
            match self
                .storage
                .declaration_facts(id)?
                .rare()
                .succession_guard
                .as_ref()?
            {
                SuccessionGuard::Condition(text) => DiagramSuccessionGuard::Condition(text.clone()),
                SuccessionGuard::Else => DiagramSuccessionGuard::Else,
            },
        )
    }

    /// What an accept, send or assignment action does, as written (`accept Press`,
    /// `assign level := 0`). The entry, do or exit action of a state that only holds other
    /// actions (`entry action { assign level := 0; }`) does what those do, in declaration order.
    /// `None` for every other element.
    pub(crate) fn action_text(&self, symbol: SymbolId) -> Option<Box<str>> {
        let action = self.declaration_of(symbol)?;
        let own = self
            .storage
            .declaration_facts(action)?
            .rare()
            .action_text
            .clone();
        own.or_else(|| {
            matches!(
                self.effective_membership_role(action)?,
                MembershipRole::StateSubaction(_)
            )
            .then(|| self.owned_actions_text(action))
            .flatten()
        })
    }

    /// The texts of the actions `action` owns, joined in declaration order. An owned action
    /// with neither a text nor a name is marked by an ellipsis rather than left out silently.
    fn owned_actions_text(&self, action: DeclarationId) -> Option<Box<str>> {
        let texts = self
            .child_declarations(action)
            .iter()
            .filter_map(|child| {
                let symbol = self.symbol_id(*child)?;
                let kind = element_kind::element_kind(self.storage.declaration(*child)?.kind);
                if !kind.conforms_to(ElementKind::ActionUsage) {
                    return None;
                }
                let facts = self.storage.declaration_facts(*child)?;
                Some(
                    facts
                        .rare()
                        .action_text
                        .clone()
                        .or_else(|| {
                            self.symbol_name(symbol)
                                .map(|name| format!("action {name}").into())
                        })
                        .or_else(|| self.owned_actions_text(*child))
                        .unwrap_or_else(|| "\u{2026}".into()),
                )
            })
            .collect::<Vec<_>>();
        (!texts.is_empty()).then(|| texts.join("; ").into())
    }

    /// Every workspace feature bound to another feature by its value (`in :>> level = s.level;`),
    /// with the feature it is bound to and that feature's authored path. A default value binds
    /// nothing yet, an initial value (`:=`) binds only at the start, and a computed value has no
    /// feature at its other end; none of these is listed.
    pub(crate) fn feature_value_bindings(&self) -> HashMap<SymbolId, (SymbolId, Box<str>)> {
        use crate::lower::facts::FeatureValueKind;
        let referents = self
            .resolution
            .feature_reference_expression_projections
            .iter()
            .map(|projection| (projection.expression, projection.referent))
            .chain(
                self.resolution
                    .feature_chain_expression_projections
                    .iter()
                    .map(|projection| (projection.expression, projection.target_feature)),
            )
            .collect::<HashMap<_, _>>();
        self.storage
            .feature_values
            .iter()
            .filter(|value| !value.is_default && value.kind == FeatureValueKind::Bind)
            .filter_map(|value| {
                let referent = *referents.get(&value.value)?;
                let authored = self
                    .outgoing_reference_ids(value.value)
                    .iter()
                    .find(|reference| {
                        self.resolution.outcome(**reference)
                            == Some(ResolutionStatus::Resolved(referent))
                    })
                    .and_then(|reference| self.storage.references.get(reference.index()))
                    .map(|reference| self.authored_path(reference.path).into())
                    .unwrap_or_default();
                Some((
                    self.symbol_id(value.declaration)?,
                    (self.symbol_id(referent)?, authored),
                ))
            })
            .collect()
    }

    /// Where the succession of a `then` shorthand starts, keyed by the [`SymbolId`] of what the
    /// `then` declared: its continuation to a named feature, or the node written after it.
    ///
    /// The source is settled when the body is lowered (SysML 7.17.4, see
    /// [`crate::lower::facts::ThenSource`]); a consumer must not work it out from the order of
    /// the members it happens to see. `None` for an element no `then` declared, and when the
    /// node a `first <node>;` names does not resolve.
    pub(crate) fn then_source(&self, symbol: SymbolId) -> Option<SymbolId> {
        use crate::lower::facts::ThenSource;
        let id = self.declaration_of(symbol)?;
        match self.storage.declaration_facts(id)?.then_source? {
            ThenSource::Declaration(source) => self.symbol_id(source),
            ThenSource::InitialNode(marker) => self
                .outgoing_reference_ids(marker)
                .iter()
                .filter(|reference| {
                    self.storage
                        .references
                        .get(reference.index())
                        .is_some_and(|record| record.kind == ReferenceKind::Succession)
                })
                .find_map(|reference| match self.resolution.outcome(*reference) {
                    Some(ResolutionStatus::Resolved(target)) => self.symbol_id(target),
                    _ => None,
                }),
        }
    }

    pub(crate) fn inspect(&self, symbol: SymbolId) -> QueryOutcome<ElementInspection> {
        let Some(id) = self.declaration_of(symbol) else {
            return self.query_outcome(QueryAnswer::Unresolved);
        };
        match self.inspection(id) {
            Some(inspection) => self.resolved_outcome(inspection),
            None => self.query_outcome(QueryAnswer::Unresolved),
        }
    }

    pub(crate) fn inspect_at(
        &self,
        document: &str,
        position: TextPosition,
    ) -> QueryOutcome<ElementInspectionAt> {
        let Some(document_id) = self.documents.document(&self.storage, document) else {
            return self.query_outcome(QueryAnswer::Unresolved);
        };
        let Some(positions) = self.documents.positions(document_id) else {
            return self.query_outcome(QueryAnswer::Unresolved);
        };

        let containing = positions
            .spans
            .innermost_containing(position)
            .and_then(|id| self.inspection(id));

        // The reference's own outcome is carried through rather than filtered to the resolved
        // case: "nothing here" and "here, but unresolved" are different answers.
        let referenced = leaf_ranges_containing(&positions.references, position)
            .next()
            .map_or(ReferenceAt::None, |reference_id| {
                match self.resolution.outcome(reference_id) {
                    Some(ResolutionStatus::Resolved(target)) => self
                        .inspection(target)
                        .map_or(ReferenceAt::Unresolved, |inspection| {
                            ReferenceAt::Resolved(Box::new(inspection))
                        }),
                    Some(ResolutionStatus::Ambiguous(candidates)) => ReferenceAt::Ambiguous(
                        self.resolution
                            .ambiguous_candidates(candidates)
                            .iter()
                            .filter_map(|candidate| self.inspection(*candidate))
                            .collect(),
                    ),
                    Some(ResolutionStatus::Unsupported) => ReferenceAt::Unsupported,
                    Some(ResolutionStatus::NonConverged) => ReferenceAt::Incomplete,
                    Some(ResolutionStatus::Unresolved) | None => ReferenceAt::Unresolved,
                }
            });

        self.resolved_outcome(ElementInspectionAt {
            containing,
            referenced,
        })
    }

    pub(crate) fn document_symbols(&self, document: &str) -> QueryOutcome<Box<[SymbolEntry]>> {
        let Some(document_id) = self.documents.document(&self.storage, document) else {
            return self.query_outcome(QueryAnswer::Unresolved);
        };
        let Some(positions) = self.documents.positions(document_id) else {
            return self.query_outcome(QueryAnswer::Unresolved);
        };
        let entries = positions
            .spans
            .iter()
            .filter_map(|(range, id)| {
                let declaration = self.storage.declaration(*id)?;
                Some(SymbolEntry {
                    identity: self.symbol_id(*id)?,
                    kind: element_kind::element_kind(declaration.kind),
                    name: declaration
                        .name
                        .resolved()
                        .and_then(|name| self.storage.symbol(name))
                        .map(Into::into),
                    owner: declaration.owner.and_then(|owner| self.symbol_id(owner)),
                    location: self.source_location(*id)?,
                    declaration_range: *range,
                })
            })
            .collect::<Vec<_>>();
        self.resolved_outcome(entries.into_boxed_slice())
    }

    pub(crate) fn search_elements(
        &self,
        search: ElementSearch,
    ) -> QueryOutcome<Box<[SymbolEntry]>> {
        let role = match search.source {
            ElementSource::Workspace => SourceRole::Workspace,
            ElementSource::StandardLibrary => SourceRole::StandardLibrary,
            ElementSource::Library => SourceRole::Library,
            ElementSource::External => SourceRole::External,
        };
        let mut entries = self
            .storage
            .declarations
            .iter()
            .enumerate()
            .filter_map(|(index, declaration)| {
                let document = self.storage.document(declaration.document)?;
                if document.role != role
                    || element_kind::element_kind(declaration.kind) != search.kind
                {
                    return None;
                }
                let id = DeclarationId::from_index(index).ok()?;
                let location = self.source_location(id)?;
                Some(SymbolEntry {
                    identity: self.symbol_id(id)?,
                    kind: search.kind,
                    name: declaration
                        .name
                        .resolved()
                        .and_then(|name| self.storage.symbol(name))
                        .map(Into::into),
                    owner: declaration.owner.and_then(|owner| self.symbol_id(owner)),
                    declaration_range: location.range,
                    location,
                })
            })
            .collect::<Vec<_>>();
        entries.sort_by(|left, right| {
            self.document_order(left.location.document, right.location.document)
                .then_with(|| left.location.range.cmp(&right.location.range))
                .then_with(|| left.identity.cmp(&right.identity))
        });
        self.resolved_outcome(entries.into_boxed_slice())
    }

    /// Whether this publication contains a declaration with the exact authored name and kind.
    ///
    /// This is publication-wide by construction. Consumers use it instead of searching one
    /// document's syntax outline or reconstructing qualified names.
    pub(crate) fn named_element_exists(&self, kind: ElementKind, name: &str) -> QueryOutcome<bool> {
        let exists = self.storage.declarations.iter().any(|declaration| {
            element_kind::element_kind(declaration.kind) == kind
                && declaration
                    .name
                    .resolved()
                    .and_then(|symbol| self.storage.symbol(symbol))
                    == Some(name)
        });
        self.resolved_outcome(exists)
    }

    /// Every declared element in canonical source order, with admitted-source provenance.
    pub(crate) fn all_elements(&self) -> QueryOutcome<Box<[PublishedElement]>> {
        let mut entries = self
            .storage
            .declarations
            .iter()
            .enumerate()
            .filter_map(|(index, declaration)| {
                let document = self.storage.document(declaration.document)?;
                let source = match document.role {
                    SourceRole::Workspace => ElementSource::Workspace,
                    SourceRole::StandardLibrary => ElementSource::StandardLibrary,
                    SourceRole::Library => ElementSource::Library,
                    SourceRole::External => ElementSource::External,
                };
                let id = DeclarationId::from_index(index).ok()?;
                Some(PublishedElement {
                    entry: self.symbol_entry(id)?,
                    source,
                })
            })
            .collect::<Vec<_>>();
        entries.sort_by(|left, right| {
            self.document_order(left.entry.location.document, right.entry.location.document)
                .then_with(|| left.entry.location.range.cmp(&right.entry.location.range))
                .then_with(|| left.entry.identity.cmp(&right.entry.identity))
        });
        self.resolved_outcome(entries.into_boxed_slice())
    }

    pub(crate) fn effective_features(&self, symbol: SymbolId) -> QueryOutcome<Box<[SymbolEntry]>> {
        let declaration = match self.single_declaration(symbol) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        let mut queue = std::collections::VecDeque::from([declaration]);
        // Membership exclusion is owned by the canonical Type derivation. In particular,
        // differently named and anonymous redefinitions replace their targets by identity.
        let eligible = self
            .owned_feature_members(declaration)
            .into_iter()
            .chain(self.inherited_feature_members(declaration))
            .collect::<std::collections::BTreeSet<_>>();
        // A usage's effective feature set starts with the types it has: those it is typed by and
        // those it inherits through the features it subsets (KerML 8.3.3.3.3). An untyped nested
        // `action a { ... }` subsets `Actions::Action::subactions` and so is an `Action`, with
        // its own `start` and `done`. Keeping the usage itself first also preserves any direct
        // nested features it authors.
        let mut feature_types = self.types.feature_types(declaration);
        feature_types.sort_by_key(|target| self.symbol_id(*target));
        queue.extend(feature_types);

        let mut visited = std::collections::BTreeSet::new();
        let mut names = std::collections::BTreeSet::<ShadowKey>::new();
        let mut result = Vec::new();
        while let Some(owner) = queue.pop_front() {
            if !visited.insert(owner) {
                continue;
            }
            let mut children = self
                .child_declarations(owner)
                .iter()
                .copied()
                .filter(|id| self.types.featuring_type(*id) == Some(owner))
                .collect::<Vec<_>>();
            children.sort_by(|left, right| {
                match (self.source_location(*left), self.source_location(*right)) {
                    (Some(left), Some(right)) => left
                        .document
                        .cmp(&right.document)
                        .then_with(|| left.range.cmp(&right.range)),
                    (Some(_), None) => std::cmp::Ordering::Less,
                    (None, Some(_)) => std::cmp::Ordering::Greater,
                    (None, None) => left.cmp(right),
                }
            });
            for child in children {
                if !eligible.contains(&child) {
                    continue;
                }
                let Some(entry) = self.symbol_entry(child) else {
                    continue;
                };
                // An anonymous member shadows nothing and is shadowed by nothing, so its key
                // is its own handle rather than a materialised identity string.
                let shadow_key = match entry.name.clone() {
                    Some(name) => ShadowKey::Named(name),
                    None => ShadowKey::Anonymous(entry.identity),
                };
                if names.insert(shadow_key) {
                    result.push(entry);
                }
            }

            let mut bases = self
                .types
                .supertypes(owner)
                .iter()
                .filter(|(_, scopes)| {
                    types::scopes_of(*scopes)
                        .any(|scope| scope == types::ScopeBits::Subclassification)
                })
                .map(|(target, _)| *target)
                .collect::<Vec<_>>();
            bases.sort_by_key(|target| self.symbol_id(*target));
            queue.extend(bases);
        }
        self.resolved_outcome(result.into_boxed_slice())
    }

    pub(crate) fn effective_identification(
        &self,
        symbol: SymbolId,
    ) -> QueryOutcome<crate::EffectiveIdentification<'_>> {
        let declaration = match self.single_declaration(symbol) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        let Some(facts) = self.resolution.effective_names.get(declaration.index()) else {
            return self.query_outcome(QueryAnswer::Incomplete);
        };
        let component = |value| {
            use crate::resolve::results::EffectiveNameOutcome;
            Some(match value {
                EffectiveNameOutcome::Resolved(name) => {
                    crate::EffectiveName::Resolved(self.storage.symbol(name)?)
                }
                EffectiveNameOutcome::Absent => crate::EffectiveName::Absent,
                EffectiveNameOutcome::Unresolved => crate::EffectiveName::Unresolved,
                EffectiveNameOutcome::NonConverged => crate::EffectiveName::NonConverged,
            })
        };
        let (Some(name), Some(short_name)) = (component(facts.name), component(facts.short_name))
        else {
            return self.query_outcome(QueryAnswer::Incomplete);
        };
        self.resolved_outcome(crate::EffectiveIdentification {
            name,
            short_name,
            provenance: facts.provenance,
        })
    }

    pub(crate) fn symbol_entry(&self, id: DeclarationId) -> Option<SymbolEntry> {
        let declaration = self.storage.declaration(id)?;
        let location = self.source_location(id)?;
        Some(SymbolEntry {
            identity: self.symbol_id(id)?,
            kind: element_kind::element_kind(declaration.kind),
            name: declaration
                .name
                .resolved()
                .and_then(|name| self.storage.symbol(name))
                .map(Into::into),
            owner: declaration.owner.and_then(|owner| self.symbol_id(owner)),
            declaration_range: location.range,
            location,
        })
    }
}
