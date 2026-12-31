//! Phase 2: lowering. Authored facts derived from parsed trees, and nothing else.

use crate::lower::facts::definition_prefix_node_modifiers;
use crate::lower::facts::AdmittedDocument;
use crate::lower::facts::AnnotationForm;
use crate::lower::facts::AuthoredExpression;
use crate::lower::facts::AuthoredFilterCondition;
use crate::lower::facts::AuthoredImportFacts;
use crate::lower::facts::AuthoredImportShape;
use crate::lower::facts::AuthoredInvocation;
use crate::lower::facts::AuthoredReference;
use crate::lower::facts::AuthoredRelationshipDeclaration;
use crate::lower::facts::AuthoredUnitToken;
use crate::lower::facts::CanonicalDocument;
use crate::lower::facts::ConstructorExpressionRecord;
use crate::lower::facts::Declaration;
use crate::lower::facts::DeclarationFacts;
use crate::lower::facts::DeclarationModifiers;
use crate::lower::facts::DocumentationRecord;
use crate::lower::facts::ExpressionArgumentRecord;
use crate::lower::facts::ExpressionGrammar;
use crate::lower::facts::FeatureChainExpressionRecord;
use crate::lower::facts::FeatureReferenceExpressionRecord;
use crate::lower::facts::FeatureValueKind;
use crate::lower::facts::FeatureValueRecord;
use crate::lower::facts::FilterForm;
use crate::lower::facts::FilterPredicate;
use crate::lower::facts::LineIndex;
use crate::lower::facts::MembershipRecord;
use crate::lower::facts::MetadataAnnotationForm;
use crate::lower::facts::MetadataAnnotationRecord;
use crate::lower::facts::OperatorExpressionKind;
use crate::lower::facts::OperatorExpressionRecord;
use crate::lower::facts::OwnedEndFeature;
use crate::lower::facts::OwnedEndRecord;
use crate::lower::facts::ParameterDirection;
use crate::lower::facts::ParserReferenceId;
use crate::lower::facts::PendingEvaluationFact;
use crate::lower::facts::PendingReference;
use crate::lower::facts::RecoveryRecord;
use crate::lower::facts::RelationshipFlags;
use crate::lower::facts::UnsupportedFamily;
use crate::lower::facts::UnsupportedRecord;
use crate::lower::facts::{MemberAccessNarrowing, MemberAccessTarget};
use crate::lower::intern::SymbolPathArenaBuilder;
use crate::lower::intern::SymbolTableBuilder;
use crate::lower::storage::ParsedSources;
use crate::lower::storage::SemanticModelStorage;
use crate::model::AuthoredReferenceId;
use crate::model::ConstructionError;
use crate::model::DeclarationId;
use crate::model::DeclarationKind;
use crate::model::DocumentIdx;
use crate::model::MembershipKind;
use crate::model::NameId;
use crate::model::ReferenceKind;
use crate::model::Visibility;
use crate::MembershipRole;
use crate::StateSubactionKind;
use hashbrown::HashTable;
use std::hash::BuildHasher;

use source_identity::ContentDigest;
use source_identity::SourceLanguage;
use source_identity::SourceRole;
use std::collections::hash_map::RandomState;
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::sync::Arc;
use sysml_v2_parser::ast::CollectionOperator;
use sysml_v2_parser::ast::CommentBody;
use sysml_v2_parser::ast::DeclarationName;
use sysml_v2_parser::ast::ReferenceSeparator;
use sysml_v2_parser::ast::StringLiteral;
use sysml_v2_parser::ast::{
    AliasBody, AliasDef, AnnotatingMember, CommentAnnotation, Dependency, DocComment, ExposeMember,
    Expression, ExtendedDefinition, FeatureValue, FeatureValueKind as ParserFeatureValueKind,
    Import, ImportShape, ImportVisibility, LibraryPackage, Membership,
    MembershipKind as ParserMembershipKind, NamespaceDecl, Node, Package, PackageBody,
    PackageBodyElement, QualifiedIdentification, QualifiedReferenceId, RelationshipBodyElement,
    RootElement, SingleTargetSubsetting, Span, SubsettingKind, SubsettingRelationship,
    TextualRepresentation, TypeCheckKind, VariantTypedUsage, VariantUsage, VariantUsageForm,
    Visibility as ParserVisibility,
};
use sysml_v2_parser::{ParseError, ParsedDocument};

pub(crate) mod actions;
pub(crate) mod connections;
pub(crate) mod constraints;
pub(crate) mod document;
pub(crate) mod facts;
pub(crate) mod intern;
pub(crate) mod kerml;
pub(crate) mod memo;
pub(crate) mod metadata;
pub(crate) mod parts;
pub(crate) mod requirements;
pub(crate) mod states;
pub(crate) mod storage;
pub(crate) mod views;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FeatureValueEndpoints {
    pub(crate) expression: DeclarationId,
    pub(crate) result: DeclarationId,
}

/// The top-level instantiation expression of a FeatureValue, awaiting its callee reference.
///
/// `record_feature_value` mints the value Expression and knows its top-level syntax node; the
/// expression walker that later lowers that node pushes the callee reference. The argument
/// Features are minted there, where the callee reference that scopes a named argument exists, and
/// only for the node recorded here; every other instantiation expression is minted as its own
/// element by [`SemanticModelBuilder::enter_instantiation`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PendingInstantiation {
    pub(crate) expression: DeclarationId,
    /// The expression for an invocation, its result for a constructor.
    pub(crate) container: DeclarationId,
    pub(crate) form: crate::lower::facts::InstantiationForm,
    /// The top-level expression node's span, identifying the node within `expression`.
    pub(crate) span: Span,
}

/// An instantiation expression whose arguments are being lowered: nested instantiations written
/// at the same evaluation site are owned by the innermost one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct InstantiationScope {
    /// The evaluation site the expression walker sources operand references at.
    pub(crate) site: DeclarationId,
    /// The InvocationExpression / ConstructorExpression element.
    pub(crate) element: DeclarationId,
}

/// One buffered body-less `#tag` prefix metadata keyword awaiting binding to the member it
/// precedes. Both fields are arena/source identities copied out of the parser node, so the buffer
/// does not borrow the parsed document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PendingPrefixMetadata {
    /// `OwnedFeatureTyping` -- the metadata type the tag refers to (`refinement`).
    pub(crate) reference: QualifiedReferenceId,
    /// The `#tag` keyword span, used both for the minted annotation's declaration and, when the
    /// prefix never binds, for its unsupported-member diagnostic.
    pub(crate) span: Span,
    /// The namespace whose body holds the tag. It only ever binds to a member of this namespace.
    pub(crate) owner: Option<DeclarationId>,
    /// The body family an unbound tag is reported under.
    pub(crate) family: UnsupportedFamily,
}

#[derive(Debug, Default)]
pub(crate) struct SemanticModelBuilder {
    pub(crate) documents: Vec<AdmittedDocument>,
    pub(crate) document_index: HashTable<DocumentIdx>,
    pub(crate) document_hash_builder: RandomState,
    pub(crate) declarations: Vec<Declaration>,
    pub(crate) declaration_facts: Vec<DeclarationFacts>,
    pub(crate) memberships: Vec<MembershipRecord>,
    /// Last state or entry action in each body, for TargetTransitionUsage source binding.
    transition_sources: BTreeMap<DeclarationId, DeclarationId>,
    pub(crate) references: Vec<AuthoredReference>,
    pub(crate) relationship_declarations: Vec<AuthoredRelationshipDeclaration>,
    pub(crate) documentation: Vec<DocumentationRecord>,
    pub(crate) feature_values: Vec<FeatureValueRecord>,
    pub(crate) operator_expressions: Vec<OperatorExpressionRecord>,
    pub(crate) expression_arguments: Vec<ExpressionArgumentRecord>,
    /// Contiguous argument records minted by each accepted operator expression.
    operator_argument_ranges: BTreeMap<DeclarationId, std::ops::Range<usize>>,
    pub(crate) constructor_expressions: Vec<ConstructorExpressionRecord>,
    pub(crate) pending_instantiations: Vec<PendingInstantiation>,
    pub(crate) instantiation_scopes: Vec<InstantiationScope>,
    pub(crate) feature_chain_expressions: Vec<FeatureChainExpressionRecord>,
    pub(crate) feature_reference_expressions: Vec<FeatureReferenceExpressionRecord>,
    pub(crate) metadata_annotations: Vec<MetadataAnnotationRecord>,
    pub(crate) unsupported: Vec<UnsupportedRecord>,
    pub(crate) recovery: Vec<RecoveryRecord>,
    pub(crate) evaluation_facts: Vec<PendingEvaluationFact>,
    pub(crate) unit_tokens: Vec<AuthoredUnitToken>,
    pub(crate) filter_conditions: Vec<AuthoredFilterCondition>,
    pub(crate) invocations: Vec<AuthoredInvocation>,
    pub(crate) assignments: Vec<crate::lower::facts::AssignmentRecord>,
    pub(crate) unlowered_expressions: Vec<crate::lower::facts::UnloweredExpressionSite>,
    pub(crate) trigger_invocations: Vec<crate::lower::facts::TriggerInvocationRecord>,
    /// Owned end Features in lowering order; sorted stably by owner at the freeze barrier.
    pub(crate) owned_end_features: Vec<OwnedEndRecord>,
    pub(crate) symbols: SymbolTableBuilder,
    pub(crate) paths: SymbolPathArenaBuilder,
    pub(crate) path_scratch: Vec<NameId>,
    /// Next ordinal per owner and kind, counted separately for absent names and for malformed
    /// (reserved-keyword) names: their identity segments differ (`a` and `m`), and sharing one
    /// counter would renumber a declaration's anonymous siblings when its name is fixed or broken.
    pub(crate) next_anonymous_ordinals:
        BTreeMap<(DocumentIdx, Option<DeclarationId>, DeclarationKind, bool), u32>,
    pub(crate) next_reference_ordinals: BTreeMap<(DeclarationId, ReferenceKind), u32>,
    /// A role supplied by an enclosing membership production and consumed by the very next
    /// membership construction. This preserves roles such as `variant` while reusing the ordinary
    /// element lowering for the owned member.
    pub(crate) next_membership_override: Option<(MembershipKind, Visibility, MembershipRole, Span)>,
    /// Body-less `#tag` prefix metadata keywords (`PrefixMetadataAnnotation`, e.g. the `#refinement`
    /// in `#refinement dependency X to Y;`) seen in a definition body but not yet bound. The parser
    /// emits them as standalone sibling `MetadataKeywordUsage` elements with no link to the member
    /// they prefix, so the enclosing body walker buffers them here and binds them to that member's
    /// declaration via [`Self::bind_pending_prefix_metadata`]. Every walker that fills this drains
    /// it before any other member and at the end of the body, so an unbound prefix stays an
    /// explicit unsupported member rather than leaking to a later declaration.
    pub(crate) pending_prefix_metadata: Vec<PendingPrefixMetadata>,
    /// Counts each owner's authored `end` members so every positional connector end carries the
    /// order it was written in. Keyed by owner alone: an owner's ends are lowered in source order
    /// by one walker, so the counter is the authored position.
    pub(crate) next_positional_end_ordinals: BTreeMap<DeclarationId, u32>,
    /// Counts each owner's authored FeatureMemberships in lowering order. The resulting one-based
    /// position is the canonical ordered `ownedFeature` fact consumed after publication.
    pub(crate) next_owned_feature_ordinals: BTreeMap<DeclarationId, u32>,
    /// Counts each declaration's authored unit tokens, so each carries the order it was written
    /// in rather than the order the table happened to be filled.
    pub(crate) next_unit_token_ordinals: BTreeMap<DeclarationId, u32>,
}

impl SemanticModelBuilder {
    pub(crate) fn admit_document(
        &mut self,
        identity: impl Into<Box<str>>,
        role: SourceRole,
        language: SourceLanguage,
        digest: ContentDigest,
        parsed: Arc<ParsedDocument>,
        parse_errors: Vec<ParseError>,
    ) -> Result<DocumentIdx, ConstructionError> {
        let identity = identity.into();
        let hash = self.document_hash_builder.hash_one(identity.as_ref());
        if self
            .document_index
            .find(hash, |candidate| {
                self.documents[candidate.index()].identity.as_ref() == identity.as_ref()
            })
            .is_some()
        {
            return Err(ConstructionError::DuplicateDocumentIdentity);
        }
        let id = DocumentIdx::from_index(self.documents.len())?;
        self.documents
            .try_reserve(1)
            .map_err(|_| ConstructionError::Capacity)?;
        let documents = &self.documents;
        let hash_builder = &self.document_hash_builder;
        self.document_index
            .try_reserve(1, |candidate| {
                hash_builder.hash_one(documents[candidate.index()].identity.as_ref())
            })
            .map_err(|_| ConstructionError::Capacity)?;
        self.documents.push(AdmittedDocument {
            identity,
            role,
            language,
            digest,
            parsed,
            parse_errors: parse_errors.into_boxed_slice(),
        });
        let documents = &self.documents;
        let hash_builder = &self.document_hash_builder;
        self.document_index.insert_unique(hash, id, |candidate| {
            hash_builder.hash_one(documents[candidate.index()].identity.as_ref())
        });
        Ok(id)
    }

    pub(crate) fn intern_name(&mut self, value: &str) -> Result<NameId, ConstructionError> {
        self.symbols.intern(value)
    }

    pub(crate) fn intern_declared_name(
        &mut self,
        value: &str,
    ) -> Result<Option<NameId>, ConstructionError> {
        (!value.is_empty())
            .then(|| self.intern_name(value))
            .transpose()
    }

    #[cfg(test)]
    pub(crate) fn push_declaration(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        name: Option<NameId>,
    ) -> Result<DeclarationId, ConstructionError> {
        self.push_typed_declaration(
            document,
            owner,
            DeclarationKind::Package,
            name,
            Span::dummy(),
            DeclarationFacts::none(),
        )
    }

    /// Mints one declaration identity and records its authored facts in the same call.
    ///
    /// `facts` is a required parameter rather than an optional follow-up so that every present and
    /// future lowering site has to make an explicit decision about the declaration's modifiers,
    /// multiplicity, direction, and short name. A site with nothing to record passes
    /// `DeclarationFacts::none()`; a site that simply forgets does not compile.
    /// The next authored position among `owner`'s connector ends.
    pub(crate) fn next_positional_end_ordinal(
        &mut self,
        owner: DeclarationId,
    ) -> Result<u32, ConstructionError> {
        let ordinal = self.next_positional_end_ordinals.entry(owner).or_insert(0);
        let value = *ordinal;
        *ordinal = ordinal.checked_add(1).ok_or(ConstructionError::Capacity)?;
        Ok(value)
    }

    pub(crate) fn push_typed_declaration(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        kind: DeclarationKind,
        name: impl Into<facts::DeclaredName>,
        span: Span,
        facts: DeclarationFacts,
    ) -> Result<DeclarationId, ConstructionError> {
        let name = name.into();
        if document.index() >= self.documents.len()
            || owner.is_some_and(|id| id.index() >= self.declarations.len())
            || name
                .resolved()
                .is_some_and(|id| id.index() >= self.symbols.len())
            || facts
                .short_name
                .resolved()
                .is_some_and(|id| id.index() >= self.symbols.len())
            || facts
                .derived_name
                .is_some_and(|id| id.index() >= self.symbols.len())
        {
            return Err(ConstructionError::InvalidIdentity);
        }
        let contributes_owned_end = facts.modifiers.end || facts.positional_end.is_some();
        let id = DeclarationId::from_index(self.declarations.len())?;
        let anonymous_ordinal = if !matches!(name, facts::DeclaredName::Resolved(_)) {
            let malformed = matches!(name, facts::DeclaredName::Malformed);
            let ordinal = self
                .next_anonymous_ordinals
                .entry((document, owner, kind, malformed))
                .or_insert(0);
            let value = *ordinal;
            *ordinal = ordinal.checked_add(1).ok_or(ConstructionError::Capacity)?;
            Some(value)
        } else {
            None
        };
        self.declarations.push(Declaration {
            document,
            owner,
            name,
            anonymous_ordinal,
            kind,
            span,
        });
        self.declaration_facts.push(facts);
        if let (true, Some(owner)) = (contributes_owned_end, owner) {
            self.owned_end_features.push(OwnedEndRecord {
                owner,
                end: OwnedEndFeature::Declared(id),
            });
        }
        if contributes_owned_end {
            if let Some(count) = owner
                .and_then(|owner| self.declaration_facts.get_mut(owner.index()))
                .and_then(|owner_facts| owner_facts.owned_end_feature_count.as_mut())
            {
                *count = count.checked_add(1).ok_or(ConstructionError::Capacity)?;
            }
        }
        // SysML 8.4.5.1 maps individual definition syntax to an anonymous nested
        // Multiplicity. Its library subsetting belongs to resolution, not authored facts.
        if self.declaration_facts[id.index()].modifiers.individual
            && crate::model::metaclass::is_occurrence_definition(kind)
        {
            let multiplicity = self.push_typed_declaration(
                document,
                Some(id),
                DeclarationKind::KermlMultiplicity,
                None,
                span,
                DeclarationFacts {
                    is_individual_multiplicity: true,
                    ..DeclarationFacts::none()
                },
            )?;
            // This implicit owning membership must not consume a pending authored
            // membership-role override belonging to the enclosing definition.
            self.memberships.push(MembershipRecord {
                member: multiplicity,
                kind: MembershipKind::Owning,
                visibility: Visibility::Default,
                role: None,
                span,
            });
        }
        debug_assert_eq!(self.declarations.len(), self.declaration_facts.len());
        Ok(id)
    }

    /// Records the authored body of one `doc`/`comment`/`rep` annotating element.
    pub(crate) fn push_documentation(
        &mut self,
        element: DeclarationId,
        form: AnnotationForm,
        locale: Option<NameId>,
        language: Option<NameId>,
        text: NameId,
        (span, body_span): (Span, Span),
    ) -> Result<(), ConstructionError> {
        if element.index() >= self.declarations.len()
            || text.index() >= self.symbols.len()
            || locale.is_some_and(|id| id.index() >= self.symbols.len())
            || language.is_some_and(|id| id.index() >= self.symbols.len())
        {
            return Err(ConstructionError::InvalidIdentity);
        }
        self.documentation.push(DocumentationRecord {
            element,
            form,
            locale,
            language,
            text,
            span,
            body_span,
        });
        Ok(())
    }

