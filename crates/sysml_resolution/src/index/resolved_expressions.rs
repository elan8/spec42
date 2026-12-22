//! Phase 6: the resolved structure of every authored constraint / calc / value expression.
//!
//! [`crate::index::expressions::ExpressionIndex`] settles what an expression *evaluates to*; this
//! index settles what it *is* -- the same tree resolution already walks to fold constants, kept
//! this time instead of discarded.
//!
//! One flat node arena per declaration. The walk is gated by the canonical classifier
//! ([`classify_authored_node`]): an expression those reject is
//! [`ExpressionOutcome::Unsupported`] and no tree is offered, so this module never widens the
//! supported-shape boundary the evaluation engine owns. Within an accepted expression the walk
//! threads the operand ordinal in lockstep with lowering, so `FeatureReference` node *n* names the
//! `n`-th [`ReferenceKind::ExpressionOperand`] reference the declaration authored -- the same
//! pairing `EvalNode::Operand` relies on.

use sysml_v2_parser::ast::{BinaryOperator, Expression, Node, Span, UnaryOperator};
use sysml_v2_parser::ParsedDocument;

use crate::evaluate::classify::{
    classify_authored_node, is_arithmetic_operator, is_comparison_operator, is_logical_operator,
    is_unary_operator,
};
use crate::evaluate::fold::literal_expression_value;
pub(crate) use crate::expression::{
    ContextualExpressionResult, ContextualExpressionRow, ContextualTree, ContextualTreeRef,
    RawExpressionNode, RawExpressionNodeKind, ResolvedExpressionRow,
};
use crate::expression::{
    ExpressionNode, ExpressionNodeKind, ExpressionOperator, ExpressionOutcome, PublishedExpression,
};
use crate::index::types::{ScopeBits, TypeIndex};
use crate::lower::facts::{AuthoredExpression, PendingEvaluationFact};
use crate::lower::storage::{ParsedSources, SemanticModelStorage};
use crate::model::evaluation::evaluated_scalar;
use crate::model::resolver::SemanticModel;
use crate::model::span::document_range;
use crate::model::AuthoredReferenceId;
use crate::model::DeclarationId;
use crate::model::DocumentIdx;
use crate::model::ReferenceKind;
use crate::model::SymbolPathId;
use crate::pipeline::schedule::BuildSchedule;
use crate::resolve::names::EffectiveScopeIndex;
use crate::resolve::results::{ResolutionError, ResolutionResults, ResolutionStatus};
use crate::OccurrenceRole;
use crate::QueryAnswer;
use crate::QueryOutcome;
use crate::SourceLocation;
use crate::SymbolId;
use crate::TextPosition;
use crate::TextRange;
use crate::{ContextualExpressionOutcome, PublishedContextualExpression};

type RoleReferenceIndex = std::collections::BTreeMap<
    (DocumentIdx, ReferenceKind, usize, usize),
    Vec<AuthoredReferenceId>,
>;

impl ResolvedExpressionRow {
    fn unsupported(document: DocumentIdx) -> Self {
        Self {
            result_typing: crate::index::expression_typing::RawResultTyping::Unsettled,
            outcome: ExpressionOutcome::Unsupported,
            document,
            nodes: Default::default(),
            root: None,
        }
    }
}

/// Every declaration's resolved expression tree, indexed by declaration ordinal.
#[derive(Debug)]
pub(crate) struct ResolvedExpressionIndex {
    pub(crate) rows: Box<[Option<ResolvedExpressionRow>]>,
    /// Each Function's or Expression's result expression
    /// ([`crate::lower::storage::SemanticModelStorage::result_expression_of`]): the owner's
    /// expression body is that element's row.
    bodies: Box<[Option<DeclarationId>]>,
    pub(crate) contextual: ContextualExpressionRows,
}

pub(crate) type ContextualEntry = ((DeclarationId, DeclarationId), ContextualExpressionRow);

/// Contextual expression rows keyed by `(context, element)`, stored as one exactly sized,
/// key-sorted chunk per context.
#[derive(Debug, Default)]
pub(crate) struct ContextualExpressionRows {
    chunks: Box<[Box<[ContextualEntry]>]>,
}

impl ContextualExpressionRows {
    /// One key-sorted chunk per context, in ascending context order.
    pub(crate) fn chunks_mut(&mut self) -> &mut [Box<[ContextualEntry]>] {
        &mut self.chunks
    }

    /// Every row, in the same `(context, element)` order as [`Self::iter`].
    pub(crate) fn values_mut(&mut self) -> impl Iterator<Item = &mut ContextualExpressionRow> {
        self.chunks
            .iter_mut()
            .flat_map(|chunk| chunk.iter_mut())
            .map(|(_, row)| row)
    }

    fn chunk(&self, context: DeclarationId) -> Option<usize> {
        self.chunks
            .binary_search_by_key(&context, |chunk| chunk[0].0 .0)
            .ok()
    }

    pub(crate) fn get(
        &self,
        key: &(DeclarationId, DeclarationId),
    ) -> Option<&ContextualExpressionRow> {
        let chunk = &self.chunks[self.chunk(key.0)?];
        let index = chunk.binary_search_by_key(key, |(key, _)| *key).ok()?;
        Some(&chunk[index].1)
    }

    #[cfg(test)]
    pub(crate) fn get_mut(
        &mut self,
        key: &(DeclarationId, DeclarationId),
    ) -> Option<&mut ContextualExpressionRow> {
        let chunk = self.chunk(key.0)?;
        let chunk = &mut self.chunks[chunk];
        let index = chunk.binary_search_by_key(key, |(key, _)| *key).ok()?;
        Some(&mut chunk[index].1)
    }

    #[cfg(test)]
    pub(crate) fn keys(&self) -> impl Iterator<Item = &(DeclarationId, DeclarationId)> {
        self.iter().map(|(key, _)| key)
    }

    pub(crate) fn iter(
        &self,
    ) -> impl Iterator<Item = (&(DeclarationId, DeclarationId), &ContextualExpressionRow)> {
        self.chunks
            .iter()
            .flat_map(|chunk| chunk.iter())
            .map(|(key, row)| (key, row))
    }

    pub(crate) fn range(
        &self,
        range: std::ops::RangeInclusive<(DeclarationId, DeclarationId)>,
    ) -> impl Iterator<Item = (&(DeclarationId, DeclarationId), &ContextualExpressionRow)> {
        let (start, end) = range.into_inner();
        let first = self.chunks.partition_point(|chunk| chunk[0].0 .0 < start.0);
        self.chunks[first..]
            .iter()
            .take_while(move |chunk| chunk[0].0 .0 <= end.0)
            .flat_map(|chunk| chunk.iter())
            .skip_while(move |(key, _)| *key < start)
            .take_while(move |(key, _)| *key <= end)
            .map(|(key, row)| (key, row))
    }
}

/// The settled facts this index reads, borrowed from the phase products that own them.
pub(crate) struct ResolvedExpressionInputs<'a> {
    pub(crate) storage: &'a SemanticModelStorage,
    pub(crate) sources: &'a ParsedSources,
    pub(crate) resolution: &'a ResolutionResults,
    pub(crate) types: &'a TypeIndex,
    pub(crate) scopes: &'a EffectiveScopeIndex,
    pub(crate) direct_names: &'a crate::resolve::names::NameIndex,
    pub(crate) effective_imports: &'a crate::resolve::names::NameIndex,
}

impl ResolvedExpressionIndex {
    /// Classifies every authored constraint / calc / value expression into its resolved tree.
    pub(crate) fn build(
        inputs: &ResolvedExpressionInputs<'_>,
        schedule: BuildSchedule,
    ) -> Result<Self, ResolutionError> {
        let count = inputs.storage.declarations.len();
        let mut rows: Vec<Option<ResolvedExpressionRow>> =
            std::iter::repeat_with(|| None).take(count).collect();
        let mut role_references = RoleReferenceIndex::new();
        for (index, reference) in inputs.storage.references.iter().enumerate() {
            if matches!(
                reference.kind,
                ReferenceKind::InvocationCallee | ReferenceKind::MetaCastTarget
            ) {
                let document = inputs
                    .storage
                    .declaration(reference.source)
                    .ok_or(ResolutionError::InvalidStorage)?
                    .document;
                role_references
                    .entry((
                        document,
                        reference.kind,
                        reference.span.offset,
                        reference.span.len,
                    ))
                    .or_default()
                    .push(
                        AuthoredReferenceId::from_index(index)
                            .map_err(|_| ResolutionError::Capacity)?,
                    );
            }
        }

        // The `ExpressionOperand` references a declaration authored, in ordinal order. Slot `n`
        // pairs with the `n`-th `FeatureReference` the walk produces for that declaration.
        let mut ordered: std::collections::BTreeMap<DeclarationId, Vec<AuthoredReferenceId>> =
            std::collections::BTreeMap::new();
        let mut member_access: std::collections::BTreeMap<DeclarationId, Vec<AuthoredReferenceId>> =
            std::collections::BTreeMap::new();
        for (index, reference) in inputs.storage.references.iter().enumerate() {
            // `AuthoredReferenceId::from_index` is computed per matched kind, not once up front
            // for every reference in the model: most references are neither an ExpressionOperand
            // nor a MemberAccessOperand, and this loop runs once per reference in the whole
            // workspace, not once per expression.
            if reference.kind == ReferenceKind::ExpressionOperand {
                let id = AuthoredReferenceId::from_index(index)
                    .map_err(|_| ResolutionError::Capacity)?;
                ordered.entry(reference.source).or_default().push(id);
            } else if reference.kind == ReferenceKind::MemberAccessOperand {
                let id = AuthoredReferenceId::from_index(index)
                    .map_err(|_| ResolutionError::Capacity)?;
                member_access.entry(reference.source).or_default().push(id);
            }
        }
        for slots in ordered.values_mut() {
            slots.sort_by_key(|id| inputs.storage.references[id.index()].ordinal);
        }
        for slots in member_access.values_mut() {
            slots.sort_by_key(|id| inputs.storage.references[id.index()].ordinal);
        }
        let empty: Vec<AuthoredReferenceId> = Vec::new();

        // A declaration can author several boolean expressions in one constraint body; they are
        // conjoined into one tree, in authored (operand-ordinal) order.
        let mut by_declaration: std::collections::BTreeMap<
            DeclarationId,
            Vec<&PendingEvaluationFact>,
        > = std::collections::BTreeMap::new();
        for pending in inputs.storage.evaluation_facts.iter() {
            by_declaration
                .entry(pending.declaration)
                .or_default()
                .push(pending);
        }
        for (declaration, mut pendings) in by_declaration {
            pendings.sort_by_key(|pending| pending.expression.operand_start);
            let row = classify_declaration(
                inputs,
                &pendings,
                ordered.get(&declaration).unwrap_or(&empty),
                member_access.get(&declaration).unwrap_or(&empty),
                &role_references,
            );
            if let Some(slot) = rows.get_mut(declaration.index()) {
                *slot = Some(row);
            }
        }

        // A Function or Expression's body is its result expression's row.
        let bodies = inputs.storage.value_expressions();
        let body = |declaration: DeclarationId| -> Option<&ResolvedExpressionRow> {
            rows.get(declaration.index())
                .and_then(Option::as_ref)
                .or_else(|| {
                    let expression = bodies.get(declaration.index()).copied().flatten()?;
                    rows.get(expression.index()).and_then(Option::as_ref)
                })
        };
        // Retain only substitution identities an expression can actually consume. Scope
        // members unrelated to bodies or operand bindings need no contextual map entry.
        let mut expression_elements = vec![false; count];
        let mut relevant = vec![false; count];
        for index in 0..count {
            let declaration =
                DeclarationId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
            expression_elements[index] = body(declaration).is_some()
                || inputs.types.specialization.entries(declaration).iter().any(
                    |(ancestor, scopes)| {
                        scopes & ScopeBits::Redefinition.bit() != 0 && body(*ancestor).is_some()
                    },
                );
            relevant[index] = expression_elements[index];
        }
        for row in rows.iter().flatten() {
            for node in row.nodes.iter() {
                if let RawExpressionNodeKind::FeatureReference {
                    target, reference, ..
                } = &node.kind
                {
                    if let Some(target) = target {
                        relevant[target.index()] = true;
                    }
                    if let Some(ResolutionStatus::Resolved(root)) = reference
                        .and_then(|reference| inputs.resolution.member_access_paths.get(&reference))
                        .and_then(|path| path.first())
                    {
                        relevant[root.index()] = true;
                    }
                }
            }
        }
        let settled_ambiguous = &inputs.resolution.ambiguous_candidates[..];
        let contexts = schedule.map_init(
            0..count,
            || (Vec::new(), settled_ambiguous.to_vec()),
            |(contextual, ambiguous_candidates), context_index| {
            let context =
                DeclarationId::from_index(context_index).map_err(|_| ResolutionError::Capacity)?;
            let members = inputs.scopes.members(Some(context));
            if !members
                .iter()
                .any(|member| expression_elements[member.index()])
            {
                return Ok(None);
            }
            let substitutions = effective_substitutions(inputs.types, members, &relevant);
            for (&element, effective) in &substitutions {
                let effective = effective.as_slice();
                if !expression_elements[element.index()] {
                    continue;
                }
                if effective.len() != 1 {
                    contextual.push((
                        (context, element),
                        ContextualExpressionRow {
                            evaluation: crate::EvaluationState::NotRun,
                            resolved_unit: None,
                            unbound_inputs: Box::default(),
                            authored: element,
                            effective: element,
                            result: ContextualExpressionResult::Ambiguous(
                                effective.to_vec().into_boxed_slice(),
                            ),
                        },
                    ));
                    continue;
                }
                let effective = effective[0];
                let mut origins = Vec::new();
                if body(effective).is_some() {
                    origins.push(effective);
                } else {
                    origins.extend(
                        inputs
                            .types
                            .specialization
                            .entries(effective)
                            .iter()
                            .filter(|(_, scopes)| scopes & ScopeBits::Redefinition.bit() != 0)
                            .map(|(ancestor, _)| *ancestor)
                            .filter(|ancestor| body(*ancestor).is_some()),
                    );
                    let all = origins.clone();
                    origins.retain(|general| {
                        !all.iter().any(|specific| {
                            specific != general
                                && inputs.types.specialization.reaches(
                                    *specific,
                                    *general,
                                    ScopeBits::Redefinition,
                                )
                        })
                    });
                }
                if origins.is_empty() {
                    continue;
                }
                if origins.len() != 1 {
                    contextual.push((
                        (context, element),
                        ContextualExpressionRow {
                            evaluation: crate::EvaluationState::NotRun,
                            resolved_unit: None,
                            unbound_inputs: Box::default(),
                            authored: element,
                            effective,
                            result: ContextualExpressionResult::Ambiguous(
                                origins.into_boxed_slice(),
                            ),
                        },
                    ));
                    continue;
                }
                let origin = origins[0];
                let Some(owner) = inputs
                    .storage
                    .declaration(origin)
                    .and_then(|declaration| declaration.owner)
                else {
                    continue;
                };
                if context != owner
                    && !inputs.types.specialization.reaches(
                        context,
                        owner,
                        ScopeBits::AnySpecialization,
                    )
                {
                    continue;
                }
                let base = body(origin).ok_or(ResolutionError::InvalidStorage)?;
                let mut ambiguous = Vec::new();
                let mut unresolved = false;
                let mut replacements = Vec::new();
                for (node_index, node) in base.nodes.iter().enumerate() {
                    let RawExpressionNodeKind::FeatureReference {
                        target: original_target,
                        reference,
                        ..
                    } = &node.kind
                    else {
                        continue;
                    };
                    let mut target = *original_target;
                    if let Some(reference_id) = reference {
                        let root = inputs
                            .resolution
                            .member_access_paths
                            .get(reference_id)
                            .and_then(|path| path.first());
                        if matches!(root, Some(ResolutionStatus::Resolved(root)) if substitutions.contains_key(root))
                        {
                            let mut contextual_reference =
                                inputs.storage.references[reference_id.index()].clone();
                            contextual_reference.source = context;
                            let mut candidates = Vec::new();
                            let mut next_candidates = Vec::new();
                            ambiguous_candidates.truncate(settled_ambiguous.len());
                            let mut work = crate::resolve::results::ResolutionWork::default();
                            let status = crate::resolve::resolve_member_access_reference(
                                &inputs.storage.declarations,
                                &inputs.storage.paths,
                                &contextual_reference,
                                &inputs.resolution.outcomes,
                                crate::resolve::ResolutionIndexes {
                                    direct_names: inputs.direct_names,
                                    exported_names: inputs.direct_names,
                                    effective_imports: Some(inputs.effective_imports),
                                    exported_imports: Some(inputs.effective_imports),
                                    inherited_names: Some(&inputs.resolution.inherited_names),
                                    memberships: None,
                                },
                                crate::resolve::ResolutionScratch {
                                    ambiguous_candidates,
                                    candidates: &mut candidates,
                                    next_candidates: &mut next_candidates,
                                    work: &mut work,
                                },
                            )?;
                            match status {
                                ResolutionStatus::Resolved(resolved) => target = Some(resolved),
                                ResolutionStatus::Ambiguous(range) => ambiguous.extend_from_slice(
                                    &ambiguous_candidates
                                        [range.start as usize..(range.start + range.len) as usize],
                                ),
                                _ => unresolved = true,
                            }
                            if target != *original_target {
                                replacements.push((node_index, target));
                            }
                            continue;
                        }
                    }
                    let Some(target) = &mut target else {
                        continue;
                    };
                    let Some(target_owner) = inputs
                        .storage
                        .declaration(*target)
                        .and_then(|declaration| declaration.owner)
                    else {
                        continue;
                    };
                    if target_owner != owner
                        && !inputs.types.specialization.reaches(
                            owner,
                            target_owner,
                            ScopeBits::AnySpecialization,
                        )
                    {
                        continue;
                    }
                    match substitutions
                        .get(target)
                        .map_or(&[][..], EffectiveCandidates::as_slice)
                    {
                        [one] => *target = *one,
                        [] => {
                            unresolved = true;
                        }
                        many => ambiguous.extend_from_slice(many),
                    }
                    if Some(*target) != *original_target {
                        replacements.push((node_index, Some(*target)));
                    }
                }
                ambiguous.sort_unstable();
                ambiguous.dedup();
                contextual.push((
                    (context, element),
                    ContextualExpressionRow {
                        evaluation: crate::EvaluationState::NotRun,
                        resolved_unit: None,
                        unbound_inputs: Box::default(),
                        authored: origin,
                        effective,
                        result: if unresolved {
                            ContextualExpressionResult::Unresolved
                        } else if ambiguous.is_empty() {
                            ContextualExpressionResult::Resolved(if replacements.is_empty() {
                                ContextualTree::Authored
                            } else {
                                let mut row = base.clone();
                                let nodes = std::sync::Arc::make_mut(&mut row.nodes);
                                for (index, replacement) in replacements {
                                    if let RawExpressionNodeKind::FeatureReference {
                                        target, ..
                                    } = &mut nodes[index].kind
                                    {
                                        *target = replacement;
                                    }
                                }
                                ContextualTree::Rebound(Box::new(row))
                            })
                        } else {
                            ContextualExpressionResult::Ambiguous(ambiguous.into_boxed_slice())
                        },
                    },
                ));
            }
            Ok((!contextual.is_empty()).then(|| contextual.drain(..).collect::<Box<[_]>>()))
        });
        let mut chunks = Vec::new();
        for chunk in contexts {
            chunks.extend(chunk?);
        }
        Ok(Self {
            rows: rows.into_boxed_slice(),
            bodies,
            contextual: ContextualExpressionRows {
                chunks: chunks.into_boxed_slice(),
            },
        })
    }