    /// Interns an optional authored declaration name or `<shortName>`, decoding it through the
    /// owning document (`ParsedDocument::decoded_declaration_name`): the parser carries names
    /// as source spans, and an escaped unrestricted name decodes to its `NAME` value here. An
    /// absent or empty spelling is `None`.
    pub(crate) fn intern_declaration_name(
        &mut self,
        document: DocumentIdx,
        name: Option<DeclarationName>,
    ) -> Result<facts::DeclaredName, ConstructionError> {
        let Some(name) = name else {
            return Ok(facts::DeclaredName::Absent);
        };
        match name.state() {
            sysml_v2_parser::ast::DeclarationNameState::ReservedKeyword => {
                return Ok(facts::DeclaredName::Malformed);
            }
            sysml_v2_parser::ast::DeclarationNameState::Parsed => {}
        }
        let parsed = Arc::clone(
            &self
                .documents
                .get(document.index())
                .ok_or(ConstructionError::InvalidParserReference)?
                .parsed,
        );
        let decoded = parsed
            .decoded_declaration_name(name)
            .ok_or(ConstructionError::InvalidParserReference)?;
        self.intern_declared_name(decoded.as_ref())
            .map(facts::DeclaredName::from)
    }

    /// Interns the decoded contents of an optional authored string literal through its owning
    /// document. The semantic model stores the value, while the parser remains the source-fidelity
    /// owner for quotes and escapes.
    pub(crate) fn intern_string_literal(
        &mut self,
        document: DocumentIdx,
        literal: Option<StringLiteral>,
    ) -> Result<Option<NameId>, ConstructionError> {
        let Some(literal) = literal else {
            return Ok(None);
        };
        let parsed = Arc::clone(
            &self
                .documents
                .get(document.index())
                .ok_or(ConstructionError::InvalidParserReference)?
                .parsed,
        );
        let decoded = parsed
            .decoded_string_literal(literal)
            .ok_or(ConstructionError::InvalidParserReference)?;
        self.intern_declared_name(decoded.as_ref())
    }

    /// Interns a regular-comment body processed per KerML 8.2.3.3.2 note 1 (shared by
    /// `Comment`, `Documentation`, and, through 8.2.3.3.3 note 1, `TextualRepresentation`):
    /// whitespace after `/*` up to the first line terminator is dropped and each later line loses
    /// its leading whitespace, one `*`, and one following space. The parser owns that lexical
    /// rule, so consumers (hover, reports, generated documents) never re-implement it -- spec42
    /// issue #210.
    pub(crate) fn intern_comment_body(
        &mut self,
        document: DocumentIdx,
        body: CommentBody,
    ) -> Result<NameId, ConstructionError> {
        let parsed = Arc::clone(
            &self
                .documents
                .get(document.index())
                .ok_or(ConstructionError::InvalidParserReference)?
                .parsed,
        );
        let text = parsed
            .normalized_comment_body(body)
            .ok_or(ConstructionError::InvalidParserReference)?;
        self.intern_name(text.as_ref())
    }

    /// Interns an optional authored `<shortName>` prefix; see `intern_declaration_name`.
    pub(crate) fn intern_short_name(
        &mut self,
        document: DocumentIdx,
        short_name: Option<DeclarationName>,
    ) -> Result<facts::DeclaredName, ConstructionError> {
        self.intern_declaration_name(document, short_name)
    }

    /// Records a `doc /* ... */` body element against the declaration owning that body.
    ///
    /// `declaration` is `None` only for a `doc` written at document-root scope, whose annotated
    /// element is the file root -- an element this model deliberately does not mint a declaration
    /// for -- so there is nothing to bind it to.
    pub(crate) fn record_root_doc_comment(
        &mut self,
        document: DocumentIdx,
        declaration: Option<DeclarationId>,
        node: &Node<DocComment>,
    ) -> Result<(), ConstructionError> {
        match declaration {
            Some(declaration) => self.record_doc_comment(document, declaration, node),
            None => Ok(()),
        }
    }

    /// Root-scope counterpart of `record_comment_annotation`; see `record_root_doc_comment`.
    pub(crate) fn record_root_comment_annotation(
        &mut self,
        document: DocumentIdx,
        declaration: Option<DeclarationId>,
        node: &Node<CommentAnnotation>,
    ) -> Result<(), ConstructionError> {
        match declaration {
            Some(declaration) => self.record_comment_annotation(document, declaration, node),
            None => Ok(()),
        }
    }

    /// Root-scope counterpart of `record_textual_representation`; see `record_root_doc_comment`.
    pub(crate) fn record_root_textual_representation(
        &mut self,
        document: DocumentIdx,
        declaration: Option<DeclarationId>,
        node: &Node<TextualRepresentation>,
    ) -> Result<(), ConstructionError> {
        match declaration {
            Some(declaration) => self.record_textual_representation(document, declaration, node),
            None => Ok(()),
        }
    }

    /// Lowers the grammar's whole `AnnotatingElement` production (`ast::AnnotatingMember`:
    /// `doc`, `comment`, `rep`, and the `@Name` metadata spelling), which upstream dispatches as
    /// one member in every scope that accepts all four alternatives. One production, one lowering:
    /// the alternatives keep the same per-form owners (`record_doc_comment`,
    /// `record_comment_annotation`, `record_textual_representation`,
    /// `lower_metadata_annotation`) they have wherever a scope still spells them out separately.
    ///
    /// `annotated` is `None` only where the construct owning the body mints no declaration of its
    /// own -- a `connect a to b { ... }` statement lowers its ends directly against the enclosing
    /// declaration -- so there is no element the annotation belongs to and attributing it to the
    /// enclosing type would misreport it. The three documentation forms are simply not recorded
    /// there (they are inert text with nowhere to hang); an `@Name` annotation is not, because it
    /// carries a reference whose source declaration is exactly what is missing, so it is reported
    /// as an explicit `family` unsupported member rather than dropped.
    pub(crate) fn lower_annotating_member(
        &mut self,
        document: DocumentIdx,
        annotated: Option<DeclarationId>,
        family: UnsupportedFamily,
        member: &AnnotatingMember,
    ) -> Result<(), ConstructionError> {
        match member {
            AnnotatingMember::Doc(node) => self.record_root_doc_comment(document, annotated, node),
            AnnotatingMember::Comment(node) => {
                self.record_root_comment_annotation(document, annotated, node)
            }
            AnnotatingMember::TextualRep(node) => {
                self.record_root_textual_representation(document, annotated, node)
            }
            AnnotatingMember::MetadataAnnotation(node) => match annotated {
                Some(annotated) => self.lower_metadata_annotation(document, annotated, node),
                None => {
                    self.push_unsupported(document, family, node.span);
                    Ok(())
                }
            },
        }
    }