    pub(crate) fn row(&self, declaration: DeclarationId) -> Option<&ResolvedExpressionRow> {
        self.rows
            .get(declaration.index())
            .and_then(|row| row.as_ref())
    }

    /// The expression body of `declaration`: its own row, or for a Function or Expression the
    /// row of its result expression.
    pub(crate) fn body(&self, declaration: DeclarationId) -> Option<&ResolvedExpressionRow> {
        body_row(&self.rows, &self.bodies, declaration)
    }

    /// The resolved tree of a contextual row authored by `authored`. `None` only when a
    /// [`ContextualTree::Authored`] or [`ContextualTree::Retyped`] row names an element without a
    /// body (a broken storage invariant).
    pub(crate) fn contextual_tree<'a>(
        &'a self,
        authored: DeclarationId,
        tree: &'a ContextualTree,
    ) -> Option<ContextualTreeRef<'a>> {
        let (row, result_typing) = match tree {
            ContextualTree::Authored => {
                let row = self.body(authored)?;
                (row, &row.result_typing)
            }
            ContextualTree::Retyped(typing) => (self.body(authored)?, typing),
            ContextualTree::Rebound(row) => (&**row, &row.result_typing),
        };
        Some(ContextualTreeRef {
            result_typing,
            outcome: row.outcome,
            document: row.document,
            nodes: &row.nodes,
            root: row.root,
        })
    }

    /// Stores each resolved contextual row's settled typing, in [`ContextualExpressionRows::iter`]
    /// order, after every body row's typing is settled.
    pub(crate) fn settle_contextual_typing(
        &mut self,
        typings: Vec<Option<crate::index::expression_typing::RawResultTyping>>,
    ) {
        let Self {
            rows,
            bodies,
            contextual,
        } = self;
        for (value, typing) in contextual.values_mut().zip(typings) {
            let (ContextualExpressionResult::Resolved(tree), Some(typing)) =
                (&mut value.result, typing)
            else {
                continue;
            };
            match tree {
                ContextualTree::Rebound(row) => row.result_typing = typing,
                ContextualTree::Authored | ContextualTree::Retyped(_) => {
                    let Some(base) = body_row(rows, bodies, value.authored) else {
                        continue;
                    };
                    *tree = if base.result_typing == typing {
                        ContextualTree::Authored
                    } else {
                        ContextualTree::Retyped(typing)
                    };
                }
            }
        }
    }
}

fn body_row<'a>(
    rows: &'a [Option<ResolvedExpressionRow>],
    bodies: &[Option<DeclarationId>],
    declaration: DeclarationId,
) -> Option<&'a ResolvedExpressionRow> {
    let row = |declaration: DeclarationId| rows.get(declaration.index()).and_then(Option::as_ref);
    row(declaration).or_else(|| row(bodies.get(declaration.index()).copied().flatten()?))
}

/// Identity-based effective substitutions: only canonical feature-specialization edges can
/// replace a reference. Equal display names alone never establish a substitution.
enum EffectiveCandidates {
    One(DeclarationId),
    Many(Vec<DeclarationId>),
}

impl EffectiveCandidates {
    fn as_slice(&self) -> &[DeclarationId] {
        match self {
            Self::One(one) => std::slice::from_ref(one),
            Self::Many(many) => many,
        }
    }

    fn push(&mut self, candidate: DeclarationId) {
        match self {
            Self::One(one) if *one == candidate => {}
            Self::One(one) => *self = Self::Many(vec![*one, candidate]),
            Self::Many(many) => many.push(candidate),
        }
    }
}

fn effective_substitutions(
    types: &TypeIndex,
    members: &[DeclarationId],
    relevant: &[bool],
) -> std::collections::BTreeMap<DeclarationId, EffectiveCandidates> {
    let mut substitutions: std::collections::BTreeMap<_, EffectiveCandidates> =
        std::collections::BTreeMap::new();
    for &member in members {
        if relevant[member.index()] {
            substitutions
                .entry(member)
                .and_modify(|candidates: &mut EffectiveCandidates| candidates.push(member))
                .or_insert(EffectiveCandidates::One(member));
        }
        for &(ancestor, scopes) in types.specialization.entries(member) {
            if scopes & ScopeBits::Redefinition.bit() != 0 && relevant[ancestor.index()] {
                substitutions
                    .entry(ancestor)
                    .and_modify(|candidates| candidates.push(member))
                    .or_insert(EffectiveCandidates::One(member));
            }
        }
    }
    for candidates in substitutions.values_mut() {
        let EffectiveCandidates::Many(candidates) = candidates else {
            continue;
        };
        candidates.sort_unstable();
        candidates.dedup();
        if candidates.len() < 2 {
            continue;
        }
        let all = candidates.clone();
        candidates.retain(|general| {
            !all.iter().any(|specific| {
                specific != general
                    && types
                        .specialization
                        .reaches(*specific, *general, ScopeBits::Redefinition)
            })
        });
    }
    substitutions
}