    /// Mints the annotating element (KerML `AnnotatingElement`) of one `doc`/`comment`/`rep`
    /// member: a declaration of `kind`, optionally named by its `Identification`, owned by the
    /// namespace `owner` it is written in under an `OwningMembership` (KerML `NonFeatureMember`).
    fn push_annotating_element(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        kind: DeclarationKind,
        identification: Option<&sysml_v2_parser::ast::Identification>,
        span: Span,
    ) -> Result<DeclarationId, ConstructionError> {
        let (name, short_name) = match identification {
            Some(identification) => (
                self.intern_declaration_name(document, identification.name)?,
                self.intern_short_name(document, identification.short_name)?,
            ),
            None => (facts::DeclaredName::Absent, facts::DeclaredName::Absent),
        };
        let element = self.push_typed_declaration(
            document,
            Some(owner),
            kind,
            name,
            span,
            DeclarationFacts {
                short_name,
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(element, MembershipKind::Owning, Visibility::Default, span)?;
        Ok(element)
    }

    /// Lowers a `doc /* ... */` member of `declaration`'s body as a `Documentation` it owns.
    pub(crate) fn record_doc_comment(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        node: &Node<DocComment>,
    ) -> Result<(), ConstructionError> {
        let locale = self.intern_string_literal(document, node.value.locale)?;
        let text = self.intern_comment_body(document, node.value.body)?;
        let element = self.push_annotating_element(
            document,
            declaration,
            DeclarationKind::Documentation,
            node.value.identification.as_ref(),
            node.span,
        )?;
        self.push_documentation(
            element,
            AnnotationForm::Documentation,
            locale,
            None,
            text,
            (node.span, *node.value.body.span()),
        )
    }

    /// Lowers a `comment /* ... */` member of `declaration`'s body as a `Comment` it owns, with
    /// one [`ReferenceKind::Annotation`] per `about` target: the Annotations the Comment owns
    /// (KerML 8.3.2.3, `Comment = 'comment' ... 'about' ownedRelationship += Annotation`).
    pub(crate) fn record_comment_annotation(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        node: &Node<CommentAnnotation>,
    ) -> Result<(), ConstructionError> {
        let locale = self.intern_string_literal(document, node.value.locale)?;
        let text = self.intern_comment_body(document, node.value.body)?;
        let element = self.push_annotating_element(
            document,
            declaration,
            DeclarationKind::Comment,
            node.value.identification.as_ref(),
            node.span,
        )?;
        self.push_documentation(
            element,
            AnnotationForm::Comment,
            locale,
            None,
            text,
            (node.span, *node.value.body.span()),
        )?;
        for target in &node.value.about_targets {
            let span = self.documents[document.index()]
                .parsed
                .qualified_reference(*target)
                .ok_or(ConstructionError::InvalidParserReference)?
                .metadata
                .span;
            self.push_reference(PendingReference {
                source: element,
                kind: ReferenceKind::Annotation,
                document,
                local: *target,
                flags: RelationshipFlags::default(),
                span,
                import: None,
            })?;
        }
        Ok(())
    }

    /// Lowers a `rep <language> "..." /* ... */` member of `declaration`'s body as a
    /// `TextualRepresentation` it owns.
    pub(crate) fn record_textual_representation(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        node: &Node<TextualRepresentation>,
    ) -> Result<(), ConstructionError> {
        let language = self.intern_string_literal(document, node.value.language)?;
        let text = self.intern_comment_body(document, node.value.body)?;
        let element = self.push_annotating_element(
            document,
            declaration,
            DeclarationKind::TextualRepresentation,
            node.value.rep_identification.as_ref(),
            node.span,
        )?;
        self.push_documentation(
            element,
            AnnotationForm::TextualRepresentation,
            None,
            language,
            text,
            (node.span, *node.value.body.span()),
        )
    }

    /// Constructs the canonical value Expression and result Feature for a `FeatureValue` clause.
    /// Mints one anonymous `Expression` under an `OwningMembership` of `owner`, with its `out`
    /// result parameter, and returns `(expression, result)`.
    fn push_owned_expression(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        kind: DeclarationKind,
        role: Option<MembershipRole>,
        span: Span,
    ) -> Result<(DeclarationId, DeclarationId), ConstructionError> {
        let expression = self.push_typed_declaration(
            document,
            Some(owner),
            kind,
            None,
            span,
            DeclarationFacts::none(),
        )?;
        match role {
            Some(role) => self.push_role_membership(
                expression,
                MembershipKind::Feature,
                Visibility::Default,
                role,
                span,
            )?,
            None => self.push_membership(
                expression,
                MembershipKind::Owning,
                Visibility::Default,
                span,
            )?,
        }
        let result = self.push_typed_declaration(
            document,
            Some(expression),
            DeclarationKind::KermlFeature,
            None,
            span,
            DeclarationFacts {
                direction: Some(ParameterDirection::Out),
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(result, MembershipKind::Feature, Visibility::Default, span)?;
        self.declaration_facts[expression.index()].expression_result = Some(result);
        Ok((expression, result))
    }

    pub(crate) fn record_feature_value(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        value: &Node<FeatureValue>,
    ) -> Result<FeatureValueEndpoints, ConstructionError> {
        let kind = match value.value.kind {
            ParserFeatureValueKind::Bind => FeatureValueKind::Bind,
            ParserFeatureValueKind::Assign => FeatureValueKind::Assign,
        };
        let (expression, result) =
            self.mint_value_expression(document, declaration, None, &value.value.expression)?;
        if declaration.index() >= self.declarations.len() {
            return Err(ConstructionError::InvalidIdentity);
        }
        let endpoints = FeatureValueEndpoints { expression, result };
        // The record preserves both canonical endpoints and which of the five authored spellings
        // (`=`, `:=`, `default =`, `default :=`, bare `default`) was written.
        self.feature_values.push(FeatureValueRecord {
            declaration,
            value: endpoints.expression,
            result: endpoints.result,
            kind,
            is_default: value.value.is_default,
            has_operator: value.value.has_operator,
            is_expression_body: matches!(value.value.expression.value, Expression::BodyExpr(_)),
            span: value.value.span,
        });
        Ok(endpoints)
    }

    /// Mints the result expression `node` authored as a member of `owner`'s body (KerML and
    /// SysML `ResultExpressionMember`): an Expression owned through a ResultExpressionMembership
    /// with its own `out` result, minted exactly as a FeatureValue's value Expression is. It is
    /// the evaluation site of `node`; `owner`'s value is derived from it
    /// ([`crate::lower::storage::SemanticModelStorage::value_expressions`]), never evaluated at
    /// `owner` itself.
    pub(crate) fn mint_result_expression(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        node: &Node<Expression>,
    ) -> Result<DeclarationId, ConstructionError> {
        let (expression, _) = self.mint_value_expression(
            document,
            owner,
            Some(MembershipRole::ResultExpression),
            node,
        )?;
        Ok(expression)
    }

    /// Mints the Expression element whose value `node` is -- a FeatureValue's value or a result
    /// expression -- owned by `owner` (through `role`, or an OwningMembership), with its own `out`
    /// result and the records its top-level node shape needs. Returns the expression and result.
    fn mint_value_expression(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        role: Option<MembershipRole>,
        node: &Node<Expression>,
    ) -> Result<(DeclarationId, DeclarationId), ConstructionError> {
        // A literal, null or metadata-access value is itself the value Expression, an instance
        // of that metaclass.
        let expression_kind = crate::lower::facts::leaf_expression_kind(&node.value)
            .unwrap_or(DeclarationKind::KermlExpression);
        let (expression, result) =
            self.push_owned_expression(document, owner, expression_kind, role, node.span)?;
        self.record_value_expression_shape(document, expression, result, node)?;
        Ok((expression, result))
    }

    fn record_value_expression_shape(
        &mut self,
        document: DocumentIdx,
        expression: DeclarationId,
        result: DeclarationId,
        node: &Node<Expression>,
    ) -> Result<(), ConstructionError> {
        if matches!(
            node.value,
            Expression::MemberAccess { .. } | Expression::FeatureChainRef(_)
        ) {
            let input_parameter = self.push_typed_declaration(
                document,
                Some(expression),
                DeclarationKind::KermlFeature,
                None,
                node.span,
                DeclarationFacts {
                    direction: Some(ParameterDirection::In),
                    ..DeclarationFacts::none()
                },
            )?;
            self.push_membership(
                input_parameter,
                MembershipKind::Feature,
                Visibility::Default,
                node.span,
            )?;
            let source_target = self.push_typed_declaration(
                document,
                Some(input_parameter),
                DeclarationKind::KermlFeature,
                None,
                node.span,
                DeclarationFacts::none(),
            )?;
            self.push_membership(
                source_target,
                MembershipKind::Feature,
                Visibility::Default,
                node.span,
            )?;
            let subsetting_chain = self.push_typed_declaration(
                document,
                Some(expression),
                DeclarationKind::KermlFeature,
                None,
                node.span,
                DeclarationFacts::none(),
            )?;
            self.push_membership(
                subsetting_chain,
                MembershipKind::Owning,
                Visibility::Default,
                node.span,
            )?;
            self.feature_chain_expressions
                .push(FeatureChainExpressionRecord {
                    expression,
                    result,
                    input_parameter,
                    source_target,
                    subsetting_chain,
                });
        }
        if matches!(node.value, Expression::FeatureRef(_)) {
            self.feature_reference_expressions
                .push(FeatureReferenceExpressionRecord { expression, result });
        }
        self.record_operator_expression(document, expression, result, node)?;
        if matches!(node.value, Expression::Constructor { .. }) {
            self.constructor_expressions
                .push(ConstructorExpressionRecord { expression, result });
        }
        let instantiation = match &node.value {
            Expression::Invocation { callee, .. }
                if matches!(
                    callee.value,
                    Expression::FeatureRef(_) | Expression::FeatureChainRef(_)
                ) =>
            {
                Some((
                    expression,
                    crate::lower::facts::InstantiationForm::Invocation,
                ))
            }
            Expression::Constructor { .. } => {
                Some((result, crate::lower::facts::InstantiationForm::Constructor))
            }
            _ => None,
        };
        if let Some((container, form)) = instantiation {
            self.pending_instantiations.push(PendingInstantiation {
                expression,
                container,
                form,
                span: node.span,
            });
        }
        Ok(())
    }

    fn push_expression_argument(
        &mut self,
        document: DocumentIdx,
        expression: DeclarationId,
        ordinal: u32,
        kind: DeclarationKind,
        span: Span,
    ) -> Result<(), ConstructionError> {
        let argument = self.push_typed_declaration(
            document,
            Some(expression),
            kind,
            None,
            span,
            DeclarationFacts::none(),
        )?;
        self.push_membership(argument, MembershipKind::Owning, Visibility::Default, span)?;
        let result = self.push_typed_declaration(
            document,
            Some(argument),
            DeclarationKind::KermlFeature,
            None,
            span,
            DeclarationFacts {
                direction: Some(ParameterDirection::Out),
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(result, MembershipKind::Feature, Visibility::Default, span)?;
        self.declaration_facts[argument.index()].expression_result = Some(result);
        self.expression_arguments.push(ExpressionArgumentRecord {
            expression,
            argument,
            result,
            ordinal,
        });
        Ok(())
    }

    /// Materializes the ordered argument Expressions of the two operator metaclasses whose
    /// specialization constraints consume `arguments->first().result`.
    fn record_operator_expression(
        &mut self,
        document: DocumentIdx,
        expression: DeclarationId,
        result: DeclarationId,
        node: &Node<Expression>,
    ) -> Result<(), ConstructionError> {
        // Each argument is minted at its operand's span, as an instance of the operand's leaf
        // metaclass when it is a literal, null or metadata access.
        let site = |operand: &Node<Expression>| {
            (
                operand.span,
                crate::lower::facts::leaf_expression_kind(&operand.value)
                    .unwrap_or(DeclarationKind::KermlExpression),
            )
        };
        let (kind, spans) = match &node.value {
            Expression::Index { base, operands, .. } => (
                OperatorExpressionKind::Index,
                std::iter::once(site(base))
                    .chain(
                        operands
                            .value
                            .elements
                            .iter()
                            .map(|element| site(&element.expression)),
                    )
                    .collect::<Vec<_>>(),
            ),
            Expression::Select { base, selector } => {
                let selector_span = self.documents[document.index()]
                    .parsed
                    .qualified_reference(*selector)
                    .ok_or(ConstructionError::InvalidParserReference)?
                    .metadata
                    .span;
                (
                    OperatorExpressionKind::Select,
                    vec![
                        site(base),
                        (selector_span, DeclarationKind::KermlExpression),
                    ],
                )
            }
            Expression::CollectionOp {
                op: CollectionOperator::Select,
                base,
                args,
                brace_body,
                ..
            } => (
                OperatorExpressionKind::Select,
                std::iter::once(site(base))
                    .chain(args.iter().map(|argument| site(&argument.value)))
                    .chain(
                        brace_body
                            .iter()
                            .map(|body| (body.span, DeclarationKind::KermlExpression)),
                    )
                    .collect::<Vec<_>>(),
            ),
            _ => return Ok(()),
        };
        self.operator_expressions.push(OperatorExpressionRecord {
            expression,
            result,
            kind,
        });
        let argument_start = self.expression_arguments.len();
        for (ordinal, (span, kind)) in spans.into_iter().enumerate() {
            self.push_expression_argument(
                document,
                expression,
                u32::try_from(ordinal).map_err(|_| ConstructionError::Capacity)?,
                kind,
                span,
            )?;
        }
        self.operator_argument_ranges
            .insert(expression, argument_start..self.expression_arguments.len());
        Ok(())
    }

    fn operator_arguments(
        &self,
        expression: DeclarationId,
    ) -> Result<Vec<ExpressionArgumentRecord>, ConstructionError> {
        let range = self
            .operator_argument_ranges
            .get(&expression)
            .ok_or(ConstructionError::InvalidIdentity)?;
        Ok(self.expression_arguments[range.clone()].to_vec())
    }

    /// Pushes a membership whose OMG metaclass carries a role the member's element kind does not
    /// imply (a `return` parameter's `ReturnParameterMembership`, for instance).
    pub(crate) fn push_role_membership(
        &mut self,
        member: DeclarationId,
        kind: MembershipKind,
        visibility: Visibility,
        role: MembershipRole,
        span: Span,
    ) -> Result<(), ConstructionError> {
        if self
            .next_membership_override
            .replace((kind, visibility, role, span))
            .is_some()
        {
            return Err(ConstructionError::InvalidMembership);
        }
        self.push_membership(member, kind, visibility, span)
    }

    pub(crate) fn push_membership(
        &mut self,
        member: DeclarationId,
        kind: MembershipKind,
        visibility: Visibility,
        span: Span,
    ) -> Result<(), ConstructionError> {
        if member.index() >= self.declarations.len() {
            return Err(ConstructionError::InvalidIdentity);
        }
        let (kind, visibility, role, span) = self.next_membership_override.take().map_or(
            (kind, visibility, None, span),
            |(kind, visibility, role, span)| (kind, visibility, Some(role), span),
        );
        if kind == MembershipKind::Feature {
            if let Some(owner) = self.declarations[member.index()].owner {
                let ordinal = self.next_owned_feature_ordinals.entry(owner).or_insert(0);
                *ordinal = ordinal.checked_add(1).ok_or(ConstructionError::Capacity)?;
                self.declaration_facts[member.index()].owned_feature_position = Some(*ordinal);
            }
        }
        self.memberships.push(MembershipRecord {
            member,
            kind,
            visibility,
            role,
            span,
        });
        if self.declarations[member.index()].kind == DeclarationKind::StateUsage
            || role == Some(MembershipRole::StateSubaction(StateSubactionKind::Entry))
        {
            if let Some(owner) = self.declarations[member.index()].owner {
                self.transition_sources.insert(owner, member);
            }
        }
        Ok(())
    }

    pub(crate) fn push_reference(
        &mut self,
        pending: PendingReference,
    ) -> Result<AuthoredReferenceId, ConstructionError> {
        let PendingReference {
            source,
            kind,
            document,
            local,
            flags,
            span,
            import,
        } = pending;
        if source.index() >= self.declarations.len() || document.index() >= self.documents.len() {
            return Err(ConstructionError::InvalidParserReference);
        }
        let parsed = Arc::clone(&self.documents[document.index()].parsed);
        let reference = parsed
            .qualified_reference(local)
            .ok_or(ConstructionError::InvalidParserReference)?;
        let mut segments = std::mem::take(&mut self.path_scratch);
        segments.clear();
        segments
            .try_reserve(reference.segments.len())
            .map_err(|_| ConstructionError::Capacity)?;
        let path = (|| {
            for index in 0..reference.segments.len() {
                let decoded = reference
                    .segment_decoded_text(index)
                    .ok_or(ConstructionError::InvalidParserReference)?;
                segments.push(self.intern_name(decoded.as_ref())?);
            }
            self.paths.push(&segments, reference.metadata.is_absolute)
        })();
        segments.clear();
        self.path_scratch = segments;
        let path = path?;
        let dotted = reference
            .segments
            .iter()
            .any(|segment| segment.separator_before == Some(ReferenceSeparator::Dot));
        let flags = RelationshipFlags { dotted, ..flags };
        let chaining_feature_ends = if dotted {
            let last = reference.segments.len().saturating_sub(1);
            reference
                .segments
                .iter()
                .enumerate()
                .filter(|(index, segment)| {
                    *index > 0 && segment.separator_before == Some(ReferenceSeparator::Dot)
                })
                .map(|(index, _)| index - 1)
                .chain(std::iter::once(last))
                .map(|index| u32::try_from(index).map_err(|_| ConstructionError::Capacity))
                .collect::<Result<Vec<_>, _>>()?
                .into_boxed_slice()
        } else {
            Box::default()
        };
        let operand_spelling = self.intern_operand_spelling(&parsed, kind, span)?;
        let ordinal = self
            .next_reference_ordinals
            .entry((source, kind))
            .or_insert(0);
        let authored_ordinal = *ordinal;
        *ordinal = ordinal.checked_add(1).ok_or(ConstructionError::Capacity)?;
        let id = AuthoredReferenceId::from_index(self.references.len())?;
        self.references.push(AuthoredReference {
            source,
            kind,
            target: ParserReferenceId { document, local },
            path,
            operand_spelling,
            ordinal: authored_ordinal,
            import,
            flags,
            member_access_narrowings: Box::default(),
            chaining_feature_ends,
            span,
        });
        Ok(id)
    }

    fn intern_operand_spelling(
        &mut self,
        parsed: &ParsedDocument,
        kind: ReferenceKind,
        span: Span,
    ) -> Result<Option<NameId>, ConstructionError> {
        if !matches!(
            kind,
            ReferenceKind::ExpressionOperand | ReferenceKind::MemberAccessOperand
        ) {
            return Ok(None);
        }
        let end = span
            .offset
            .checked_add(span.len)
            .ok_or(ConstructionError::Capacity)?;
        let spelling = parsed
            .source
            .as_str()
            .get(span.offset..end)
            .ok_or(ConstructionError::InvalidParserReference)?;
        self.intern_name(spelling).map(Some)
    }

    /// Reserves one authored-reference position for a grammar-owned endpoint that has no name to
    /// resolve. This keeps later positional endpoints (for example a transition succession's
    /// target when its source is implicit) at their canonical ordinal without inventing a
    /// reference or resolved semantic fact.
    pub(crate) fn reserve_reference_ordinal(
        &mut self,
        source: DeclarationId,
        kind: ReferenceKind,
    ) -> Result<(), ConstructionError> {
        let ordinal = self
            .next_reference_ordinals
            .entry((source, kind))
            .or_insert(0);
        *ordinal = ordinal.checked_add(1).ok_or(ConstructionError::Capacity)?;
        Ok(())
    }

    /// Pushes one `ReferenceKind::MemberAccessOperand` reference for a flattened dotted
    /// feature-chain: `chain` is the ordered list of
    /// parser `QualifiedReferenceId`s from the root segment outward (a bare `FeatureRef`/
    /// `FeatureChainRef` flattens to a one-entry chain). Builds one combined `SymbolPathId` by
    /// concatenating every chain entry's own segments in order -- mirroring `push_reference`'s
    /// single-reference path construction, but across multiple parser references -- so
    /// `resolve_member_access_reference` in resolver.rs can walk the whole dotted path as one
    /// path with a root-lookup first segment followed by type-directed member segments. Always
    /// non-rooted (`::`-absolute chains do not occur in dotted member-access position), matching
    /// `ConnectorEnd`/`ExpressionOperand`'s existing `DeclarationDomain::Any` shape.
    pub(crate) fn push_member_access_reference(
        &mut self,
        source: DeclarationId,
        document: DocumentIdx,
        chain: &[QualifiedReferenceId],
        span: Span,
    ) -> Result<AuthoredReferenceId, ConstructionError> {
        self.push_member_access_reference_with_kind(
            source,
            document,
            ReferenceKind::MemberAccessOperand,
            chain,
            span,
        )
    }

    /// Lowers a member-access expression without erasing authored `as Type` narrowing.
    ///
    /// The flattened path remains the canonical sequence of authored feature names. Each cast is
    /// also an ordinary typed `TypeCheckTarget` reference and the member-access fact records the
    /// exact segment boundary at which that resolved type becomes the scope for later hops.
    ///
    /// The resulting reference is tagged `ReferenceKind::MemberAccessOperand`. Callers whose
    /// operand carries a distinct authored role that the resolver already walks hop-by-hop
    /// (currently `AllocateSource` / `AllocateTarget`, both in `resolve`'s `member_access_slots`)
    /// use [`Self::push_member_access_expression_with_kind`] to keep that role.
    pub(crate) fn push_member_access_expression(
        &mut self,
        source: DeclarationId,
        document: DocumentIdx,
        node: &Node<Expression>,
    ) -> Result<Option<AuthoredReferenceId>, ConstructionError> {
        self.push_member_access_expression_with_kind(
            source,
            document,
            ReferenceKind::MemberAccessOperand,
            node,
        )
    }

    /// [`Self::push_member_access_expression`] tagging the flattened chain with `kind` rather than
    /// the default `ReferenceKind::MemberAccessOperand`. `kind` must be one the resolver routes
    /// through `resolve_member_access_reference` (`member_access_slots`): a dotted operand tagged
    /// with a kind that only the lexical pass handles would silently never resolve.
    pub(crate) fn push_member_access_expression_with_kind(
        &mut self,
        source: DeclarationId,
        document: DocumentIdx,
        kind: ReferenceKind,
        node: &Node<Expression>,
    ) -> Result<Option<AuthoredReferenceId>, ConstructionError> {
        fn collect<'a>(
            node: &'a Node<Expression>,
            chain: &mut Vec<QualifiedReferenceId>,
            casts: &mut Vec<(usize, QualifiedReferenceId)>,
            operator_base: &mut Option<&'a Node<Expression>>,
        ) -> bool {
            match &node.value {
                Expression::FeatureRef(target) | Expression::FeatureChainRef(target) => {
                    chain.push(*target);
                    true
                }
                Expression::MemberAccess { base, member, .. } => {
                    if !collect(base, chain, casts, operator_base) {
                        return false;
                    }
                    chain.push(*member);
                    true
                }
                Expression::Sequence { operands, .. } => match operands.value.elements.as_slice() {
                    [only] => collect(&only.expression, chain, casts, operator_base),
                    _ => false,
                },
                Expression::TypeCheck {
                    kind,
                    operand: Some(operand),
                    type_name,
                } => {
                    if !collect(operand, chain, casts, operator_base) {
                        return false;
                    }
                    if *kind == TypeCheckKind::As {
                        casts.push((chain.len(), *type_name));
                    }
                    true
                }
                Expression::Index { .. }
                | Expression::CollectionOp {
                    op: CollectionOperator::Select,
                    ..
                } => {
                    *operator_base = Some(node);
                    true
                }
                _ => false,
            }
        }

        let mut chain = Vec::new();
        let mut casts = Vec::new();
        let mut operator_base = None;
        if !collect(node, &mut chain, &mut casts, &mut operator_base) || chain.is_empty() {
            return Ok(None);
        }
        // Occurrence endpoint roles need their own indexed-occurrence contract. Do not
        // reinterpret them as expression-result lookups merely because they share this helper.
        if operator_base.is_some() && kind != ReferenceKind::MemberAccessOperand {
            return Ok(None);
        }
        // A member access after an operator is its own FeatureChainExpression, even when the caller
        // has not yet materialized the enclosing operator's other operands (#337).
        let source = if operator_base.is_some()
            && kind == ReferenceKind::MemberAccessOperand
            && !self
                .feature_chain_expressions
                .iter()
                .any(|chain| chain.expression == source)
        {
            let (expression, _) = self.mint_value_expression(document, source, None, node)?;
            self.push_evaluation_fact(expression, self.calc_expression_site(document, &node.value));
            expression
        } else {
            source
        };
        let parsed = Arc::clone(&self.documents[document.index()].parsed);
        let mut narrowings = Vec::with_capacity(casts.len() + usize::from(operator_base.is_some()));
        if let Some(base) = operator_base {
            let (expression, result) = self.mint_value_expression(document, source, None, base)?;
            self.expression_arguments.push(ExpressionArgumentRecord {
                expression: source,
                argument: expression,
                result,
                ordinal: 0,
            });
            self.lower_access_operator_argument(document, expression, base)?;
            narrowings.push(MemberAccessNarrowing {
                segment_count: 0,
                target: MemberAccessTarget::ExpressionResult(result),
            });
        }
        for (chain_entry_count, target) in casts {
            let segment_count =
                chain[..chain_entry_count]
                    .iter()
                    .try_fold(0usize, |count, local| {
                        let reference = parsed
                            .qualified_reference(*local)
                            .ok_or(ConstructionError::InvalidParserReference)?;
                        count
                            .checked_add(reference.segments.len())
                            .ok_or(ConstructionError::Capacity)
                    })?;
            let target_reference =
                self.push_type_check_target_reference_id(document, source, target)?;
            narrowings.push(MemberAccessNarrowing {
                segment_count: u32::try_from(segment_count)
                    .map_err(|_| ConstructionError::Capacity)?,
                target: MemberAccessTarget::Reference(target_reference),
            });
        }
        let reference_span = if operator_base.is_some() {
            let first = parsed
                .qualified_reference(chain[0])
                .ok_or(ConstructionError::InvalidParserReference)?
                .metadata
                .span;
            let last = parsed
                .qualified_reference(
                    *chain
                        .last()
                        .ok_or(ConstructionError::InvalidParserReference)?,
                )
                .ok_or(ConstructionError::InvalidParserReference)?
                .metadata
                .span;
            first.covering(&last)
        } else {
            node.span
        };
        let reference = self.push_member_access_reference_with_kind(
            source,
            document,
            kind,
            &chain,
            reference_span,
        )?;
        self.references[reference.index()].member_access_narrowings = narrowings.into_boxed_slice();
        Ok(Some(reference))
    }

    pub(crate) fn push_member_access_reference_with_kind(
        &mut self,
        source: DeclarationId,
        document: DocumentIdx,
        kind: ReferenceKind,
        chain: &[QualifiedReferenceId],
        span: Span,
    ) -> Result<AuthoredReferenceId, ConstructionError> {
        if chain.is_empty()
            || source.index() >= self.declarations.len()
            || document.index() >= self.documents.len()
        {
            return Err(ConstructionError::InvalidParserReference);
        }
        let parsed = Arc::clone(&self.documents[document.index()].parsed);
        let mut segments = std::mem::take(&mut self.path_scratch);
        segments.clear();
        let path = (|| {
            for local in chain {
                let reference = parsed
                    .qualified_reference(*local)
                    .ok_or(ConstructionError::InvalidParserReference)?;
                segments
                    .try_reserve(reference.segments.len())
                    .map_err(|_| ConstructionError::Capacity)?;
                for index in 0..reference.segments.len() {
                    let decoded = reference
                        .segment_decoded_text(index)
                        .ok_or(ConstructionError::InvalidParserReference)?;
                    segments.push(self.intern_name(decoded.as_ref())?);
                }
            }
            self.paths.push(&segments, false)
        })();
        segments.clear();
        self.path_scratch = segments;
        let path = path?;
        let operand_spelling = self.intern_operand_spelling(&parsed, kind, span)?;
        let ordinal = self
            .next_reference_ordinals
            .entry((source, kind))
            .or_insert(0);
        let authored_ordinal = *ordinal;
        *ordinal = ordinal.checked_add(1).ok_or(ConstructionError::Capacity)?;
        let id = AuthoredReferenceId::from_index(self.references.len())?;
        self.references.push(AuthoredReference {
            source,
            kind,
            target: ParserReferenceId {
                document,
                local: *chain
                    .last()
                    .ok_or(ConstructionError::InvalidParserReference)?,
            },
            path,
            operand_spelling,
            ordinal: authored_ordinal,
            import: None,
            flags: RelationshipFlags::default(),
            member_access_narrowings: Box::default(),
            chaining_feature_ends: Box::default(),
            span,
        });
        Ok(id)
    }

    /// Resolves the callee of an `Expression::Invocation` (e.g. `sum` in `sum(partMasses)`) as an
    /// authored `ReferenceKind::InvocationCallee` reference sourced at `declaration`. A simple/
    /// qualified name (`FeatureRef`/`FeatureChainRef`) resolves through the same
    /// `DeclarationDomain::Any` lexical lookup fixed point every other operand kind uses; a dotted
    /// chain (`MemberAccess`, e.g. a callee like `SysML::sum`) resolves through the same
    /// typed member-access lowering path `ExpressionOperand`'s own
    /// `MemberAccess` arm uses (publishing `ReferenceKind::MemberAccessOperand`, not
    /// `InvocationCallee`, matching that shared path's existing "one kind per algorithm" trade-off
    /// -- see `ReferenceKind::MemberAccessOperand`'s doc comment). Any other callee shape (e.g. an
    /// invocation whose callee is itself computed, `(a + b)(x)`) is left unresolved: this narrow
    /// helper has no `UnsupportedFamily` to publish a diagnostic against (the invocation itself is
    /// a supported shape; only this specific callee sub-shape is not), so it silently resolves
    /// nothing for that callee rather than fabricating a reference.
    ///
    /// `argument_count` and `span` describe the call site itself. They are recorded only when the
    /// callee resolves through an `InvocationCallee` reference, because an invocation whose callee
    /// this helper cannot name has nothing to compare its arguments against, and a record without a
    /// callee would be an argument count attributed to no callee at all.
    pub(crate) fn lower_invocation_callee(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        callee: &Node<Expression>,
        argument_count: usize,
        span: Span,
    ) -> Result<Option<AuthoredReferenceId>, ConstructionError> {
        match &callee.value {
            Expression::FeatureRef(target) | Expression::FeatureChainRef(target) => {
                let reference =
                    self.push_invocation_callee_reference(document, declaration, *target)?;
                self.push_invocation(declaration, document, reference, argument_count, span)?;
                Ok(Some(reference))
            }
            Expression::MemberAccess { .. } => {
                self.push_member_access_expression(declaration, document, callee)?;
                Ok(None)
            }
            _ => Ok(None),
        }
    }

    /// Lowers the head of the instantiation expression `node` (an `Expression::Invocation` or
    /// `Expression::Constructor`) written at the evaluation site `site`, and returns whether it
    /// opened an instantiation scope the caller must close with [`Self::leave_instantiation`] once
    /// it has lowered the arguments.
    ///
    /// Every instantiation expression is its own KerML `InvocationExpression` /
    /// `ConstructorExpression` element. The top-level instantiation of a FeatureValue is the value
    /// Expression `record_feature_value` already minted (see [`PendingInstantiation`]); any other --
    /// one nested in another expression, or written directly in a constraint, calculation, filter or
    /// operand body -- is minted here as an anonymous Expression with its own `out` result, owned
    /// by the innermost instantiation it is nested in at the same site (or by `site` itself). The
    /// callee reference, the invocation record and the argument Features belong to that element,
    /// so a nested callee never types its enclosing expression. Operand references stay sourced at
    /// `site`: they are the evaluation site's operand slots, which evaluation pairs by ordinal.
    ///
    /// An invocation whose callee is a dotted member access, or a computed callee, names no callee
    /// this helper can record, so it mints no element (see [`Self::lower_invocation_callee`]).
    pub(crate) fn enter_instantiation(
        &mut self,
        document: DocumentIdx,
        site: DeclarationId,
        node: &Node<Expression>,
    ) -> Result<bool, ConstructionError> {
        use crate::lower::facts::InstantiationForm;
        let (form, target, args) = match &node.value {
            Expression::Invocation { callee, args } => match &callee.value {
                Expression::FeatureRef(target) | Expression::FeatureChainRef(target) => {
                    (InstantiationForm::Invocation, *target, args)
                }
                _ => {
                    self.lower_invocation_callee(document, site, callee, args.len(), node.span)?;
                    return Ok(false);
                }
            },
            Expression::Constructor { type_name, args } => {
                (InstantiationForm::Constructor, *type_name, args)
            }
            _ => return Ok(false),
        };
        let pending = self
            .pending_instantiations
            .iter()
            .position(|pending| pending.expression == site && pending.span == node.span)
            .map(|index| self.pending_instantiations.swap_remove(index));
        let (element, container) = match pending {
            Some(pending) => (pending.expression, pending.container),
            None => {
                let owner = self
                    .instantiation_scopes
                    .last()
                    .filter(|scope| scope.site == site)
                    .map_or(site, |scope| scope.element);
                let element = self.push_typed_declaration(
                    document,
                    Some(owner),
                    DeclarationKind::KermlExpression,
                    None,
                    node.span,
                    DeclarationFacts::none(),
                )?;
                self.push_membership(
                    element,
                    MembershipKind::Owning,
                    Visibility::Default,
                    node.span,
                )?;
                let result = self.push_typed_declaration(
                    document,
                    Some(element),
                    DeclarationKind::KermlFeature,
                    None,
                    node.span,
                    DeclarationFacts {
                        direction: Some(ParameterDirection::Out),
                        ..DeclarationFacts::none()
                    },
                )?;
                self.push_membership(
                    result,
                    MembershipKind::Feature,
                    Visibility::Default,
                    node.span,
                )?;
                self.declaration_facts[element.index()].expression_result = Some(result);
                if form == InstantiationForm::Constructor {
                    self.constructor_expressions
                        .push(ConstructorExpressionRecord {
                            expression: element,
                            result,
                        });
                }
                (
                    element,
                    match form {
                        InstantiationForm::Invocation => element,
                        InstantiationForm::Constructor => result,
                    },
                )
            }
        };
        let callee = self.push_invocation_callee_reference(document, element, target)?;
        if form == InstantiationForm::Invocation {
            self.push_invocation(element, document, callee, args.len(), node.span)?;
        }
        self.mint_instantiation_arguments(document, container, form, callee, args)?;
        self.instantiation_scopes
            .push(InstantiationScope { site, element });
        Ok(true)
    }

    /// Records what the expression node `node`, written at the evaluation site `site`, leaves out
    /// of the publication (see [`crate::lower::facts::UnloweredExpression`]). Every expression
    /// walker calls this once per node it visits.
    ///
    /// A literal (whose `LiteralExpression` owns neither parameters nor its own result), an
    /// invocation or constructor (each its own element, see [`Self::enter_instantiation`]) and a
    /// one-operand grouping are fully represented. The top-level node of a FeatureValue is its
    /// value Expression: a feature reference, feature chain or body is represented with its
    /// result (and a chain's input parameter), while an operator's operand parameters are not.
    /// Every other node is no element at all.
    pub(crate) fn note_expression_node(&mut self, site: DeclarationId, node: &Node<Expression>) {
        use crate::lower::facts::UnloweredExpression;
        match &node.value {
            Expression::LiteralInteger(_)
            | Expression::LiteralReal(_)
            | Expression::LiteralBoolean(_)
            | Expression::LiteralString(_)
            | Expression::Null
            | Expression::Invocation { .. }
            | Expression::Constructor { .. } => return,
            Expression::Sequence { operands, .. } if operands.value.elements.len() == 1 => return,
            _ => {}
        }
        let top_level = self
            .declarations
            .get(site.index())
            .is_some_and(|declaration| {
                crate::model::element_kind::element_kind(declaration.kind)
                    .conforms_to(sysml_contract::ElementKind::Expression)
                    && declaration.span == node.span
            });
        let kind = match (top_level, &node.value) {
            // A metadata access over a qualified name is its own element owning its referenced
            // element (see `Self::lower_metadata_access`); any other base is reported unsupported.
            (_, Expression::MetadataAccess(base))
                if matches!(base.value, Expression::FeatureRef(_)) =>
            {
                return
            }
            (
                true,
                Expression::FeatureRef(_)
                | Expression::FeatureChainRef(_)
                | Expression::MemberAccess { .. }
                | Expression::BodyExpr(_),
            ) => return,
            (true, _) => UnloweredExpression::Parameters,
            (false, _) => UnloweredExpression::Element,
        };
        self.unlowered_expressions
            .push(crate::lower::facts::UnloweredExpressionSite { site, kind });
    }

    /// Mints the element a leaf expression node `node` -- a literal, a null or a metadata access
    /// (see [`crate::lower::facts::leaf_expression_kind`]) -- written at the evaluation site
    /// `site` is an instance of, and returns it; `None` for any other node.
    ///
    /// The element is an anonymous Expression of its own metaclass under an `OwningMembership` of
    /// the innermost instantiation it is nested in at `site` (or of `site` itself), exactly as
    /// [`Self::enter_instantiation`] places a nested instantiation. It owns no result parameter:
    /// a LiteralExpression's `result` is the one it inherits from its library type. A node that
    /// already has its element -- the top-level node of a FeatureValue (its value Expression) or
    /// an operand an operator expression minted as its argument -- is not minted twice.
    pub(crate) fn lower_leaf_expression(
        &mut self,
        document: DocumentIdx,
        site: DeclarationId,
        node: &Node<Expression>,
    ) -> Result<Option<DeclarationId>, ConstructionError> {
        let Some(kind) = crate::lower::facts::leaf_expression_kind(&node.value) else {
            return Ok(None);
        };
        let is_minted = |declaration: DeclarationId| {
            self.declarations
                .get(declaration.index())
                .is_some_and(|declaration| declaration.span == node.span)
        };
        let site_is_value = self
            .declarations
            .get(site.index())
            .is_some_and(|declaration| declaration.kind == kind && declaration.span == node.span);
        if site_is_value {
            return Ok(Some(site));
        }
        if let Some(argument) = self
            .expression_arguments
            .iter()
            .find(|argument| argument.expression == site && is_minted(argument.argument))
        {
            return Ok(Some(argument.argument));
        }
        let owner = self
            .instantiation_scopes
            .last()
            .filter(|scope| scope.site == site)
            .map_or(site, |scope| scope.element);
        let element = self.push_typed_declaration(
            document,
            Some(owner),
            kind,
            None,
            node.span,
            DeclarationFacts::none(),
        )?;
        self.push_membership(
            element,
            MembershipKind::Owning,
            Visibility::Default,
            node.span,
        )?;
        Ok(Some(element))
    }

    /// Closes the instantiation scope [`Self::enter_instantiation`] opened, if it opened one.
    pub(crate) fn leave_instantiation(&mut self, entered: bool) {
        if entered {
            self.instantiation_scopes.pop();
        }
    }

    /// Mints the argument Features of one instantiation expression.
    ///
    /// Each argument becomes an anonymous `in` Feature of `container` (the expression for an
    /// invocation, its result for a constructor) at its authored position. A named argument's
    /// parameter is an authored Redefinition resolved among the members of the settled `callee` (a
    /// lookup that starts from the callee reference's target, recorded as a root
    /// [`MemberAccessNarrowing`]).
    fn mint_instantiation_arguments(
        &mut self,
        document: DocumentIdx,
        container: DeclarationId,
        form: crate::lower::facts::InstantiationForm,
        callee: AuthoredReferenceId,
        args: &[sysml_v2_parser::ast::Argument],
    ) -> Result<(), ConstructionError> {
        for (position, argument) in args.iter().enumerate() {
            // A named argument spans its parameter name through its value.
            let parameter_span = argument
                .parameter
                .map(|parameter| {
                    self.documents[document.index()]
                        .parsed
                        .qualified_reference(parameter)
                        .map(|reference| reference.metadata.span)
                        .ok_or(ConstructionError::InvalidParserReference)
                })
                .transpose()?;
            let span = match parameter_span {
                Some(start) => Span {
                    len: (argument.value.span.offset + argument.value.span.len)
                        .checked_sub(start.offset)
                        .ok_or(ConstructionError::InvalidParserReference)?,
                    ..start
                },
                None => argument.value.span,
            };
            let feature = self.push_typed_declaration(
                document,
                Some(container),
                DeclarationKind::KermlFeature,
                None,
                span,
                DeclarationFacts {
                    direction: Some(ParameterDirection::In),
                    rare: Some(Box::new(crate::lower::facts::RareDeclarationFacts {
                        instantiation_argument: Some(crate::lower::facts::InstantiationArgument {
                            form,
                            position: u32::try_from(position)
                                .map_err(|_| ConstructionError::Capacity)?,
                            named: argument.parameter.is_some(),
                        }),
                        ..Default::default()
                    })),
                    ..DeclarationFacts::none()
                },
            )?;
            self.push_membership(feature, MembershipKind::Feature, Visibility::Default, span)?;
            if let (Some(parameter), Some(span)) = (argument.parameter, parameter_span) {
                let reference = self.push_reference(PendingReference {
                    source: feature,
                    kind: ReferenceKind::Redefinition,
                    document,
                    local: parameter,
                    flags: RelationshipFlags::default(),
                    span,
                    import: None,
                })?;
                self.references[reference.index()].member_access_narrowings =
                    Box::new([MemberAccessNarrowing {
                        segment_count: 0,
                        target: MemberAccessTarget::Reference(callee),
                    }]);
            }
        }
        Ok(())
    }

    /// Pushes one `ReferenceKind::InvocationCallee` reference for a callee/`Constructor` type name
    /// that is already a parser `QualifiedReferenceId` (an `Expression::Invocation`'s `FeatureRef`/
    /// `FeatureChainRef` callee via `lower_invocation_callee`, or an `Expression::Constructor`'s
    /// `type_name` directly).
    pub(crate) fn push_invocation_callee_reference(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        target: QualifiedReferenceId,
    ) -> Result<AuthoredReferenceId, ConstructionError> {
        let span = self.documents[document.index()]
            .parsed
            .qualified_reference(target)
            .ok_or(ConstructionError::InvalidParserReference)?
            .metadata
            .span;
        self.push_reference(PendingReference {
            source: declaration,
            kind: ReferenceKind::InvocationCallee,
            document,
            local: target,
            flags: RelationshipFlags::default(),
            span,
            import: None,
        })
    }

    /// Pushes one `ReferenceKind::MetaCastTarget` reference for an `Expression::MetaCast`'s
    /// `metaclass` (e.g. `KerML::Classifier` in `Atom meta KerML::Classifier`), mirroring
    /// `push_type_check_target_reference`'s shape but its own `ReferenceKind` since a meta-cast
    /// target joins the `DeclarationDomain::Type` fixed point rather than `TypeCheckTarget`
    /// directly (kept distinct purely for query-output clarity).
    pub(crate) fn push_meta_cast_target_reference(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        target: QualifiedReferenceId,
    ) -> Result<(), ConstructionError> {
        let span = self.documents[document.index()]
            .parsed
            .qualified_reference(target)
            .ok_or(ConstructionError::InvalidParserReference)?
            .metadata
            .span;
        self.push_reference(PendingReference {
            source: declaration,
            kind: ReferenceKind::MetaCastTarget,
            document,
            local: target,
            flags: RelationshipFlags::default(),
            span,
            import: None,
        })?;
        Ok(())
    }

    /// Lowers a metadata access expression (`X.metadata`, KerML 8.3.4.8.15): mints its
    /// `MetadataAccessExpression` element (see [`Self::lower_leaf_expression`]) and the
    /// `ReferenceKind::MetadataAccessTarget` reference its `ElementReferenceMember` denotes,
    /// sourced at that element. Returns `false`, minting nothing, when `node` is not a metadata
    /// access whose base is a qualified name (BNF `referencedElement = [QualifiedName]`): the
    /// caller then reports the node unsupported rather than publishing an expression without
    /// its referenced element.
    pub(crate) fn lower_metadata_access(
        &mut self,
        document: DocumentIdx,
        site: DeclarationId,
        node: &Node<Expression>,
    ) -> Result<bool, ConstructionError> {
        let Expression::MetadataAccess(base) = &node.value else {
            return Ok(false);
        };
        let Expression::FeatureRef(target) = &base.value else {
            return Ok(false);
        };
        let Some(element) = self.lower_leaf_expression(document, site, node)? else {
            return Ok(false);
        };
        let span = self.documents[document.index()]
            .parsed
            .qualified_reference(*target)
            .ok_or(ConstructionError::InvalidParserReference)?
            .metadata
            .span;
        self.push_reference(PendingReference {
            source: element,
            kind: ReferenceKind::MetadataAccessTarget,
            document,
            local: *target,
            flags: RelationshipFlags::default(),
            span,
            import: None,
        })?;
        Ok(true)
    }

    /// Pushes one `ReferenceKind::TypeCheckTarget` reference for an `Expression::TypeCheck`'s
    /// `type_name` (e.g. `Type` in `x istype Type`), mirroring `push_invocation_callee_reference`'s
    /// shape but its own `ReferenceKind` since a type-check target joins the `DeclarationDomain::
    /// Type` fixed point rather than `InvocationCallee`'s `Any` domain.
    pub(crate) fn push_type_check_target_reference(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        target: QualifiedReferenceId,
    ) -> Result<(), ConstructionError> {
        self.push_type_check_target_reference_id(document, declaration, target)?;
        Ok(())
    }

    fn push_type_check_target_reference_id(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        target: QualifiedReferenceId,
    ) -> Result<AuthoredReferenceId, ConstructionError> {
        let span = self.documents[document.index()]
            .parsed
            .qualified_reference(target)
            .ok_or(ConstructionError::InvalidParserReference)?
            .metadata
            .span;
        self.push_reference(PendingReference {
            source: declaration,
            kind: ReferenceKind::TypeCheckTarget,
            document,
            local: target,
            flags: RelationshipFlags::default(),
            span,
            import: None,
        })
    }

    pub(crate) fn push_expression_operand_reference(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        target: QualifiedReferenceId,
        role: crate::lower::facts::ExpressionOperandRole,
    ) -> Result<(), ConstructionError> {
        self.push_expression_operand_reference_id(document, declaration, target, role)?;
        Ok(())
    }

    /// [`Self::push_expression_operand_reference`], returning the reference it pushed.
    pub(crate) fn push_expression_operand_reference_id(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        target: QualifiedReferenceId,
        role: crate::lower::facts::ExpressionOperandRole,
    ) -> Result<AuthoredReferenceId, ConstructionError> {
        let span = self.documents[document.index()]
            .parsed
            .qualified_reference(target)
            .ok_or(ConstructionError::InvalidParserReference)?
            .metadata
            .span;
        self.push_reference(PendingReference {
            source: declaration,
            kind: ReferenceKind::ExpressionOperand,
            document,
            local: target,
            flags: RelationshipFlags {
                operand_role: Some(role),
                ..RelationshipFlags::default()
            },
            span,
            import: None,
        })
    }

    /// The site of a constraint-body expression: what the author wrote, and where.
    ///
    /// Records the expression; it does not classify it. What the expression evaluates to is phase
    /// 5's answer to give, over this record.
    pub(crate) fn constraint_expression_site(
        &self,
        document: DocumentIdx,
        node: &Expression,
    ) -> AuthoredExpression {
        AuthoredExpression {
            document,
            grammar: ExpressionGrammar::Constraint,
            operand_start: 0,
            operand_scope: crate::lower::facts::ExpressionOperandScope::Local,
            node: node.clone(),
        }
    }

    /// The site of a calculation-body expression. See [`Self::constraint_expression_site`].
    pub(crate) fn calc_expression_site(
        &self,
        document: DocumentIdx,
        node: &Expression,
    ) -> AuthoredExpression {
        AuthoredExpression {
            document,
            grammar: ExpressionGrammar::Calc,
            operand_start: 0,
            operand_scope: crate::lower::facts::ExpressionOperandScope::Local,
            node: node.clone(),
        }
    }

    pub(crate) fn push_unsupported(
        &mut self,
        document: DocumentIdx,
        family: UnsupportedFamily,
        span: Span,
    ) {
        self.unsupported.push(UnsupportedRecord {
            document,
            family,
            span,
        });
    }

    pub(crate) fn push_recovery(&mut self, document: DocumentIdx, span: Span) {
        self.recovery.push(RecoveryRecord { document, span });
    }

    /// Records one evaluation candidate: the declaration, and the expression site it authored.
    ///
    /// Every authored expression is recorded, whatever its shape. The publication has to be able
    /// to say "an expression is here and this engine does not evaluate its shape"; dropping the
    /// record would leave the declaration indistinguishable from one that authored no expression,
    /// which is a different fact about the model. Deciding which is which is phase 5's, so the
    /// record is unconditional here.
    pub(crate) fn push_evaluation_fact(
        &mut self,
        declaration: DeclarationId,
        expression: AuthoredExpression,
    ) {
        self.evaluation_facts.push(PendingEvaluationFact {
            declaration,
            expression,
        });
    }

    /// Records that `owner`'s ResultExpressionMemberships are not all lowered
    /// (`DeclarationFacts::result_expressions_incomplete`).
    pub(crate) fn mark_result_expressions_incomplete(
        &mut self,
        owner: DeclarationId,
    ) -> Result<(), ConstructionError> {
        self.declaration_facts
            .get_mut(owner.index())
            .ok_or(ConstructionError::InvalidMembership)?
            .result_expressions_incomplete = true;
        Ok(())
    }

    /// Records one authored unit token, in lockstep with the classifier that counts them.
    pub(crate) fn push_unit_token(
        &mut self,
        declaration: DeclarationId,
        document: DocumentIdx,
        text: &str,
        span: Span,
        reference: Option<u32>,
    ) -> Result<(), ConstructionError> {
        let text = self.symbols.intern(text)?;
        let ordinal = self
            .next_unit_token_ordinals
            .entry(declaration)
            .or_insert(0);
        let assigned = *ordinal;
        *ordinal = ordinal.checked_add(1).ok_or(ConstructionError::Capacity)?;
        self.unit_tokens.push(AuthoredUnitToken {
            declaration,
            document,
            ordinal: assigned,
            text,
            span,
            reference,
        });
        Ok(())
    }

    /// Records one authored `filter` condition against the declaration it was written in.
    pub(crate) fn push_filter_condition(
        &mut self,
        owner: DeclarationId,
        document: DocumentIdx,
        form: FilterForm,
        span: Span,
        expression: AuthoredExpression,
        predicate: FilterPredicate,
    ) -> Result<(), ConstructionError> {
        self.filter_conditions.push(AuthoredFilterCondition {
            owner,
            document,
            form,
            span,
            expression,
            predicate,
        });
        Ok(())
    }

    /// Records one authored invocation's argument count against the callee reference naming it.
    pub(crate) fn push_invocation(
        &mut self,
        declaration: DeclarationId,
        document: DocumentIdx,
        callee: AuthoredReferenceId,
        argument_count: usize,
        span: Span,
    ) -> Result<(), ConstructionError> {
        self.invocations.push(AuthoredInvocation {
            declaration,
            document,
            callee,
            argument_count: u32::try_from(argument_count)
                .map_err(|_| ConstructionError::Capacity)?,
            span,
        });
        Ok(())
    }

    /// How many `ExpressionOperand` references this declaration has already been given.
    ///
    /// The classifier assigns each `EvalNode::Operand` leaf the ordinal the matching reference will
    /// receive, so an expression lowered after another one at the same declaration -- a view's
    /// second `filter`, say -- must start counting where the first left off.
    pub(crate) fn expression_operand_offset(&self, declaration: DeclarationId) -> u32 {
        self.next_reference_ordinals
            .get(&(declaration, ReferenceKind::ExpressionOperand))
            .copied()
            .unwrap_or(0)
    }

    /// The phase-2 barrier: the sealed storage and, separately, the parse product the later
    /// construction phases still read.
    ///
    /// They come apart here so that nothing downstream can put a tree back into the model: the
    /// sealed `SemanticModelStorage` keeps each document's identity, role and line index, and the
    /// trees leave in a value the publication barrier drops.
    pub(crate) fn freeze(self) -> (SemanticModelStorage, ParsedSources) {
        let mut documents = Vec::with_capacity(self.documents.len());
        let mut canonical = Vec::with_capacity(self.documents.len());
        for document in self.documents {
            canonical.push(CanonicalDocument {
                identity: document.identity.clone(),
                role: document.role,
                lines: LineIndex::build(document.parsed.source.as_str()),
            });
            documents.push(document);
        }
        debug_assert!(
            self.metadata_annotations
                .is_sorted_by(|left, right| left.annotation < right.annotation),
            "metadata annotations are recorded in declaration order"
        );
        let storage = SemanticModelStorage {
            documents: canonical.into_boxed_slice(),
            declarations: self.declarations.into_boxed_slice(),
            declaration_facts: self.declaration_facts.into_boxed_slice(),
            memberships: self.memberships.into_boxed_slice(),
            references: self.references.into_boxed_slice(),
            relationship_declarations: self.relationship_declarations.into_boxed_slice(),
            documentation: self.documentation.into_boxed_slice(),
            feature_values: self.feature_values.into_boxed_slice(),
            operator_expressions: self.operator_expressions.into_boxed_slice(),
            expression_arguments: self.expression_arguments.into_boxed_slice(),
            constructor_expressions: self.constructor_expressions.into_boxed_slice(),
            feature_chain_expressions: self.feature_chain_expressions.into_boxed_slice(),
            feature_reference_expressions: self.feature_reference_expressions.into_boxed_slice(),
            metadata_annotations: self.metadata_annotations.into_boxed_slice(),
            unsupported: self.unsupported.into_boxed_slice(),
            recovery: self.recovery.into_boxed_slice(),
            symbols: self.symbols.freeze(),
            paths: self.paths.freeze(),
            evaluation_facts: self.evaluation_facts.into_boxed_slice(),
            unit_tokens: self.unit_tokens.into_boxed_slice(),
            filter_conditions: self.filter_conditions.into_boxed_slice(),
            invocations: self.invocations.into_boxed_slice(),
            assignments: self.assignments.into_boxed_slice(),
            trigger_invocations: self.trigger_invocations.into_boxed_slice(),
            unlowered_expressions: {
                let mut sites = self.unlowered_expressions;
                sites.sort_unstable();
                sites.dedup();
                sites.into_boxed_slice()
            },
            owned_end_features: {
                let mut ends = self.owned_end_features;
                // Lowering walks each owner's body once in source order, so a stable sort by
                // owner keeps the authored order of every owner's ends.
                ends.sort_by_key(|record| record.owner);
                ends.into_boxed_slice()
            },
        };
        (storage, ParsedSources::new(documents))
    }

    pub(crate) fn canonicalize_document(
        &mut self,
        document: DocumentIdx,
    ) -> Result<(), ConstructionError> {
        let parsed = Arc::clone(
            &self
                .documents
                .get(document.index())
                .ok_or(ConstructionError::InvalidIdentity)?
                .parsed,
        );
        for element in &parsed.root.elements {
            self.lower_root_element(document, element)?;
        }
        // A `#tag` that ends the document's last body never met a member to bind to.
        self.flush_pending_prefix_metadata(document);
        self.synthesize_multiplicities(document)?;
        self.synthesize_conjugated_port_definitions(document)?;
        self.derive_owned_cross_features(document)
    }

    /// KerML 8.3.3.3.4 `Feature::ownedCrossFeature` of every end Feature of `document` that does
    /// not author one in the grammar's cross position:
    ///
    /// ```text
    /// ownedCrossFeature = if not isEnd or owningType = null then null else
    ///     let ownedMemberFeatures = ownedMember->selectByKind(Feature)->reject(f |
    ///         f.oclIsKindOf(Multiplicity) or f.oclIsKindOf(MetadataFeature) or
    ///         f.oclIsKindOf(BindingConnector) or
    ///         f.owningMembership.oclIsKindOf(FeatureMembership) or
    ///         f.owningMembership.oclIsKindOf(FeatureValue)) in
    ///     if ownedMemberFeatures->isEmpty() then null else ownedMemberFeatures->first()
    /// ```
    ///
    /// as the Pilot's `FeatureUtil.getOwnedCrossFeatureOf` evaluates it: the first owned Feature
    /// under a plain OwningMembership, such as a body `member feature`. It runs after the document
    /// walk, which pushes memberships in authored order, so memoized per-document lowering agrees.
    fn derive_owned_cross_features(
        &mut self,
        document: DocumentIdx,
    ) -> Result<(), ConstructionError> {
        use sysml_contract::ElementKind;
        let values: BTreeSet<DeclarationId> = self
            .feature_values
            .iter()
            .map(|record| record.value)
            .collect();
        let mut first_by_owner: BTreeMap<DeclarationId, DeclarationId> = BTreeMap::new();
        for membership in &self.memberships {
            if membership.kind != MembershipKind::Owning || values.contains(&membership.member) {
                continue;
            }
            let member = &self.declarations[membership.member.index()];
            let Some(owner) = member.owner else {
                continue;
            };
            let kind = crate::model::element_kind::element_kind(member.kind);
            if member.document != document
                || !kind.conforms_to(ElementKind::Feature)
                || matches!(
                    kind,
                    ElementKind::Multiplicity
                        | ElementKind::MultiplicityRange
                        | ElementKind::MetadataUsage
                        | ElementKind::MetadataFeature
                        | ElementKind::BindingConnector
                        | ElementKind::BindingConnectorAsUsage
                )
            {
                continue;
            }
            first_by_owner.entry(owner).or_insert(membership.member);
        }
        for (end, cross_feature) in first_by_owner {
            let end_declaration = &self.declarations[end.index()];
            let owned_by_type = end_declaration.owner.is_some_and(|owner| {
                crate::model::element_kind::element_kind(self.declarations[owner.index()].kind)
                    .conforms_to(ElementKind::Type)
            });
            let facts = &mut self.declaration_facts[end.index()];
            if facts.modifiers.end
                && owned_by_type
                && facts.rare().cross_feature_projection.is_none()
            {
                facts.rare_mut().cross_feature_projection =
                    Some(crate::lower::facts::CrossFeatureProjection {
                        cross_feature,
                        owned_cross_feature: cross_feature,
                    });
            }
        }
        Ok(())
    }

    /// Mints the `ConjugatedPortDefinition` every `PortDefinition` owns (SysML 8.3.12.2,
    /// `PortDefinition::conjugatedPortDefinition`; the Pilot grammar's
    /// `ConjugatedPortDefinitionMember`).
    ///
    /// It is an owned member under an `OwningMembership`, so `~P` typing and the port-conjugation
    /// rules have an element to name. It declares no name: its effective name `~` + the original
    /// definition's name is a derived fact (`derived_name`), so the declared/effective provenance
    /// stays distinguishable. Its `PortConjugation` to the original definition is an implied
    /// relationship settled with the other implied facts; nothing about the original definition is
    /// copied. A conjugated port definition never mints one of its own
    /// (`validateConjugatedPortDefinitionConjugatedPortDefinitionIsEmpty`). Minting runs after the
    /// document walk, like the multiplicity ranges, so memoized per-document lowering agrees.
    fn synthesize_conjugated_port_definitions(
        &mut self,
        document: DocumentIdx,
    ) -> Result<(), ConstructionError> {
        let originals = self
            .declarations
            .iter()
            .enumerate()
            .filter(|(_, declaration)| {
                declaration.document == document
                    && declaration.kind == DeclarationKind::PortDefinition
            })
            .map(|(index, declaration)| {
                DeclarationId::from_index(index).map(|id| (id, declaration.name, declaration.span))
            })
            .collect::<Result<Vec<_>, _>>()?;
        for (original, name, span) in originals {
            let derived_name = match name.resolved() {
                Some(name) => {
                    let derived = format!("~{}", self.symbols.get(name));
                    self.intern_declared_name(&derived)?
                }
                None => None,
            };
            let conjugated = self.push_typed_declaration(
                document,
                Some(original),
                DeclarationKind::ConjugatedPortDefinition,
                None,
                span,
                DeclarationFacts {
                    derived_name,
                    ..DeclarationFacts::none()
                },
            )?;
            self.push_membership(
                conjugated,
                MembershipKind::Owning,
                Visibility::Default,
                span,
            )?;
        }
        Ok(())
    }

    /// Mints the anonymous Multiplicities the source implies: the `MultiplicityRange` every
    /// authored `[m..n]` denotes (KerML 8.3.4.11), and the empty Multiplicity of an `individual`
    /// definition.
    ///
    /// The range is an owned member of the declaration whose multiplicity it is, under an
    /// `OwningMembership`, so `Type::multiplicity` (`deriveTypeMultiplicity`) and the featuring
    /// rules have an element to name. Its bounds are deliberately not copied: the owning
    /// declaration's authored `multiplicity` fact remains their single owner, reached through the
    /// range's owner. Minting runs after the document walk, so no membership override pending for
    /// an authored member can leak onto a range, and anonymous ordinals of every other kind are
    /// unaffected (they are keyed by kind).
    fn synthesize_multiplicities(
        &mut self,
        document: DocumentIdx,
    ) -> Result<(), ConstructionError> {
        // Lowering a bound can itself declare features that author a multiplicity (an expression
        // body's parameters), so passes repeat over the declarations the previous one added.
        let mut first = 0;
        while first < self.declarations.len() {
            let end = self.declarations.len();
            self.synthesize_multiplicities_from(document, first)?;
            first = end;
        }
        Ok(())
    }

    /// One pass of [`Self::synthesize_multiplicities`], over the declarations from `first` on.
    fn synthesize_multiplicities_from(
        &mut self,
        document: DocumentIdx,
        first: usize,
    ) -> Result<(), ConstructionError> {
        let owners = self
            .declarations
            .iter()
            .zip(self.declaration_facts.iter())
            .enumerate()
            .skip(first)
            .filter(|(_, (declaration, facts))| {
                declaration.document == document && facts.multiplicity.is_some()
            })
            .filter_map(|(index, (_, facts))| {
                let record = facts.multiplicity.as_ref()?;
                let bounds = [
                    record.bound_spans.lower.clone(),
                    Some(record.bound_spans.upper.clone()),
                ];
                Some(DeclarationId::from_index(index).map(|id| (id, record.span, bounds)))
            })
            .collect::<Result<Vec<_>, _>>()?;
        if owners.is_empty() {
            return Ok(());
        }
        // Bound syntax is consumed here, before publication discards parser trees. Retain
        // the normal evaluation input, so a bound's published expression is not reconstructed
        // later from its text, span, or simplified Integer/Expression classification.
        use sysml_v2_parser::ast::visit::{self, Visitor};
        #[derive(Default)]
        struct BoundExpressions(BTreeMap<(usize, usize), Node<Expression>>);
        impl Visitor for BoundExpressions {
            fn visit_multiplicity(&mut self, node: &Node<sysml_v2_parser::ast::Multiplicity>) {
                for bound in node
                    .value
                    .lower
                    .iter()
                    .map(|bound| bound.as_ref())
                    .chain(std::iter::once(node.value.upper.as_ref()))
                {
                    self.0
                        .insert((bound.span.offset, bound.span.len), bound.clone());
                }
                visit::walk_multiplicity(self, node);
            }
        }
        let parsed = Arc::clone(&self.documents[document.index()].parsed);
        let mut bound_expressions = BoundExpressions::default();
        bound_expressions.visit_root_namespace(&parsed.root);
        for (owner, span, bounds) in owners {
            let range = self.push_typed_declaration(
                document,
                Some(owner),
                DeclarationKind::KermlMultiplicityRange,
                None,
                span,
                DeclarationFacts::none(),
            )?;
            self.push_membership(range, MembershipKind::Owning, Visibility::Default, span)?;
            // `MultiplicityRange::bound`: each authored bound is an owned Expression, in source
            // order. Only its identity, ownership and result are minted here; the bound's value
            // stays the owner's `multiplicity` fact; an unbounded `*` is a `LiteralInfinity` bound.
            // The feature-reference operands of a reference or integer-arithmetic bound are lowered
            // as `FeatureReferenceExpression` operands of the bound, so its result type can be
            // derived from their referents. Any other shape is lowered as a feature value's
            // expression is: evaluation and the published expression tree read the operands that
            // lowering records, whatever the shape.
            for site in bounds.into_iter().flatten() {
                let (expression, result) =
                    self.push_owned_expression(document, range, site.kind, None, site.span)?;
                self.declaration_facts[expression.index()].multiplicity_bound_form =
                    Some(site.form);
                for operand in site.operands.iter().copied() {
                    self.push_expression_operand_reference(
                        document,
                        expression,
                        operand,
                        crate::lower::facts::ExpressionOperandRole::FeatureReference,
                    )?;
                }
                if let Some(bound) = bound_expressions.0.get(&(site.span.offset, site.span.len)) {
                    if !matches!(bound.value, Expression::LiteralInfinity) {
                        self.push_evaluation_fact(
                            expression,
                            self.calc_expression_site(document, &bound.value),
                        );
                    }
                    if site.form == crate::lower::facts::MultiplicityBoundForm::Unsupported {
                        self.record_value_expression_shape(document, expression, result, bound)?;
                        self.lower_calc_expression(
                            document,
                            expression,
                            UnsupportedFamily::AttributeMember,
                            bound,
                        )?;
                    }
                }
            }
        }
        Ok(())
    }

    pub(crate) fn lower_root_element(
        &mut self,
        document: DocumentIdx,
        element: &Node<RootElement>,
    ) -> Result<(), ConstructionError> {
        match &element.value {
            RootElement::Package(node) => self.lower_package(document, None, node),
            RootElement::LibraryPackage(node) => self.lower_library_package(document, None, node),
            RootElement::Namespace(node) => self.lower_namespace(document, None, node),
            RootElement::Import(node) => self.lower_import(document, None, node),
            RootElement::Member(node) => self.lower_package_element(document, None, node),
        }
    }

    pub(crate) fn lower_package(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        node: &Node<Package>,
    ) -> Result<(), ConstructionError> {
        let name = self.simple_name(document, &node.identification)?;
        let short_name = self.intern_short_name(document, node.identification.short_name)?;
        let declaration = self.push_typed_declaration(
            document,
            owner,
            DeclarationKind::Package,
            name,
            node.span,
            DeclarationFacts {
                short_name,
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(
            declaration,
            MembershipKind::Owning,
            self.member_visibility(
                &node.value.membership,
                ParserMembershipKind::OwningMembership,
            )?,
            node.value.membership.span,
        )?;
        self.lower_package_body(document, Some(declaration), &node.value.body)
    }

    pub(crate) fn lower_library_package(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        node: &Node<LibraryPackage>,
    ) -> Result<(), ConstructionError> {
        let name = self.simple_name(document, &node.identification)?;
        let short_name = self.intern_short_name(document, node.identification.short_name)?;
        let declaration = self.push_typed_declaration(
            document,
            owner,
            DeclarationKind::LibraryPackage,
            name,
            node.span,
            DeclarationFacts {
                short_name,
                modifiers: DeclarationModifiers {
                    standard: node.is_standard,
                    ..DeclarationModifiers::default()
                },
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(
            declaration,
            MembershipKind::Owning,
            self.member_visibility(
                &node.value.membership,
                ParserMembershipKind::OwningMembership,
            )?,
            node.value.membership.span,
        )?;
        self.lower_package_body(document, Some(declaration), &node.value.body)
    }

    pub(crate) fn lower_namespace(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        node: &Node<NamespaceDecl>,
    ) -> Result<(), ConstructionError> {
        let name = self.simple_name(document, &node.identification)?;
        let short_name = self.intern_short_name(document, node.identification.short_name)?;
        let declaration = self.push_typed_declaration(
            document,
            owner,
            DeclarationKind::Namespace,
            name,
            node.span,
            DeclarationFacts {
                short_name,
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(
            declaration,
            MembershipKind::Owning,
            Visibility::Default,
            node.span,
        )?;
        self.lower_package_body(document, Some(declaration), &node.value.body)
    }

    pub(crate) fn simple_name(
        &mut self,
        document: DocumentIdx,
        identification: &QualifiedIdentification,
    ) -> Result<facts::DeclaredName, ConstructionError> {
        self.intern_declaration_name(document, identification.simple_name())
    }

    pub(crate) fn lower_package_body(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        body: &PackageBody,
    ) -> Result<(), ConstructionError> {
        if let PackageBody::Brace { elements, .. } = body {
            for element in elements {
                self.lower_package_element(document, owner, element)?;
            }
        }
        Ok(())
    }

    pub(crate) fn lower_package_element(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        element: &Node<PackageBodyElement>,
    ) -> Result<(), ConstructionError> {
        // A body-less `#tag` (`PrefixMetadataMember`, `#Tag requirement r;`) is a standalone
        // sibling that annotates the member after it.
        if let PackageBodyElement::MetadataKeywordUsage(keyword) = &element.value {
            if keyword.value.body.is_none() {
                self.buffer_prefix_metadata_keyword(
                    owner,
                    UnsupportedFamily::PackageMember,
                    keyword,
                );
                return Ok(());
            }
        }
        self.lower_prefixable_member(document, owner, element.span, |this| {
            this.lower_package_member(document, owner, element)
        })
    }

    fn lower_package_member(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        element: &Node<PackageBodyElement>,
    ) -> Result<(), ConstructionError> {
        match &element.value {
            PackageBodyElement::Error(node) => {
                self.push_recovery(document, node.span);
            }
            PackageBodyElement::Unsupported(node) => {
                self.push_unsupported(document, UnsupportedFamily::ParserUnsupported, node.span);
            }
            PackageBodyElement::Annotating(member) => {
                self.lower_annotating_member(
                    document,
                    owner,
                    UnsupportedFamily::PackageMember,
                    member,
                )?;
            }
            PackageBodyElement::Filter(node) => match owner {
                Some(declaration) => self.lower_filter_condition(
                    document,
                    declaration,
                    FilterForm::PackageImport,
                    &node.value.condition,
                )?,
                None => {
                    self.push_unsupported(document, UnsupportedFamily::PackageMember, node.span);
                }
            },
            PackageBodyElement::Package(node) => self.lower_package(document, owner, node)?,
            PackageBodyElement::LibraryPackage(node) => {
                self.lower_library_package(document, owner, node)?
            }
            PackageBodyElement::Import(node) => self.lower_import(document, owner, node)?,
            PackageBodyElement::PartDef(node) => self.lower_part_def(document, owner, node)?,
            PackageBodyElement::PartUsage(node) => self.lower_part_usage(document, owner, node)?,
            PackageBodyElement::ExtendedUsage(node) => {
                self.lower_extended_usage(document, owner, node)?
            }
            PackageBodyElement::AttributeUsage(node) => {
                self.lower_attribute_usage(document, owner, node)?
            }
            PackageBodyElement::PortDef(node) => self.lower_port_def(document, owner, node)?,
            PackageBodyElement::InterfaceDef(node) => {
                self.lower_interface_def(document, owner, node)?
            }
            PackageBodyElement::AliasDef(node) => self.lower_alias_def(document, owner, node)?,
            PackageBodyElement::AttributeDef(node) => {
                self.lower_attribute_def(document, owner, node)?
            }
            PackageBodyElement::EnumDef(node) => self.lower_enum_def(document, owner, node)?,
            PackageBodyElement::EnumerationUsage(node) => {
                self.lower_enum_usage(document, owner, node)?
            }
            PackageBodyElement::ActionDef(node) => self.lower_action_def(document, owner, node)?,
            PackageBodyElement::ActionUsage(node) => {
                self.lower_action_usage(document, owner, node)?
            }
            PackageBodyElement::RequirementDef(node) => {
                self.lower_requirement_def(document, owner, node)?
            }
            PackageBodyElement::RequirementUsage(node) => {
                self.lower_requirement_usage(document, owner, node)?
            }
            PackageBodyElement::Satisfy(node) => match owner {
                Some(owner) => {
                    self.lower_satisfy(document, owner, UnsupportedFamily::PackageMember, node)?
                }
                None => {
                    self.push_unsupported(document, UnsupportedFamily::PackageMember, node.span)
                }
            },
            PackageBodyElement::UseCaseDef(node) => {
                self.lower_use_case_def(document, owner, node)?
            }
            PackageBodyElement::Actor(node) => {
                self.push_unsupported(document, UnsupportedFamily::PackageMember, node.span)
            }
            PackageBodyElement::StateDef(node) => self.lower_state_def(document, owner, node)?,
            PackageBodyElement::StateUsage(node) => {
                self.lower_state_usage(document, owner, node)?
            }
            PackageBodyElement::ItemDef(node) => self.lower_item_def(document, owner, node)?,
            PackageBodyElement::MetadataDef(node) => {
                self.lower_metadata_def(document, owner, node)?
            }
            PackageBodyElement::IndividualDef(node) => {
                self.lower_individual_def(document, owner, node)?
            }
            PackageBodyElement::ConstraintDef(node) => {
                self.lower_constraint_def(document, owner, node)?
            }
            PackageBodyElement::ConstraintUsage(node) => {
                self.lower_constraint_usage(document, owner, node)?
            }
            PackageBodyElement::CalcDef(node) => self.lower_calc_def(document, owner, node)?,
            PackageBodyElement::CalcUsage(node) => self.lower_calc_usage(document, owner, node)?,
            PackageBodyElement::ViewDef(node) => self.lower_view_def(document, owner, node)?,
            PackageBodyElement::ViewpointDef(node) => {
                self.lower_viewpoint_def(document, owner, node)?
            }
            PackageBodyElement::RenderingDef(node) => {
                self.lower_rendering_def(document, owner, node)?
            }
            PackageBodyElement::ViewUsage(node) => self.lower_view_usage(document, owner, node)?,
            PackageBodyElement::ViewpointUsage(node) => {
                self.lower_viewpoint_usage(document, owner, node)?
            }
            PackageBodyElement::RenderingUsage(node) => {
                self.lower_rendering_usage(document, owner, node)?
            }
            PackageBodyElement::Expose(node) => match owner {
                Some(owner) => self.lower_expose(document, owner, node)?,
                None => {
                    self.push_unsupported(document, UnsupportedFamily::PackageMember, node.span)
                }
            },
            PackageBodyElement::ConnectionDef(node) => {
                self.lower_connection_def(document, owner, node)?
            }
            PackageBodyElement::OccurrenceDef(node) => {
                self.lower_occurrence_def(document, owner, node)?
            }
            PackageBodyElement::OccurrenceUsage(node) => {
                self.lower_occurrence_usage(document, owner, node)?
            }
            PackageBodyElement::Dependency(node) => {
                self.lower_dependency(document, owner, node)?;
            }
            PackageBodyElement::AllocationDef(node) => {
                self.lower_allocation_def(document, owner, node)?
            }
            PackageBodyElement::AllocationUsage(node) => {
                self.lower_allocation_usage(document, owner, node)?
            }
            PackageBodyElement::FlowDef(node) => self.lower_flow_def(document, owner, node)?,
            PackageBodyElement::FlowUsage(node) => match owner {
                Some(owner) => self.lower_flow_usage(document, owner, node)?,
                None => {
                    self.push_unsupported(document, UnsupportedFamily::PackageMember, node.span)
                }
            },
            PackageBodyElement::ConcernUsage(node) => {
                self.lower_concern_usage(document, owner, node)?
            }
            PackageBodyElement::CaseDef(node) => self.lower_case_def(document, owner, node)?,
            PackageBodyElement::CaseUsage(node) => self.lower_case_usage(document, owner, node)?,
            PackageBodyElement::AnalysisCaseDef(node) => {
                self.lower_analysis_case_def(document, owner, node)?
            }
            PackageBodyElement::AnalysisCaseUsage(node) => {
                self.lower_analysis_case_usage(document, owner, node)?
            }
            PackageBodyElement::VerificationCaseDef(node) => {
                self.lower_verification_case_def(document, owner, node)?
            }
            PackageBodyElement::VerificationCaseUsage(node) => {
                self.lower_verification_case_usage(document, owner, node)?
            }
            PackageBodyElement::UseCaseUsage(node) => {
                self.lower_use_case_usage(document, owner, node)?
            }
            PackageBodyElement::KermlClassifier(node) => {
                self.lower_kerml_classifier_decl(document, owner, node)?
            }
            PackageBodyElement::KermlInvariant(node) => {
                self.lower_kerml_invariant_member(document, owner, node)?
            }
            PackageBodyElement::KermlConnector(node) => match owner {
                Some(owner) => self.lower_kerml_connector_member(
                    document,
                    owner,
                    UnsupportedFamily::PackageMember,
                    node,
                )?,
                // A connector at the root of a document has no type to be featured by, so there
                // is no owner to source its ends at; the `connect` statement arm above defers the
                // same shape for the same reason.
                None => {
                    self.push_unsupported(document, UnsupportedFamily::PackageMember, node.span)
                }
            },
            PackageBodyElement::KermlSuccession(node) => match owner {
                Some(owner) => self.lower_kerml_succession_member(document, owner, node)?,
                // As for a root connector: no type to source its ends at.
                None => {
                    self.push_unsupported(document, UnsupportedFamily::PackageMember, node.span)
                }
            },
            PackageBodyElement::KermlRelationship(node) => match owner {
                Some(owner) => self.lower_kerml_relationship_decl(document, owner, node)?,
                None => {
                    self.push_unsupported(document, UnsupportedFamily::PackageMember, node.span)
                }
            },
            PackageBodyElement::KermlFeature(node) => self.lower_kerml_feature_member(
                document,
                owner,
                UnsupportedFamily::PackageMember,
                node,
            )?,
            PackageBodyElement::ItemUsage(node) => self.lower_item_usage(document, owner, node)?,
            PackageBodyElement::MetadataUsage(node) => {
                self.lower_metadata_usage(document, owner, node)?
            }
            PackageBodyElement::PortUsage(node) => self.lower_port_usage(document, owner, node)?,
            PackageBodyElement::ConnectionUsage(node) => {
                self.lower_connection_usage(document, owner, node)?
            }
            PackageBodyElement::InterfaceUsage(node) => {
                self.lower_interface_usage(document, owner, node)?
            }
            PackageBodyElement::Ref(node) => self.lower_ref_decl(document, owner, node)?,
            PackageBodyElement::MetadataKeywordUsage(node) => {
                self.push_unsupported(document, UnsupportedFamily::PackageMember, node.span)
            }
            PackageBodyElement::Connect(node) => {
                if let Some(owner) = owner {
                    self.lower_bare_connect(
                        document,
                        owner,
                        UnsupportedFamily::PackageMember,
                        node,
                    )?;
                } else {
                    self.push_unsupported(document, UnsupportedFamily::PackageMember, node.span);
                }
            }
            PackageBodyElement::DefaultReferenceUsage(node) => self.lower_default_reference_usage(
                document,
                owner,
                UnsupportedFamily::PackageMember,
                node,
            )?,
            PackageBodyElement::AssertConstraint(node) => match owner {
                Some(declaration) => {
                    self.lower_assert_constraint_member(document, declaration, node)?
                }
                None => {
                    self.push_unsupported(document, UnsupportedFamily::PackageMember, node.span)
                }
            },
            PackageBodyElement::KermlBareDeclaration(node) => {
                self.push_unsupported(document, UnsupportedFamily::PackageMember, node.span)
            }
            PackageBodyElement::PerformUsage(node) => self.lower_perform(document, owner, node)?,
            PackageBodyElement::BindingConnectorUsage(node) => match owner {
                Some(owner) => self.lower_binding_connector_usage(
                    document,
                    owner,
                    UnsupportedFamily::PackageMember,
                    node,
                )?,
                None => {
                    self.push_unsupported(document, UnsupportedFamily::PackageMember, node.span)
                }
            },
            PackageBodyElement::Succession(node) => match owner {
                Some(owner) => {
                    self.lower_first_stmt(document, owner, UnsupportedFamily::PackageMember, node)?
                }
                None => {
                    self.push_unsupported(document, UnsupportedFamily::PackageMember, node.span)
                }
            },
            PackageBodyElement::ExhibitState(node) => {
                self.lower_exhibit_state(document, owner, UnsupportedFamily::PackageMember, node)?
            }
            PackageBodyElement::IncludeUseCase(node) => {
                self.push_unsupported(document, UnsupportedFamily::PackageMember, node.span)
            }
            PackageBodyElement::ExtendedDefinition(node) => {
                self.lower_extended_definition(document, owner, node)?
            }
        }
        Ok(())
    }

    pub(crate) fn lower_import(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        node: &Node<Import>,
    ) -> Result<(), ConstructionError> {
        let declaration = self.push_typed_declaration(
            document,
            owner,
            DeclarationKind::Import,
            None,
            node.span,
            // An import declares no name, modifier, multiplicity, or direction of its own; its
            // recursive/wildcard/filter facts belong to the authored import reference below.
            DeclarationFacts::none(),
        )?;
        let (visibility, span) = match node.value.visibility {
            ImportVisibility::Authored { visibility, span } => (Self::visibility(visibility), span),
            // The grammar requires the prefix. Keeping the import lets its names resolve;
            // the parser already reports the missing keyword.
            ImportVisibility::Missing {
                import_keyword_span,
            } => (Visibility::Default, import_keyword_span),
        };
        self.push_membership(declaration, MembershipKind::Import, visibility, span)?;
        let import_all = node.value.target.all_span.is_some();
        let (kind, flags) = match &node.value.target.shape {
            ImportShape::Membership { recursive_suffix } => (
                ReferenceKind::MembershipImport,
                RelationshipFlags {
                    recursive: recursive_suffix.is_some(),
                    import_all,
                    ..RelationshipFlags::default()
                },
            ),
            ImportShape::Namespace {
                recursive_suffix, ..
            } => (
                ReferenceKind::NamespaceImport,
                RelationshipFlags {
                    recursive: recursive_suffix.is_some(),
                    import_all,
                    wildcard: true,
                    ..RelationshipFlags::default()
                },
            ),
            ImportShape::Filter {
                recursive_suffix, ..
            } => (
                ReferenceKind::FilterImport,
                RelationshipFlags {
                    recursive: recursive_suffix.is_some(),
                    import_all,
                    ..RelationshipFlags::default()
                },
            ),
        };
        let import = Some(AuthoredImportFacts {
            shape: match &node.value.target.shape {
                ImportShape::Membership { .. } => AuthoredImportShape::Membership,
                ImportShape::Namespace { .. } => AuthoredImportShape::Namespace,
                ImportShape::Filter { .. } => AuthoredImportShape::Filter,
            },
            recursive: flags.recursive,
        });
        self.push_reference(PendingReference {
            source: declaration,
            kind,
            document,
            local: node.value.target.reference,
            flags,
            span: node.value.target.span,
            import,
        })?;
        if let sysml_v2_parser::ast::Body::Brace { elements, .. } = &node.value.body {
            self.lower_relationship_body_elements(document, Some(declaration), elements)?;
        }
        Ok(())
    }

    /// Lowers a view body's `expose <target>;` member.
    ///
    /// Mirrors [`Self::lower_import`]'s shape -- the production carries the same `ImportTarget` --
    /// while retaining the shape on the authored reference. An expose selects what a view shows
    /// rather than bringing names into a scope, so it has no import-conformance facts, but its
    /// membership / namespace / filtered shape is required by `ViewUsage::exposedElement`.
    pub(crate) fn lower_expose(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        node: &Node<ExposeMember>,
    ) -> Result<(), ConstructionError> {
        let declaration = self.push_typed_declaration(
            document,
            Some(owner),
            DeclarationKind::Expose,
            None,
            node.span,
            DeclarationFacts::none(),
        )?;
        self.push_membership(
            declaration,
            MembershipKind::Feature,
            Visibility::Default,
            node.span,
        )?;
        let flags = match &node.value.target.shape {
            ImportShape::Membership { recursive_suffix } => RelationshipFlags {
                recursive: recursive_suffix.is_some(),
                ..RelationshipFlags::default()
            },
            ImportShape::Namespace {
                recursive_suffix, ..
            } => RelationshipFlags {
                recursive: recursive_suffix.is_some(),
                wildcard: true,
                ..RelationshipFlags::default()
            },
            ImportShape::Filter {
                recursive_suffix, ..
            } => RelationshipFlags {
                recursive: recursive_suffix.is_some(),
                filtered: true,
                ..RelationshipFlags::default()
            },
        };
        self.push_reference(PendingReference {
            source: declaration,
            kind: ReferenceKind::ViewExpose,
            document,
            local: node.value.target.reference,
            flags,
            span: node.value.target.span,
            import: None,
        })?;
        if let sysml_v2_parser::ast::Body::Brace { elements, .. } = &node.value.body {
            self.lower_relationship_body_elements(document, Some(declaration), elements)?;
        }
        Ok(())
    }

    /// Dispatches a shared KerML `RelationshipBody`-shaped element list (BNF `RelationshipBody :
    /// Relationship = ';' | '{' (ownedRelationship += OwnedAnnotation)* '}'`, `ast::
    /// RelationshipBodyElement`), used verbatim by `Import`/`Dependency`/plain `connect`
    /// statements/`alias ... for ...` bodies: recovery nodes, the whole annotating production
    /// bound to `annotated` (`lower_annotating_member`), and an owned KerML `feature` member
    /// (`dependency z to x, y { feature e; }`, the BNF's `ownedRelatedElement`), which is lowered
    /// by the same `lower_kerml_feature_member` owner every other KerML feature member uses.
    ///
    /// `annotated` is `None` only where the construct owning the body mints no declaration of its
    /// own -- a `connect a to b { ... }` statement lowers its ends directly against the enclosing
    /// declaration -- so there is no element the annotation belongs to and attributing it to the
    /// enclosing type would misreport it.
    pub(crate) fn lower_relationship_body_elements(
        &mut self,
        document: DocumentIdx,
        annotated: Option<DeclarationId>,
        elements: &[Node<RelationshipBodyElement>],
    ) -> Result<(), ConstructionError> {
        for element in elements {
            match &element.value {
                RelationshipBodyElement::Error(error) => {
                    self.push_recovery(document, error.span);
                }
                RelationshipBodyElement::Annotating(member) => {
                    let first = self.declarations.len();
                    self.lower_annotating_member(
                        document,
                        annotated,
                        UnsupportedFamily::RelationshipBodyMember,
                        member,
                    )?;
                    // A relationship body owns its annotating elements through Annotations
                    // (KerML `OwnedAnnotation`), which annotate the relationship itself.
                    for index in first..self.declarations.len() {
                        if self.declarations[index].owner == annotated
                            && matches!(
                                self.declarations[index].kind,
                                DeclarationKind::Comment
                                    | DeclarationKind::Documentation
                                    | DeclarationKind::TextualRepresentation
                            )
                        {
                            self.declaration_facts[index].is_owned_annotation = true;
                        }
                    }
                }
                RelationshipBodyElement::KermlFeature(node) => self.lower_kerml_feature_member(
                    document,
                    annotated,
                    UnsupportedFamily::RelationshipBodyMember,
                    node,
                )?,
            }
        }
        Ok(())
    }

    pub(crate) fn lower_subsetting_relationship(
        &mut self,
        document: DocumentIdx,
        source: DeclarationId,
        relationship: &Node<SubsettingRelationship>,
    ) -> Result<(), ConstructionError> {
        let kind = match relationship.value.kind {
            SubsettingKind::Subsets => ReferenceKind::Subsetting,
            SubsettingKind::References => ReferenceKind::References,
            SubsettingKind::Redefines => ReferenceKind::Redefinition,
            SubsettingKind::Crosses => ReferenceKind::Crosses,
            SubsettingKind::Intersects => ReferenceKind::Intersects,
        };
        for target in relationship.value.target.iter().copied() {
            let span = self.documents[document.index()]
                .parsed
                .qualified_reference(target)
                .ok_or(ConstructionError::InvalidParserReference)?
                .metadata
                .span;
            self.push_reference(PendingReference {
                source,
                kind,
                document,
                local: target,
                flags: RelationshipFlags {
                    implied: relationship.value.is_implied,
                    ..RelationshipFlags::default()
                },
                span,
                import: None,
            })?;
        }
        Ok(())
    }

    /// Lowers authored reference-subsetting (`::>`/`references`) or cross-subsetting
    /// (`=>`/`crosses`) clauses. Each clause names one target; a feature can carry several
    /// clauses, which stay separate relationships so validation can apply the KerML
    /// at-most-one rule.
    pub(crate) fn lower_single_target_subsettings(
        &mut self,
        document: DocumentIdx,
        source: DeclarationId,
        kind: ReferenceKind,
        relationships: &[Node<SingleTargetSubsetting>],
    ) -> Result<(), ConstructionError> {
        for relationship in relationships {
            let target = relationship.value.target;
            let span = self.documents[document.index()]
                .parsed
                .qualified_reference(target)
                .ok_or(ConstructionError::InvalidParserReference)?
                .metadata
                .span;
            self.push_reference(PendingReference {
                source,
                kind,
                document,
                local: target,
                flags: RelationshipFlags::default(),
                span,
                import: None,
            })?;
        }
        Ok(())
    }

    /// Lowers the specialization clauses of a shared `UsageDeclaration` (SysML BNF 300:
    /// `Identification? FeatureSpecializationPart?`): its `:` typing and every `:>`/`:>>`/`::>`/
    /// `crosses`/`intersects` relationship, each through the same helper the keyworded usage
    /// families use. The identification and multiplicity are declaration facts the caller records
    /// when it mints the declaration, so they are not read here.
    pub(crate) fn lower_usage_declaration_clauses(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        usage: &sysml_v2_parser::ast::UsageDeclaration,
        variation: bool,
        direction: Option<ParameterDirection>,
    ) -> Result<(), ConstructionError> {
        if let Some(relationship) = &usage.typing {
            self.lower_typing_relationship_impl(
                document,
                declaration,
                relationship,
                variation,
                direction,
            )?;
        }
        if let Some((relationship, _)) = &usage.subsets {
            self.lower_subsetting_relationship(document, declaration, relationship)?;
        }
        for relationship in [usage.redefines.as_ref(), usage.intersects.as_ref()]
            .into_iter()
            .flatten()
        {
            self.lower_subsetting_relationship(document, declaration, relationship)?;
        }
        self.lower_single_target_subsettings(
            document,
            declaration,
            ReferenceKind::References,
            &usage.references,
        )?;
        self.lower_single_target_subsettings(
            document,
            declaration,
            ReferenceKind::Crosses,
            &usage.crosses,
        )?;
        Ok(())
    }

    /// Lowers a `UsageExtensionKeyword*` run (`#Tag`, SysML BNF 296: `PrefixMetadataMember`,
    /// a `MetadataUsage` typed by the annotation) as one `MetadataAnnotation` reference per
    /// keyword, sourced at the prefixed declaration -- the same reference `@Tag`
    /// (`lower_metadata_annotation`) publishes, because both productions annotate their owner
    /// with a metadata feature typed by the named metadata definition.
    pub(crate) fn lower_usage_extension_keywords(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        keywords: &[Node<sysml_v2_parser::ast::UsageExtensionKeyword>],
    ) -> Result<(), ConstructionError> {
        for keyword in keywords {
            let kind = self.metadata_feature_kind(document)?;
            let annotation = self.push_typed_declaration(
                document,
                Some(declaration),
                kind,
                None,
                keyword.span,
                DeclarationFacts::none(),
            )?;
            // `PrefixMetadataMember` is an OwningMembership, not a FeatureMembership.
            self.push_membership(
                annotation,
                MembershipKind::Owning,
                Visibility::Default,
                keyword.span,
            )?;
            self.metadata_annotations.push(MetadataAnnotationRecord {
                annotation,
                annotated_element: declaration,
                form: MetadataAnnotationForm::PrefixKeyword,
            });
            let span = self.documents[document.index()]
                .parsed
                .qualified_reference(keyword.value.annotation)
                .ok_or(ConstructionError::InvalidParserReference)?
                .metadata
                .span;
            self.push_reference(PendingReference {
                source: annotation,
                kind: ReferenceKind::MetadataAnnotation,
                document,
                local: keyword.value.annotation,
                flags: RelationshipFlags::default(),
                span,
                import: None,
            })?;
        }
        Ok(())
    }

    /// Buffers a body-less `#tag` prefix metadata keyword seen in a definition body. It binds to
    /// the declaration of the member that immediately follows it (see
    /// [`Self::bind_pending_prefix_metadata`]); the parser gives no parent link, so the binding is
    /// the walker's responsibility, exactly as it is for sibling `doc`/`comment` annotations.
    pub(crate) fn buffer_prefix_metadata_keyword(
        &mut self,
        owner: Option<DeclarationId>,
        family: UnsupportedFamily,
        node: &Node<sysml_v2_parser::ast::MetadataKeywordUsage>,
    ) {
        self.pending_prefix_metadata.push(PendingPrefixMetadata {
            reference: node.value.reference,
            span: node.span,
            owner,
            family,
        });
    }

    /// Lowers one member of `owner`'s body through `lower` and binds the body-less `#tag` prefixes
    /// buffered for `owner` to the declaration that member mints: the first new declaration owned
    /// by `owner` whose span lies within `member_span`. A member that mints no such declaration
    /// (an import, a recovery node) leaves its prefixes as explicit unsupported members.
    ///
    /// The prefixes are taken before `lower` runs, so a nested body cannot bind them, and any
    /// prefix a nested body left unbound is reported once `lower` returns, because that body has
    /// ended. Walkers that use this need no end-of-body flush: a trailing prefix is reported when
    /// the enclosing body's next member is lowered, or at the end of the document.
    pub(crate) fn lower_prefixable_member(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        member_span: Span,
        lower: impl FnOnce(&mut Self) -> Result<(), ConstructionError>,
    ) -> Result<(), ConstructionError> {
        let (prefixes, foreign): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.pending_prefix_metadata)
                .into_iter()
                .partition(|entry| entry.owner == owner);
        self.report_unbound_prefix_metadata(document, foreign);
        let first_new = self.declarations.len();
        lower(self)?;
        let nested = std::mem::take(&mut self.pending_prefix_metadata);
        self.report_unbound_prefix_metadata(document, nested);
        if prefixes.is_empty() {
            return Ok(());
        }
        let member = self.declarations[first_new..]
            .iter()
            .position(|declaration| {
                declaration.document == document
                    && declaration.owner == owner
                    && declaration.kind != DeclarationKind::Import
                    && declaration.span.offset >= member_span.offset
                    && declaration.span.offset + declaration.span.len
                        <= member_span.offset + member_span.len
            })
            .map(|offset| DeclarationId::from_index(first_new + offset))
            .transpose()
            .map_err(|_| ConstructionError::Capacity)?;
        match member {
            Some(member) => {
                self.pending_prefix_metadata = prefixes;
                self.bind_pending_prefix_metadata(document, member)
            }
            None => {
                self.report_unbound_prefix_metadata(document, prefixes);
                Ok(())
            }
        }
    }

    /// Reports each prefix in `entries` as an explicit unsupported member of the body it was
    /// authored in.
    fn report_unbound_prefix_metadata(
        &mut self,
        document: DocumentIdx,
        entries: Vec<PendingPrefixMetadata>,
    ) {
        for entry in entries {
            self.push_unsupported(document, entry.family, entry.span);
        }
    }

    /// Binds every buffered body-less `#tag` prefix metadata keyword to `declaration` -- the member
    /// they prefix -- as one `MetadataAnnotation` per keyword, the same reference `#Tag` on a usage
    /// prefix (`lower_usage_extension_keywords`) and `@Tag` (`lower_metadata_annotation`) publish.
    pub(crate) fn bind_pending_prefix_metadata(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
    ) -> Result<(), ConstructionError> {
        let entries = std::mem::take(&mut self.pending_prefix_metadata)
            .into_iter()
            .map(|entry| (entry.reference, entry.span))
            .collect();
        self.bind_prefix_metadata(document, declaration, entries)
    }

    /// Binds each `#tag` prefix keyword, given as its metadata reference and keyword span, to
    /// `declaration` as one `MetadataAnnotation`.
    fn bind_prefix_metadata(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        entries: Vec<(QualifiedReferenceId, Span)>,
    ) -> Result<(), ConstructionError> {
        for (reference, keyword_span) in entries {
            let kind = self.metadata_feature_kind(document)?;
            let annotation = self.push_typed_declaration(
                document,
                Some(declaration),
                kind,
                None,
                keyword_span,
                DeclarationFacts::none(),
            )?;
            // `PrefixMetadataMember` is an OwningMembership, as `AnnotatingMember` is: the
            // annotation is not an `ownedFeature` of the member it prefixes.
            self.push_membership(
                annotation,
                MembershipKind::Owning,
                Visibility::Default,
                keyword_span,
            )?;
            self.metadata_annotations.push(MetadataAnnotationRecord {
                annotation,
                annotated_element: declaration,
                form: MetadataAnnotationForm::PrefixKeyword,
            });
            let span = self.documents[document.index()]
                .parsed
                .qualified_reference(reference)
                .ok_or(ConstructionError::InvalidParserReference)?
                .metadata
                .span;
            self.push_reference(PendingReference {
                source: annotation,
                kind: ReferenceKind::MetadataAnnotation,
                document,
                local: reference,
                flags: RelationshipFlags::default(),
                span,
                import: None,
            })?;
        }
        Ok(())
    }

    /// Reports every buffered `#tag` prefix metadata keyword that never bound to a following member
    /// as an explicit unsupported member of `family`. Called before any non-prefixable member and
    /// at the end of a body so a dangling prefix stays visible rather than leaking onto a later
    /// declaration.
    pub(crate) fn flush_pending_prefix_metadata(&mut self, document: DocumentIdx) {
        let entries = std::mem::take(&mut self.pending_prefix_metadata);
        self.report_unbound_prefix_metadata(document, entries);
    }

    /// Lowers a package-level `alias X for Y;` member into a declaration plus an authored
    /// `AliasBinding` reference for `Y`, following the Subclassification/typing lowering pattern
    /// above: `target` is already a structured `QualifiedReferenceId` (not a flattened string), so
    /// it resolves through the same lexical lookup fixed point as every other authored reference.
    pub(crate) fn lower_alias_def(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        node: &Node<AliasDef>,
    ) -> Result<(), ConstructionError> {
        let name = self.intern_declaration_name(document, node.value.identification.name)?;
        let short_name = self.intern_short_name(document, node.identification.short_name)?;
        let declaration = self.push_typed_declaration(
            document,
            owner,
            DeclarationKind::Alias,
            name,
            node.span,
            DeclarationFacts {
                short_name,
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(
            declaration,
            MembershipKind::Alias,
            self.member_visibility(&node.value.membership, ParserMembershipKind::Alias)?,
            node.value.membership.span,
        )?;
        let target = node.value.target;
        let span = self.documents[document.index()]
            .parsed
            .qualified_reference(target)
            .ok_or(ConstructionError::InvalidParserReference)?
            .metadata
            .span;
        self.push_reference(PendingReference {
            source: declaration,
            kind: ReferenceKind::AliasBinding,
            document,
            local: target,
            flags: RelationshipFlags::default(),
            span,
            import: None,
        })?;
        if let AliasBody::Brace { elements, .. } = &node.value.body {
            self.lower_relationship_body_elements(document, Some(declaration), elements)?;
        }
        Ok(())
    }

    /// Lowers an `individual def` (BNF IndividualDef), mirroring `lower_item_def`: ownership,
    /// membership, an optional `:>` specialization relationship, and owned members via the
    /// shared `lower_attribute_body` walker (`IndividualDef.body: AttributeBody` is the same
    /// shape `ItemDef`/`ClassDef` use).
    pub(crate) fn lower_individual_def(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        node: &Node<sysml_v2_parser::ast::IndividualDef>,
    ) -> Result<(), ConstructionError> {
        let name = self.intern_declaration_name(document, node.value.identification.name)?;
        let short_name = self.intern_short_name(document, node.identification.short_name)?;
        let (is_abstract, variation) =
            definition_prefix_node_modifiers(node.value.definition_prefix.as_ref());
        let declaration = self.push_typed_declaration(
            document,
            owner,
            DeclarationKind::OccurrenceDefinition,
            name,
            node.span,
            DeclarationFacts {
                short_name,
                modifiers: DeclarationModifiers {
                    // SysML 8.2.2.9.1 maps IndividualDefinition to OccurrenceDefinition.
                    individual: true,
                    is_abstract,
                    variation,
                    ..DeclarationModifiers::default()
                },
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(
            declaration,
            MembershipKind::Owning,
            self.member_visibility(
                &node.value.membership,
                ParserMembershipKind::OwningMembership,
            )?,
            node.value.membership.span,
        )?;
        if let Some(relationship) = &node.value.specializes {
            self.lower_typing_relationship(document, declaration, relationship)?;
        }
        self.lower_attribute_body(document, declaration, &node.value.body)
    }

    /// Lowers a `#<keyword>+ def <Name> ...` short-form definition (BNF ExtendedDefinition),
    /// mirroring `lower_package`: ownership, membership, an optional `:>` specialization
    /// relationship, and owned members through the same `lower_package_body` walker `body:
    /// PackageBody` shares with an ordinary `package { ... }`. Its membership retains authored
    /// visibility. Prefix keywords annotate this declaration just as they do a
    /// language-keyword-led definition (SysML 7.27.4).
    pub(crate) fn lower_extended_definition(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        node: &Node<ExtendedDefinition>,
    ) -> Result<(), ConstructionError> {
        let name = self.intern_declaration_name(document, node.value.identification.name)?;
        let short_name = self.intern_short_name(document, node.identification.short_name)?;
        let (is_abstract, variation) =
            definition_prefix_node_modifiers(node.value.definition_prefix.as_ref());
        let declaration = self.push_typed_declaration(
            document,
            owner,
            DeclarationKind::ExtendedDefinition,
            name,
            node.span,
            DeclarationFacts {
                short_name,
                modifiers: DeclarationModifiers {
                    is_abstract,
                    variation,
                    ..DeclarationModifiers::default()
                },
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(
            declaration,
            MembershipKind::Owning,
            self.member_visibility(
                &node.value.membership,
                ParserMembershipKind::OwningMembership,
            )?,
            node.value.membership.span,
        )?;
        // The keywords belong to this declaration's own header, so they bind directly rather than
        // through the body-level prefix buffer a preceding sibling tag may still occupy.
        let keywords = node
            .value
            .prefix_keywords
            .iter()
            .map(|keyword| (keyword.value.reference, keyword.span))
            .collect::<Vec<_>>();
        self.bind_prefix_metadata(document, declaration, keywords)?;
        if let Some(relationship) = &node.value.specializes {
            self.lower_typing_relationship(document, declaration, relationship)?;
        }
        self.lower_package_body(document, Some(declaration), &node.value.body)
    }

    /// Lowers a `dependency` relationship declaration (BNF Dependency), mirroring `lower_satisfy`:
    /// an anonymous (or optionally named, via `Identification`) `DeclarationKind::Dependency`
    /// feature owned by the enclosing scope, with each `client`/`supplier` operand resolved as
    /// its own authored `ReferenceKind::DependencyClient`/`DependencySupplier` reference. Unlike
    /// `AliasDef`/`Import`, `Dependency` has no `membership: Membership` field of its own, so
    /// membership is always synthesized as `MembershipKind::Feature`/`Visibility::Default` at the
    /// declaration's own span (matching `lower_satisfy`'s anonymous-relationship shape).
    /// Its `RelationshipBody` members (doc/comment/metadata only) are walked through the same
    /// `lower_relationship_body_elements` helper `AliasDef`/`Import` use.
    ///
    /// Returns the minted `DeclarationKind::Dependency` identity so a definition-body walker can
    /// bind a preceding body-less `#tag` prefix (`#refinement dependency X to Y;`) to it via
    /// [`Self::bind_pending_prefix_metadata`].
    pub(crate) fn lower_dependency(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        node: &Node<Dependency>,
    ) -> Result<DeclarationId, ConstructionError> {
        let name = self.intern_declaration_name(
            document,
            node.value
                .identification
                .as_ref()
                .and_then(|identification| identification.name),
        )?;
        let short_name = self.intern_short_name(
            document,
            node.value
                .identification
                .as_ref()
                .and_then(|identification| identification.short_name),
        )?;
        let declaration = self.push_typed_declaration(
            document,
            owner,
            DeclarationKind::Dependency,
            name,
            node.span,
            DeclarationFacts {
                short_name,
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(
            declaration,
            MembershipKind::Feature,
            Visibility::Default,
            node.span,
        )?;
        for target in node.value.clients.iter().copied() {
            let span = self.documents[document.index()]
                .parsed
                .qualified_reference(target)
                .ok_or(ConstructionError::InvalidParserReference)?
                .metadata
                .span;
            self.push_reference(PendingReference {
                source: declaration,
                kind: ReferenceKind::DependencyClient,
                document,
                local: target,
                flags: RelationshipFlags::default(),
                span,
                import: None,
            })?;
        }
        for target in node.value.suppliers.iter().copied() {
            let span = self.documents[document.index()]
                .parsed
                .qualified_reference(target)
                .ok_or(ConstructionError::InvalidParserReference)?
                .metadata
                .span;
            self.push_reference(PendingReference {
                source: declaration,
                kind: ReferenceKind::DependencySupplier,
                document,
                local: target,
                flags: RelationshipFlags::default(),
                span,
                import: None,
            })?;
        }
        self.lower_relationship_body_elements(
            document,
            Some(declaration),
            node.value.body.braced_elements().unwrap_or_default(),
        )?;
        Ok(declaration)
    }

    pub(crate) fn lower_typing_relationship(
        &mut self,
        document: DocumentIdx,
        source: DeclarationId,
        relationship: &Node<sysml_v2_parser::ast::TypingRelationship>,
    ) -> Result<(), ConstructionError> {
        self.lower_typing_relationship_impl(document, source, relationship, false, None)
    }

    /// Shared implementation behind `lower_typing_relationship`, with two extra flags.
    ///
    /// `variation` is set only by the occurrence-prefixed part, item and view usages (when the
    /// prefix's variance slot is `DefinitionPrefix::Variation`), mirroring the `conjugated` flag convention on a port's
    /// typing target. `direction` is set only by `lower_kerml_feature_member`, whose node absorbed
    /// the directed kinded parameter (`in expr p : Boolean`) upstream: that declaration's typing
    /// reference has always carried its direction, so it keeps doing so now that the declaration
    /// reaches this shared path instead of pushing its own reference. Every other caller goes
    /// through the `lower_typing_relationship` wrapper above.
    pub(crate) fn lower_typing_relationship_impl(
        &mut self,
        document: DocumentIdx,
        source: DeclarationId,
        relationship: &Node<sysml_v2_parser::ast::TypingRelationship>,
        variation: bool,
        direction: Option<ParameterDirection>,
    ) -> Result<(), ConstructionError> {
        let kind = match relationship.value.kind {
            sysml_v2_parser::ast::TypingKind::Typing => ReferenceKind::FeatureTyping,
            sysml_v2_parser::ast::TypingKind::Subclassification => ReferenceKind::Subclassification,
        };
        for target in relationship.value.target.iter().copied() {
            let span = self.documents[document.index()]
                .parsed
                .qualified_reference(target)
                .ok_or(ConstructionError::InvalidParserReference)?
                .metadata
                .span;
            self.push_reference(PendingReference {
                source,
                kind,
                document,
                local: target,
                flags: RelationshipFlags {
                    conjugated: relationship.value.is_conjugated,
                    implied: relationship.value.is_implied,
                    variation,
                    direction,
                    ..RelationshipFlags::default()
                },
                span,
                import: None,
            })?;
        }
        Ok(())
    }

    /// Lowers a `variant <name>;` member (BNF `VariantUsageElement`'s untyped reference form,
    /// `ast::VariantUsage`) found inside a `variation part`/`variation part def` body, mirroring
    /// `lower_purpose_member`: the referenced sibling usage is a bare `QualifiedReferenceId` (not
    /// wrapped in an `Expression`). Per the Pilot grammar, that form introduces an anonymous
    /// `ReferenceUsage` under the `VariantMembership`; its authored `Subsetting` resolves the
    /// reference usage's target through the ordinary lexical fixed point. The typed inline
    /// form (`variant part name : Type { ... }`) introduces its concrete usage directly.
    ///
    /// Every `VariantTypedUsage` kind wraps the exact same node its ordinary spelling uses, so
    /// each delegates to the lowering that already exists for it -- there is no new lowering
    /// logic, just reuse. The `body.is_none()` guard is kept on all six: `VariantUsage.body` is a
    /// second, *outer* body that the inner node's own lowering never sees, so lowering the inner
    /// declaration while silently dropping that body would publish a partial model that looks
    /// complete. The untyped form with a body, and the case where neither `reference` nor `typed`
    /// is present, stay explicit unsupported-member diagnostics.
    ///
    /// Before delegation, the enclosing production installs a one-shot `VariantMembership` role.
    /// The ordinary usage lowering consumes it when it constructs the member's canonical
    /// Membership record, so reusing element lowering does not erase the relationship metaclass.
    pub(crate) fn lower_variant_usage(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        family: UnsupportedFamily,
        node: &Node<VariantUsage>,
    ) -> Result<(), ConstructionError> {
        let visibility = self.member_visibility(
            &node.value.membership,
            ParserMembershipKind::VariantMembership,
        )?;
        if self
            .next_membership_override
            .replace((
                MembershipKind::Owning,
                visibility,
                MembershipRole::Variant,
                node.value.membership.span,
            ))
            .is_some()
        {
            return Err(ConstructionError::InvalidMembership);
        }
        // `VariantUsageForm` makes the two authored shapes exclusive: an inline typed usage, or
        // a reference to an existing element with an optional body. A body on the reference form
        // belongs to the anonymous ReferenceUsage introduced by that form.
        match &node.value.form {
            VariantUsageForm::Typed(typed) => {
                let direct_owner = Some(owner);
                match typed {
                    VariantTypedUsage::CaseUsage(node) => {
                        self.lower_case_usage(document, direct_owner, node)
                    }
                    VariantTypedUsage::AnalysisCaseUsage(node) => {
                        self.lower_analysis_case_usage(document, direct_owner, node)
                    }
                    VariantTypedUsage::VerificationCaseUsage(node) => {
                        self.lower_verification_case_usage(document, direct_owner, node)
                    }
                    VariantTypedUsage::UseCaseUsage(node) => {
                        self.lower_use_case_usage(document, direct_owner, node)
                    }
                    VariantTypedUsage::State(node) => {
                        self.lower_state_usage(document, direct_owner, node)
                    }
                    VariantTypedUsage::Calculation(node) => {
                        self.lower_calc_usage(document, direct_owner, node)
                    }
                    VariantTypedUsage::Constraint(node) => {
                        self.lower_constraint_usage(document, direct_owner, node)
                    }
                    VariantTypedUsage::Perform(perform) => {
                        self.lower_perform(document, direct_owner, perform.as_ref())
                    }
                    VariantTypedUsage::Part(part) => {
                        self.lower_part_usage(document, direct_owner, part.as_ref())
                    }
                    VariantTypedUsage::Attribute(attribute) => {
                        self.lower_attribute_usage(document, direct_owner, attribute.as_ref())
                    }
                    VariantTypedUsage::Item(item) => {
                        self.lower_item_usage(document, direct_owner, item.as_ref())
                    }
                    VariantTypedUsage::Port(port) => {
                        self.lower_port_usage(document, direct_owner, port.as_ref())
                    }
                    VariantTypedUsage::Action(action) => {
                        self.lower_action_usage(document, direct_owner, action.as_ref())
                    }
                    VariantTypedUsage::Requirement(requirement) => {
                        self.lower_requirement_usage(document, direct_owner, requirement.as_ref())
                    }
                }?;
                if self.next_membership_override.is_some() {
                    return Err(ConstructionError::InvalidMembership);
                }
                Ok(())
            }
            VariantUsageForm::Reference { reference, body } => {
                let declaration = self.push_typed_declaration(
                    document,
                    Some(owner),
                    DeclarationKind::ReferenceUsage,
                    None,
                    node.span,
                    DeclarationFacts::none(),
                )?;
                self.push_membership(
                    declaration,
                    MembershipKind::Owning,
                    visibility,
                    node.value.membership.span,
                )?;
                if let Some(body) = body {
                    for element in body.members() {
                        self.lower_part_usage_body_element(document, declaration, family, element)?;
                    }
                }
                let target = *reference;
                let span = self.documents[document.index()]
                    .parsed
                    .qualified_reference(target)
                    .ok_or(ConstructionError::InvalidParserReference)?
                    .metadata
                    .span;
                self.push_reference(PendingReference {
                    source: declaration,
                    // Pilot `VariantReference = OwnedReferenceSubsetting ...`: the anonymous
                    // ReferenceUsage subsets the referenced existing usage.
                    kind: ReferenceKind::Subsetting,
                    document,
                    local: target,
                    flags: RelationshipFlags::default(),
                    span,
                    import: None,
                })?;
                Ok(())
            }
        }
    }

    pub(crate) fn member_visibility(
        &self,
        membership: &Membership,
        expected: ParserMembershipKind,
    ) -> Result<Visibility, ConstructionError> {
        if membership.kind != expected {
            return Err(ConstructionError::InvalidMembership);
        }
        Ok(membership
            .visibility
            .map(Self::visibility)
            .unwrap_or(Visibility::Default))
    }

    pub(crate) fn visibility(value: ParserVisibility) -> Visibility {
        match value {
            ParserVisibility::Public => Visibility::Public,
            ParserVisibility::Private => Visibility::Private,
            ParserVisibility::Protected => Visibility::Protected,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sysml_v2_parser::ast::{QualifiedReferenceArena, RootNamespace, SourceStorage};

    fn empty_document() -> Arc<ParsedDocument> {
        Arc::new(ParsedDocument {
            name_language: sysml_v2_parser::ast::NameLanguage::Sysml,
            source: SourceStorage::default(),
            qualified_references: QualifiedReferenceArena::default(),
            root: RootNamespace {
                elements: Vec::new(),
            },
        })
    }

    #[test]
    fn canonicalization_assigns_dense_typed_slots_and_interns_names() {
        let mut builder = SemanticModelBuilder::default();
        let parsed = empty_document();
        let document = builder
            .admit_document(
                "model",
                SourceRole::Workspace,
                SourceLanguage::SysML,
                ContentDigest::of_bytes(&[]),
                parsed.clone(),
                Vec::new(),
            )
            .unwrap();
        let first_name = builder.intern_name("Vehicle").unwrap();
        let second_name = builder.intern_name("Vehicle").unwrap();
        assert_eq!(first_name, second_name);
        let root = builder
            .push_declaration(document, None, Some(first_name))
            .unwrap();
        let child = builder
            .push_declaration(document, Some(root), Some(second_name))
            .unwrap();

        let (model, sources) = builder.freeze();
        assert_eq!(model.document(document).unwrap().identity.as_ref(), "model");
        // The trees leave with the parse product, not with the storage: the sealed model keeps
        // only what a settled span needs.
        assert!(Arc::ptr_eq(
            &sources.into_documents()[document.index()].parsed,
            &parsed
        ));
        assert_eq!(model.declaration(root).unwrap().owner, None);
        assert_eq!(model.declaration(child).unwrap().owner, Some(root));
        assert_eq!(model.symbol(first_name), Some("Vehicle"));
        assert_eq!(model.symbols.spans.len(), 1);
    }

    /// Every annotation form, nested and across spliced documents, is found by its own
    /// declaration, and no other declaration is taken for an annotation.
    #[test]
    fn metadata_annotations_are_found_by_their_declaration() {
        let text = "package P {
            metadata def Tag { attribute note; }
            #Tag part def Prefixed { #Tag part nested { @Tag; } }
            part def Annotated { @Tag { note = 1; } @Tag; }
            metadata named : Tag about Prefixed;
            #Tag #Tag part twice;
        }";
        let parsed = Arc::new(sysml_v2_parser::parse_for_editor(text).document);
        let mut builder = SemanticModelBuilder::default();
        for identity in ["first", "second"] {
            let document = builder
                .admit_document(
                    identity,
                    SourceRole::Workspace,
                    SourceLanguage::SysML,
                    ContentDigest::of_bytes(text.as_bytes()),
                    Arc::clone(&parsed),
                    Vec::new(),
                )
                .unwrap();
            let lowered =
                document::lower_document(Arc::clone(&parsed), SourceLanguage::SysML).unwrap();
            builder.splice(document, &lowered).unwrap();
        }
        let (model, _) = builder.freeze();

        for form in [
            facts::MetadataAnnotationForm::PrefixKeyword,
            facts::MetadataAnnotationForm::AnnotatingMember,
            facts::MetadataAnnotationForm::Usage,
        ] {
            assert!(model
                .metadata_annotations
                .iter()
                .any(|record| record.form == form));
        }
        for index in 0..model.declarations.len() {
            let id = DeclarationId::from_index(index).unwrap();
            assert_eq!(
                model.metadata_annotation(id),
                model
                    .metadata_annotations
                    .iter()
                    .find(|record| record.annotation == id)
            );
        }
    }

    #[test]
    fn document_identity_index_rejects_duplicates_after_growth_without_mutation() {
        let parsed = empty_document();
        let mut builder = SemanticModelBuilder::default();
        for index in 0..256 {
            builder
                .admit_document(
                    format!("model-{index}"),
                    SourceRole::Workspace,
                    SourceLanguage::SysML,
                    ContentDigest::of_bytes(&[]),
                    parsed.clone(),
                    Vec::new(),
                )
                .unwrap();
        }
        let before = builder.documents.len();

        assert_eq!(
            builder
                .admit_document(
                    "model-0",
                    SourceRole::Workspace,
                    SourceLanguage::SysML,
                    ContentDigest::of_bytes(&[]),
                    parsed,
                    Vec::new(),
                )
                .unwrap_err(),
            ConstructionError::DuplicateDocumentIdentity
        );
        assert_eq!(builder.documents.len(), before);
    }

    #[test]
    fn anonymous_ordinals_are_owner_local_and_ignore_named_declarations() {
        let parsed = empty_document();
        let mut builder = SemanticModelBuilder::default();
        let document = builder
            .admit_document(
                "model",
                SourceRole::Workspace,
                SourceLanguage::SysML,
                ContentDigest::of_bytes(&[]),
                parsed,
                Vec::new(),
            )
            .unwrap();
        let owner_name = builder.intern_name("Owner").unwrap();
        let owner = builder
            .push_typed_declaration(
                document,
                None,
                DeclarationKind::Package,
                Some(owner_name),
                Span::dummy(),
                DeclarationFacts::none(),
            )
            .unwrap();
        let first = builder
            .push_typed_declaration(
                document,
                Some(owner),
                DeclarationKind::Import,
                None,
                Span::dummy(),
                DeclarationFacts::none(),
            )
            .unwrap();
        let named = builder.intern_name("Named").unwrap();
        builder
            .push_typed_declaration(
                document,
                Some(owner),
                DeclarationKind::PartUsage,
                Some(named),
                Span::dummy(),
                DeclarationFacts::none(),
            )
            .unwrap();
        let second = builder
            .push_typed_declaration(
                document,
                Some(owner),
                DeclarationKind::Import,
                None,
                Span::dummy(),
                DeclarationFacts::none(),
            )
            .unwrap();

        assert_eq!(
            builder.declarations[first.index()].anonymous_ordinal,
            Some(0)
        );
        assert_eq!(
            builder.declarations[second.index()].anonymous_ordinal,
            Some(1)
        );
    }

    /// Fixing or breaking one name must not renumber its anonymous siblings: `part port;` (a
    /// malformed name) between two anonymous parts leaves them 0 and 1, as `part 'port';` does.
    #[test]
    fn malformed_names_do_not_take_anonymous_ordinals() {
        let parsed = empty_document();
        let mut builder = SemanticModelBuilder::default();
        let document = builder
            .admit_document(
                "model",
                SourceRole::Workspace,
                SourceLanguage::SysML,
                ContentDigest::of_bytes(&[]),
                parsed,
                Vec::new(),
            )
            .unwrap();
        let owner_name = builder.intern_name("Owner").unwrap();
        let owner = builder
            .push_typed_declaration(
                document,
                None,
                DeclarationKind::PartDefinition,
                Some(owner_name),
                Span::dummy(),
                DeclarationFacts::none(),
            )
            .unwrap();
        let mut push = |name: facts::DeclaredName| {
            builder
                .push_typed_declaration(
                    document,
                    Some(owner),
                    DeclarationKind::PartUsage,
                    name,
                    Span::dummy(),
                    DeclarationFacts::none(),
                )
                .unwrap()
        };
        let malformed = push(facts::DeclaredName::Malformed);
        let first = push(facts::DeclaredName::Absent);
        let second = push(facts::DeclaredName::Absent);

        let ordinal = |id: DeclarationId| builder.declarations[id.index()].anonymous_ordinal;
        assert_eq!(ordinal(malformed), Some(0));
        assert_eq!(ordinal(first), Some(0));
        assert_eq!(ordinal(second), Some(1));
    }
}