fn classify_declaration(
    inputs: &ResolvedExpressionInputs<'_>,
    pendings: &[&PendingEvaluationFact],
    operands: &[AuthoredReferenceId],
    member_access: &[AuthoredReferenceId],
    role_references: &RoleReferenceIndex,
) -> ResolvedExpressionRow {
    let document = pendings
        .first()
        .map_or(DocumentIdx(0), |pending| pending.expression.document);

    // The canonical accept boundary. If any authored expression on this declaration is a shape
    // the evaluation classifier rejects, the whole declaration reports `unsupported` -- a
    // conjunction with an unmodelled clause is not a tree this slice can hand back honestly.
    for pending in pendings {
        let Some(parsed) = inputs.sources.parsed(pending.expression.document) else {
            return ResolvedExpressionRow::unsupported(document);
        };
        if canonical_classification(parsed, &pending.expression).is_none() {
            return ResolvedExpressionRow::unsupported(document);
        }
    }

    let mut builder = TreeBuilder {
        storage: inputs.storage,
        resolution: inputs.resolution,
        parsed: None,
        document,
        role_references,
        operands,
        member_access: member_access.to_vec(),
        next_ordinal: 0,
        nodes: Vec::new(),
    };
    let mut roots = Vec::with_capacity(pendings.len());
    for pending in pendings {
        let Some(parsed) = inputs.sources.parsed(pending.expression.document) else {
            return ResolvedExpressionRow::unsupported(document);
        };
        builder.parsed = Some(parsed);
        builder.document = pending.expression.document;
        match builder.walk(&pending.expression.node, Span::dummy()) {
            Some(root) => roots.push(root),
            None => return ResolvedExpressionRow::unsupported(document),
        }
    }

    // The walk mirrors the canonical classifier's operand traversal, so it must consume exactly
    // the operand references lowering pushed for this declaration. A mismatch would mispair every
    // `FeatureReference` after the drift point, so it degrades to "no tree" rather than a wrong
    // one -- and fails a debug build so a test catches it.
    debug_assert_eq!(
        builder.next_ordinal as usize,
        operands.len(),
        "resolved-expression walk consumed a different operand count than lowering pushed"
    );
    if builder.next_ordinal as usize != operands.len() {
        return ResolvedExpressionRow::unsupported(document);
    }

    let root = match roots.as_slice() {
        [] => return ResolvedExpressionRow::unsupported(document),
        [single] => *single,
        many => builder.push(
            RawExpressionNodeKind::Operator {
                operator: ExpressionOperator::And,
                operands: many.to_vec().into_boxed_slice(),
            },
            Span::dummy(),
        ),
    };
    ResolvedExpressionRow {
        result_typing: crate::index::expression_typing::RawResultTyping::Unsettled,
        outcome: ExpressionOutcome::Resolved,
        document,
        nodes: builder.nodes.into(),
        root: Some(root),
    }
}

fn canonical_classification(
    parsed: &ParsedDocument,
    expression: &AuthoredExpression,
) -> Option<()> {
    let mut ordinal = expression.operand_start;
    classify_authored_node(parsed, expression, &mut ordinal).map(|_| ())
}

struct TreeBuilder<'a> {
    storage: &'a SemanticModelStorage,
    resolution: &'a ResolutionResults,
    parsed: Option<&'a ParsedDocument>,
    document: DocumentIdx,
    role_references: &'a RoleReferenceIndex,
    operands: &'a [AuthoredReferenceId],
    /// `MemberAccessOperand` references still available to pair with a dotted chain, matched by
    /// source span so an invocation callee is not consumed as an operand leaf.
    member_access: Vec<AuthoredReferenceId>,
    /// The global operand ordinal the next `FeatureReference` leaf consumes, dense from zero
    /// across every authored expression on the declaration.
    next_ordinal: u32,
    nodes: Vec<RawExpressionNode>,
}

impl TreeBuilder<'_> {
    /// A callee or metaclass has its own reference role and never consumes an operand ordinal.
    fn role_reference(&mut self, kind: ReferenceKind, span: Span) -> Option<u32> {
        let ids = self
            .role_references
            .get(&(self.document, kind, span.offset, span.len))?;
        let reference_id = *ids.first()?;
        let reference = &self.storage.references[reference_id.index()];
        let resolved = |id| match self.resolution.outcome(id) {
            Some(ResolutionStatus::Resolved(target)) => Some(target),
            _ => None,
        };
        let first = resolved(reference_id);
        let target = if ids.iter().all(|id| resolved(*id) == first) {
            first
        } else {
            None
        };
        Some(self.push(
            RawExpressionNodeKind::FeatureReference {
                target,
                authored: authored_path(self.storage, reference.path).into_boxed_str(),
                reference: Some(reference_id),
            },
            span,
        ))
    }
    fn push(&mut self, kind: RawExpressionNodeKind, span: Span) -> u32 {
        let index = self.nodes.len() as u32;
        self.nodes.push(RawExpressionNode {
            kind,
            span,
            operator_span: None,
        });
        index
    }

    /// Consumes the next authored operand reference and produces a `FeatureReference` node.
    fn feature_reference(&mut self, fallback_span: Span) -> u32 {
        let index = self.next_ordinal as usize;
        self.next_ordinal = self.next_ordinal.saturating_add(1);
        let reference_id = self.operands.get(index).copied();
        let (target, authored, span) = match reference_id {
            Some(reference_id) => {
                let reference = &self.storage.references[reference_id.index()];
                let target = match self.resolution.outcome(reference_id) {
                    Some(ResolutionStatus::Resolved(declaration)) => Some(declaration),
                    _ => None,
                };
                (
                    target,
                    authored_path(self.storage, reference.path).into_boxed_str(),
                    reference.span,
                )
            }
            None => (None, Box::from(""), fallback_span),
        };
        self.push(
            RawExpressionNodeKind::FeatureReference {
                target,
                authored,
                reference: reference_id,
            },
            span,
        )
    }

    /// Pairs a dotted chain with the `MemberAccessOperand` lowered for the same span.
    ///
    /// A root expression has no span of its own (`Span::dummy`). `self.member_access` is seeded
    /// once per declaration, ordinal-sorted (source order), and pendings are walked in that same
    /// source order (`operand_start`-sorted) with every nested (non-root) chain in an earlier
    /// pending already matched-and-removed by the time a later pending's root is walked -- so the
    /// earliest remaining entry is always this root's own chain, even when the declaration
    /// authors several independent bare dotted-chain expressions (e.g.
    /// `require constraint { s.enabled; t.ready; }`), not just one. Requiring exactly one
    /// candidate to *remain* here (rather than taking the earliest) would treat every such
    /// declaration but the last pending as unpaired, downgrading the whole declaration to
    /// `Unsupported` instead of resolving each chain.
    fn member_access_feature(&mut self, span: Span) -> Option<u32> {
        let position = if span == Span::dummy() {
            (!self.member_access.is_empty()).then_some(0)
        } else {
            self.member_access
                .iter()
                .position(|id| self.storage.references[id.index()].span == span)
        }?;
        let reference_id = self.member_access.remove(position);
        let reference = &self.storage.references[reference_id.index()];
        let target = match self.resolution.outcome(reference_id) {
            Some(ResolutionStatus::Resolved(declaration)) => Some(declaration),
            _ => None,
        };
        let authored = authored_path(self.storage, reference.path).into_boxed_str();
        let span = reference.span;
        Some(self.push(
            RawExpressionNodeKind::FeatureReference {
                target,
                authored,
                reference: Some(reference_id),
            },
            span,
        ))
    }

    /// Walks one AST expression node, mirroring `classify_constraint_node` / `classify_calc_node`'s
    /// traversal order and operand-ordinal threading. Returns `None` for a shape outside the slice.
    /// `outer_span` is the enclosing node's span, used where the node itself carries none (the
    /// root of an `AuthoredExpression` is a bare `Expression`, not a `Node<Expression>`).
    fn walk(&mut self, node: &Expression, outer_span: Span) -> Option<u32> {
        match node {
            Expression::LiteralInteger(_)
            | Expression::LiteralReal(_)
            | Expression::LiteralBoolean(_)
            | Expression::LiteralString(_)
            | Expression::Bracket { .. } => {
                let value = literal_expression_value(self.parsed?, node)
                    .as_ref()
                    .and_then(evaluated_scalar)?;
                Some(self.push(RawExpressionNodeKind::Literal(value), outer_span))
            }
            Expression::FeatureRef(_) | Expression::FeatureChainRef(_) => {
                Some(self.feature_reference(outer_span))
            }
            Expression::MemberAccess { .. } => self.member_access_feature(outer_span),
            Expression::Sequence { operands, .. } => {
                let elements = &operands.value.elements;
                if let [only] = elements.as_slice() {
                    return self.walk(&only.expression.value, only.expression.span);
                }
                let children =
                    self.walk_children(elements.iter().map(|element| &element.expression))?;
                Some(self.push(
                    RawExpressionNodeKind::Sequence { elements: children },
                    outer_span,
                ))
            }
            Expression::BodyExpr(body) if body.value.parameters.is_empty() => {
                let result = body.value.result.as_ref()?;
                self.walk(&result.value, result.span)
            }
            Expression::UnaryOp { op, operand } if is_unary_operator(op) => {
                let child = self.walk(&operand.value, operand.span)?;
                Some(self.push(
                    RawExpressionNodeKind::Operator {
                        operator: unary_operator(op),
                        operands: Box::from([child]),
                    },
                    operand.span.covering(&outer_span),
                ))
            }
            Expression::BinaryOp { op, left, right }
                if is_comparison_operator(op)
                    || is_arithmetic_operator(op)
                    || is_logical_operator(op) =>
            {
                let left_node = self.walk(&left.value, left.span)?;
                let right_node = self.walk(&right.value, right.span)?;
                let operator = binary_operator(op)?;
                let index = self.push(
                    RawExpressionNodeKind::Operator {
                        operator,
                        operands: Box::from([left_node, right_node]),
                    },
                    left.span.covering(&right.span),
                );
                self.nodes[index as usize].operator_span =
                    binary_operator_span(self.parsed, left.span, right.span, operator);
                Some(index)
            }
            // `select`'s selector is an operand leaf; its base is walked first, matching the
            // classifier. The pair is an unsupported shape here (a `select` is not yet a node
            // kind), but nothing resolved under it is lost.
            Expression::Select { base, .. } => {
                let base_node = self.walk(&base.value, base.span)?;
                let selector = self.feature_reference(base.span);
                Some(self.push(
                    RawExpressionNodeKind::Unsupported {
                        children: Box::from([base_node, selector]),
                    },
                    base.span,
                ))
            }
            Expression::Index { base, operands, .. } => {
                let mut children = vec![self.walk(&base.value, base.span)?];
                children.extend(
                    self.walk_children(operands.value.elements.iter().map(|e| &e.expression))?,
                );
                Some(self.push(
                    RawExpressionNodeKind::Unsupported {
                        children: children.into_boxed_slice(),
                    },
                    base.span,
                ))
            }
            Expression::Invocation { callee, args } => {
                let callee_node = self
                    .role_reference(ReferenceKind::InvocationCallee, callee.span)
                    .or_else(|| self.member_access_feature(callee.span));
                let arguments = self.walk_children(args.iter().map(|arg| &arg.value))?;
                let Some(callee_node) = callee_node else {
                    // Computed callees have no canonical role reference. Keep their argument
                    // trees with an explicit unsupported call rather than discarding the row.
                    return Some(self.push(
                        RawExpressionNodeKind::Unsupported {
                            children: arguments,
                        },
                        outer_span,
                    ));
                };
                Some(self.push(
                    RawExpressionNodeKind::Invocation {
                        callee: callee_node,
                        arguments,
                    },
                    if outer_span == Span::dummy() {
                        callee.span
                    } else {
                        outer_span
                    },
                ))
            }
            Expression::Constructor { args, .. } => {
                let children = self.walk_children(args.iter().map(|arg| &arg.value))?;
                Some(self.push(RawExpressionNodeKind::Unsupported { children }, outer_span))
            }
            Expression::CollectionOp { base, args, .. } => {
                let mut children = vec![self.walk(&base.value, base.span)?];
                children.extend(self.walk_children(args.iter().map(|arg| &arg.value))?);
                Some(self.push(
                    RawExpressionNodeKind::Unsupported {
                        children: children.into_boxed_slice(),
                    },
                    base.span,
                ))
            }
            Expression::TypeCheck { operand, .. } => {
                let children: Box<[u32]> = match operand {
                    Some(operand) => Box::from([self.walk(&operand.value, operand.span)?]),
                    None => Box::default(),
                };
                Some(self.push(RawExpressionNodeKind::Unsupported { children }, outer_span))
            }
            Expression::MetaCast { base, metaclass } => {
                let child = self.walk(&base.value, base.span)?;
                let metaclass_span = self.parsed?.qualified_reference(*metaclass)?.metadata.span;
                let metaclass =
                    self.role_reference(ReferenceKind::MetaCastTarget, metaclass_span)?;
                Some(self.push(
                    RawExpressionNodeKind::MetaCast {
                        operand: child,
                        metaclass,
                    },
                    base.span.covering(&metaclass_span),
                ))
            }
            _ => None,
        }
    }

    fn walk_children<'n>(
        &mut self,
        children: impl Iterator<Item = &'n Node<Expression>>,
    ) -> Option<Box<[u32]>> {
        let mut indexes = Vec::new();
        for child in children {
            indexes.push(self.walk(&child.value, child.span)?);
        }
        Some(indexes.into_boxed_slice())
    }
}

fn binary_operator(op: &BinaryOperator) -> Option<ExpressionOperator> {
    Some(match op {
        BinaryOperator::Eq => ExpressionOperator::Equal,
        BinaryOperator::Ne => ExpressionOperator::NotEqual,
        BinaryOperator::StrictEq => ExpressionOperator::IdenticalTo,
        BinaryOperator::StrictNe => ExpressionOperator::NotIdenticalTo,
        BinaryOperator::Lt => ExpressionOperator::Less,
        BinaryOperator::Le => ExpressionOperator::LessOrEqual,
        BinaryOperator::Gt => ExpressionOperator::Greater,
        BinaryOperator::Ge => ExpressionOperator::GreaterOrEqual,
        BinaryOperator::Add => ExpressionOperator::Add,
        BinaryOperator::Sub => ExpressionOperator::Subtract,
        BinaryOperator::Mul => ExpressionOperator::Multiply,
        BinaryOperator::Div => ExpressionOperator::Divide,
        BinaryOperator::Mod => ExpressionOperator::Modulo,
        BinaryOperator::Pow | BinaryOperator::Exp => ExpressionOperator::Power,
        BinaryOperator::And | BinaryOperator::BitAnd => ExpressionOperator::And,
        BinaryOperator::Or | BinaryOperator::BitOr => ExpressionOperator::Or,
        BinaryOperator::Xor => ExpressionOperator::Xor,
        BinaryOperator::Implies => ExpressionOperator::Implies,
        BinaryOperator::Range | BinaryOperator::NullCoalesce => return None,
    })
}

/// Source location only. The AST already owns the identity of the operator.
fn binary_operator_span(
    parsed: Option<&ParsedDocument>,
    left: Span,
    right: Span,
    operator: ExpressionOperator,
) -> Option<Span> {
    let start = left.offset.checked_add(left.len)?;
    let between = parsed?.source.slice(&Span {
        offset: start,
        len: right.offset.checked_sub(start)?,
        ..left
    })?;
    let token = between.trim();
    if token != operator.as_str() {
        return None;
    }
    Some(Span {
        offset: start + between.len() - between.trim_start().len(),
        len: token.len(),
        ..left
    })
}

fn unary_operator(op: &UnaryOperator) -> ExpressionOperator {
    match op {
        UnaryOperator::Not => ExpressionOperator::Not,
        _ => ExpressionOperator::Negate,
    }
}

/// The authored path text of a reference, as written -- the index-time twin of
/// `SemanticModel::authored_path`.
fn authored_path(storage: &SemanticModelStorage, path: SymbolPathId) -> String {
    let Some((segments, rooted)) = storage.paths.get(path) else {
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
        text.push_str(storage.symbol(*segment).unwrap_or_default());
    }
    text
}

impl<D> SemanticModel<D> {
    pub(crate) fn contextual_expression(
        &self,
        symbol: SymbolId,
        context: SymbolId,
    ) -> QueryOutcome<ContextualExpressionOutcome> {
        let element = match self.single_declaration(symbol) {
            Ok(element) => element,
            Err(outcome) => return outcome,
        };
        let context_declaration = match self.single_declaration(context) {
            Ok(context) => context,
            Err(outcome) => return outcome,
        };
        let Some(contextual) = self
            .resolved_expressions
            .contextual
            .get(&(context_declaration, element))
        else {
            return self.query_outcome(QueryAnswer::Unresolved);
        };
        let row = match &contextual.result {
            ContextualExpressionResult::Resolved(tree) => match self
                .resolved_expressions
                .contextual_tree(contextual.authored, tree)
            {
                Some(row) => row,
                None => return self.query_outcome(QueryAnswer::Unresolved),
            },
            ContextualExpressionResult::Unresolved => {
                return self.query_outcome(QueryAnswer::Unresolved)
            }
            ContextualExpressionResult::Ambiguous(candidates) => {
                return self.resolved_outcome(ContextualExpressionOutcome::Ambiguous(
                    candidates
                        .iter()
                        .filter_map(|candidate| self.symbol_id(*candidate))
                        .collect(),
                ))
            }
        };
        let Some(authored_element) = self.symbol_id(contextual.authored) else {
            return self.query_outcome(QueryAnswer::Unresolved);
        };
        let Some(nodes) = row
            .nodes
            .iter()
            .map(|node| self.project_expression_node(node, row.document))
            .collect::<Option<Vec<_>>>()
        else {
            return self.query_outcome(QueryAnswer::Unresolved);
        };
        let Some(effective_element) = self.symbol_id(contextual.effective) else {
            return self.query_outcome(QueryAnswer::Unresolved);
        };
        let Some(result_typing) = self.project_result_typing(row.result_typing) else {
            return self.query_outcome(QueryAnswer::Unresolved);
        };
        let Some(unbound_inputs) = self.project_unbound_inputs(contextual) else {
            return self.query_outcome(QueryAnswer::Unresolved);
        };
        self.resolved_outcome(ContextualExpressionOutcome::Resolved(
            PublishedContextualExpression {
                context,
                authored_element,
                evaluation: contextual.evaluation.clone(),
                unbound_inputs,
                expression: PublishedExpression {
                    element: effective_element,
                    outcome: row.outcome,
                    result_typing,
                    root: row.root,
                    nodes: nodes.into_boxed_slice(),
                },
            },
        ))
    }

    pub(crate) fn project_unbound_inputs(
        &self,
        contextual: &ContextualExpressionRow,
    ) -> Option<Box<[crate::PublishedUnboundInput]>> {
        contextual
            .unbound_inputs
            .iter()
            .map(|input| {
                Some(crate::PublishedUnboundInput {
                    authored: crate::TextId::from_index(input.authored.index())?,
                    feature: self.symbol_id(input.feature)?,
                })
            })
            .collect()
    }

    /// The resolved structure of one element's authored constraint / calc / value expression.
    ///
    /// One indexed lookup and a projection of its rows -- no traversal, no re-resolution, no
    /// evaluation. `ExpressionOutcome::NotApplicable` when the element authored no such expression;
    /// `ExpressionOutcome::Unsupported` when it authored one whose shape is outside the published
    /// slice.
    pub(crate) fn resolved_expression(
        &self,
        symbol: SymbolId,
    ) -> QueryOutcome<PublishedExpression> {
        let declaration = match self.single_declaration(symbol) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        let Some(element) = self.symbol_id(declaration) else {
            return self.query_outcome(QueryAnswer::Unresolved);
        };
        match self.published_expression(declaration, element) {
            Some(expression) => self.resolved_outcome(expression),
            None => self.query_outcome(QueryAnswer::Unresolved),
        }
    }

    /// Projects one declaration's settled expression row onto the published contract, or
    /// [`ExpressionOutcome::NotApplicable`] when it authored no constraint / calc / value
    /// expression. `None` only when a node span or identity cannot be projected (a broken
    /// storage invariant). Shared by [`Self::resolved_expression`] and the metadata-annotation
    /// query, which reads the value tree of each body entry.
    pub(crate) fn published_expression(
        &self,
        declaration: DeclarationId,
        element: SymbolId,
    ) -> Option<PublishedExpression> {
        // A feature's value lives on its value expression. The feature itself authors no row, so
        // the query follows that link rather than reporting the value as absent.
        let Some(row) = self.resolved_expressions.body(declaration).or_else(|| {
            let value = self.value_expression(declaration)?;
            self.resolved_expressions.body(value)
        }) else {
            return Some(PublishedExpression {
                element,
                outcome: ExpressionOutcome::NotApplicable,
                result_typing: crate::ExpressionResultTyping::NotApplicable,
                nodes: Box::default(),
                root: None,
            });
        };
        let nodes: Vec<ExpressionNode> = row
            .nodes
            .iter()
            .map(|raw| self.project_expression_node(raw, row.document))
            .collect::<Option<_>>()?;
        Some(PublishedExpression {
            element,
            outcome: row.outcome,
            result_typing: self.project_result_typing(&row.result_typing)?,
            nodes: nodes.into_boxed_slice(),
            root: row.root,
        })
    }

    fn project_result_typing(
        &self,
        typing: &crate::index::expression_typing::RawResultTyping,
    ) -> Option<crate::ExpressionResultTyping> {
        use crate::index::expression_typing::RawResultTyping;
        use crate::ExpressionResultTyping;
        Some(match typing {
            RawResultTyping::Unsettled => return None,
            RawResultTyping::Resolved(types) => ExpressionResultTyping::Resolved(
                types
                    .iter()
                    .map(|id| self.symbol_id(*id))
                    .collect::<Option<_>>()?,
            ),
            RawResultTyping::Unresolved => ExpressionResultTyping::Unresolved,
            RawResultTyping::Ambiguous(functions) => ExpressionResultTyping::Ambiguous(
                functions
                    .iter()
                    .map(|id| self.symbol_id(*id))
                    .collect::<Option<_>>()?,
            ),
            RawResultTyping::Unsupported => ExpressionResultTyping::Unsupported,
        })
    }

    fn project_expression_node(
        &self,
        raw: &RawExpressionNode,
        document: DocumentIdx,
    ) -> Option<ExpressionNode> {
        let range = document_range(&self.storage, document, &raw.span).unwrap_or(TextRange {
            start: TextPosition {
                line: raw.span.line.saturating_sub(1),
                character: 0,
            },
            end: TextPosition {
                line: raw.span.line.saturating_sub(1),
                character: 0,
            },
        });
        let location = SourceLocation {
            document: self.document_handle(document)?,
            range,
            role: OccurrenceRole::Reference,
        };
        let kind = match &raw.kind {
            RawExpressionNodeKind::Invocation { callee, arguments } => {
                ExpressionNodeKind::Invocation {
                    callee: *callee,
                    arguments: arguments.clone(),
                }
            }
            RawExpressionNodeKind::Sequence { elements } => ExpressionNodeKind::Sequence {
                elements: elements.clone(),
            },
            RawExpressionNodeKind::MetaCast { operand, metaclass } => {
                ExpressionNodeKind::MetaCast {
                    operand: *operand,
                    metaclass: *metaclass,
                }
            }
            RawExpressionNodeKind::Literal(value) => ExpressionNodeKind::Literal(value.clone()),
            RawExpressionNodeKind::FeatureReference {
                target, authored, ..
            } => ExpressionNodeKind::FeatureReference {
                symbol: target.and_then(|declaration| self.symbol_id(declaration)),
                authored: authored.clone(),
            },
            RawExpressionNodeKind::Operator { operator, operands } => {
                ExpressionNodeKind::Operator {
                    operator: *operator,
                    operands: operands.clone(),
                }
            }
            RawExpressionNodeKind::Unsupported { children } => ExpressionNodeKind::Unsupported {
                children: children.clone(),
            },
        };
        Some(ExpressionNode { kind, location })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(keys: &[&[(u32, u32)]]) -> ContextualExpressionRows {
        ContextualExpressionRows {
            chunks: keys
                .iter()
                .map(|chunk| {
                    chunk
                        .iter()
                        .map(|&(context, element)| {
                            (
                                (DeclarationId(context), DeclarationId(element)),
                                ContextualExpressionRow {
                                    authored: DeclarationId(element),
                                    effective: DeclarationId(element),
                                    result: ContextualExpressionResult::Unresolved,
                                    evaluation: crate::EvaluationState::NotRun,
                                    resolved_unit: None,
                                    unbound_inputs: Box::default(),
                                },
                            )
                        })
                        .collect()
                })
                .collect(),
        }
    }

    fn context_range(rows: &ContextualExpressionRows, context: u32) -> Vec<(u32, u32)> {
        rows.range(
            (DeclarationId(context), DeclarationId(0))
                ..=(DeclarationId(context), DeclarationId(u32::MAX)),
        )
        .map(|((context, element), _)| (context.0, element.0))
        .collect()
    }

    #[test]
    fn contextual_rows_lookup_by_context_and_element() {
        let mut rows = rows(&[&[(1, 4), (1, 9)], &[(3, 2)], &[(7, 1), (7, 5), (7, 8)]]);
        assert_eq!(context_range(&rows, 1), [(1, 4), (1, 9)]);
        assert_eq!(context_range(&rows, 7), [(7, 1), (7, 5), (7, 8)]);
        assert!(context_range(&rows, 0).is_empty());
        assert!(context_range(&rows, 2).is_empty());
        assert!(context_range(&rows, 8).is_empty());
        assert_eq!(
            rows.range((DeclarationId(1), DeclarationId(5))..=(DeclarationId(7), DeclarationId(5)))
                .map(|((context, element), _)| (context.0, element.0))
                .collect::<Vec<_>>(),
            [(1, 9), (3, 2), (7, 1), (7, 5)]
        );
        assert_eq!(
            rows.keys()
                .map(|(context, element)| (context.0, element.0))
                .collect::<Vec<_>>(),
            [(1, 4), (1, 9), (3, 2), (7, 1), (7, 5), (7, 8)]
        );
        assert_eq!(
            rows.get(&(DeclarationId(7), DeclarationId(5)))
                .map(|row| row.authored),
            Some(DeclarationId(5))
        );
        assert!(rows.get(&(DeclarationId(7), DeclarationId(4))).is_none());
        assert!(rows.get(&(DeclarationId(2), DeclarationId(4))).is_none());
        rows.get_mut(&(DeclarationId(3), DeclarationId(2)))
            .expect("row exists")
            .resolved_unit = Some(DeclarationId(11));
        assert_eq!(
            rows.get(&(DeclarationId(3), DeclarationId(2)))
                .and_then(|row| row.resolved_unit),
            Some(DeclarationId(11))
        );
        assert!(rows
            .get_mut(&(DeclarationId(9), DeclarationId(2)))
            .is_none());
    }
}
