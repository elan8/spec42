//! Phase 9: the read-only query surface over a finished model.

use std::collections::{BTreeMap, BTreeSet};

pub(crate) mod ends;
mod import_plan;
mod model_edit;
pub use model_edit::{
    EditPlan, EditRefusal, EditTarget, NewMember, SuggestedView, UsageKind, ViewSuggestion,
};
mod redefinition;
mod repair;
pub use import_plan::{
    CompletionImports, ImportChoice, ImportPlan, ImportRemainder, ImportRemainderReason,
};
mod visible;

pub use repair::{
    ImplicitRedefinitionRepair, ImportCandidate, QualificationCandidate, ReferenceRepair,
    ReferenceRepairOutcome, RepairNamespace, RepairSlot,
};
pub use visible::VisibleMemberRef;
pub use visible::VisibleMembers;

use crate::connection_query::ConnectorEndpoint;
use crate::connection_query::ConnectorKind;
use crate::connection_query::PublishedConnectionGraph;
use crate::connection_query::PublishedConnector;
use crate::connection_query::PublishedConnectorEnd;
use crate::diagnose::valid_identifier;
use crate::index::bindings as binding;
use crate::index::documents::leaf_ranges_containing;
use crate::index::documents::record_visited_index_entries;
use crate::index::types;
use crate::lower::facts::Declaration;
use crate::lower::facts::MetadataAnnotationForm as LoweredMetadataAnnotationForm;
use crate::lower::facts::MetadataAnnotationRecord;
use crate::lower::facts::ParameterDirection;
use crate::metadata_query::MetadataAnnotationForm;
use crate::metadata_query::MetadataAnnotationValue;
use crate::metadata_query::PublishedMetadataAnnotation;
use crate::model::element_kind;
use crate::model::render as writer;
use crate::model::resolver::PublicationPhase;
use crate::model::resolver::ResolvedSemanticModel;
use crate::model::resolver::SemanticModel;
use crate::model::span::document_range;
use crate::model::AuthoredReferenceId;
use crate::model::DeclarationId;
use crate::model::DeclarationKind;
use crate::model::DocumentIdx;
use crate::model::MembershipKind;
use crate::model::ReferenceKind;
use crate::namespace_query::NamespaceDerivedElementCollection;
use crate::namespace_query::NamespaceImportDerivedElement;
use crate::projection::AdmittedSourceCounts;
use crate::projection::LibraryElementInclusion;
use crate::projection::ProjectedElement;
use crate::projection::ProjectionEnvelope;
use crate::projection::ProjectionPhase;
use crate::projection::ProjectionTruncation;
use crate::projection::PublishedModelProjection;
use crate::projection::MODEL_PROJECTION_SCHEMA_VERSION;
use crate::requirement_query::RequirementDerivedFactCollection;
use crate::requirement_query::RequirementDerivedFactOutcome;
use crate::requirement_query::RequirementDerivedFactPrerequisite;
use crate::resolve::definition_usage_candidate_matches;
use crate::resolve::definition_usage_source_matches;
use crate::resolve::implied::action_derived_fact_rule;
use crate::resolve::implied::binding_connector_check_rule;
use crate::resolve::implied::definition_usage_derived_rule;
use crate::resolve::implied::element_derived_documentation_rule;
use crate::resolve::implied::element_derived_owner_rule;
use crate::resolve::implied::feature_derived_relationship_kinds;
use crate::resolve::implied::feature_derived_relationship_rule;
use crate::resolve::implied::lowered_redefinition_source_kind;
use crate::resolve::implied::namespace_derived_element_rule;
use crate::resolve::implied::namespace_import_derived_element_rule;
use crate::resolve::implied::requirement_derived_fact_rule;
use crate::resolve::implied::specialization_check_rule;
use crate::resolve::implied::type_derived_element_rule;
use crate::resolve::implied::type_derived_fact_rule;
use crate::resolve::implied::type_derived_relationship_kinds;
use crate::resolve::implied::type_derived_relationship_rule;
use crate::resolve::implied::type_featuring_check_rule;
use crate::resolve::implied::LibrarySpecializationAnchor;
use crate::resolve::implied::GENERATED_LIBRARY_REDEFINITION_RULES;
use crate::resolve::is_action_usage_declaration;
use crate::resolve::is_usage_declaration;
use crate::resolve::names::lookup_lexical_into;
use crate::resolve::names::FirstScopePolicy;
use crate::resolve::names::LookupTarget;
use crate::resolve::requirement_derived_membership_role;
use crate::resolve::requirement_derived_source_matches;
use crate::resolve::results::ResolutionError;
use crate::resolve::results::ResolutionStatus;
use crate::resolve::results::ResolutionWork;
use crate::resolve::DeclarationDomain;
use crate::resolve::ResolutionIndexes;
use crate::specialization_query::SpecializationCheckKind;
use crate::specialization_query::SpecializationCheckOutcome;
use crate::specialization_query::SpecializationCheckPrerequisite;
use crate::state_query::PublishedEffect;
use crate::state_query::PublishedGuard;
use crate::state_query::PublishedState;
use crate::state_query::PublishedStateMachine;
use crate::state_query::PublishedTransition;
use crate::state_query::PublishedTrigger;
use crate::traceability::BindingConnector;
use crate::traceability::BindingConnectorCheckKind;
use crate::traceability::BindingConnectorValidationOutcome;
use crate::traceability::BindingEndpoint;
use crate::traceability::SatisfyEndpoint;
use crate::traceability::SatisfyPolarity;
use crate::traceability::SatisfyRelationship;
use crate::traceability::{DerivationEndpoint, DerivationRelationship};
use crate::type_query::Conformance;
use crate::type_query::ConformanceObstacle;
use crate::type_query::EffectiveType;
use crate::type_query::EffectiveTypeOrigin;
use crate::type_query::RequirementUsageTyping;
use crate::type_query::SpecializationScope;
use crate::type_query::SubsettingConformance;
use crate::type_query::TypeDerivedElementCollection;
use crate::type_query::TypeDerivedFactCollection;
use crate::type_query::TypeDerivedFactOutcome;
use crate::type_query::TypeDerivedFactPrerequisite;
use crate::type_query::TypeDerivedFactValue;
use crate::type_query::TypeDerivedRelationshipCollection;
use crate::type_query::TypeFeaturingCheckKind;
use crate::type_query::TypeFeaturingCheckOutcome;
use crate::type_query::TypeFeaturingCheckPrerequisite;
use crate::type_query::TypeReference;
use crate::verification::RequirementVerification;
use crate::verification::VerificationOutcome;
use crate::verification::VerificationRequirement;
use crate::ActionDerivedFactCollection;
use crate::ActionDerivedFactOutcome;
use crate::ActionDerivedFactPrerequisite;
use crate::AnnotationForm as InspectionAnnotationForm;
use crate::DefinitionUsageDerivedKind;
use crate::DefinitionUsageDerivedOutcome;
use crate::DefinitionUsageDerivedPrerequisite;
use crate::DerivedElementOwner;
use crate::Diagnostic;
use crate::Documentation;
use crate::ElementDerivedDocumentationCollection;
use crate::ElementRelationship;
use crate::ElementSource;
use crate::ExpressionOutcome;
use crate::FeatureDerivedRelationshipCollection;
use crate::LibrarySpecializationAnchorBranch;
use crate::MultiplicityFacts;
use crate::NavigationTarget;
use crate::OccurrenceRole;
use crate::PublicationCompleteness;
use crate::PublishedDiagnostics;
use crate::PublishedExpression;
use crate::QueryAnswer;
use crate::QueryOutcome;
use crate::RelationshipProvenance;
use crate::RelationshipTarget;
use crate::RenameOutcome;
use crate::SourceLocation;
use crate::SymbolId;
use crate::SymbolToken;
use crate::TextPosition;
use crate::TextRange;
use crate::ViewExposedElements;
use crate::ViewExposureObstacle;
use crate::ViewSelectionObstacle;
use crate::ViewSelectionOutcome;

use source_identity::PublicationModelDigest;
use source_identity::RootDigest;
use source_identity::SourceRole;
use spec42_constraint_manifest::ElementDerivedOwnerKind;
use spec42_constraint_manifest::NamespaceImportDerivedElementKind;
use sysml_contract::{DocumentId, DocumentToken};

/// Disposable query state for one immutable model. The borrow covers every prerequisite of the
/// inherited-member closure: storage, memberships, specialization and redefinition outcomes.
/// Cyclic declarations retain the canonical exclusion-context traversal and are never memoized.
/// An excluded ancestor could affect an acyclic entry only if a general led back to that ancestor,
/// making the entry cyclic; the specialization graph includes typing and feature specialization.
pub(crate) struct InheritedFeatureQueries<'m, D> {
    model: &'m SemanticModel<D>,
    memo: std::collections::BTreeMap<DeclarationId, Vec<DeclarationId>>,
}

impl<'m, D> InheritedFeatureQueries<'m, D> {
    pub(crate) fn model(&self) -> &'m SemanticModel<D> {
        self.model
    }

    pub(crate) fn members(&mut self, declaration: DeclarationId) -> Vec<DeclarationId> {
        self.model.inherited_feature_members_excluding(
            declaration,
            &mut std::collections::BTreeSet::new(),
            &mut self.memo,
        )
    }
}

impl<D> SemanticModel<D> {
    pub(crate) fn completeness(&self) -> PublicationCompleteness {
        self.metadata.completeness
    }

    pub(crate) fn affected_documents(
        &self,
        changed_document: &str,
    ) -> QueryOutcome<Box<[crate::AffectedDocument]>> {
        let Some(changed) = self
            .storage
            .documents
            .iter()
            .position(|document| document.identity.as_ref() == changed_document)
            .map(|index| DocumentIdx(index as u32))
        else {
            return self.query_outcome(QueryAnswer::Unresolved);
        };

        // `provider -> consumer`. Both resolved and ambiguous outcomes are owned facts: every
        // ambiguous candidate can affect the consumer if it changes. Unresolved/unsupported
        // dependency-shaping references remain explicit through the publication completeness or
        // the conservative result below; they are never guessed from authored text.
        let mut reverse = vec![Vec::<DocumentIdx>::new(); self.storage.documents.len()];
        let mut unsettled_dependency = false;
        for (ordinal, reference) in self.storage.references.iter().enumerate() {
            if !matches!(
                reference.kind,
                ReferenceKind::NamespaceImport
                    | ReferenceKind::MembershipImport
                    | ReferenceKind::FilterImport
                    | ReferenceKind::AliasBinding
            ) {
                continue;
            }
            let Some(source_document) = self
                .storage
                .declaration(reference.source)
                .map(|declaration| declaration.document)
            else {
                unsettled_dependency = true;
                continue;
            };
            let reference_id = AuthoredReferenceId(ordinal as u32);
            let targets: Vec<DeclarationId> = match self.resolution.outcome(reference_id) {
                Some(ResolutionStatus::Resolved(target)) => vec![target],
                Some(ResolutionStatus::Ambiguous(range)) => {
                    self.resolution.ambiguous_candidates(range).to_vec()
                }
                Some(
                    ResolutionStatus::Unresolved
                    | ResolutionStatus::Unsupported
                    | ResolutionStatus::NonConverged,
                )
                | None => {
                    unsettled_dependency = true;
                    continue;
                }
            };
            for target in targets {
                if let Some(target_document) = self
                    .storage
                    .declaration(target)
                    .map(|declaration| declaration.document)
                {
                    if target_document != source_document {
                        reverse[target_document.index()].push(source_document);
                    }
                }
            }
        }

        let mut seen = vec![false; self.storage.documents.len()];
        let mut pending = vec![changed];
        seen[changed.index()] = true;
        while let Some(provider) = pending.pop() {
            for consumer in reverse[provider.index()].iter().copied() {
                if !seen[consumer.index()] {
                    seen[consumer.index()] = true;
                    pending.push(consumer);
                }
            }
        }
        let mut affected = seen
            .into_iter()
            .enumerate()
            .filter(|(index, affected)| *affected && *index != changed.index())
            .filter_map(|(index, _)| self.storage.documents.get(index))
            .map(|document| crate::AffectedDocument {
                identity: document.identity.clone(),
                source: match document.role {
                    source_identity::SourceRole::Workspace => crate::ElementSource::Workspace,
                    source_identity::SourceRole::StandardLibrary => {
                        crate::ElementSource::StandardLibrary
                    }
                    source_identity::SourceRole::Library => crate::ElementSource::Library,
                    source_identity::SourceRole::External => crate::ElementSource::External,
                },
            })
            .collect::<Vec<_>>();
        affected.sort_by(|left, right| left.identity.cmp(&right.identity));
        let affected = affected.into_boxed_slice();
        if unsettled_dependency
            && self
                .metadata
                .completeness
                .contains(crate::PublicationObstacle::NonConverged)
        {
            QueryOutcome::new(self.metadata.completeness, QueryAnswer::Incomplete)
        } else {
            self.resolved_outcome(affected)
        }
    }

    pub(crate) fn resolved_outcome<T>(&self, value: T) -> QueryOutcome<T> {
        self.query_outcome(QueryAnswer::Resolved(value))
    }

    pub(crate) fn query_outcome<T>(&self, answer: QueryAnswer<T>) -> QueryOutcome<T> {
        QueryOutcome::new(self.metadata.completeness, answer)
    }

    /// The handle for one declaration of this publication.
    ///
    /// The handle is the declaration's rank in canonical-identity order, so minting one is an
    /// array read and comparing two is an integer compare that orders exactly as comparing the
    /// two canonical identity strings did. It is valid for this publication only; a consumer that
    /// needs to survive a rebuild takes `symbol_token` instead.
    pub(crate) fn symbol_id(&self, id: DeclarationId) -> Option<SymbolId> {
        SymbolId::from_index(self.identities.rank_of(id)?)
    }

    /// The authored name of one declaration, borrowed from the symbol blob.
    pub(crate) fn authored_name(&self, id: DeclarationId) -> Option<&str> {
        self.storage
            .symbol(self.storage.declaration(id)?.name.resolved()?)
    }

    pub(crate) fn declaration_kind(&self, id: DeclarationId) -> Option<DeclarationKind> {
        Some(self.storage.declaration(id)?.kind)
    }

    /// The authored name of the declaration's owner, borrowed from the symbol blob.
    pub(crate) fn declaration_owner_name(&self, id: DeclarationId) -> Option<&str> {
        let owner = self.storage.declaration(id)?.owner?;
        self.authored_name(owner)
    }

    /// The identity of the document that declares this element.
    pub(crate) fn declaration_document_identity(&self, id: DeclarationId) -> Option<&str> {
        let declaration = self.storage.declaration(id)?;
        Some(&self.storage.document(declaration.document)?.identity)
    }

    /// The role of the document that declares this element.
    pub(crate) fn declaration_source_role(
        &self,
        id: DeclarationId,
    ) -> Option<source_identity::SourceRole> {
        let declaration = self.storage.declaration(id)?;
        Some(self.storage.document(declaration.document)?.role)
    }

    /// The settled range of the declaration's identifier.
    pub(crate) fn declaration_identifier_range(&self, id: DeclarationId) -> Option<TextRange> {
        self.documents.declaration_identifier(id)
    }

    /// The declaration a handle addresses, or `None` when it is not one of this publication's.
    ///
    /// A handle that ranks beyond this publication names nothing, and every query built on this
    /// answers `Unresolved` for it rather than an empty result -- an identity that names nothing
    /// is unanswerable, not false. A handle from *another* publication whose rank is still in
    /// range is indistinguishable from a valid one and will answer about whatever element now
    /// holds that rank; that is why `SymbolId` documents one-publication validity, and why
    /// `symbol_token` exists for anything that has to outlive a build.
    pub(crate) fn declaration_of(&self, symbol: SymbolId) -> Option<DeclarationId> {
        self.identities.at_rank(symbol.index())
    }

    /// One interned run of authored text, borrowed from the symbol blob.
    pub(crate) fn text(&self, id: crate::TextId) -> Option<&str> {
        self.storage
            .symbol(crate::model::NameId(u32::try_from(id.index()).ok()?))
    }

    /// The authored name behind one handle, borrowed from the symbol blob.
    pub(crate) fn symbol_name(&self, symbol: SymbolId) -> Option<&str> {
        self.authored_name(self.declaration_of(symbol)?)
    }

    /// One declaration's `::`-joined display path, borrowed from the settled blob.
    pub(crate) fn symbol_qualified_name(&self, symbol: SymbolId) -> Option<&str> {
        let id = self.declaration_of(symbol)?;
        self.qualified_names.qualified_name(id)
    }

    pub(crate) fn symbol_element_qualified_name(&self, symbol: SymbolId) -> Option<String> {
        self.normative_qualified_name(self.declaration_of(symbol)?, 0)
    }

    /// The stable structural encoding of a handle, materialised for a boundary.
    ///
    /// The encoding is derived from the owner chain, so this allocates: it is what a consumer
    /// asks for explicitly when a string has to leave the process.
    pub(crate) fn symbol_token(&self, symbol: SymbolId) -> Option<SymbolToken> {
        let id = self.declaration_of(symbol)?;
        self.identities
            .identity(&self.storage, id)
            .map(SymbolToken::from_encoded)
    }

    /// The public handle for one of this publication's stored documents.
    pub(crate) fn document_handle(&self, document: DocumentIdx) -> Option<DocumentId> {
        // The lookup proves the ordinal addresses a document of *this* publication, so a handle
        // that leaves here always resolves back through `document_identity`.
        self.storage.document(document)?;
        DocumentId::from_index(document.index())
    }

    /// The normalised identity of one document, borrowed from the settled blob.
    pub(crate) fn document_identity(&self, document: DocumentId) -> Option<&str> {
        let id = DocumentIdx(u32::try_from(document.index()).ok()?);
        Some(&self.storage.document(id)?.identity)
    }

    /// The document's identity, materialised for a boundary.
    pub(crate) fn document_token(&self, document: DocumentId) -> Option<DocumentToken> {
        self.document_identity(document)
            .map(DocumentToken::from_encoded)
    }

    /// The handle an identity string names in this publication, if it names one.
    pub(crate) fn document_of(&self, identity: &str) -> Option<DocumentId> {
        let index = self
            .storage
            .documents
            .iter()
            .position(|document| &*document.identity == identity)?;
        DocumentId::from_index(index)
    }

    /// The handle a document token names in this publication, if it still names one.
    pub(crate) fn resolve_document_token(&self, token: &DocumentToken) -> Option<DocumentId> {
        self.document_of(token.as_str())
    }

    /// Orders two locations by the identity string of their document, then their range.
    ///
    /// The comparison is on the identity, not the handle: a document ordinal is a storage slot
    /// the authority is free to reassign, and contractually ordered output must not depend on it.
    pub(crate) fn location_order(
        &self,
        left: &SourceLocation,
        right: &SourceLocation,
    ) -> std::cmp::Ordering {
        self.document_order(left.document, right.document)
            .then_with(|| left.range.cmp(&right.range))
            .then_with(|| left.role.cmp(&right.role))
    }

    pub(crate) fn document_order(&self, left: DocumentId, right: DocumentId) -> std::cmp::Ordering {
        self.document_identity(left)
            .cmp(&self.document_identity(right))
    }

    pub(crate) fn target_order(
        &self,
        left: &NavigationTarget,
        right: &NavigationTarget,
    ) -> std::cmp::Ordering {
        self.document_order(left.location.document, right.location.document)
            .then_with(|| left.location.range.cmp(&right.location.range))
            .then_with(|| {
                self.symbol_name(left.symbol)
                    .cmp(&self.symbol_name(right.symbol))
            })
    }

    /// The handle a token names in this publication, if it still names one.
    pub(crate) fn resolve_token(&self, token: &SymbolToken) -> Option<SymbolId> {
        self.identities
            .declarations(&self.storage, token.as_str())
            .first()
            .copied()
            .and_then(|id| self.symbol_id(id))
    }

    pub(crate) fn declaration_target(&self, id: DeclarationId) -> Option<NavigationTarget> {
        let declaration = self.storage.declaration(id)?;
        declaration.name.resolved()?;
        Some(NavigationTarget {
            symbol: self.symbol_id(id)?,
            location: SourceLocation {
                document: self.document_handle(declaration.document)?,
                range: self.documents.declaration_identifier(id)?,
                role: OccurrenceRole::Declaration,
            },
        })
    }

    pub(crate) fn target_at(
        &self,
        document: &str,
        position: TextPosition,
    ) -> QueryOutcome<NavigationTarget> {
        let Some(document_id) = self.documents.document(&self.storage, document) else {
            return self.query_outcome(QueryAnswer::Unresolved);
        };
        let Some(positions) = self.documents.positions(document_id) else {
            return self.query_outcome(QueryAnswer::Unresolved);
        };
        let mut reference_matches = Vec::new();
        for reference_id in leaf_ranges_containing(&positions.references, position) {
            match self.resolution.outcome(reference_id) {
                Some(ResolutionStatus::Resolved(target)) => {
                    // A feature chain resolves to its last hop, but the cursor may be on an
                    // earlier one: `controller` in `controller.sensor` names `controller`.
                    let target = self.chain_hop_at(reference_id, position).unwrap_or(target);
                    if let Some(target) = self.declaration_target(target) {
                        reference_matches.push(target);
                    }
                }
                Some(ResolutionStatus::Ambiguous(range)) => {
                    let mut targets = self
                        .resolution
                        .ambiguous_candidates(range)
                        .iter()
                        .filter_map(|id| self.declaration_target(*id))
                        .collect::<Vec<_>>();
                    targets.sort_by(|left, right| self.target_order(left, right));
                    targets.dedup_by(|a, b| a.symbol == b.symbol);
                    return self.query_outcome(QueryAnswer::Ambiguous(targets.into_boxed_slice()));
                }
                Some(ResolutionStatus::Unsupported) => {
                    return self.query_outcome(QueryAnswer::Unsupported)
                }
                Some(ResolutionStatus::NonConverged) => {
                    return self.query_outcome(QueryAnswer::Incomplete)
                }
                Some(ResolutionStatus::Unresolved) | None => {
                    return self.query_outcome(QueryAnswer::Unresolved)
                }
            }
        }
        reference_matches.sort_by(|left, right| self.target_order(left, right));
        reference_matches.dedup_by(|a, b| a.symbol == b.symbol);
        if reference_matches.len() == 1 {
            return self.resolved_outcome(reference_matches.remove(0));
        }
        if reference_matches.len() > 1 {
            return self
                .query_outcome(QueryAnswer::Ambiguous(reference_matches.into_boxed_slice()));
        }
        let mut declarations = leaf_ranges_containing(&positions.identifiers, position)
            .filter_map(|id| self.declaration_target(id))
            .collect::<Vec<_>>();
        declarations.sort_by(|left, right| self.target_order(left, right));
        match declarations.len() {
            0 => self.query_outcome(QueryAnswer::Unresolved),
            1 => self.resolved_outcome(declarations.remove(0)),
            _ => self.query_outcome(QueryAnswer::Ambiguous(declarations.into_boxed_slice())),
        }
    }

    /// The declaration an earlier hop of a dotted feature chain resolved to, when `position` is on
    /// that hop rather than the chain's last one.
    fn chain_hop_at(
        &self,
        reference_id: AuthoredReferenceId,
        position: TextPosition,
    ) -> Option<DeclarationId> {
        let hops = self
            .resolution
            .member_access_paths
            .get(&reference_id)
            .or_else(|| self.resolution.qualifier_paths.get(&reference_id))?;
        let reference = self.storage.references.get(reference_id.index())?;
        let (segments, _) = self.storage.paths.get(reference.path)?;
        let name = self
            .documents
            .reference_segment_at(reference_id, position)?;
        let hop = segments.iter().position(|segment| *segment == name)?;
        if hop + 1 >= hops.len() {
            return None;
        }
        match hops.get(hop)? {
            ResolutionStatus::Resolved(target) => Some(*target),
            _ => None,
        }
    }

    pub(crate) fn references(
        &self,
        symbol: SymbolId,
        include_declaration: bool,
    ) -> QueryOutcome<Box<[SourceLocation]>> {
        if self
            .metadata
            .completeness
            .contains(crate::PublicationObstacle::NonConverged)
        {
            return self.query_outcome(QueryAnswer::Incomplete);
        }
        let Some(target) = self.declaration_of(symbol) else {
            return self.query_outcome(QueryAnswer::Unresolved);
        };
        self.references_for(target, include_declaration)
    }

    pub(crate) fn references_for(
        &self,
        target: DeclarationId,
        include_declaration: bool,
    ) -> QueryOutcome<Box<[SourceLocation]>> {
        let Some(target_declaration) = self.storage.declaration(target) else {
            return self.query_outcome(QueryAnswer::Unresolved);
        };
        let mut locations = Vec::new();
        if include_declaration {
            if let Some(target) = self.declaration_target(target) {
                locations.push(target.location);
            }
        }
        let references = self.reverse_references.references(target);
        record_visited_index_entries(references.len());
        for id in references {
            let Some(reference) = self.storage.references.get(id.index()) else {
                return self.query_outcome(QueryAnswer::Incomplete);
            };
            let Some(source) = self.storage.declaration(reference.source) else {
                return self.query_outcome(QueryAnswer::Incomplete);
            };
            // An unnamed target has no identifier to point at, so the whole reference span is the
            // honest location -- the same answer the text search used to fall back to.
            let range = match target_declaration
                .name
                .resolved()
                .and_then(|name| self.documents.reference_identifier(*id, name))
            {
                Some(range) => range,
                None => match document_range(&self.storage, source.document, &reference.span) {
                    Ok(range) => range,
                    Err(_) => return self.query_outcome(QueryAnswer::Incomplete),
                },
            };
            locations.push(SourceLocation {
                document: match self.document_handle(source.document) {
                    Some(document) => document,
                    None => return self.query_outcome(QueryAnswer::Incomplete),
                },
                range,
                role: OccurrenceRole::Reference,
            });
        }
        // References that pass through the target (`P` in `P::Foo`) are located by the segment
        // that spells it; with no such segment there is nothing honest to point at.
        let hops = self.reverse_references.hops(target);
        record_visited_index_entries(hops.len());
        for id in hops {
            let Some(reference) = self.storage.references.get(id.index()) else {
                return self.query_outcome(QueryAnswer::Incomplete);
            };
            let Some(source) = self.storage.declaration(reference.source) else {
                return self.query_outcome(QueryAnswer::Incomplete);
            };
            let Some(range) = target_declaration
                .name
                .resolved()
                .and_then(|name| self.documents.reference_identifier(*id, name))
            else {
                continue;
            };
            locations.push(SourceLocation {
                document: match self.document_handle(source.document) {
                    Some(document) => document,
                    None => return self.query_outcome(QueryAnswer::Incomplete),
                },
                range,
                role: OccurrenceRole::Reference,
            });
        }
        locations.sort_by(|left, right| self.location_order(left, right));
        locations.dedup();
        self.resolved_outcome(locations.into_boxed_slice())
    }

    /// The identifier ranges of the references to `target` that spell it as `name`, in location
    /// order. `None` when a reference cannot be located.
    pub(crate) fn references_spelled(
        &self,
        target: DeclarationId,
        name: crate::model::NameId,
    ) -> Option<Box<[SourceLocation]>> {
        let references = self.reverse_references.references(target);
        record_visited_index_entries(references.len());
        let mut locations = Vec::new();
        for id in references {
            let reference = self.storage.references.get(id.index())?;
            let source = self.storage.declaration(reference.source)?;
            if let Some(range) = self.documents.reference_identifier(*id, name) {
                locations.push(SourceLocation {
                    document: self.document_handle(source.document)?,
                    range,
                    role: OccurrenceRole::Reference,
                });
            }
        }
        locations.sort_by(|left, right| self.location_order(left, right));
        locations.dedup();
        Some(locations.into_boxed_slice())
    }

    pub(crate) fn prepare_rename(
        &self,
        document: &str,
        position: TextPosition,
        new_name: Option<&str>,
    ) -> RenameOutcome {
        // An edit must never be derived from a publication whose semantic facts are partial.
        // Read-only consumers may deliberately present partial values, but applying a rename
        // makes those values authoritative in source and therefore requires a complete model.
        if !self.metadata.completeness.is_complete() {
            return RenameOutcome::Incomplete;
        }
        let target = match self.target_at(document, position).answer {
            QueryAnswer::Resolved(target) => target,
            QueryAnswer::Ambiguous(targets) => return RenameOutcome::Ambiguous(targets),
            QueryAnswer::Unsupported => return RenameOutcome::Unsupported,
            QueryAnswer::Recovery => return RenameOutcome::Recovery,
            QueryAnswer::Incomplete => return RenameOutcome::Incomplete,
            QueryAnswer::Unresolved => return RenameOutcome::Unresolved,
        };
        let occurrences = match self.rename_occurrences(target, new_name) {
            Ok(occurrences) => occurrences,
            Err(model_edit::EditRefusal::InvalidName) => return RenameOutcome::InvalidName,
            Err(model_edit::EditRefusal::Collision(collisions)) => {
                return RenameOutcome::Collision(collisions)
            }
            Err(_) => return RenameOutcome::Incomplete,
        };
        let range = occurrences
            .iter()
            .find(|location| {
                self.document_identity(location.document) == Some(document)
                    && range_contains(location.range, position)
            })
            .map(|location| location.range)
            .unwrap_or(target.location.range);
        RenameOutcome::Ready {
            symbol: target.symbol,
            range,
            occurrences,
        }
    }

    pub(crate) fn resolve_qualifier_scopes(
        &self,
        owner: Option<DeclarationId>,
        qualifier: &str,
    ) -> Result<Vec<DeclarationId>, ResolutionError> {
        let Some(segments) = qualifier
            .split("::")
            .filter(|segment| !segment.is_empty())
            .map(|segment| self.storage.symbols.find(segment))
            .collect::<Option<Vec<_>>>()
        else {
            return Ok(Vec::new());
        };
        let Some(first) = segments.first().copied() else {
            return Ok(Vec::new());
        };
        let mut candidates = Vec::new();
        let mut work = ResolutionWork::default();
        lookup_lexical_into(
            &self.storage.declarations,
            &ResolutionIndexes {
                direct_names: &self.direct_names,
                exported_names: &self.direct_names,
                effective_imports: Some(&self.effective_imports),
                exported_imports: Some(&self.effective_imports),
                inherited_names: Some(&self.resolution.inherited_names),
                memberships: None,
            },
            owner,
            first,
            // An interactive lookup has no redefining feature to exclude.
            LookupTarget {
                domain: DeclarationDomain::Any,
                excluded: None,
                excludes_anonymous_performs: false,
                first_scope: FirstScopePolicy::OwnedThenInherited,
            },
            &mut candidates,
            &mut work,
        )?;
        let mut next = Vec::new();
        for segment in &segments[1..] {
            next.clear();
            for candidate in candidates.iter().copied() {
                let direct = self.direct_names.candidates(Some(candidate), *segment);
                if direct.is_empty() {
                    next.extend_from_slice(
                        self.effective_imports.candidates(Some(candidate), *segment),
                    );
                } else {
                    next.extend_from_slice(direct);
                }
            }
            next.sort_unstable();
            next.dedup();
            std::mem::swap(&mut candidates, &mut next);
        }
        Ok(candidates)
    }

    /// The documents whose diagnostics this publication derives, in canonical order.
    ///
    /// Every workspace-authored document, plus any admitted document the host explicitly named.
    ///
    /// The default is provenance: a workspace does not inherit its library's diagnostics, and
    /// deriving every admitted document would make the barrier cost the whole library on every
    /// rebuild. But provenance is not the same question as *authoring surface*: an editor with a
    /// library file open is authoring it, and only the host knows that. Naming the document is how
    /// it says so, and it is a build input rather than a query option because a diagnostic must be
    /// settled before the publication is visible.
    pub(crate) fn reported_document_indices(&self, reported: &[Box<str>]) -> Vec<usize> {
        let mut indices = (0..self.storage.documents.len())
            .filter(|index| {
                let document = &self.storage.documents[*index];
                document.role == source_identity::SourceRole::Workspace
                    || reported
                        .iter()
                        .any(|identity| identity.as_ref() == document.identity.as_ref())
            })
            .collect::<Vec<_>>();
        indices.sort_by(|left, right| {
            self.storage.documents[*left]
                .identity
                .cmp(&self.storage.documents[*right].identity)
                .then_with(|| left.cmp(right))
        });
        indices
    }

    /// Every declaration each admitted document authored, indexed by document.
    ///
    /// One pass over storage, so the diagnostic barrier costs the corpus once rather than once per
    /// document per rule.
    pub(crate) fn declarations_by_document(
        &self,
    ) -> Result<Vec<Vec<DeclarationId>>, ResolutionError> {
        let mut by_document = vec![Vec::new(); self.storage.documents.len()];
        for index in 0..self.storage.declarations.len() {
            let id = DeclarationId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
            let declaration = self
                .storage
                .declaration(id)
                .ok_or(ResolutionError::InvalidStorage)?;
            by_document
                .get_mut(declaration.document.index())
                .ok_or(ResolutionError::InvalidStorage)?
                .push(id);
        }
        Ok(by_document)
    }
}

impl ResolvedSemanticModel {
    pub(crate) fn visible_members(
        &self,
        document: &str,
        position: TextPosition,
        qualifier: Option<&str>,
    ) -> QueryOutcome<VisibleMembers<'_>> {
        if self
            .metadata
            .completeness
            .contains(crate::PublicationObstacle::NonConverged)
        {
            return self.query_outcome(QueryAnswer::Incomplete);
        }
        let Some(document_id) = self.documents.document(&self.storage, document) else {
            return self.query_outcome(QueryAnswer::Unresolved);
        };
        let Some(positions) = self.documents.positions(document_id) else {
            return self.query_outcome(QueryAnswer::Unresolved);
        };
        let owner = positions.spans.innermost_containing(position);
        let mut ids = Vec::new();
        if let Some(qualifier) = qualifier {
            let scopes = match self.resolve_qualifier_scopes(owner, qualifier) {
                Ok(scopes) if !scopes.is_empty() => scopes,
                Ok(_) => return self.query_outcome(QueryAnswer::Unresolved),
                Err(_) => return self.query_outcome(QueryAnswer::Incomplete),
            };
            if scopes.len() > 1 {
                let candidates = scopes
                    .into_iter()
                    .map(|scope| self.visible_member_records(self.qualified_members(scope)))
                    .collect::<Vec<_>>()
                    .into_boxed_slice();
                return self.query_outcome(QueryAnswer::Ambiguous(candidates));
            }
            ids.extend(self.qualified_members(scopes[0]));
        } else {
            let scopes = crate::resolve::names::EffectiveScopes::new(
                &self.direct_names,
                &self.effective_imports,
                &self.resolution.inherited_names,
            );
            let mut scope = owner;
            loop {
                // `visible_member_records` sorts and deduplicates all scopes together.
                scopes.append_members(scope, &mut ids);
                let Some(current) = scope else {
                    break;
                };
                scope = self
                    .storage
                    .declaration(current)
                    .and_then(|declaration| declaration.owner);
            }
        }
        let members = self.visible_member_records(ids);
        self.query_outcome(QueryAnswer::Resolved(members))
    }

    /// The members a qualified name reaches through `scope`, as `visible_members_named` resolves
    /// each segment: its public owned members, else its public inherited ones, else what its
    /// public imports bring in, name by name. A private import is not among them, wherever the
    /// reference is (KerML 8.2.3.5.3).
    fn qualified_members(&self, scope: DeclarationId) -> Vec<DeclarationId> {
        let public = |member: &&DeclarationId| self.memberships.is_public(**member);
        let mut by_name =
            std::collections::BTreeMap::<crate::model::NameId, Vec<DeclarationId>>::new();
        for (name, candidates) in self.direct_names.entries_for_owner(Some(scope)) {
            by_name
                .entry(name)
                .or_default()
                .extend(candidates.iter().filter(public));
        }
        for (name, candidates) in self
            .resolution
            .inherited_names
            .entries_for_owner(Some(scope))
        {
            let tier = by_name.entry(name).or_default();
            if tier.is_empty() {
                tier.extend(candidates.iter().filter(public));
            }
        }
        for (name, candidates) in self.exported_imports.entries_for_owner(Some(scope)) {
            let tier = by_name.entry(name).or_default();
            if tier.is_empty() {
                tier.extend_from_slice(candidates);
            }
        }
        by_name.into_values().flatten().collect()
    }

    /// The declarations a completion request can see, ordered and filtered once.
    ///
    /// Nothing is materialised: the result carries handles, and every string a caller reads is a
    /// slice of a blob this publication already holds. The filter keeps exactly the declarations
    /// whose facts are all settled, which is what makes [`VisibleMemberRef`]'s accessors total.
    pub(crate) fn visible_member_records(&self, mut ids: Vec<DeclarationId>) -> VisibleMembers<'_> {
        ids.sort_unstable();
        ids.dedup();
        ids.retain(|id| {
            self.symbol_id(*id).is_some()
                && self.authored_name(*id).is_some()
                && self.declaration_document_identity(*id).is_some()
                && self.declaration_identifier_range(*id).is_some()
        });
        ids.sort_by(|left, right| {
            self.authored_name(*left)
                .cmp(&self.authored_name(*right))
                .then_with(|| {
                    self.declaration_document_identity(*left)
                        .cmp(&self.declaration_document_identity(*right))
                })
                .then_with(|| {
                    self.declaration_identifier_range(*left)
                        .cmp(&self.declaration_identifier_range(*right))
                })
        });
        VisibleMembers::new(self, ids.into_boxed_slice())
    }

    /// The diagnostics one document owns, as the settled slice rather than a filtered scan.
    ///
    /// A document this publication did not admit has no diagnostics, which is a different answer
    /// from "no diagnostic was reported": the caller asked about a document that is not part of
    /// this model, and the empty slice says so alongside the publication's completeness.
    /// The publication obstacles one document contributes: parser recovery (a parser error, not a
    /// warning, or a recovered node) and constructs lowering does not model. Non-convergence is a property of
    /// the whole solve and is never attributed to a document.
    pub(crate) fn document_obstacles(
        &self,
        document: DocumentId,
    ) -> impl Iterator<Item = crate::PublicationObstacle> {
        let id = u32::try_from(document.index()).ok().map(DocumentIdx);
        let diagnostics = id
            .and_then(|id| self.diagnostics.by_document.get(id.index()))
            .and_then(|(start, end)| {
                self.diagnostics
                    .diagnostics
                    .get(*start as usize..*end as usize)
            })
            .unwrap_or_default();
        let recovery = id.is_some_and(|id| {
            self.storage
                .recovery
                .iter()
                .any(|record| record.document == id)
        }) || diagnostics.iter().any(|diagnostic| {
            diagnostic.origin() == sysml_contract::DiagnosticOrigin::Parser
                && diagnostic.severity() == crate::DiagnosticSeverity::Error
        });
        let unsupported = id.is_some_and(|id| {
            self.storage
                .unsupported
                .iter()
                .any(|record| record.document == id)
        });
        [
            recovery.then_some(crate::PublicationObstacle::ParseRecovery),
            unsupported.then_some(crate::PublicationObstacle::UnsupportedSyntax),
        ]
        .into_iter()
        .flatten()
    }

    pub(crate) fn published_document_diagnostics(
        &self,
        document: &str,
    ) -> PublishedDiagnostics<'_> {
        let diagnostics = match self.documents.document(&self.storage, document) {
            Some(id) => match self.diagnostics.by_document.get(id.index()) {
                Some((start, end)) => self
                    .diagnostics
                    .diagnostics
                    .get(*start as usize..*end as usize)
                    .unwrap_or_default(),
                None => &[],
            },
            None => &[],
        };
        PublishedDiagnostics::new(self.completeness(), diagnostics)
    }

    pub(crate) fn published_diagnostics(&self) -> PublishedDiagnostics<'_> {
        PublishedDiagnostics::new(self.completeness(), &self.diagnostics.diagnostics)
    }

    pub(crate) fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics.diagnostics
    }

    pub(crate) fn document_unsupported_constructs(
        &self,
        document: DocumentId,
    ) -> impl Iterator<Item = crate::UnsupportedConstructId> + '_ {
        self.storage
            .unsupported
            .iter()
            .enumerate()
            .filter(move |(_, record)| record.document.index() == document.index())
            .map(|(index, _)| crate::UnsupportedConstructId(index))
    }

    pub(crate) fn unsupported_construct(
        &self,
        id: crate::UnsupportedConstructId,
    ) -> Option<crate::UnsupportedConstruct> {
        self.unsupported_construct_fact(self.storage.unsupported.get(id.0)?)
            .ok()
    }
    pub(crate) fn write_semantic_sexpr(
        &self,
        source_digest: &source_identity::RootDigest,
        semantic_contract_version: &str,
        output: &mut dyn std::fmt::Write,
    ) -> std::fmt::Result {
        writer::write_semantic(self, source_digest, semantic_contract_version, output)
    }

    pub(crate) fn write_navigation_sexpr(
        &self,
        output: &mut dyn std::fmt::Write,
    ) -> std::fmt::Result {
        writer::write_navigation_only(self, output)
    }

    pub(crate) fn write_diagnostics_sexpr(
        &self,
        output: &mut dyn std::fmt::Write,
        include_messages: bool,
    ) -> std::fmt::Result {
        writer::write_diagnostics(self, output, include_messages)
    }

    pub(crate) fn write_types_sexpr(&self, output: &mut dyn std::fmt::Write) -> std::fmt::Result {
        writer::write_types_only(self, output)
    }

    pub(crate) fn write_expressions_sexpr(
        &self,
        output: &mut dyn std::fmt::Write,
    ) -> std::fmt::Result {
        writer::write_expressions_only(self, output)
    }

    pub(crate) fn write_metadata_annotations_sexpr(
        &self,
        output: &mut dyn std::fmt::Write,
    ) -> std::fmt::Result {
        writer::write_metadata_annotations_only(self, output)
    }

    pub(crate) fn write_binding_paths_sexpr(
        &self,
        output: &mut dyn std::fmt::Write,
    ) -> std::fmt::Result {
        writer::write_binding_paths_only(self, output)
    }
    pub(crate) fn write_connections_sexpr(
        &self,
        output: &mut dyn std::fmt::Write,
    ) -> std::fmt::Result {
        writer::write_connections_only(self, output)
    }

    pub(crate) fn write_projection_sexpr(
        &self,
        source_digest: &source_identity::RootDigest,
        model_digest: &source_identity::PublicationModelDigest,
        output: &mut dyn std::fmt::Write,
    ) -> std::fmt::Result {
        writer::write_projection_only(self, source_digest, model_digest, output)
    }
}

impl<D> SemanticModel<D> {
    /// Resolves one published identity to the single declaration it names.
    ///
    /// Every type query needs this, and every one of them owes the caller the same three explicit
    /// answers: the publication did not converge, the identity names nothing, or it names several
    /// identically authored siblings and choosing between them would be a guess.
    pub(crate) fn single_declaration<T>(
        &self,
        symbol: SymbolId,
    ) -> Result<DeclarationId, QueryOutcome<T>> {
        if self
            .metadata
            .completeness
            .contains(crate::PublicationObstacle::NonConverged)
        {
            return Err(self.query_outcome(QueryAnswer::Incomplete));
        }
        self.declaration_of(symbol)
            .ok_or(self.query_outcome(QueryAnswer::Unresolved))
    }

    pub(crate) fn symbols(
        &self,
        declarations: impl Iterator<Item = DeclarationId>,
    ) -> Box<[SymbolId]> {
        let mut symbols = declarations
            .filter_map(|id| self.symbol_id(id))
            .collect::<Vec<_>>();
        symbols.sort();
        symbols.dedup();
        symbols.into_boxed_slice()
    }

    /// Preserve the canonical membership sequence for normative ordered collections.
    pub(crate) fn symbols_in_order(
        &self,
        declarations: impl Iterator<Item = DeclarationId>,
    ) -> Box<[SymbolId]> {
        let mut seen = std::collections::BTreeSet::new();
        declarations
            .filter_map(|id| self.symbol_id(id))
            .filter(|symbol| seen.insert(*symbol))
            .collect::<Vec<_>>()
            .into_boxed_slice()
    }

    pub(crate) fn direct_types(&self, symbol: SymbolId) -> QueryOutcome<Box<[TypeReference]>> {
        let declaration = match self.single_declaration(symbol) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        let mut types = self
            .types
            .direct_types(declaration)
            .iter()
            .filter_map(|(target, provenance)| {
                Some(TypeReference {
                    symbol: self.symbol_id(*target)?,
                    provenance: match provenance {
                        types::FactProvenance::Authored => RelationshipProvenance::Authored,
                        types::FactProvenance::Implied => RelationshipProvenance::Implied,
                    },
                })
            })
            .collect::<Vec<_>>();
        types.sort_by_key(|left| left.symbol);
        self.resolved_outcome(types.into_boxed_slice())
    }

    /// Projects one exact KerML Feature relationship collection from the canonical relationship
    /// index. No relationship is re-derived here: authored and implied edges, their provenance,
    /// and target-resolution state are all the same facts an element inspection publishes.
    pub(crate) fn feature_derived_relationships(
        &self,
        symbol: SymbolId,
        collection: FeatureDerivedRelationshipCollection,
    ) -> QueryOutcome<Box<[ElementRelationship]>> {
        let declaration = match self.single_declaration(symbol) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        let Some(rule) = feature_derived_relationship_rule(collection) else {
            // A public enum value with no generated pinned-manifest contract is not a silently
            // empty collection. It is an incomplete implementation boundary.
            return self.query_outcome(QueryAnswer::Unsupported);
        };
        if rule.metaclass != "Feature"
            || self
                .memberships
                .get(declaration)
                .is_none_or(|membership| membership.kind != MembershipKind::Feature)
        {
            // The rule is defined on raw KerML Feature. A non-feature source has no valid empty
            // answer, and a lowering projection we do not yet classify as a Feature must remain
            // explicit rather than being accepted by display name or owning syntax.
            return self.query_outcome(QueryAnswer::Unsupported);
        }
        let _rule_id = rule.rule_id;
        let mut relationships = self
            .relationships_of_kinds(declaration, feature_derived_relationship_kinds(collection))
            .into_vec();
        if matches!(
            collection,
            FeatureDerivedRelationshipCollection::OwnedReferenceSubsetting
                | FeatureDerivedRelationshipCollection::OwnedCrossSubsetting
        ) {
            relationships.truncate(1);
        }
        self.resolved_outcome(relationships.into_boxed_slice())
    }

    /// Projects one exact KerML Type relationship collection or operand projection from the
    /// canonical relationship index. Operand queries intentionally return their relationships,
    /// retaining authored/implied provenance and unresolved target state.
    pub(crate) fn type_derived_relationships(
        &self,
        symbol: SymbolId,
        collection: TypeDerivedRelationshipCollection,
    ) -> QueryOutcome<Box<[ElementRelationship]>> {
        let declaration = match self.single_declaration(symbol) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        let Some(rule) = type_derived_relationship_rule(collection) else {
            return self.query_outcome(QueryAnswer::Unsupported);
        };
        if collection == TypeDerivedRelationshipCollection::OwnedSubclassification {
            let is_classifier = self.storage.declaration(declaration).is_some_and(|source| {
                crate::model::element_kind::element_kind(source.kind)
                    .conforms_to(sysml_contract::ElementKind::Classifier)
            });
            if rule.metaclass != "Classifier" || !is_classifier {
                return self.query_outcome(QueryAnswer::Unsupported);
            }
            let _rule_id = rule.rule_id;
            return self.resolved_outcome(
                self.relationships_of_kinds(declaration, &[ReferenceKind::Subclassification]),
            );
        }
        if rule.metaclass != "Type"
            || self
                .storage
                .declaration(declaration)
                .is_none_or(|declaration| !DeclarationDomain::Type.accepts(declaration.kind))
        {
            return self.query_outcome(QueryAnswer::Unsupported);
        }
        let _rule_id = rule.rule_id;
        self.resolved_outcome(
            self.relationships_of_kinds(declaration, type_derived_relationship_kinds(collection)),
        )
    }

    /// Projects one exact final Type member-element collection from canonical declaration owner
    /// membership, and modifier facts. It deliberately does not reconstruct `FeatureMembership`
    /// objects or consult source spelling, because callers ask for the selected member elements
    /// themselves.
    pub(crate) fn type_derived_elements(
        &self,
        symbol: SymbolId,
        collection: TypeDerivedElementCollection,
    ) -> QueryOutcome<Box<[SymbolId]>> {
        let declaration = match self.single_declaration(symbol) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        let Some(rule) = type_derived_element_rule(collection) else {
            return self.query_outcome(QueryAnswer::Unsupported);
        };
        if rule.metaclass != "Type"
            || self
                .storage
                .declaration(declaration)
                .is_none_or(|value| !DeclarationDomain::Type.accepts(value.kind))
        {
            return self.query_outcome(QueryAnswer::Unsupported);
        }
        let _rule_id = rule.rule_id;
        let values = self.symbols_in_order(
            self.child_declarations(declaration).iter().copied().filter(
                |candidate| match collection {
                    TypeDerivedElementCollection::OwnedFeature => self
                        .memberships
                        .get(*candidate)
                        .is_some_and(|membership| membership.kind == MembershipKind::Feature),
                    TypeDerivedElementCollection::OwnedEndFeature => {
                        self.memberships
                            .get(*candidate)
                            .is_some_and(|membership| membership.kind == MembershipKind::Feature)
                            && self
                                .storage
                                .declaration_facts(*candidate)
                                .is_some_and(|facts| facts.modifiers.end)
                    }
                },
            ),
        );
        self.resolved_outcome(values)
    }

    /// Every feature membership one Type owns directly, in canonical declaration order.
    pub(crate) fn owned_feature_members(&self, owner: DeclarationId) -> Vec<DeclarationId> {
        self.child_declarations(owner)
            .iter()
            .copied()
            .filter(|candidate| {
                *candidate != owner
                    && self
                        .memberships
                        .get(*candidate)
                        .is_some_and(|membership| membership.kind == MembershipKind::Feature)
            })
            .collect()
    }

    /// KerML `Type::featureMembership`: the owned feature memberships in order, then the
    /// inherited ones (`inheritedMembership`, with redefinition reduction applied).
    pub(crate) fn feature_members(&self, owner: DeclarationId) -> Vec<DeclarationId> {
        let mut members = self.owned_feature_members(owner);
        members.extend(self.inherited_feature_members(owner));
        members
    }

    /// The direct Redefinition targets owned by one Feature, preserving the distinction from
    /// its transitive redefinition ancestors used by Type::removeRedefinedFeatures.
    pub(crate) fn collect_redefined_members(
        &self,
        member: DeclarationId,
        into: &mut std::collections::BTreeSet<DeclarationId>,
    ) {
        for reference_id in self.outgoing_reference_ids(member) {
            if self.storage.references[reference_id.index()].kind != ReferenceKind::Redefinition {
                continue;
            }
            if let Some(ResolutionStatus::Resolved(target)) = self.resolution.outcome(*reference_id)
            {
                into.insert(target);
            }
        }
        for index in self.outgoing_implied_indices(member) {
            let implied = &self.resolution.implied_relationships[*index as usize];
            if implied.kind == ReferenceKind::Redefinition {
                into.insert(implied.target);
            }
        }
    }

    /// The canonical inherited FeatureMembership closure of one Type.
    ///
    /// KerML derives `inheritedMembership` from each direct general's non-private memberships,
    /// with redefinition reduction applied at every type boundary. Flattening all ancestors would
    /// resurrect a membership an intermediate type removed. Cycles use the normative excluded-type
    /// set; acyclic results may be reused within this immutable query.
    pub(crate) fn inherited_feature_members(
        &self,
        declaration: DeclarationId,
    ) -> Vec<DeclarationId> {
        self.inherited_feature_queries().members(declaration)
    }

    pub(crate) fn inherited_feature_queries(&self) -> InheritedFeatureQueries<'_, D> {
        InheritedFeatureQueries {
            model: self,
            memo: std::collections::BTreeMap::new(),
        }
    }

    fn inherited_feature_members_excluding(
        &self,
        declaration: DeclarationId,
        excluded: &mut std::collections::BTreeSet<DeclarationId>,
        memo: &mut std::collections::BTreeMap<DeclarationId, Vec<DeclarationId>>,
    ) -> Vec<DeclarationId> {
        match self.memoized_inherited_members(memo, declaration) {
            Some(members) => members.to_vec(),
            None => self.inherited_feature_members_uncached(declaration, excluded, memo),
        }
    }

    /// The memoized members of `declaration`. A memo entry is usable only for a non-cyclic
    /// declaration: a cyclic result depends on the excluded set of the query that computed it.
    fn memoized_inherited_members<'m>(
        &self,
        memo: &'m std::collections::BTreeMap<DeclarationId, Vec<DeclarationId>>,
        declaration: DeclarationId,
    ) -> Option<&'m [DeclarationId]> {
        if self.types.specialization().is_cyclic(declaration) {
            return None;
        }
        memo.get(&declaration).map(Vec::as_slice)
    }

    fn inherited_feature_members_uncached(
        &self,
        declaration: DeclarationId,
        excluded: &mut std::collections::BTreeSet<DeclarationId>,
        memo: &mut std::collections::BTreeMap<DeclarationId, Vec<DeclarationId>>,
    ) -> Vec<DeclarationId> {
        let cyclic = self.types.specialization().is_cyclic(declaration);
        excluded.insert(declaration);
        let mut candidates = Vec::new();
        for general in self.types.ordered_generals(declaration) {
            if excluded.contains(general) {
                continue;
            }
            candidates.extend(
                self.owned_feature_members(*general)
                    .into_iter()
                    .filter(|member| {
                        self.memberships.get(*member).is_some_and(|membership| {
                            membership.visibility
                                != crate::resolve::names::EffectiveVisibility::Private
                        })
                    }),
            );
            match self.memoized_inherited_members(memo, *general) {
                Some(members) => candidates.extend_from_slice(members),
                None => candidates
                    .extend(self.inherited_feature_members_uncached(*general, excluded, memo)),
            }
        }
        excluded.remove(&declaration);
        let mut seen = std::collections::HashSet::new();
        candidates.retain(|candidate| seen.insert(*candidate));
        let owned = self.owned_feature_members(declaration);
        let mut owned_targets = std::collections::BTreeSet::new();
        for member in &owned {
            self.collect_redefined_members(*member, &mut owned_targets);
        }
        let mut redefined = candidates
            .iter()
            .flat_map(|member| {
                self.types
                    .specialization()
                    .ancestors_in_scope(*member, types::ScopeBits::Redefinition)
            })
            .collect::<Vec<_>>();
        redefined.sort_unstable();
        redefined.dedup();
        // KerML Type::removeRedefinedFeatures has two conditions: remove a member redefined
        // by another inherited member, and remove one whose redefinition chain contains a
        // directly redefined target of an owned feature. The second condition also handles an
        // explicit redefinition that names a grandparent rather than its nearest redefiner.
        candidates.retain(|candidate| {
            redefined.binary_search(candidate).is_err()
                && (owned_targets.is_empty()
                    || !owned_targets.contains(candidate)
                        && !self
                            .types
                            .specialization()
                            .ancestors_in_scope(*candidate, types::ScopeBits::Redefinition)
                            .any(|ancestor| owned_targets.contains(&ancestor)))
        });
        if !cyclic {
            memo.insert(declaration, candidates.clone());
        }
        candidates
    }

    /// The effective `Definition::usage` / `Usage::usage` collection.
    ///
    /// This is the sole owner of the owned-plus-inherited FeatureMembership closure filtered to
    /// SysML Usage metaclasses. Definition/Usage projections and more-specific derivations such as
    /// `ActionDefinition::action` consume this result instead of rebuilding the closure.
    pub(crate) fn effective_usage_members(&self, declaration: DeclarationId) -> Vec<DeclarationId> {
        self.owned_feature_members(declaration)
            .into_iter()
            .chain(self.inherited_feature_members(declaration))
            .filter(|member| {
                self.storage
                    .declaration(*member)
                    .is_some_and(|member| is_usage_declaration(member.kind))
            })
            .collect()
    }

    /// Whether one member of a Type belongs to the selected derived collection.
    pub(crate) fn type_derived_fact_selects(
        &self,
        collection: TypeDerivedFactCollection,
        member: DeclarationId,
    ) -> bool {
        let facts = self.storage.declaration_facts(member);
        match collection {
            TypeDerivedFactCollection::Multiplicity
            | TypeDerivedFactCollection::OwnedConjugator => false,
            TypeDerivedFactCollection::OwnedFeatureMembership
            | TypeDerivedFactCollection::FeatureMembership
            | TypeDerivedFactCollection::Feature
            | TypeDerivedFactCollection::InheritedMembership
            | TypeDerivedFactCollection::InheritedFeature => true,
            TypeDerivedFactCollection::EndFeature => facts.is_some_and(|facts| facts.modifiers.end),
            TypeDerivedFactCollection::DirectedFeature => {
                facts.is_some_and(|facts| facts.direction.is_some())
            }
            TypeDerivedFactCollection::Input => facts.is_some_and(|facts| {
                matches!(
                    facts.direction,
                    Some(ParameterDirection::In | ParameterDirection::InOut)
                )
            }),
            TypeDerivedFactCollection::Output => facts.is_some_and(|facts| {
                matches!(
                    facts.direction,
                    Some(ParameterDirection::Out | ParameterDirection::InOut)
                )
            }),
        }
    }

    /// Returns one exact Type derivation over canonical membership and specialization-closure
    /// facts, or the explicit first missing prerequisite for the derivations whose normative
    /// result is a relationship or multiplicity identity that compact declaration-aligned storage
    /// does not own.
    pub(crate) fn type_derived_fact(
        &self,
        symbol: SymbolId,
        collection: TypeDerivedFactCollection,
    ) -> QueryOutcome<TypeDerivedFactOutcome> {
        let declaration = match self.single_declaration(symbol) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        let Some(rule) = type_derived_fact_rule(collection) else {
            return self.resolved_outcome(TypeDerivedFactOutcome::Unsupported {
                prerequisite: TypeDerivedFactPrerequisite::RuleNotPublished,
            });
        };
        if rule.metaclass != "Type"
            || self
                .storage
                .declaration(declaration)
                .is_none_or(|value| !DeclarationDomain::MetamodelType.accepts(value.kind))
        {
            return self.query_outcome(QueryAnswer::Unsupported);
        }
        let _rule_id = rule.rule_id;
        if collection == TypeDerivedFactCollection::Multiplicity {
            let values = self
                .storage
                .type_multiplicity(declaration)
                .and_then(|element| self.symbol_id(element))
                .map(|element| TypeDerivedFactValue::Multiplicity { element })
                .into_iter()
                .collect::<Vec<_>>();
            return self
                .resolved_outcome(TypeDerivedFactOutcome::Values(values.into_boxed_slice()));
        }
        if collection == TypeDerivedFactCollection::OwnedConjugator {
            // `ownedConjugator` is the one `Conjugation` a type owns (KerML 8.3.3.1.10). An
            // authored `conjugates` is sourced at the conjugated type, so the authored reference
            // *is* the owned relationship and its settled target is `originalType`; a minted
            // `ConjugatedPortDefinition` owns an implied `PortConjugation` instead.
            let mut values = self
                .storage
                .references
                .iter()
                .enumerate()
                .filter(|(_, reference)| {
                    reference.source == declaration && reference.kind == ReferenceKind::Conjugation
                })
                .filter_map(|(index, _)| {
                    let id = AuthoredReferenceId::from_index(index).ok()?;
                    match self.resolution.outcome(id)? {
                        ResolutionStatus::Resolved(target) => {
                            Some(TypeDerivedFactValue::Conjugator {
                                original_type: self.symbol_id(target)?,
                            })
                        }
                        _ => None,
                    }
                })
                .collect::<Vec<_>>();
            values.extend(
                self.outgoing_implied_indices(declaration)
                    .iter()
                    .map(|index| &self.resolution.implied_relationships[*index as usize])
                    .filter(|implied| implied.kind == ReferenceKind::Conjugation)
                    .filter_map(|implied| {
                        Some(TypeDerivedFactValue::Conjugator {
                            original_type: self.symbol_id(implied.target)?,
                        })
                    }),
            );
            return self
                .resolved_outcome(TypeDerivedFactOutcome::Values(values.into_boxed_slice()));
        }
        let members = match collection {
            TypeDerivedFactCollection::OwnedFeatureMembership => {
                self.owned_feature_members(declaration)
            }
            TypeDerivedFactCollection::InheritedMembership
            | TypeDerivedFactCollection::InheritedFeature => {
                self.inherited_feature_members(declaration)
            }
            _ => self
                .owned_feature_members(declaration)
                .into_iter()
                .chain(self.inherited_feature_members(declaration))
                .collect(),
        };
        // `FeatureMembership`-valued collections publish the canonical Membership relationship
        // identity of each member's owning membership, alongside the member it owns.
        let membership_valued = matches!(
            collection,
            TypeDerivedFactCollection::OwnedFeatureMembership
                | TypeDerivedFactCollection::InheritedMembership
                | TypeDerivedFactCollection::FeatureMembership
        );
        // Keep the owner-defined membership order, with one value per member.
        let mut seen = std::collections::BTreeSet::new();
        let selected = members
            .into_iter()
            .filter(|member| self.type_derived_fact_selects(collection, *member))
            .filter_map(|member| Some((self.symbol_id(member)?, member)))
            .filter(|(symbol, _)| seen.insert(*symbol))
            .collect::<Vec<_>>();
        let values = selected
            .into_iter()
            .filter_map(|(symbol, member)| {
                Some(if membership_valued {
                    TypeDerivedFactValue::FeatureMembership {
                        membership: crate::MembershipId::from_index(member.index())?,
                        member: symbol,
                    }
                } else {
                    TypeDerivedFactValue::Feature(symbol)
                })
            })
            .collect::<Vec<_>>();
        self.resolved_outcome(TypeDerivedFactOutcome::Values(values.into_boxed_slice()))
    }

    /// Returns one exact Systems::DefinitionAndUsage derived property from the canonical direct
    /// declaration owner, feature-membership, kind, and modifier facts.
    ///
    /// This intentionally stops at the first unavailable owner for broader inherited-feature and
    /// time-variation predicates. A direct child scan is never substituted for an inherited
    /// collection. Variant derivations consume the canonical membership role and return the
    /// relationship's distinct identity where the normative property is relationship-valued.
    pub(crate) fn definition_usage_derived(
        &self,
        symbol: SymbolId,
        kind: DefinitionUsageDerivedKind,
    ) -> QueryOutcome<DefinitionUsageDerivedOutcome> {
        let declaration = match self.single_declaration(symbol) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        let Some(rule) = definition_usage_derived_rule(kind) else {
            return self.resolved_outcome(DefinitionUsageDerivedOutcome::Unsupported {
                prerequisite: DefinitionUsageDerivedPrerequisite::RuleNotPublished,
            });
        };
        let Some(source) = self.storage.declaration(declaration) else {
            return self.query_outcome(QueryAnswer::Incomplete);
        };
        if !definition_usage_source_matches(rule.metaclass, source.kind) {
            return self.query_outcome(QueryAnswer::Unsupported);
        }
        let _rule_id = rule.rule_id;
        match kind {
            // `usage` and `directedUsage` select over the *effective* feature membership of the
            // definition or usage -- everything it owns plus everything it inherits -- so they
            // read the same canonical specialization closure `Type::inheritedMembership` does,
            // rather than the direct child scan the `owned`/`nested` collections below use.
            DefinitionUsageDerivedKind::DefinitionDirectedUsage
            | DefinitionUsageDerivedKind::UsageDirectedUsage
            | DefinitionUsageDerivedKind::DefinitionUsage
            | DefinitionUsageDerivedKind::UsageUsage => {
                let directed = matches!(
                    kind,
                    DefinitionUsageDerivedKind::DefinitionDirectedUsage
                        | DefinitionUsageDerivedKind::UsageDirectedUsage
                );
                let values = self.symbols_in_order(
                    self.effective_usage_members(declaration)
                        .into_iter()
                        .filter(|member| {
                            !directed
                                || self
                                    .storage
                                    .declaration_facts(*member)
                                    .is_some_and(|facts| facts.direction.is_some())
                        }),
                );
                self.resolved_outcome(DefinitionUsageDerivedOutcome::Elements(values))
            }
            DefinitionUsageDerivedKind::DefinitionVariant
            | DefinitionUsageDerivedKind::UsageVariant => {
                let values = self.symbols_in_order(
                    self.child_declarations(declaration)
                        .iter()
                        .copied()
                        .filter(|candidate| {
                            self.effective_membership_role(*candidate)
                                == Some(crate::MembershipRole::Variant)
                                && self
                                    .storage
                                    .declaration(*candidate)
                                    .is_some_and(|member| is_usage_declaration(member.kind))
                        }),
                );
                self.resolved_outcome(DefinitionUsageDerivedOutcome::Elements(values))
            }
            DefinitionUsageDerivedKind::DefinitionVariantMembership
            | DefinitionUsageDerivedKind::UsageVariantMembership => {
                let values = self
                    .child_declarations(declaration)
                    .iter()
                    .copied()
                    .filter(|candidate| {
                        self.effective_membership_role(*candidate)
                            == Some(crate::MembershipRole::Variant)
                    })
                    .filter_map(|candidate| crate::MembershipId::from_index(candidate.index()))
                    .collect::<Vec<_>>()
                    .into_boxed_slice();
                self.resolved_outcome(DefinitionUsageDerivedOutcome::Memberships(values))
            }
            DefinitionUsageDerivedKind::UsageMayTimeVary => {
                match self.types.usage_may_time_vary(&self.storage, declaration) {
                    crate::index::types::UsageTimeVariationOutcome::Resolved(value) => {
                        self.resolved_outcome(DefinitionUsageDerivedOutcome::Boolean(value))
                    }
                    crate::index::types::UsageTimeVariationOutcome::Unresolved => {
                        self.query_outcome(QueryAnswer::Unresolved)
                    }
                    crate::index::types::UsageTimeVariationOutcome::Ambiguous => self
                        .query_outcome(QueryAnswer::Ambiguous(
                            vec![
                                DefinitionUsageDerivedOutcome::Boolean(false),
                                DefinitionUsageDerivedOutcome::Boolean(true),
                            ]
                            .into_boxed_slice(),
                        )),
                }
            }
            DefinitionUsageDerivedKind::UsageIsReference => {
                match self.types.usage_is_reference(&self.storage, declaration) {
                    Some(is_reference) => {
                        self.resolved_outcome(DefinitionUsageDerivedOutcome::Boolean(is_reference))
                    }
                    None => self.query_outcome(QueryAnswer::Unresolved),
                }
            }
            _ => {
                // The members of one element, from the settled owner->member index: a query about
                // one declaration's features costs its features, not the corpus.
                let values =
                    self.symbols_in_order(
                        self.child_declarations(declaration).iter().copied().filter(
                            |candidate_id| {
                                *candidate_id != declaration
                                    && self.memberships.get(*candidate_id).is_some_and(
                                        |membership| membership.kind == MembershipKind::Feature,
                                    )
                                    && self.storage.declaration(*candidate_id).is_some_and(
                                        |candidate| {
                                            definition_usage_candidate_matches(kind, candidate.kind)
                                        },
                                    )
                            },
                        ),
                    );
                self.resolved_outcome(DefinitionUsageDerivedOutcome::Elements(values))
            }
        }
    }

    /// Returns one exact Systems::Requirements projection from published feature-membership
    /// roles or documentation records. The generated row fixes both source metaclass and
    /// property identity, while this implementation reads only canonical lowered facts.
    pub(crate) fn requirement_derived_fact(
        &self,
        symbol: SymbolId,
        collection: RequirementDerivedFactCollection,
    ) -> QueryOutcome<RequirementDerivedFactOutcome> {
        let declaration = match self.single_declaration(symbol) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        let Some(rule) = requirement_derived_fact_rule(collection) else {
            return self.resolved_outcome(RequirementDerivedFactOutcome::Unsupported {
                prerequisite: RequirementDerivedFactPrerequisite::RuleNotPublished,
            });
        };
        let Some(source) = self.storage.declaration(declaration) else {
            return self.query_outcome(QueryAnswer::Incomplete);
        };
        if !requirement_derived_source_matches(rule.metaclass, source.kind) {
            return self.query_outcome(QueryAnswer::Unsupported);
        }
        let _rule_id = rule.rule_id;
        if collection.requires_text() {
            let values = self
                .documentation(declaration)
                .into_vec()
                .into_iter()
                .filter(|value| value.form == InspectionAnnotationForm::Documentation)
                .filter_map(|value| self.text(value.text).map(Box::<str>::from))
                .collect::<Vec<_>>()
                .into_boxed_slice();
            return self.resolved_outcome(RequirementDerivedFactOutcome::Text(values));
        }
        let Some(role) = requirement_derived_membership_role(collection) else {
            return self.resolved_outcome(RequirementDerivedFactOutcome::Unsupported {
                prerequisite: RequirementDerivedFactPrerequisite::CanonicalMembershipRole,
            });
        };
        // The derivations select from `featureMembership`, which includes inherited memberships
        // (SysML 8.3.20, 8.3.21). A subject parameter and an objective requirement are singular:
        // the pinned bodies keep only the first SubjectMembership or ObjectiveMembership.
        let first_only = matches!(
            collection,
            RequirementDerivedFactCollection::CaseDefinitionObjectiveRequirement
                | RequirementDerivedFactCollection::CaseUsageObjectiveRequirement
                | RequirementDerivedFactCollection::DefinitionSubjectParameter
                | RequirementDerivedFactCollection::UsageSubjectParameter
                | RequirementDerivedFactCollection::CaseDefinitionSubjectParameter
                | RequirementDerivedFactCollection::CaseUsageSubjectParameter
        );
        let matched = self
            .feature_members(declaration)
            .into_iter()
            .filter(|candidate_id| self.effective_membership_role(*candidate_id) == Some(role));
        let values = if role == crate::MembershipRole::Subject {
            self.symbols_in_order(self.subject_parameter(declaration).into_iter())
        } else if first_only {
            self.symbols_in_order(matched.take(1))
        } else {
            self.symbols(matched)
        };
        self.resolved_outcome(RequirementDerivedFactOutcome::Elements(values))
    }

    /// SysML subjectParameter is the first effective SubjectMembership, including inherited
    /// memberships after redefinition reduction. Checks and projections share this selection.
    pub(crate) fn subject_parameter(&self, owner: DeclarationId) -> Option<DeclarationId> {
        self.feature_members(owner).into_iter().find(|member| {
            self.effective_membership_role(*member) == Some(crate::MembershipRole::Subject)
        })
    }

    fn composite_viewpoint_usages(&self, owner: DeclarationId) -> Box<[SymbolId]> {
        self.symbols(
            self.child_declarations(owner)
                .iter()
                .copied()
                .filter(|member| {
                    self.storage
                        .declaration(*member)
                        .is_some_and(|candidate| candidate.kind == DeclarationKind::ViewpointUsage)
                        && self.types.usage_is_reference(&self.storage, *member) == Some(false)
                }),
        )
    }

    /// First `ReturnParameterMembership` parameter of `featureMemberships`, in membership order.
    ///
    /// KerML `Function::result` and `Expression::result` take "its parameter owned (possibly in a
    /// supertype) via a ReturnParameterMembership" (deriveFunctionResult, deriveExpressionResult),
    /// so an inherited result counts, and the owner's own result comes first.
    fn first_return_parameter(&self, owner: DeclarationId) -> Box<[SymbolId]> {
        let mut values = self
            .symbols_in_order(self.feature_members(owner).into_iter().filter(|member| {
                self.effective_membership_role(*member)
                    == Some(crate::MembershipRole::ReturnParameter)
            }))
            .into_vec();
        values.truncate(1);
        values.into_boxed_slice()
    }

    /// `viewRendering` as a derived-fact value: the `referencedRendering` of the view's
    /// ViewRenderingMembership (deriveViewDefinitionViewRendering, deriveViewUsageViewRendering),
    /// from the `view_rendering` query, which settles both the inline and the `render target;`
    /// forms. Unresolved and ambiguous renderings stay unresolved and ambiguous.
    fn view_rendering_fact(&self, view: SymbolId) -> QueryOutcome<ActionDerivedFactOutcome> {
        match self.view_rendering(view).answer {
            QueryAnswer::Resolved(rendering) => {
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    rendering
                        .map(|rendering| Box::from([rendering.referenced_rendering]))
                        .unwrap_or_default(),
                ))
            }
            QueryAnswer::Ambiguous(_) => self.query_outcome(QueryAnswer::Ambiguous(Box::new([]))),
            QueryAnswer::Unsupported => self.query_outcome(QueryAnswer::Unsupported),
            QueryAnswer::Unresolved => self.query_outcome(QueryAnswer::Unresolved),
            QueryAnswer::Recovery => self.query_outcome(QueryAnswer::Recovery),
            QueryAnswer::Incomplete => self.query_outcome(QueryAnswer::Incomplete),
        }
    }

    /// Owned members that conform to `Expression`, in membership order.
    ///
    /// `MultiplicityRange` bounds are these expressions: a single authored bound is only the
    /// upper expression, and `[m..n]` owns the lower expression first.
    fn owned_expression_members(&self, owner: DeclarationId) -> Box<[SymbolId]> {
        self.symbols_in_order(
            self.child_declarations(owner)
                .iter()
                .copied()
                .filter(|member| {
                    self.storage.declaration(*member).is_some_and(|candidate| {
                        element_kind::element_kind(candidate.kind)
                            .conforms_to(sysml_contract::ElementKind::Expression)
                    })
                }),
        )
    }

    /// Whether the declaration's metaclass conforms to `kind`.
    fn declaration_conforms(
        &self,
        declaration: DeclarationId,
        kind: sysml_contract::ElementKind,
    ) -> bool {
        self.storage
            .declaration(declaration)
            .is_some_and(|candidate| element_kind::element_kind(candidate.kind).conforms_to(kind))
    }

    /// The usage's definitions of metaclass `kind`: its most specific effective types, those no
    /// other effective type specializes (KerML `Feature::type`, SysML `Usage::definition`).
    fn usage_definitions(
        &self,
        declaration: DeclarationId,
        kind: sysml_contract::ElementKind,
    ) -> Vec<DeclarationId> {
        self.types
            .feature_types(declaration)
            .into_iter()
            .filter(|definition| self.declaration_conforms(*definition, kind))
            .collect()
    }

    /// `if referencedFeatureTarget() = null then self else ... endif`: the target of the
    /// usage's owned ReferenceSubsetting when it is of metaclass `kind`, nothing when it is not,
    /// and the usage itself when it references nothing.
    fn referenced_feature_target_or_self(
        &self,
        declaration: DeclarationId,
        kind: sysml_contract::ElementKind,
    ) -> Box<[SymbolId]> {
        let references = self.relationships_of_kinds(declaration, &[ReferenceKind::References]);
        match references.first().map(|relationship| &relationship.target) {
            None => self.symbols(std::iter::once(declaration)),
            Some(RelationshipTarget::Resolved(target)) => {
                let conforms = self
                    .declaration_of(*target)
                    .is_some_and(|target| self.declaration_conforms(target, kind));
                if conforms {
                    Box::new([*target])
                } else {
                    Box::new([])
                }
            }
            Some(_) => Box::new([]),
        }
    }

    /// `objectiveRequirement.featureMembership->selectByKind(RequirementVerificationMembership)
    /// .verifiedRequirement`: each `verify` member of the case's objective, as its referenced
    /// requirement or, declared inline, itself.
    fn verified_requirements(&self, case: DeclarationId) -> Box<[SymbolId]> {
        let Some(objective) = self.feature_members(case).into_iter().find(|member| {
            self.storage
                .declaration(*member)
                .is_some_and(|member| member.kind == DeclarationKind::ObjectiveRequirement)
        }) else {
            return Box::new([]);
        };
        let mut values = Vec::new();
        for member in self.feature_members(objective) {
            if self.storage.declaration(member).map(|member| member.kind)
                != Some(DeclarationKind::VerifyRequirement)
            {
                continue;
            }
            let targets =
                self.relationships_of_kinds(member, &[ReferenceKind::VerifyRequirementTarget]);
            match targets.first().map(|relationship| &relationship.target) {
                None => values.extend(self.symbol_id(member)),
                Some(RelationshipTarget::Resolved(target)) => values.push(*target),
                Some(_) => {}
            }
        }
        values.dedup();
        values.into_boxed_slice()
    }

    /// `ownedUseCase->selectByKind(IncludeUseCaseUsage).useCaseIncluded`: each `include` of the
    /// use case, as the use case it references or, declared inline, itself.
    fn included_use_cases(&self, use_case: DeclarationId) -> Box<[SymbolId]> {
        let mut values = self
            .relationships_of_kinds(use_case, &[ReferenceKind::IncludeUseCase])
            .iter()
            .filter_map(|relationship| match relationship.target {
                RelationshipTarget::Resolved(target) => Some(target),
                _ => None,
            })
            .collect::<Vec<_>>();
        values.extend(
            self.child_declarations(use_case)
                .iter()
                .copied()
                .filter(|member| {
                    self.storage
                        .declaration_facts(*member)
                        .is_some_and(|facts| facts.is_included_use_case)
                })
                .filter_map(|member| self.symbol_id(member)),
        );
        values.into_boxed_slice()
    }

    /// The `filter` conditions an owner declares, in authored order
    /// (`ownedMembership->selectByKind(ElementFilterMembership).condition`).
    fn filter_conditions(
        &self,
        owner: SymbolId,
        declaration: DeclarationId,
    ) -> Box<[crate::action_query::FilterConditionId]> {
        self.storage
            .filter_conditions
            .iter()
            .filter(|condition| condition.owner == declaration)
            .zip(1u32..)
            .map(|(_, position)| crate::action_query::FilterConditionId { owner, position })
            .collect()
    }

    /// A KerML AnnotatingElement declaration: a comment, documentation or textual
    /// representation.
    fn is_annotating_kind(kind: Option<DeclarationKind>) -> bool {
        matches!(
            kind,
            Some(
                DeclarationKind::Comment
                    | DeclarationKind::Documentation
                    | DeclarationKind::TextualRepresentation
            )
        )
    }

    fn is_owned_annotation(&self, declaration: DeclarationId) -> bool {
        self.storage
            .declaration_facts(declaration)
            .is_some_and(|facts| facts.is_owned_annotation)
    }

    /// Whether the element is owned through an OwningMembership of its owner.
    fn is_owned_member(&self, declaration: DeclarationId) -> bool {
        !self.is_owned_annotation(declaration)
            && self.memberships.get(declaration).is_some_and(|membership| {
                matches!(
                    membership.kind,
                    MembershipKind::Owning | MembershipKind::Feature
                )
            })
    }

    /// The annotating elements an element owns through Annotations.
    fn owned_annotating_elements(&self, declaration: DeclarationId) -> Vec<DeclarationId> {
        self.child_declarations(declaration)
            .iter()
            .copied()
            .filter(|member| self.is_owned_annotation(*member))
            .collect()
    }

    /// The elements an annotating element's owned Annotations (`about`) annotate.
    fn annotation_targets(&self, declaration: DeclarationId) -> Vec<SymbolId> {
        self.relationships_of_kinds(declaration, &[ReferenceKind::Annotation])
            .iter()
            .filter_map(|relationship| match relationship.target {
                RelationshipTarget::Resolved(target) => Some(target),
                _ => None,
            })
            .collect()
    }

    /// The member elements of a namespace's owned Memberships: its owned members, and the
    /// element each owned alias names.
    fn owned_membership_elements(&self, namespace: DeclarationId) -> Vec<DeclarationId> {
        let mut members = Vec::new();
        for member in self.child_declarations(namespace).iter().copied() {
            let Some(candidate) = self.storage.declaration(member) else {
                continue;
            };
            if candidate.kind == DeclarationKind::Alias {
                members.extend(
                    self.relationships_of_kinds(member, &[ReferenceKind::AliasBinding])
                        .iter()
                        .filter_map(|relationship| match relationship.target {
                            RelationshipTarget::Resolved(target) => self.declaration_of(target),
                            _ => None,
                        }),
                );
            } else if self.is_owned_member(member) {
                members.push(member);
            }
        }
        members
    }

    /// The member elements of a namespace's imported Memberships.
    fn imported_members(&self, namespace: DeclarationId) -> Vec<DeclarationId> {
        self.effective_imports
            .entries_for_owner(Some(namespace))
            .flat_map(|(_, candidates)| candidates.iter().copied())
            .collect()
    }

    /// KerML `effectiveName()`.
    pub(crate) fn effective_name(&self, declaration: DeclarationId) -> Option<&str> {
        match self
            .resolution
            .effective_names
            .get(declaration.index())?
            .name
        {
            crate::resolve::results::EffectiveNameOutcome::Resolved(name) => {
                self.storage.symbol(name)
            }
            _ => None,
        }
    }

    /// KerML `effectiveShortName()`.
    pub(crate) fn effective_short_name(&self, declaration: DeclarationId) -> Option<&str> {
        match self
            .resolution
            .effective_names
            .get(declaration.index())?
            .short_name
        {
            crate::resolve::results::EffectiveNameOutcome::Resolved(name) => {
                self.storage.symbol(name)
            }
            _ => None,
        }
    }

    /// KerML `escapedName()`: the effective name, or the short name when there is none, quoted
    /// unless it is a basic name.
    fn escaped_name(&self, declaration: DeclarationId) -> Option<String> {
        let name = self
            .effective_name(declaration)
            .or_else(|| self.effective_short_name(declaration))?;
        if valid_identifier(name) {
            return Some(name.to_owned());
        }
        let mut quoted = String::with_capacity(name.len() + 2);
        quoted.push('\'');
        for character in name.chars() {
            if matches!(character, '\'' | '\\') {
                quoted.push('\\');
            }
            quoted.push(character);
        }
        quoted.push('\'');
        Some(quoted)
    }

    /// KerML `deriveElementQualifiedName`. A top-level element is a member of its document's
    /// root namespace, which has no owner.
    fn normative_qualified_name(&self, declaration: DeclarationId, depth: usize) -> Option<String> {
        if depth > self.storage.declarations.len() || !self.is_owned_member(declaration) {
            return None;
        }
        let candidate = self.storage.declaration(declaration)?;
        // A name that an earlier owned member of the same namespace also has is not unique.
        if let Some(name) = self.effective_name(declaration) {
            let siblings = match candidate.owner {
                Some(owner) => self.child_declarations(owner).to_vec(),
                None => self
                    .documents
                    .document_declarations(candidate.document)
                    .iter()
                    .copied()
                    .filter(|other| {
                        self.storage
                            .declaration(*other)
                            .is_some_and(|other| other.owner.is_none())
                    })
                    .collect(),
            };
            let first = siblings
                .into_iter()
                .filter(|other| self.is_owned_member(*other))
                .find(|other| self.effective_name(*other) == Some(name));
            if first != Some(declaration) {
                return None;
            }
        }
        let escaped = self.escaped_name(declaration)?;
        match candidate.owner {
            None => Some(escaped),
            Some(owner) => {
                let qualified = self.normative_qualified_name(owner, depth + 1)?;
                Some(format!("{qualified}::{escaped}"))
            }
        }
    }

    /// `connectorEnd.ownedReferenceSubsetting->select(s | s <> null).subsettedFeature`, in end
    /// order. A dotted end subsets a feature chain that is not lowered as its own Feature.
    fn connector_related_features(
        &self,
        connector: DeclarationId,
    ) -> Result<Vec<DeclarationId>, ActionDerivedFactPrerequisite> {
        let mut related = Vec::new();
        for end in self.connector_ends(connector).iter() {
            match &end.endpoint {
                ConnectorEndpoint::Feature(RelationshipTarget::Resolved(target)) => {
                    related.extend(self.declaration_of(*target));
                }
                ConnectorEndpoint::FeatureChain { .. } => {
                    return Err(ActionDerivedFactPrerequisite::UnloweredFeatureChain);
                }
                ConnectorEndpoint::Feature(_) | ConnectorEndpoint::Unconnected => {}
            }
        }
        Ok(related)
    }

    /// `deriveConnectorDefaultFeaturingType`: of the featuring types (transitively) of the
    /// related features within which every related feature is featured, the first that no other
    /// such type is featured within.
    fn nearest_common_featuring_type(&self, related: &[DeclarationId]) -> Option<DeclarationId> {
        let closure = |feature: DeclarationId| {
            let mut seen = Vec::new();
            let mut pending = vec![feature];
            while let Some(current) = pending.pop() {
                for (featuring, _) in self.types.featuring_types(current).iter() {
                    if !seen.contains(featuring) {
                        seen.push(*featuring);
                        pending.push(*featuring);
                    }
                }
            }
            seen
        };
        let featured_within = |feature: DeclarationId, featuring: DeclarationId| {
            let types = closure(feature);
            types.is_empty() || types.contains(&featuring)
        };
        let mut common = Vec::new();
        for feature in related {
            for featuring in closure(*feature) {
                if !common.contains(&featuring)
                    && related
                        .iter()
                        .all(|other| featured_within(*other, featuring))
                {
                    common.push(featuring);
                }
            }
        }
        common.iter().copied().find(|candidate| {
            !common
                .iter()
                .any(|other| other != candidate && closure(*other).contains(candidate))
        })
    }

    /// The exact Actions derivation boundary. Canonical effective usages and the ordered argument
    /// sites guaranteed by assignment/for-loop lowering resolve here; other collections return
    /// their first unavailable canonical prerequisite rather than guessing.
    pub(crate) fn action_derived_fact(
        &self,
        symbol: SymbolId,
        collection: ActionDerivedFactCollection,
    ) -> QueryOutcome<ActionDerivedFactOutcome> {
        let declaration = match self.single_declaration(symbol) {
            Ok(value) => value,
            Err(outcome) => return outcome,
        };
        let Some(rule) = action_derived_fact_rule(collection) else {
            return self.resolved_outcome(ActionDerivedFactOutcome::Unsupported {
                prerequisite: ActionDerivedFactPrerequisite::RuleNotPublished,
            });
        };
        let _rule_id = rule.rule_id;
        if collection == ActionDerivedFactCollection::ActionDefinitionAction {
            let values = self.symbols(
                self.effective_usage_members(declaration)
                    .into_iter()
                    .filter(|member| {
                        self.storage
                            .declaration(*member)
                            .is_some_and(|member| is_action_usage_declaration(member.kind))
                    }),
            );
            return self.resolved_outcome(ActionDerivedFactOutcome::Values(values));
        }
        let source_kind = self
            .storage
            .declaration(declaration)
            .map(|value| value.kind);
        let argument_position = match (collection, source_kind) {
            (
                ActionDerivedFactCollection::AssignmentTargetArgument,
                Some(DeclarationKind::Assign),
            )
            | (ActionDerivedFactCollection::ForLoopSeqArgument, Some(DeclarationKind::ForLoop)) => {
                Some(1)
            }
            (
                ActionDerivedFactCollection::AssignmentValueExpression,
                Some(DeclarationKind::Assign),
            ) => Some(2),
            _ => None,
        };
        if let Some(position) = argument_position {
            return self.resolved_outcome(ActionDerivedFactOutcome::Arguments(
                vec![crate::ActionArgumentId {
                    action: symbol,
                    position,
                }]
                .into_boxed_slice(),
            ));
        }
        let action_parameter =
            |position| {
                self.symbols(self.child_declarations(declaration).iter().copied().filter(
                    |member| {
                        self.storage
                            .declaration_facts(*member)
                            .is_some_and(|facts| {
                                facts.rare().action_input_parameter_position == Some(position)
                            })
                    },
                ))
            };
        let expression_parameter = |position| {
            self.resolved_outcome(ActionDerivedFactOutcome::Arguments(
                vec![crate::ActionArgumentId {
                    action: symbol,
                    position,
                }]
                .into_boxed_slice(),
            ))
        };
        match (collection, source_kind) {
            (
                ActionDerivedFactCollection::UntilArgument,
                Some(DeclarationKind::While | DeclarationKind::Loop),
            ) => {
                if !action_parameter(3).is_empty() {
                    return expression_parameter(3);
                }
                return self.resolved_outcome(ActionDerivedFactOutcome::Arguments(Box::new([])));
            }
            (
                ActionDerivedFactCollection::TerminateOccurrenceArgument,
                Some(DeclarationKind::TerminateActionUsage),
            ) => return expression_parameter(1),
            (
                ActionDerivedFactCollection::SendPayloadArgument,
                Some(DeclarationKind::SendActionUsage),
            ) => return expression_parameter(1),
            (
                ActionDerivedFactCollection::SendSenderArgument,
                Some(DeclarationKind::SendActionUsage),
            ) => {
                if self
                    .storage
                    .declaration_facts(declaration)
                    .is_some_and(|facts| facts.send_has_sender_argument == Some(true))
                {
                    return expression_parameter(2);
                }
                return self.resolved_outcome(ActionDerivedFactOutcome::Arguments(Box::new([])));
            }
            (
                ActionDerivedFactCollection::SendReceiverArgument,
                Some(DeclarationKind::SendActionUsage),
            ) => {
                if self
                    .storage
                    .declaration_facts(declaration)
                    .is_some_and(|facts| facts.send_has_receiver_argument == Some(true))
                {
                    return expression_parameter(3);
                }
                return self.resolved_outcome(ActionDerivedFactOutcome::Arguments(Box::new([])));
            }
            (ActionDerivedFactCollection::IfArgument, Some(DeclarationKind::If))
            | (ActionDerivedFactCollection::WhileArgument, Some(DeclarationKind::While)) => {
                return expression_parameter(1);
            }
            (ActionDerivedFactCollection::IfThenAction, Some(DeclarationKind::If)) => {
                return self
                    .resolved_outcome(ActionDerivedFactOutcome::Values(action_parameter(2)));
            }
            (ActionDerivedFactCollection::IfElseAction, Some(DeclarationKind::If)) => {
                return self
                    .resolved_outcome(ActionDerivedFactOutcome::Values(action_parameter(3)));
            }
            (
                ActionDerivedFactCollection::LoopBodyAction,
                Some(DeclarationKind::While | DeclarationKind::Loop | DeclarationKind::ForLoop),
            ) => {
                return self
                    .resolved_outcome(ActionDerivedFactOutcome::Values(action_parameter(2)));
            }
            (
                ActionDerivedFactCollection::AcceptPayloadParameter,
                Some(DeclarationKind::AcceptActionUsage),
            ) => {
                return self.resolved_outcome(ActionDerivedFactOutcome::Parameters(
                    vec![crate::ActionInputParameterId {
                        action: symbol,
                        position: 1,
                    }]
                    .into_boxed_slice(),
                ));
            }
            (
                ActionDerivedFactCollection::AcceptPayloadArgument,
                Some(DeclarationKind::AcceptActionUsage),
            ) => {
                if self
                    .storage
                    .declaration_facts(declaration)
                    .is_some_and(|facts| facts.accept_has_payload_argument == Some(true))
                {
                    return expression_parameter(1);
                }
                return self.resolved_outcome(ActionDerivedFactOutcome::Arguments(Box::new([])));
            }
            (
                ActionDerivedFactCollection::AcceptReceiverArgument,
                Some(DeclarationKind::AcceptActionUsage),
            ) => {
                if self
                    .storage
                    .declaration_facts(declaration)
                    .is_some_and(|facts| facts.accept_has_receiver_argument == Some(true))
                {
                    return expression_parameter(2);
                }
                return self.resolved_outcome(ActionDerivedFactOutcome::Arguments(Box::new([])));
            }
            _ => {}
        }
        if collection == ActionDerivedFactCollection::AssignmentReferent {
            if source_kind != Some(DeclarationKind::Assign) {
                return self.resolved_outcome(ActionDerivedFactOutcome::OwnedMembershipMembers(
                    Box::new([]),
                ));
            }
            let Some(reference_id) = self
                .outgoing_reference_ids(declaration)
                .iter()
                .copied()
                .find(|reference_id| {
                    self.storage.references[reference_id.index()].kind
                        == ReferenceKind::AssignTarget
                })
            else {
                return self.resolved_outcome(ActionDerivedFactOutcome::OwnedMembershipMembers(
                    Box::new([]),
                ));
            };
            let target = match self.resolution.outcome(reference_id) {
                Some(ResolutionStatus::Resolved(target)) => target,
                Some(ResolutionStatus::Ambiguous(candidates)) => {
                    return self.query_outcome(QueryAnswer::Ambiguous(
                        self.resolution
                            .ambiguous_candidates(candidates)
                            .iter()
                            .filter_map(|candidate| {
                                self.symbol_id(*candidate).map(|member| {
                                    ActionDerivedFactOutcome::OwnedMembershipMembers(
                                        vec![crate::ActionOwnedMembershipMember {
                                            identity: crate::ActionOwnedMembershipId {
                                                action: symbol,
                                                position: 1,
                                            },
                                            kind: crate::ActionOwnedMembershipKind::Membership,
                                            member,
                                        }]
                                        .into_boxed_slice(),
                                    )
                                })
                            })
                            .collect::<Vec<_>>()
                            .into_boxed_slice(),
                    ));
                }
                Some(ResolutionStatus::Unsupported) => {
                    return self.query_outcome(QueryAnswer::Unsupported)
                }
                Some(ResolutionStatus::Unresolved) => {
                    return self.query_outcome(QueryAnswer::Unresolved)
                }
                Some(ResolutionStatus::NonConverged) | None => {
                    return self.query_outcome(QueryAnswer::Incomplete)
                }
            };
            let selects_referent = self
                .memberships
                .get(target)
                .is_some_and(|membership| membership.kind == MembershipKind::Feature)
                && self.storage.declaration(target).is_some_and(|target| {
                    !element_kind::element_kind(target.kind)
                        .conforms_to(crate::ElementKind::MetadataFeature)
                });
            let values = selects_referent
                .then(|| {
                    self.symbol_id(target)
                        .map(|member| crate::ActionOwnedMembershipMember {
                            identity: crate::ActionOwnedMembershipId {
                                action: symbol,
                                position: 1,
                            },
                            kind: crate::ActionOwnedMembershipKind::Membership,
                            member,
                        })
                })
                .flatten()
                .into_iter()
                .collect::<Vec<_>>()
                .into_boxed_slice();
            return self.resolved_outcome(ActionDerivedFactOutcome::OwnedMembershipMembers(values));
        }
        if collection == ActionDerivedFactCollection::ForLoopVariable {
            if source_kind != Some(DeclarationKind::ForLoop) {
                return self.resolved_outcome(ActionDerivedFactOutcome::Values(Box::new([])));
            }
            let values = self.symbols(self.child_declarations(declaration).iter().copied().filter(
                |member| {
                    self.storage
                        .declaration(*member)
                        .is_some_and(|member| member.kind == DeclarationKind::ForLoopVariable)
                        && self
                            .storage
                            .declaration_facts(*member)
                            .is_some_and(|facts| facts.owned_feature_position == Some(1))
                },
            ));
            return self.resolved_outcome(ActionDerivedFactOutcome::Values(values));
        }
        let first_owned_kind = |kind: DeclarationKind| {
            self.symbols_in_order(
                self.child_declarations(declaration)
                    .iter()
                    .copied()
                    .filter(|member| {
                        self.storage
                            .declaration(*member)
                            .is_some_and(|member| member.kind == kind)
                    })
                    .take(1),
            )
        };
        let state_subaction = |kind: crate::StateSubactionKind| {
            self.symbols_in_order(
                self.feature_members(declaration)
                    .into_iter()
                    .filter(|member| {
                        self.effective_membership_role(*member)
                            == Some(crate::MembershipRole::StateSubaction(kind))
                    })
                    .take(1),
            )
        };
        let usage_projection = |kinds: &[DeclarationKind]| {
            self.symbols(
                self.effective_usage_members(declaration)
                    .into_iter()
                    .filter(|member| {
                        self.storage
                            .declaration(*member)
                            .is_some_and(|member| kinds.contains(&member.kind))
                    }),
            )
        };
        match collection {
            ActionDerivedFactCollection::StateDefinitionEntryAction
                if source_kind == Some(DeclarationKind::StateDefinition) =>
            {
                self.resolved_outcome(ActionDerivedFactOutcome::Values(state_subaction(
                    crate::StateSubactionKind::Entry,
                )))
            }
            ActionDerivedFactCollection::StateDefinitionDoAction
                if source_kind == Some(DeclarationKind::StateDefinition) =>
            {
                self.resolved_outcome(ActionDerivedFactOutcome::Values(state_subaction(
                    crate::StateSubactionKind::Do,
                )))
            }
            ActionDerivedFactCollection::StateDefinitionExitAction
                if source_kind == Some(DeclarationKind::StateDefinition) =>
            {
                self.resolved_outcome(ActionDerivedFactOutcome::Values(state_subaction(
                    crate::StateSubactionKind::Exit,
                )))
            }
            ActionDerivedFactCollection::StateUsageEntryAction
                if matches!(
                    source_kind,
                    Some(DeclarationKind::StateUsage | DeclarationKind::ExhibitStateUsage)
                ) =>
            {
                self.resolved_outcome(ActionDerivedFactOutcome::Values(state_subaction(
                    crate::StateSubactionKind::Entry,
                )))
            }
            ActionDerivedFactCollection::StateUsageDoAction
                if matches!(
                    source_kind,
                    Some(DeclarationKind::StateUsage | DeclarationKind::ExhibitStateUsage)
                ) =>
            {
                self.resolved_outcome(ActionDerivedFactOutcome::Values(state_subaction(
                    crate::StateSubactionKind::Do,
                )))
            }
            ActionDerivedFactCollection::StateUsageExitAction
                if matches!(
                    source_kind,
                    Some(DeclarationKind::StateUsage | DeclarationKind::ExhibitStateUsage)
                ) =>
            {
                self.resolved_outcome(ActionDerivedFactOutcome::Values(state_subaction(
                    crate::StateSubactionKind::Exit,
                )))
            }
            ActionDerivedFactCollection::StateDefinitionState
                if source_kind == Some(DeclarationKind::StateDefinition) =>
            {
                self.resolved_outcome(ActionDerivedFactOutcome::Values(usage_projection(&[
                    DeclarationKind::StateUsage,
                    DeclarationKind::ExhibitStateUsage,
                ])))
            }
            ActionDerivedFactCollection::CalculationDefinitionCalculation
                if source_kind == Some(DeclarationKind::CalcDefinition) =>
            {
                // `calculation = action->selectByKind(CalculationUsage)`: case, analysis,
                // verification and use-case usages are CalculationUsages too.
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    self.symbols(
                        self.effective_usage_members(declaration)
                            .into_iter()
                            .filter(|member| {
                                self.storage.declaration(*member).is_some_and(|member| {
                                    element_kind::element_kind(member.kind)
                                        .conforms_to(sysml_contract::ElementKind::CalculationUsage)
                                })
                            }),
                    ),
                ))
            }
            ActionDerivedFactCollection::AllocationDefinitionAllocation
                if source_kind == Some(DeclarationKind::AllocationDefinition) =>
            {
                self.resolved_outcome(ActionDerivedFactOutcome::Values(usage_projection(&[
                    DeclarationKind::Allocate,
                ])))
            }
            ActionDerivedFactCollection::RenderingDefinitionRendering
                if source_kind == Some(DeclarationKind::RenderingDefinition) =>
            {
                self.resolved_outcome(ActionDerivedFactOutcome::Values(usage_projection(&[
                    DeclarationKind::RenderingUsage,
                ])))
            }
            ActionDerivedFactCollection::ViewDefinitionView
                if source_kind == Some(DeclarationKind::ViewDefinition) =>
            {
                self.resolved_outcome(ActionDerivedFactOutcome::Values(usage_projection(&[
                    DeclarationKind::ViewUsage,
                ])))
            }
            ActionDerivedFactCollection::ViewDefinitionViewRendering
                if source_kind == Some(DeclarationKind::ViewDefinition) =>
            {
                self.view_rendering_fact(symbol)
            }
            ActionDerivedFactCollection::ViewUsageViewRendering
                if source_kind == Some(DeclarationKind::ViewUsage) =>
            {
                self.view_rendering_fact(symbol)
            }
            ActionDerivedFactCollection::ViewDefinitionSatisfiedViewpoint
                if source_kind == Some(DeclarationKind::ViewDefinition) =>
            {
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    self.composite_viewpoint_usages(declaration),
                ))
            }
            ActionDerivedFactCollection::ViewUsageSatisfiedViewpoint
                if source_kind == Some(DeclarationKind::ViewUsage) =>
            {
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    self.composite_viewpoint_usages(declaration),
                ))
            }
            ActionDerivedFactCollection::PortDefinitionConjugatedPortDefinition
                if source_kind == Some(DeclarationKind::PortDefinition) =>
            {
                self.resolved_outcome(ActionDerivedFactOutcome::Values(first_owned_kind(
                    DeclarationKind::ConjugatedPortDefinition,
                )))
            }
            ActionDerivedFactCollection::FeatureCrossFeature
                if self
                    .memberships
                    .get(declaration)
                    .is_some_and(|membership| membership.kind == MembershipKind::Feature) =>
            {
                match crate::resolve::end_features::cross_feature_of_with_outgoing(
                    &self.storage,
                    &self.resolution.member_access_paths,
                    declaration,
                    self.outgoing_reference_ids(declaration),
                ) {
                    Ok(crate::resolve::end_features::CrossFeature::Resolved(target)) => {
                        let values = self.symbol_id(target).into_iter().collect::<Vec<_>>();
                        self.resolved_outcome(ActionDerivedFactOutcome::Values(
                            values.into_boxed_slice(),
                        ))
                    }
                    Ok(crate::resolve::end_features::CrossFeature::Absent) => {
                        self.resolved_outcome(ActionDerivedFactOutcome::Values(Box::new([])))
                    }
                    Ok(crate::resolve::end_features::CrossFeature::Unpublished) | Err(_) => {
                        self.query_outcome(QueryAnswer::Unresolved)
                    }
                }
            }
            ActionDerivedFactCollection::FeatureFeatureTarget
                if self
                    .memberships
                    .get(declaration)
                    .is_some_and(|membership| membership.kind == MembershipKind::Feature) =>
            {
                let chaining =
                    self.relationships_of_kinds(declaration, &[ReferenceKind::FeatureChaining]);
                match chaining.last().map(|relationship| &relationship.target) {
                    None => {
                        let values = self.symbol_id(declaration).into_iter().collect::<Vec<_>>();
                        self.resolved_outcome(ActionDerivedFactOutcome::Values(
                            values.into_boxed_slice(),
                        ))
                    }
                    Some(RelationshipTarget::Resolved(target)) => {
                        self.resolved_outcome(ActionDerivedFactOutcome::Values(Box::new([*target])))
                    }
                    Some(
                        RelationshipTarget::Unresolved
                        | RelationshipTarget::Ambiguous(_)
                        | RelationshipTarget::Unsupported,
                    ) => self.query_outcome(QueryAnswer::Unresolved),
                }
            }
            ActionDerivedFactCollection::FunctionResult
                if source_kind.is_some_and(|kind| {
                    element_kind::element_kind(kind)
                        .conforms_to(sysml_contract::ElementKind::Function)
                }) =>
            {
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    self.first_return_parameter(declaration),
                ))
            }
            ActionDerivedFactCollection::ExpressionResult
                if source_kind.is_some_and(|kind| {
                    element_kind::element_kind(kind)
                        .conforms_to(sysml_contract::ElementKind::Expression)
                }) =>
            {
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    self.first_return_parameter(declaration),
                ))
            }
            ActionDerivedFactCollection::BehaviorStep
                if source_kind.is_some_and(|kind| {
                    element_kind::element_kind(kind)
                        .conforms_to(sysml_contract::ElementKind::Behavior)
                }) =>
            {
                let members = self
                    .owned_feature_members(declaration)
                    .into_iter()
                    .chain(self.inherited_feature_members(declaration))
                    .filter(|member| {
                        self.storage.declaration(*member).is_some_and(|candidate| {
                            element_kind::element_kind(candidate.kind)
                                .conforms_to(sysml_contract::ElementKind::Step)
                        })
                    });
                self.resolved_outcome(ActionDerivedFactOutcome::Values(self.symbols(members)))
            }
            ActionDerivedFactCollection::MultiplicityRangeLowerBound
                if source_kind.is_some_and(|kind| {
                    element_kind::element_kind(kind)
                        .conforms_to(sysml_contract::ElementKind::MultiplicityRange)
                }) =>
            {
                let expressions = self.owned_expression_members(declaration);
                let values = if expressions.len() < 2 {
                    Vec::new()
                } else {
                    vec![expressions[0]]
                };
                self.resolved_outcome(ActionDerivedFactOutcome::Values(values.into_boxed_slice()))
            }
            ActionDerivedFactCollection::MultiplicityRangeUpperBound
                if source_kind.is_some_and(|kind| {
                    element_kind::element_kind(kind)
                        .conforms_to(sysml_contract::ElementKind::MultiplicityRange)
                }) =>
            {
                let expressions = self.owned_expression_members(declaration);
                let values = match expressions.as_ref() {
                    [] => Vec::new(),
                    [only] | [_, only, ..] => vec![*only],
                };
                self.resolved_outcome(ActionDerivedFactOutcome::Values(values.into_boxed_slice()))
            }
            ActionDerivedFactCollection::MultiplicityRangeBound
                if source_kind.is_some_and(|kind| {
                    element_kind::element_kind(kind)
                        .conforms_to(sysml_contract::ElementKind::MultiplicityRange)
                }) =>
            {
                let expressions = self.owned_expression_members(declaration);
                let values = match expressions.as_ref() {
                    [] => Vec::new(),
                    [upper] => vec![*upper],
                    [lower, upper, ..] => vec![*lower, *upper],
                };
                self.resolved_outcome(ActionDerivedFactOutcome::Values(values.into_boxed_slice()))
            }
            ActionDerivedFactCollection::ItemUsageItemDefinition
                if self
                    .declaration_conforms(declaration, sysml_contract::ElementKind::ItemUsage) =>
            {
                // `itemDefinition = occurrenceDefinition->selectByKind(Structure)`.
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    self.symbols(
                        self.usage_definitions(declaration, sysml_contract::ElementKind::Structure)
                            .into_iter(),
                    ),
                ))
            }
            ActionDerivedFactCollection::PartUsagePartDefinition
                if self
                    .declaration_conforms(declaration, sysml_contract::ElementKind::PartUsage) =>
            {
                // `itemDefinition->selectByKind(PartDefinition)`.
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    self.symbols(
                        self.usage_definitions(
                            declaration,
                            sysml_contract::ElementKind::PartDefinition,
                        )
                        .into_iter(),
                    ),
                ))
            }
            ActionDerivedFactCollection::OccurrenceUsageIndividualDefinition
                if self.declaration_conforms(
                    declaration,
                    sysml_contract::ElementKind::OccurrenceUsage,
                ) =>
            {
                // The first occurrence definition that is `individual`.
                let first = self
                    .usage_definitions(
                        declaration,
                        sysml_contract::ElementKind::OccurrenceDefinition,
                    )
                    .into_iter()
                    .find(|definition| {
                        self.storage
                            .declaration_facts(*definition)
                            .is_some_and(|facts| facts.modifiers.individual)
                    });
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    self.symbols(first.into_iter()),
                ))
            }
            ActionDerivedFactCollection::ConjugatedPortTypingPortDefinition
                if source_kind == Some(DeclarationKind::PortUsage) =>
            {
                // The ConjugatedPortTyping a port usage owns (`port p : ~P`) is authored as a
                // conjugated FeatureTyping of the original port definition, which is
                // `conjugatedPortDefinition.originalPortDefinition`.
                let originals = self
                    .storage
                    .references
                    .iter()
                    .enumerate()
                    .filter(|(_, reference)| {
                        reference.source == declaration
                            && reference.kind == ReferenceKind::FeatureTyping
                            && reference.flags.conjugated
                    })
                    .filter_map(|(index, _)| {
                        let reference = AuthoredReferenceId::from_index(index).ok()?;
                        match self.resolution.outcome(reference)? {
                            ResolutionStatus::Resolved(original) => Some(original),
                            _ => None,
                        }
                    })
                    .collect::<Vec<_>>();
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    self.symbols(originals.into_iter()),
                ))
            }
            ActionDerivedFactCollection::TransitionUsageSuccession
                if source_kind == Some(DeclarationKind::Transition) =>
            {
                // `ownedMember->selectByKind(Succession)->at(1)`.
                let first = self
                    .child_declarations(declaration)
                    .iter()
                    .copied()
                    .find(|member| {
                        self.storage.declaration(*member).is_some_and(|member| {
                            element_kind::element_kind(member.kind)
                                .conforms_to(sysml_contract::ElementKind::Succession)
                        })
                    });
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    self.symbols(first.into_iter()),
                ))
            }
            ActionDerivedFactCollection::TransitionUsageTarget
                if source_kind == Some(DeclarationKind::Transition) =>
            {
                // The succession's first target feature, when it is an ActionUsage. The
                // transition's `then` end is that target.
                let targets = self
                    .relationships_of_kinds(declaration, &[ReferenceKind::TransitionTarget])
                    .iter()
                    .filter_map(|relationship| match relationship.target {
                        RelationshipTarget::Resolved(target) => Some(target),
                        _ => None,
                    })
                    .take(1)
                    .filter(|target| {
                        self.declaration_of(*target).is_some_and(|target| {
                            self.declaration_conforms(
                                target,
                                sysml_contract::ElementKind::ActionUsage,
                            )
                        })
                    })
                    .collect::<Vec<_>>();
                self.resolved_outcome(ActionDerivedFactOutcome::Values(targets.into_boxed_slice()))
            }
            ActionDerivedFactCollection::TransitionUsageTriggerAction
                if source_kind == Some(DeclarationKind::Transition) =>
            {
                // The AcceptActionUsages owned through a `trigger` TransitionFeatureMembership.
                let triggers = self
                    .child_declarations(declaration)
                    .iter()
                    .copied()
                    .filter(|member| {
                        self.storage.declaration(*member).is_some_and(|candidate| {
                            element_kind::membership_role_with_trigger(
                                candidate.kind,
                                self.storage
                                    .declaration_facts(*member)
                                    .and_then(|facts| facts.is_trigger_action),
                            ) == Some(sysml_contract::MembershipRole::TransitionTriggerAction)
                        })
                    })
                    .collect::<Vec<_>>();
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    self.symbols_in_order(triggers.into_iter()),
                ))
            }
            ActionDerivedFactCollection::AssertConstraintUsageAssertedConstraint
                if source_kind == Some(DeclarationKind::AssertConstraintUsage) =>
            {
                // The referenced ConstraintUsage, or the usage itself when it references none.
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    self.referenced_feature_target_or_self(
                        declaration,
                        sysml_contract::ElementKind::ConstraintUsage,
                    ),
                ))
            }
            ActionDerivedFactCollection::EventOccurrenceUsageEventOccurrence
                if source_kind == Some(DeclarationKind::OccurrenceUsage)
                    && self
                        .storage
                        .declaration_facts(declaration)
                        .is_some_and(|facts| facts.modifiers.event) =>
            {
                // The referenced OccurrenceUsage, or the usage itself when it references none.
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    self.referenced_feature_target_or_self(
                        declaration,
                        sysml_contract::ElementKind::OccurrenceUsage,
                    ),
                ))
            }
            ActionDerivedFactCollection::VerificationCaseDefinitionVerifiedRequirement
                if source_kind == Some(DeclarationKind::VerificationCaseDefinition) =>
            {
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    self.verified_requirements(declaration),
                ))
            }
            ActionDerivedFactCollection::VerificationCaseUsageVerifiedRequirement
                if source_kind == Some(DeclarationKind::VerificationCaseUsage) =>
            {
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    self.verified_requirements(declaration),
                ))
            }
            ActionDerivedFactCollection::UseCaseDefinitionIncludedUseCase
                if source_kind == Some(DeclarationKind::UseCaseDefinition) =>
            {
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    self.included_use_cases(declaration),
                ))
            }
            ActionDerivedFactCollection::UseCaseUsageIncludedUseCase
                if source_kind == Some(DeclarationKind::UseCaseUsage) =>
            {
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    self.included_use_cases(declaration),
                ))
            }
            ActionDerivedFactCollection::ViewDefinitionViewCondition
                if source_kind == Some(DeclarationKind::ViewDefinition) =>
            {
                self.resolved_outcome(ActionDerivedFactOutcome::FilterConditions(
                    self.filter_conditions(symbol, declaration),
                ))
            }
            ActionDerivedFactCollection::ViewUsageViewCondition
                if source_kind == Some(DeclarationKind::ViewUsage) =>
            {
                self.resolved_outcome(ActionDerivedFactOutcome::FilterConditions(
                    self.filter_conditions(symbol, declaration),
                ))
            }
            ActionDerivedFactCollection::ElementIsLibraryElement => {
                // `libraryNamespace() <> null`: the element is, or is owned within, a library
                // package.
                let mut current = Some(declaration);
                let mut is_library = false;
                while let Some(id) = current {
                    let Some(candidate) = self.storage.declaration(id) else {
                        break;
                    };
                    if candidate.kind == DeclarationKind::LibraryPackage {
                        is_library = true;
                        break;
                    }
                    current = candidate.owner;
                }
                self.resolved_outcome(ActionDerivedFactOutcome::Flag(is_library))
            }
            ActionDerivedFactCollection::ElementName
            | ActionDerivedFactCollection::OwningMembershipOwnedMemberName
                if collection == ActionDerivedFactCollection::ElementName
                    || self.is_owned_member(declaration) =>
            {
                self.resolved_outcome(ActionDerivedFactOutcome::Text(
                    self.effective_name(declaration).map(Into::into),
                ))
            }
            ActionDerivedFactCollection::ElementShortName
            | ActionDerivedFactCollection::OwningMembershipOwnedMemberShortName
                if collection == ActionDerivedFactCollection::ElementShortName
                    || self.is_owned_member(declaration) =>
            {
                self.resolved_outcome(ActionDerivedFactOutcome::Text(
                    self.effective_short_name(declaration).map(Into::into),
                ))
            }
            ActionDerivedFactCollection::ElementQualifiedName => {
                self.resolved_outcome(ActionDerivedFactOutcome::Text(
                    self.normative_qualified_name(declaration, 0)
                        .map(String::into_boxed_str),
                ))
            }
            ActionDerivedFactCollection::ElementOwnedElement => {
                // `ownedRelationship.ownedRelatedElement`, in ownership order.
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    self.symbols_in_order(self.child_declarations(declaration).iter().copied()),
                ))
            }
            ActionDerivedFactCollection::ElementOwnedAnnotation => {
                // The Annotations the element owns that annotate it, each identified by the
                // annotating element it owns: only a relationship body owns such Annotations.
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    self.symbols_in_order(self.owned_annotating_elements(declaration).into_iter()),
                ))
            }
            ActionDerivedFactCollection::ElementOwningNamespace => {
                let owner = self
                    .storage
                    .declaration(declaration)
                    .and_then(|candidate| candidate.owner)
                    .filter(|_| self.is_owned_member(declaration));
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    self.symbols(owner.into_iter()),
                ))
            }
            ActionDerivedFactCollection::RelationshipRelatedElement
                if source_kind == Some(DeclarationKind::Dependency) =>
            {
                // `source->union(target)`: a Dependency's clients, then its suppliers.
                let values = self
                    .relationships_of_kinds(
                        declaration,
                        &[
                            ReferenceKind::DependencyClient,
                            ReferenceKind::DependencySupplier,
                        ],
                    )
                    .iter()
                    .filter_map(|relationship| match relationship.target {
                        RelationshipTarget::Resolved(target) => Some(target),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                self.resolved_outcome(ActionDerivedFactOutcome::Values(values.into_boxed_slice()))
            }
            ActionDerivedFactCollection::AnnotatingElementAnnotatedElement
                if Self::is_annotating_kind(source_kind) =>
            {
                // The annotated elements of its Annotations, else its owning namespace.
                let mut values = self.annotation_targets(declaration);
                if values.is_empty() {
                    values.extend(
                        self.storage
                            .declaration(declaration)
                            .and_then(|candidate| candidate.owner)
                            .and_then(|owner| self.symbol_id(owner)),
                    );
                }
                self.resolved_outcome(ActionDerivedFactOutcome::Values(values.into_boxed_slice()))
            }
            ActionDerivedFactCollection::AnnotatingElementAnnotation
                if Self::is_annotating_kind(source_kind) =>
            {
                // Its owning Annotation, then the Annotations it owns, each identified by the
                // element it annotates.
                let mut values = Vec::new();
                if self.is_owned_annotation(declaration) {
                    values.extend(
                        self.storage
                            .declaration(declaration)
                            .and_then(|candidate| candidate.owner)
                            .and_then(|owner| self.symbol_id(owner)),
                    );
                }
                values.extend(self.annotation_targets(declaration));
                self.resolved_outcome(ActionDerivedFactOutcome::Values(values.into_boxed_slice()))
            }
            ActionDerivedFactCollection::AnnotatingElementOwnedAnnotatingRelationship
                if Self::is_annotating_kind(source_kind) =>
            {
                // The Annotations it owns (`about`), each identified by the element it annotates.
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    self.annotation_targets(declaration).into_boxed_slice(),
                ))
            }
            ActionDerivedFactCollection::AnnotationOwnedAnnotatingElement
                if Self::is_annotating_kind(source_kind) =>
            {
                // The source identifies the Annotation that owns it, if any: that Annotation's
                // owned annotating element is the source itself.
                let values = self
                    .is_owned_annotation(declaration)
                    .then_some(declaration)
                    .into_iter();
                self.resolved_outcome(ActionDerivedFactOutcome::Values(self.symbols(values)))
            }
            ActionDerivedFactCollection::MembershipImportImportedElement
                if source_kind == Some(DeclarationKind::Import) =>
            {
                let values = self
                    .relationships_of_kinds(declaration, &[ReferenceKind::MembershipImport])
                    .iter()
                    .filter_map(|relationship| match relationship.target {
                        RelationshipTarget::Resolved(target) => Some(target),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                self.resolved_outcome(ActionDerivedFactOutcome::Values(values.into_boxed_slice()))
            }
            ActionDerivedFactCollection::NamespaceImportedMembership
                if source_kind.is_some_and(|kind| DeclarationDomain::Namespace.accepts(kind)) =>
            {
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    self.symbols(self.imported_members(declaration).into_iter()),
                ))
            }
            ActionDerivedFactCollection::NamespaceOwnedMembership
                if source_kind.is_some_and(|kind| DeclarationDomain::Namespace.accepts(kind)) =>
            {
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    self.symbols(self.owned_membership_elements(declaration).into_iter()),
                ))
            }
            ActionDerivedFactCollection::NamespaceMember
                if source_kind.is_some_and(|kind| DeclarationDomain::Namespace.accepts(kind)) =>
            {
                // `membership.memberElement`: owned, imported and, for a Type, inherited members.
                let mut members = self.owned_membership_elements(declaration);
                members.extend(self.imported_members(declaration));
                members.extend(self.inherited_feature_members(declaration));
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    self.symbols(members.into_iter()),
                ))
            }
            ActionDerivedFactCollection::PackageFilterCondition
                if matches!(
                    source_kind,
                    Some(DeclarationKind::Package | DeclarationKind::LibraryPackage)
                ) =>
            {
                self.resolved_outcome(ActionDerivedFactOutcome::FilterConditions(
                    self.filter_conditions(symbol, declaration),
                ))
            }
            ActionDerivedFactCollection::FeatureFeaturingType
                if self.declaration_conforms(declaration, sysml_contract::ElementKind::Feature) =>
            {
                // `featuring.type`, with the featuring types of a chain's first chaining
                // feature, as the canonical TypeFeaturing/FeatureChaining facts settle them.
                if self.types.featuring_requires_snapshots(declaration) {
                    return self.query_outcome(QueryAnswer::Unsupported);
                }
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    self.symbols_in_order(
                        self.types
                            .featuring_types(declaration)
                            .iter()
                            .map(|(featuring, _)| *featuring),
                    ),
                ))
            }
            ActionDerivedFactCollection::AssociationRelatedType
            | ActionDerivedFactCollection::AssociationSourceType
            | ActionDerivedFactCollection::AssociationTargetType
                if self.declaration_conforms(
                    declaration,
                    sysml_contract::ElementKind::Association,
                ) =>
            {
                // `associationEnd.type`: the most specific types of each end, in end order.
                let related = self
                    .feature_members(declaration)
                    .into_iter()
                    .filter(|member| self.is_end_feature(*member))
                    .flat_map(|end| self.usage_definitions(end, sysml_contract::ElementKind::Type))
                    .collect::<Vec<_>>();
                let values = match collection {
                    ActionDerivedFactCollection::AssociationSourceType => {
                        related.into_iter().take(1).collect()
                    }
                    ActionDerivedFactCollection::AssociationTargetType => {
                        related.into_iter().skip(1).collect()
                    }
                    _ => related,
                };
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    self.symbols_in_order(values.into_iter()),
                ))
            }
            ActionDerivedFactCollection::ConnectorRelatedFeature
            | ActionDerivedFactCollection::ConnectorSourceFeature
            | ActionDerivedFactCollection::ConnectorTargetFeature
            | ActionDerivedFactCollection::ConnectorDefaultFeaturingType
                if self
                    .declaration_conforms(declaration, sysml_contract::ElementKind::Connector) =>
            {
                let related = match self.connector_related_features(declaration) {
                    Ok(related) => related,
                    Err(prerequisite) => {
                        return self.resolved_outcome(ActionDerivedFactOutcome::Unsupported {
                            prerequisite,
                        })
                    }
                };
                let values = match collection {
                    ActionDerivedFactCollection::ConnectorSourceFeature => {
                        related.into_iter().take(1).collect()
                    }
                    ActionDerivedFactCollection::ConnectorTargetFeature => {
                        related.into_iter().skip(1).collect()
                    }
                    ActionDerivedFactCollection::ConnectorDefaultFeaturingType => self
                        .nearest_common_featuring_type(&related)
                        .into_iter()
                        .collect(),
                    _ => related,
                };
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    self.symbols_in_order(values.into_iter()),
                ))
            }
            ActionDerivedFactCollection::StepBehavior
                if self.declaration_conforms(declaration, sysml_contract::ElementKind::Step) =>
            {
                // `type->selectByKind(Behavior)`.
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    self.symbols_in_order(
                        self.usage_definitions(declaration, sysml_contract::ElementKind::Behavior)
                            .into_iter(),
                    ),
                ))
            }
            ActionDerivedFactCollection::LiteralExpressionIsModelLevelEvaluable
                if self.declaration_conforms(
                    declaration,
                    sysml_contract::ElementKind::LiteralExpression,
                ) =>
            {
                self.resolved_outcome(ActionDerivedFactOutcome::Flag(true))
            }
            ActionDerivedFactCollection::MetadataAccessExpressionReferencedElement
                if source_kind == Some(DeclarationKind::KermlMetadataAccessExpression) =>
            {
                // The member element of its first non-FeatureMembership membership: the element
                // its ElementReferenceMember names.
                let values = self
                    .relationships_of_kinds(declaration, &[ReferenceKind::MetadataAccessTarget])
                    .iter()
                    .filter_map(|relationship| match relationship.target {
                        RelationshipTarget::Resolved(target) => Some(target),
                        _ => None,
                    })
                    .take(1)
                    .collect::<Vec<_>>();
                self.resolved_outcome(ActionDerivedFactOutcome::Values(values.into_boxed_slice()))
            }
            ActionDerivedFactCollection::FeatureChainExpressionTargetFeature => {
                let values = self
                    .resolution
                    .feature_chain_expression_projections
                    .iter()
                    .filter(|projection| projection.expression == declaration)
                    .map(|projection| projection.target_feature);
                self.resolved_outcome(ActionDerivedFactOutcome::Values(self.symbols(values)))
            }
            ActionDerivedFactCollection::FeatureReferenceExpressionReferent => {
                let values = self
                    .resolution
                    .feature_reference_expression_projections
                    .iter()
                    .filter(|projection| projection.expression == declaration)
                    .map(|projection| projection.referent);
                self.resolved_outcome(ActionDerivedFactOutcome::Values(self.symbols(values)))
            }
            ActionDerivedFactCollection::InstantiationExpressionInstantiatedType => {
                // `instantiatedType()`: the Type a constructor or invocation instantiates.
                let constructed = self
                    .resolution
                    .constructor_expression_projections
                    .iter()
                    .filter(|projection| projection.expression == declaration)
                    .map(|projection| projection.instantiated_type);
                let invoked = self
                    .resolution
                    .invocation_expression_projections
                    .iter()
                    .filter(|projection| projection.expression == declaration)
                    .map(|projection| projection.instantiated_type);
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    self.symbols(constructed.chain(invoked)),
                ))
            }
            ActionDerivedFactCollection::FlowFlowEnd
            | ActionDerivedFactCollection::FlowSourceOutputFeature
            | ActionDerivedFactCollection::FlowTargetInputFeature
                if matches!(
                    source_kind,
                    Some(DeclarationKind::Flow | DeclarationKind::SuccessionFlow)
                ) =>
            {
                let ends = self
                    .child_declarations(declaration)
                    .iter()
                    .copied()
                    .filter(|member| {
                        self.storage
                            .declaration(*member)
                            .is_some_and(|member| member.kind == DeclarationKind::FlowEnd)
                    })
                    .collect::<Vec<_>>();
                // The first owned feature of the first or the second connector end.
                let end_feature = |position: usize| {
                    ends.get(position)
                        .and_then(|end| self.child_declarations(*end).first().copied())
                };
                let values = match collection {
                    ActionDerivedFactCollection::FlowSourceOutputFeature => {
                        end_feature(0).into_iter().collect()
                    }
                    ActionDerivedFactCollection::FlowTargetInputFeature => {
                        end_feature(1).into_iter().collect()
                    }
                    _ => ends,
                };
                self.resolved_outcome(ActionDerivedFactOutcome::Values(
                    self.symbols_in_order(values.into_iter()),
                ))
            }
            ActionDerivedFactCollection::StateDefinitionEntryAction
            | ActionDerivedFactCollection::StateDefinitionDoAction
            | ActionDerivedFactCollection::StateDefinitionExitAction
            | ActionDerivedFactCollection::StateUsageEntryAction
            | ActionDerivedFactCollection::StateUsageDoAction
            | ActionDerivedFactCollection::StateUsageExitAction
            | ActionDerivedFactCollection::StateDefinitionState
            | ActionDerivedFactCollection::CalculationDefinitionCalculation
            | ActionDerivedFactCollection::AllocationDefinitionAllocation
            | ActionDerivedFactCollection::RenderingDefinitionRendering
            | ActionDerivedFactCollection::ViewDefinitionView
            | ActionDerivedFactCollection::ViewDefinitionViewRendering
            | ActionDerivedFactCollection::ViewUsageViewRendering
            | ActionDerivedFactCollection::ViewDefinitionSatisfiedViewpoint
            | ActionDerivedFactCollection::ViewUsageSatisfiedViewpoint
            | ActionDerivedFactCollection::PortDefinitionConjugatedPortDefinition
            | ActionDerivedFactCollection::FeatureCrossFeature
            | ActionDerivedFactCollection::FeatureFeatureTarget
            | ActionDerivedFactCollection::FunctionResult
            | ActionDerivedFactCollection::ExpressionResult
            | ActionDerivedFactCollection::BehaviorStep
            | ActionDerivedFactCollection::MultiplicityRangeLowerBound
            | ActionDerivedFactCollection::MultiplicityRangeUpperBound
            | ActionDerivedFactCollection::MultiplicityRangeBound
            | ActionDerivedFactCollection::ItemUsageItemDefinition
            | ActionDerivedFactCollection::PartUsagePartDefinition
            | ActionDerivedFactCollection::OccurrenceUsageIndividualDefinition
            | ActionDerivedFactCollection::ConjugatedPortTypingPortDefinition
            | ActionDerivedFactCollection::TransitionUsageSuccession
            | ActionDerivedFactCollection::TransitionUsageTarget
            | ActionDerivedFactCollection::TransitionUsageTriggerAction
            | ActionDerivedFactCollection::AssertConstraintUsageAssertedConstraint
            | ActionDerivedFactCollection::EventOccurrenceUsageEventOccurrence
            | ActionDerivedFactCollection::VerificationCaseDefinitionVerifiedRequirement
            | ActionDerivedFactCollection::VerificationCaseUsageVerifiedRequirement
            | ActionDerivedFactCollection::UseCaseDefinitionIncludedUseCase
            | ActionDerivedFactCollection::UseCaseUsageIncludedUseCase
            | ActionDerivedFactCollection::ViewDefinitionViewCondition
            | ActionDerivedFactCollection::ViewUsageViewCondition
            | ActionDerivedFactCollection::ElementName
            | ActionDerivedFactCollection::ElementShortName
            | ActionDerivedFactCollection::RelationshipRelatedElement
            | ActionDerivedFactCollection::AnnotatingElementAnnotatedElement
            | ActionDerivedFactCollection::AnnotatingElementAnnotation
            | ActionDerivedFactCollection::AnnotatingElementOwnedAnnotatingRelationship
            | ActionDerivedFactCollection::AnnotationOwnedAnnotatingElement
            | ActionDerivedFactCollection::MembershipImportImportedElement
            | ActionDerivedFactCollection::NamespaceImportedMembership
            | ActionDerivedFactCollection::NamespaceMember
            | ActionDerivedFactCollection::NamespaceOwnedMembership
            | ActionDerivedFactCollection::OwningMembershipOwnedMemberName
            | ActionDerivedFactCollection::OwningMembershipOwnedMemberShortName
            | ActionDerivedFactCollection::PackageFilterCondition
            | ActionDerivedFactCollection::FeatureFeaturingType
            | ActionDerivedFactCollection::AssociationRelatedType
            | ActionDerivedFactCollection::AssociationSourceType
            | ActionDerivedFactCollection::AssociationTargetType
            | ActionDerivedFactCollection::ConnectorRelatedFeature
            | ActionDerivedFactCollection::ConnectorSourceFeature
            | ActionDerivedFactCollection::ConnectorTargetFeature
            | ActionDerivedFactCollection::ConnectorDefaultFeaturingType
            | ActionDerivedFactCollection::StepBehavior
            | ActionDerivedFactCollection::LiteralExpressionIsModelLevelEvaluable
            | ActionDerivedFactCollection::MetadataAccessExpressionReferencedElement
            | ActionDerivedFactCollection::FlowFlowEnd
            | ActionDerivedFactCollection::FlowSourceOutputFeature
            | ActionDerivedFactCollection::FlowTargetInputFeature => {
                self.resolved_outcome(ActionDerivedFactOutcome::Values(Box::new([])))
            }
            ActionDerivedFactCollection::TerminateOccurrenceArgument
            | ActionDerivedFactCollection::SendSenderArgument
            | ActionDerivedFactCollection::SendReceiverArgument
            | ActionDerivedFactCollection::SendPayloadArgument => {
                self.resolved_outcome(ActionDerivedFactOutcome::Arguments(Box::new([])))
            }
            ActionDerivedFactCollection::ActionDefinitionAction => unreachable!(),
            ActionDerivedFactCollection::AssignmentValueExpression
            | ActionDerivedFactCollection::AssignmentTargetArgument
            | ActionDerivedFactCollection::ForLoopSeqArgument => {
                self.resolved_outcome(ActionDerivedFactOutcome::Arguments(Box::new([])))
            }
            ActionDerivedFactCollection::AcceptPayloadArgument
            | ActionDerivedFactCollection::AcceptReceiverArgument
            | ActionDerivedFactCollection::WhileArgument
            | ActionDerivedFactCollection::UntilArgument
            | ActionDerivedFactCollection::IfArgument => {
                self.resolved_outcome(ActionDerivedFactOutcome::Arguments(Box::new([])))
            }
            ActionDerivedFactCollection::AcceptPayloadParameter => {
                self.resolved_outcome(ActionDerivedFactOutcome::Parameters(Box::new([])))
            }
            ActionDerivedFactCollection::LoopBodyAction
            | ActionDerivedFactCollection::IfThenAction
            | ActionDerivedFactCollection::IfElseAction => {
                self.resolved_outcome(ActionDerivedFactOutcome::Values(Box::new([])))
            }
            ActionDerivedFactCollection::AssignmentReferent => unreachable!(),
            ActionDerivedFactCollection::ForLoopVariable => unreachable!(),
        }
    }

    /// Decides the exact FeatureMembership TypeFeaturing implication from the canonical
    /// membership and effective TypeFeaturing facts. It deliberately does not inspect source
    /// spelling or reconstruct `isFeaturingType` downstream.
    pub(crate) fn type_featuring_check(
        &self,
        symbol: SymbolId,
        kind: TypeFeaturingCheckKind,
    ) -> QueryOutcome<TypeFeaturingCheckOutcome> {
        let declaration = match self.single_declaration(symbol) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        let Some(rule) = type_featuring_check_rule(kind) else {
            return self.resolved_outcome(TypeFeaturingCheckOutcome::Unsupported {
                prerequisite: TypeFeaturingCheckPrerequisite::RuleNotPublished,
            });
        };
        if rule.metaclass != "Feature" {
            return self.resolved_outcome(TypeFeaturingCheckOutcome::Unsupported {
                prerequisite: TypeFeaturingCheckPrerequisite::RuleNotPublished,
            });
        }
        let _normative_rule = rule.rule_id;
        if self.types.featuring_requires_snapshots(declaration) {
            return self.resolved_outcome(TypeFeaturingCheckOutcome::Unsupported {
                prerequisite: TypeFeaturingCheckPrerequisite::VariableFeatureSnapshots,
            });
        }
        if !self
            .memberships
            .get(declaration)
            .is_some_and(|membership| membership.kind == MembershipKind::Feature)
        {
            return self.resolved_outcome(TypeFeaturingCheckOutcome::Unsupported {
                prerequisite: TypeFeaturingCheckPrerequisite::FeatureMembershipFacts,
            });
        }
        let outcome = if self.types.featuring_types(declaration).is_empty() {
            TypeFeaturingCheckOutcome::Violated
        } else {
            TypeFeaturingCheckOutcome::Satisfied
        };
        self.resolved_outcome(outcome)
    }

    /// Returns the first unpublished canonical input for one exact specialization predicate.
    ///
    /// The resolver owns generic authored and implied specialization facts, but no predicate in
    /// this group can be discharged just because such an edge exists: each selects an endpoint,
    /// applicability role, or library anchor that remains a separate fact boundary.
    pub(crate) fn specialization_check(
        &self,
        kind: SpecializationCheckKind,
    ) -> QueryOutcome<SpecializationCheckOutcome> {
        let Some(rule) = specialization_check_rule(kind) else {
            return self.resolved_outcome(SpecializationCheckOutcome::Unsupported {
                prerequisite: SpecializationCheckPrerequisite::RuleNotPublished,
            });
        };
        let _normative_rule = (rule.rule_id, rule.metaclass);
        if kind == SpecializationCheckKind::OccurrenceDefinitionMultiplicity {
            let mut violated = false;
            let mut unresolved = false;
            for (index, (declaration, facts)) in self
                .storage
                .declarations
                .iter()
                .zip(self.storage.declaration_facts.iter())
                .enumerate()
            {
                if !crate::model::metaclass::is_occurrence_definition(declaration.kind)
                    || !facts.modifiers.individual
                {
                    continue;
                }
                let Some(multiplicity) = self
                    .storage
                    .individual_multiplicity(DeclarationId(index as u32))
                else {
                    violated = true;
                    continue;
                };
                let Some(crate::resolve::implied::LibrarySpecializationAnchor::Resolved(anchor)) =
                    self.resolution
                        .library_specialization_anchors
                        .outcome(rule.rule_id)
                else {
                    unresolved = true;
                    continue;
                };
                match self.conformance(
                    multiplicity,
                    *anchor,
                    SpecializationScope::AnySpecialization,
                ) {
                    Conformance::Conforms => {}
                    Conformance::DoesNotConform => violated = true,
                    Conformance::Indeterminate(_) => unresolved = true,
                }
            }
            return self.resolved_outcome(if violated {
                SpecializationCheckOutcome::Violated
            } else if unresolved {
                SpecializationCheckOutcome::Unresolved
            } else {
                SpecializationCheckOutcome::Satisfied
            });
        }
        if kind == SpecializationCheckKind::FeatureCrossing {
            let outcome = if self
                .storage
                .declaration_facts
                .iter()
                .filter_map(|facts| facts.rare().cross_feature_projection)
                .all(|projection| projection.cross_feature == projection.owned_cross_feature)
            {
                SpecializationCheckOutcome::Satisfied
            } else {
                SpecializationCheckOutcome::Violated
            };
            return self.resolved_outcome(outcome);
        }
        if kind == SpecializationCheckKind::FeatureOwnedCrossFeature {
            let mut outcome = SpecializationCheckOutcome::Satisfied;
            'owners: for (index, facts) in self.storage.declaration_facts.iter().enumerate() {
                let Some(projection) = facts.rare().cross_feature_projection else {
                    continue;
                };
                let Ok(owner) = DeclarationId::from_index(index) else {
                    return self.resolved_outcome(SpecializationCheckOutcome::Unresolved);
                };
                for (owner_type, _) in self.types.effective_types(owner) {
                    match self.conformance(
                        projection.owned_cross_feature,
                        *owner_type,
                        SpecializationScope::AnySpecialization,
                    ) {
                        Conformance::Conforms => {}
                        Conformance::DoesNotConform => {
                            outcome = SpecializationCheckOutcome::Violated;
                            break 'owners;
                        }
                        Conformance::Indeterminate(_) => {
                            outcome = SpecializationCheckOutcome::Unresolved;
                            break 'owners;
                        }
                    }
                }
            }
            return self.resolved_outcome(outcome);
        }
        if kind == SpecializationCheckKind::FeatureValuation {
            let mut outcome = SpecializationCheckOutcome::Satisfied;
            for value in self.storage.feature_values.iter() {
                match crate::resolve::implied::feature_valuation_specialization_applies(
                    &self.storage,
                    value,
                ) {
                    Ok(false) => continue,
                    Err(_) => {
                        outcome = SpecializationCheckOutcome::Unresolved;
                        break;
                    }
                    Ok(true) => {}
                }
                match self.conformance(
                    value.declaration,
                    value.result,
                    SpecializationScope::AnySpecialization,
                ) {
                    Conformance::Conforms => {}
                    Conformance::DoesNotConform => {
                        outcome = SpecializationCheckOutcome::Violated;
                        break;
                    }
                    Conformance::Indeterminate(_) => {
                        outcome = SpecializationCheckOutcome::Unresolved;
                        break;
                    }
                }
            }
            return self.resolved_outcome(outcome);
        }
        if kind == SpecializationCheckKind::MetadataFeatureSemantic {
            if matches!(
                self.resolution.semantic_metadata_projection_status,
                crate::resolve::results::SemanticMetadataProjectionStatus::Unresolved
            ) {
                return self.resolved_outcome(SpecializationCheckOutcome::Unresolved);
            }
            let outcome =
                if self
                    .resolution
                    .semantic_metadata_projections
                    .iter()
                    .all(|projection| {
                        matches!(
                            self.conformance(
                                projection.annotated_element,
                                projection.specialization_target,
                                SpecializationScope::AnySpecialization,
                            ),
                            Conformance::Conforms
                        )
                    })
                {
                    SpecializationCheckOutcome::Satisfied
                } else {
                    SpecializationCheckOutcome::Violated
                };
            return self.resolved_outcome(outcome);
        }
        if matches!(
            kind,
            SpecializationCheckKind::SelectExpressionResult
                | SpecializationCheckKind::IndexExpressionResult
        ) {
            let (operator_kind, status) = match kind {
                SpecializationCheckKind::SelectExpressionResult => (
                    crate::lower::facts::OperatorExpressionKind::Select,
                    self.resolution.select_expression_projection_status,
                ),
                SpecializationCheckKind::IndexExpressionResult => (
                    crate::lower::facts::OperatorExpressionKind::Index,
                    self.resolution.index_expression_projection_status,
                ),
                _ => unreachable!(),
            };
            if matches!(
                status,
                crate::resolve::results::ExpressionArgumentProjectionStatus::Unresolved
            ) {
                return self.resolved_outcome(SpecializationCheckOutcome::Unresolved);
            }
            let mut outcome = SpecializationCheckOutcome::Satisfied;
            for operator in self
                .storage
                .operator_expressions
                .iter()
                .filter(|operator| operator.kind == operator_kind)
            {
                let Some(argument) = self.storage.expression_arguments.iter().find(|argument| {
                    argument.expression == operator.expression && argument.ordinal == 0
                }) else {
                    outcome = SpecializationCheckOutcome::Unresolved;
                    break;
                };
                if operator_kind == crate::lower::facts::OperatorExpressionKind::Index {
                    let Some(crate::resolve::implied::LibrarySpecializationAnchor::Resolved(array)) =
                        self.resolution.index_expression_array_anchor.as_ref()
                    else {
                        outcome = SpecializationCheckOutcome::Unresolved;
                        break;
                    };
                    match self.conformance(
                        argument.result,
                        *array,
                        SpecializationScope::AnySpecialization,
                    ) {
                        Conformance::Conforms => continue,
                        Conformance::DoesNotConform => {}
                        Conformance::Indeterminate(_) => {
                            outcome = SpecializationCheckOutcome::Unresolved;
                            break;
                        }
                    }
                }
                match self.conformance(
                    operator.result,
                    argument.result,
                    SpecializationScope::AnySpecialization,
                ) {
                    Conformance::Conforms => {}
                    Conformance::DoesNotConform => {
                        outcome = SpecializationCheckOutcome::Violated;
                        break;
                    }
                    Conformance::Indeterminate(_) => {
                        outcome = SpecializationCheckOutcome::Unresolved;
                        break;
                    }
                }
            }
            return self.resolved_outcome(outcome);
        }
        if kind == SpecializationCheckKind::ConstructorExpressionResult {
            if matches!(
                self.resolution.constructor_expression_projection_status,
                crate::resolve::results::ConstructorExpressionProjectionStatus::Unresolved
            ) {
                return self.resolved_outcome(SpecializationCheckOutcome::Unresolved);
            }
            let mut outcome = SpecializationCheckOutcome::Satisfied;
            for constructor in self.resolution.constructor_expression_projections.iter() {
                match self.conformance(
                    constructor.result,
                    constructor.instantiated_type,
                    SpecializationScope::AnySpecialization,
                ) {
                    Conformance::Conforms => {}
                    Conformance::DoesNotConform => {
                        outcome = SpecializationCheckOutcome::Violated;
                        break;
                    }
                    Conformance::Indeterminate(_) => {
                        outcome = SpecializationCheckOutcome::Unresolved;
                        break;
                    }
                }
            }
            return self.resolved_outcome(outcome);
        }
        if kind == SpecializationCheckKind::ConstructorExpression {
            if matches!(
                self.resolution.constructor_expression_specialization_status,
                crate::resolve::results::ConstructorExpressionSpecializationStatus::Unresolved
            ) {
                return self.resolved_outcome(SpecializationCheckOutcome::Unresolved);
            }
            let Some(crate::resolve::implied::LibrarySpecializationAnchor::Resolved(anchor)) =
                self.resolution.constructor_expression_anchor.as_ref()
            else {
                return self.resolved_outcome(SpecializationCheckOutcome::Unresolved);
            };
            let mut outcome = SpecializationCheckOutcome::Satisfied;
            for constructor in self.storage.constructor_expressions.iter() {
                match self.conformance(
                    constructor.expression,
                    *anchor,
                    SpecializationScope::AnySpecialization,
                ) {
                    Conformance::Conforms => {}
                    Conformance::DoesNotConform => {
                        outcome = SpecializationCheckOutcome::Violated;
                        break;
                    }
                    Conformance::Indeterminate(_) => {
                        outcome = SpecializationCheckOutcome::Unresolved;
                        break;
                    }
                }
            }
            return self.resolved_outcome(outcome);
        }
        if kind == SpecializationCheckKind::FeatureChainExpressionResult {
            if matches!(
                self.resolution
                    .feature_chain_expression_specialization_status,
                crate::resolve::results::FeatureChainExpressionSpecializationStatus::Unresolved
            ) {
                return self.resolved_outcome(SpecializationCheckOutcome::Unresolved);
            }
            let mut outcome = SpecializationCheckOutcome::Satisfied;
            for chain in self.resolution.feature_chain_expression_projections.iter() {
                let structurally_complete =
                    self.storage
                        .declaration(chain.result)
                        .is_some_and(|declaration| declaration.owner == Some(chain.expression))
                        && self
                            .storage
                            .declaration(chain.input_parameter)
                            .is_some_and(|declaration| declaration.owner == Some(chain.expression))
                        && self.storage.declaration(chain.source_target).is_some_and(
                            |declaration| declaration.owner == Some(chain.input_parameter),
                        )
                        && self
                            .storage
                            .declaration(chain.subsetting_chain)
                            .is_some_and(|declaration| declaration.owner == Some(chain.expression))
                        && self.storage.declaration(chain.target_feature).is_some();
                if !structurally_complete {
                    outcome = SpecializationCheckOutcome::Unresolved;
                    break;
                }
                match self.conformance(
                    chain.result,
                    chain.subsetting_chain,
                    SpecializationScope::FeatureSpecialization,
                ) {
                    Conformance::Conforms => {}
                    Conformance::DoesNotConform => {
                        outcome = SpecializationCheckOutcome::Violated;
                        break;
                    }
                    Conformance::Indeterminate(_) => {
                        outcome = SpecializationCheckOutcome::Unresolved;
                        break;
                    }
                }
            }
            return self.resolved_outcome(outcome);
        }
        if kind == SpecializationCheckKind::FeatureReferenceExpressionResult {
            if matches!(
                self.resolution.feature_reference_expression_status,
                crate::resolve::results::FeatureReferenceExpressionSpecializationStatus::Unresolved
            ) {
                return self.resolved_outcome(SpecializationCheckOutcome::Unresolved);
            }
            let mut outcome = SpecializationCheckOutcome::Satisfied;
            for expression in self
                .resolution
                .feature_reference_expression_projections
                .iter()
            {
                if self
                    .storage
                    .declaration(expression.result)
                    .is_none_or(|result| result.owner != Some(expression.expression))
                {
                    outcome = SpecializationCheckOutcome::Unresolved;
                    break;
                }
                match self.conformance(
                    expression.result,
                    expression.referent,
                    SpecializationScope::FeatureSpecialization,
                ) {
                    Conformance::Conforms => {}
                    Conformance::DoesNotConform => {
                        outcome = SpecializationCheckOutcome::Violated;
                        break;
                    }
                    Conformance::Indeterminate(_) => {
                        outcome = SpecializationCheckOutcome::Unresolved;
                        break;
                    }
                }
            }
            return self.resolved_outcome(outcome);
        }
        if matches!(
            kind,
            SpecializationCheckKind::InvocationExpression
                | SpecializationCheckKind::InvocationExpressionBehaviorResult
        ) {
            if matches!(
                self.resolution.invocation_expression_projection_status,
                crate::resolve::results::InvocationExpressionProjectionStatus::Unresolved
            ) {
                return self.resolved_outcome(SpecializationCheckOutcome::Unresolved);
            }
            let mut outcome = SpecializationCheckOutcome::Satisfied;
            for invocation in self.resolution.invocation_expression_projections.iter() {
                let source = if kind == SpecializationCheckKind::InvocationExpression {
                    invocation.expression
                } else {
                    if invocation.instantiated_type_kind.is_function() {
                        continue;
                    }
                    invocation.result
                };
                match self.conformance(
                    source,
                    invocation.instantiated_type,
                    SpecializationScope::AnySpecialization,
                ) {
                    Conformance::Conforms => {}
                    Conformance::DoesNotConform => {
                        outcome = SpecializationCheckOutcome::Violated;
                        break;
                    }
                    Conformance::Indeterminate(_) => {
                        outcome = SpecializationCheckOutcome::Unresolved;
                        break;
                    }
                }
            }
            return self.resolved_outcome(outcome);
        }
        if matches!(
            kind,
            SpecializationCheckKind::DecisionNodeOutgoingSuccession
                | SpecializationCheckKind::MergeNodeIncomingSuccession
        ) {
            use crate::resolve::results::SuccessionEndpointSubsettingKind;
            use crate::resolve::results::SuccessionEndpointSubsettingStatus;

            let (projection_kind, status, endpoint_kind) = match kind {
                SpecializationCheckKind::DecisionNodeOutgoingSuccession => (
                    SuccessionEndpointSubsettingKind::DecisionOutgoing,
                    self.resolution.decision_outgoing_subsetting_status,
                    crate::model::DeclarationKind::Decide,
                ),
                SpecializationCheckKind::MergeNodeIncomingSuccession => (
                    SuccessionEndpointSubsettingKind::MergeIncoming,
                    self.resolution.merge_incoming_subsetting_status,
                    crate::model::DeclarationKind::Merge,
                ),
                _ => unreachable!(),
            };
            if status == SuccessionEndpointSubsettingStatus::Unresolved {
                return self.resolved_outcome(SpecializationCheckOutcome::Unresolved);
            }
            let mut outcome = SpecializationCheckOutcome::Satisfied;
            for projection in self
                .resolution
                .succession_endpoint_subsetting_projections
                .iter()
                .filter(|projection| projection.kind == projection_kind)
            {
                let structurally_complete = self
                    .storage
                    .declaration(projection.succession)
                    .is_some_and(|declaration| {
                        declaration.kind == crate::model::DeclarationKind::Succession
                    })
                    && self
                        .storage
                        .declaration(projection.endpoint)
                        .is_some_and(|declaration| declaration.kind == endpoint_kind)
                    && self
                        .storage
                        .declaration(projection.subsetting_target)
                        .is_some();
                if !structurally_complete {
                    outcome = SpecializationCheckOutcome::Unresolved;
                    break;
                }
                match self.conformance(
                    projection.succession,
                    projection.subsetting_target,
                    SpecializationScope::FeatureSpecialization,
                ) {
                    Conformance::Conforms => {}
                    Conformance::DoesNotConform => {
                        outcome = SpecializationCheckOutcome::Violated;
                        break;
                    }
                    Conformance::Indeterminate(_) => {
                        outcome = SpecializationCheckOutcome::Unresolved;
                        break;
                    }
                }
            }
            return self.resolved_outcome(outcome);
        }
        if kind == SpecializationCheckKind::TransitionUsagePayload {
            if self.resolution.transition_payload_subsetting_status
                == crate::resolve::results::TransitionPayloadSubsettingStatus::Unresolved
            {
                return self.resolved_outcome(SpecializationCheckOutcome::Unresolved);
            }
            let mut outcome = SpecializationCheckOutcome::Satisfied;
            for projection in self
                .resolution
                .transition_payload_subsetting_projections
                .iter()
            {
                let structurally_complete = self
                    .storage
                    .declaration(projection.transition)
                    .is_some_and(|declaration| {
                        declaration.kind == crate::model::DeclarationKind::Transition
                    })
                    && self
                        .storage
                        .declaration(projection.transition_payload_parameter)
                        .is_some_and(|declaration| {
                            declaration.kind == crate::model::DeclarationKind::ParameterUsage
                                && declaration.owner == Some(projection.transition)
                        })
                    && self
                        .storage
                        .declaration(projection.trigger_action)
                        .is_some_and(|declaration| {
                            declaration.kind == crate::model::DeclarationKind::AcceptActionUsage
                                && declaration.owner == Some(projection.transition)
                        })
                    && self
                        .storage
                        .declaration(projection.trigger_payload_parameter)
                        .is_some_and(|declaration| {
                            declaration.kind == crate::model::DeclarationKind::ParameterUsage
                                && declaration.owner == Some(projection.trigger_action)
                        });
                if !structurally_complete {
                    outcome = SpecializationCheckOutcome::Unresolved;
                    break;
                }
                match self.conformance(
                    projection.transition_payload_parameter,
                    projection.trigger_payload_parameter,
                    SpecializationScope::FeatureSpecialization,
                ) {
                    Conformance::Conforms => {}
                    Conformance::DoesNotConform => {
                        outcome = SpecializationCheckOutcome::Violated;
                        break;
                    }
                    Conformance::Indeterminate(_) => {
                        outcome = SpecializationCheckOutcome::Unresolved;
                        break;
                    }
                }
            }
            return self.resolved_outcome(outcome);
        }
        if kind == SpecializationCheckKind::TransitionUsageSuccessionSource {
            if self.resolution.transition_succession_source_status
                == crate::resolve::results::TransitionSuccessionSourceStatus::Unresolved
            {
                return self.resolved_outcome(SpecializationCheckOutcome::Unresolved);
            }
            let mut outcome = SpecializationCheckOutcome::Satisfied;
            for projection in self
                .resolution
                .transition_succession_source_projections
                .iter()
            {
                let structurally_complete =
                    self.storage
                        .declaration(projection.transition)
                        .is_some_and(|declaration| {
                            declaration.kind == crate::model::DeclarationKind::Transition
                        })
                        && self.storage.declaration(projection.succession).is_some_and(
                            |declaration| {
                                declaration.kind == crate::model::DeclarationKind::Succession
                                    && declaration.owner == Some(projection.transition)
                            },
                        );
                if !structurally_complete {
                    outcome = SpecializationCheckOutcome::Unresolved;
                    break;
                }
                if projection.transition_source != projection.succession_source {
                    outcome = SpecializationCheckOutcome::Violated;
                    break;
                }
            }
            return self.resolved_outcome(outcome);
        }
        if kind == SpecializationCheckKind::TransitionUsageTransitionFeature {
            use crate::lower::facts::TransitionFeatureRole;
            use crate::resolve::results::TransitionFeatureSpecializationStatus;

            if self.resolution.transition_feature_specialization_status
                == TransitionFeatureSpecializationStatus::Unresolved
            {
                return self.resolved_outcome(SpecializationCheckOutcome::Unresolved);
            }
            let mut outcome = SpecializationCheckOutcome::Satisfied;
            for projection in self
                .resolution
                .transition_feature_specialization_projections
                .iter()
            {
                let structurally_complete =
                    self.storage
                        .declaration(projection.transition)
                        .is_some_and(|declaration| {
                            declaration.kind == crate::model::DeclarationKind::Transition
                        })
                        && self.storage.declaration(projection.feature).is_some_and(
                            |declaration| {
                                declaration.owner == Some(projection.transition)
                            && match projection.role {
                                TransitionFeatureRole::Trigger => {
                                    declaration.kind
                                        == crate::model::DeclarationKind::AcceptActionUsage
                                }
                                TransitionFeatureRole::Guard => {
                                    declaration.kind
                                        == crate::model::DeclarationKind::KermlBooleanExpression
                                }
                                TransitionFeatureRole::Effect => declaration.kind.is_action_usage(),
                            }
                            },
                        )
                        && self
                            .storage
                            .declaration(projection.library_anchor)
                            .is_some();
                if !structurally_complete {
                    outcome = SpecializationCheckOutcome::Unresolved;
                    break;
                }
                match self.conformance(
                    projection.feature,
                    projection.library_anchor,
                    SpecializationScope::FeatureSpecialization,
                ) {
                    Conformance::Conforms => {}
                    Conformance::DoesNotConform => {
                        outcome = SpecializationCheckOutcome::Violated;
                        break;
                    }
                    Conformance::Indeterminate(_) => {
                        outcome = SpecializationCheckOutcome::Unresolved;
                        break;
                    }
                }
            }
            return self.resolved_outcome(outcome);
        }
        if matches!(
            kind,
            SpecializationCheckKind::StateUsageExclusiveState
                | SpecializationCheckKind::StateUsageSubstate
                | SpecializationCheckKind::TransitionUsageAction
                | SpecializationCheckKind::TransitionUsageState
                | SpecializationCheckKind::FeatureSuboccurrence
                | SpecializationCheckKind::FeaturePortion
                | SpecializationCheckKind::FeatureSubobject
                | SpecializationCheckKind::OccurrenceUsageSuboccurrence
        ) {
            return self.resolved_outcome(self.library_role_specialization_check(kind));
        }
        if matches!(
            kind,
            SpecializationCheckKind::UsageVariationDefinition
                | SpecializationCheckKind::UsageVariationUsage
        ) {
            let owner_is_usage = kind == SpecializationCheckKind::UsageVariationUsage;
            let mut outcome = SpecializationCheckOutcome::Satisfied;
            for (index, declaration) in self.storage.declarations.iter().enumerate() {
                if !is_usage_declaration(declaration.kind) {
                    continue;
                }
                let Ok(usage) = DeclarationId::from_index(index) else {
                    return self.resolved_outcome(SpecializationCheckOutcome::Unresolved);
                };
                if self.effective_membership_role(usage) != Some(crate::MembershipRole::Variant) {
                    continue;
                }
                let Some(owner) = declaration.owner else {
                    outcome = SpecializationCheckOutcome::Unresolved;
                    break;
                };
                let Some(owner_declaration) = self.storage.declaration(owner) else {
                    outcome = SpecializationCheckOutcome::Unresolved;
                    break;
                };
                if is_usage_declaration(owner_declaration.kind) != owner_is_usage
                    || !self.is_variation(owner)
                {
                    continue;
                }
                match self.conformance(usage, owner, SpecializationScope::AnySpecialization) {
                    Conformance::Conforms => {}
                    Conformance::DoesNotConform => {
                        outcome = if self.specialization_hierarchy_is_unsettled(usage) {
                            SpecializationCheckOutcome::Unresolved
                        } else {
                            SpecializationCheckOutcome::Violated
                        };
                        break;
                    }
                    Conformance::Indeterminate(_) => {
                        outcome = SpecializationCheckOutcome::Unresolved;
                        break;
                    }
                }
            }
            return self.resolved_outcome(outcome);
        }
        let prerequisite = match kind {
            SpecializationCheckKind::FeatureCrossing => unreachable!("handled above"),
            SpecializationCheckKind::FeatureOwnedCrossFeature => unreachable!("handled above"),
            SpecializationCheckKind::FeaturePortion
            | SpecializationCheckKind::FeatureSubobject
            | SpecializationCheckKind::FeatureSuboccurrence => unreachable!("handled above"),
            SpecializationCheckKind::FeatureValuation => unreachable!("handled above"),
            SpecializationCheckKind::MetadataFeatureSemantic => unreachable!("handled above"),
            SpecializationCheckKind::ConnectorObject => {
                SpecializationCheckPrerequisite::ConnectorAssociationProjectionAndLibraryAnchor
            }
            SpecializationCheckKind::StepOwnedPerformance
            | SpecializationCheckKind::StepSubperformance => {
                SpecializationCheckPrerequisite::StepOwnershipTypingAndLibraryAnchor
            }
            SpecializationCheckKind::SelectExpressionResult
            | SpecializationCheckKind::IndexExpressionResult => unreachable!("handled above"),
            SpecializationCheckKind::ConstructorExpressionResult => unreachable!("handled above"),
            SpecializationCheckKind::ConstructorExpression => unreachable!("handled above"),
            SpecializationCheckKind::FeatureChainExpressionResult => unreachable!("handled above"),
            SpecializationCheckKind::FeatureReferenceExpressionResult => {
                unreachable!("handled above")
            }
            SpecializationCheckKind::InvocationExpressionBehaviorResult => {
                unreachable!("handled above")
            }
            SpecializationCheckKind::InvocationExpression => {
                SpecializationCheckPrerequisite::InvocationInstantiatedType
            }
            SpecializationCheckKind::MergeNodeIncomingSuccession
            | SpecializationCheckKind::DecisionNodeOutgoingSuccession => {
                unreachable!("handled above")
            }
            SpecializationCheckKind::StateUsageExclusiveState
            | SpecializationCheckKind::StateUsageSubstate
            | SpecializationCheckKind::TransitionUsageAction
            | SpecializationCheckKind::TransitionUsageState => unreachable!("handled above"),
            SpecializationCheckKind::TransitionUsagePayload => unreachable!("handled above"),
            SpecializationCheckKind::TransitionUsageSuccessionSource => {
                unreachable!("handled above")
            }
            SpecializationCheckKind::TransitionUsageTransitionFeature => {
                unreachable!("handled above")
            }
            SpecializationCheckKind::IncludeUseCase => {
                SpecializationCheckPrerequisite::UseCaseOwnerAndLibraryAnchor
            }
            SpecializationCheckKind::UsageVariationDefinition
            | SpecializationCheckKind::UsageVariationUsage => unreachable!("handled above"),
            SpecializationCheckKind::OccurrenceDefinitionMultiplicity
            | SpecializationCheckKind::OccurrenceUsageSuboccurrence => {
                unreachable!("handled above")
            }
        };
        self.resolved_outcome(SpecializationCheckOutcome::Unsupported { prerequisite })
    }

    /// `specializesFromLibrary(anchor)` for every occupant of the roles `kind` constrains, read
    /// from the same occupant derivation that synthesized the implied edges.
    fn library_role_specialization_check(
        &self,
        kind: SpecializationCheckKind,
    ) -> SpecializationCheckOutcome {
        use crate::resolve::role_specializations::library_specialization_role_occupants;

        let Ok(occupants) =
            library_specialization_role_occupants(&self.storage, &self.resolution.outcomes)
        else {
            return SpecializationCheckOutcome::Unresolved;
        };
        if occupants.transitions_unsettled
            && matches!(
                kind,
                SpecializationCheckKind::TransitionUsageAction
                    | SpecializationCheckKind::TransitionUsageState
            )
        {
            return SpecializationCheckOutcome::Unresolved;
        }
        if occupants.features_unsettled
            && matches!(
                kind,
                SpecializationCheckKind::FeatureSuboccurrence
                    | SpecializationCheckKind::FeaturePortion
                    | SpecializationCheckKind::FeatureSubobject
                    | SpecializationCheckKind::OccurrenceUsageSuboccurrence
            )
        {
            return SpecializationCheckOutcome::Unresolved;
        }
        let anchors = &self
            .resolution
            .library_specialization_anchors
            .specialization_roles;
        let mut outcome = SpecializationCheckOutcome::Satisfied;
        for occupant in occupants
            .occupants
            .iter()
            .filter(|occupant| occupant.role.check() == kind)
        {
            let LibrarySpecializationAnchor::Resolved(anchor) = anchors.anchor(occupant.role)
            else {
                return SpecializationCheckOutcome::Unresolved;
            };
            if occupant.source == *anchor {
                continue;
            }
            match self.conformance(
                occupant.source,
                *anchor,
                SpecializationScope::FeatureSpecialization,
            ) {
                Conformance::Conforms => {}
                Conformance::DoesNotConform => outcome = SpecializationCheckOutcome::Violated,
                Conformance::Indeterminate(_) => return SpecializationCheckOutcome::Unresolved,
            }
        }
        outcome
    }

    /// Projects the exact `deriveElementOwner` result from the canonical declaration ownership
    /// fact. The query neither reads source text nor follows rendered qualified names.
    pub(crate) fn derived_element_owner(
        &self,
        symbol: SymbolId,
    ) -> QueryOutcome<DerivedElementOwner> {
        let declaration = match self.single_declaration(symbol) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        let Some(rule) = element_derived_owner_rule() else {
            return self.query_outcome(QueryAnswer::Unsupported);
        };
        if rule.metaclass != "Element" || rule.kind != ElementDerivedOwnerKind::Owner {
            return self.query_outcome(QueryAnswer::Unsupported);
        }
        let _rule_id = rule.rule_id;
        let value = self
            .storage
            .declaration(declaration)
            .and_then(|declaration| declaration.owner)
            .and_then(|owner| self.symbol_id(owner))
            .map_or(DerivedElementOwner::NoOwner, DerivedElementOwner::Owner);
        self.resolved_outcome(value)
    }

    /// Projects one exact Root Element documentation-form derivation from canonical
    /// documentation records. It does not inspect source syntax or recreate ownership paths.
    pub(crate) fn element_derived_documentation(
        &self,
        symbol: SymbolId,
        collection: ElementDerivedDocumentationCollection,
    ) -> QueryOutcome<Box<[Documentation]>> {
        let declaration = match self.single_declaration(symbol) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        let Some(rule) = element_derived_documentation_rule(collection) else {
            return self.query_outcome(QueryAnswer::Unsupported);
        };
        if rule.metaclass != "Element" {
            return self.query_outcome(QueryAnswer::Unsupported);
        }
        let _rule_id = rule.rule_id;
        let form = match collection {
            ElementDerivedDocumentationCollection::Documentation => {
                InspectionAnnotationForm::Documentation
            }
            ElementDerivedDocumentationCollection::TextualRepresentation => {
                InspectionAnnotationForm::TextualRepresentation
            }
        };
        let values = self
            .documentation(declaration)
            .into_vec()
            .into_iter()
            .filter(|documentation| documentation.form == form)
            .collect::<Vec<_>>()
            .into_boxed_slice();
        self.resolved_outcome(values)
    }

    /// Projects one exact Namespace element-valued derivation from settled declaration ownership
    /// and membership facts. It neither traverses rendered names nor turns compact membership
    /// records into a second relationship store.
    pub(crate) fn namespace_derived_elements(
        &self,
        symbol: SymbolId,
        collection: NamespaceDerivedElementCollection,
    ) -> QueryOutcome<Box<[SymbolId]>> {
        let declaration = match self.single_declaration(symbol) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        let Some(rule) = namespace_derived_element_rule(collection) else {
            return self.query_outcome(QueryAnswer::Unsupported);
        };
        if rule.metaclass != "Namespace"
            || self
                .storage
                .declaration(declaration)
                .is_none_or(|value| !DeclarationDomain::Namespace.accepts(value.kind))
        {
            return self.query_outcome(QueryAnswer::Unsupported);
        }
        let _rule_id = rule.rule_id;
        let values = self.symbols(
            self.storage
                .declarations
                .iter()
                .enumerate()
                .filter_map(|(index, candidate_declaration)| {
                    let candidate = DeclarationId::from_index(index).ok()?;
                    (candidate != declaration && candidate_declaration.owner == Some(declaration))
                        .then_some(candidate)
                })
                .filter(|candidate| match collection {
                    NamespaceDerivedElementCollection::OwnedMember => self
                        .memberships
                        .get(*candidate)
                        .is_some_and(|membership| membership.kind == MembershipKind::Owning),
                    NamespaceDerivedElementCollection::OwnedImport => self
                        .storage
                        .declaration(*candidate)
                        .is_some_and(|candidate| candidate.kind == DeclarationKind::Import),
                }),
        );
        self.resolved_outcome(values)
    }

    /// Projects `ViewUsage::exposedElement` from owned expose members and effective filters.
    /// Namespace exposes expand their importable members; the target namespace itself is not an
    /// exposed element merely because it is the reference's resolution target.
    pub(crate) fn view_exposed_elements(
        &self,
        symbol: SymbolId,
    ) -> QueryOutcome<ViewExposedElements> {
        let view = match self.single_declaration(symbol) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        if self
            .storage
            .declaration(view)
            .is_none_or(|value| value.kind != DeclarationKind::ViewUsage)
        {
            return self.query_outcome(QueryAnswer::Unsupported);
        }

        let mut candidates = std::collections::BTreeSet::new();
        let mut namespaces = std::collections::BTreeSet::new();
        let mut obstacles = std::collections::BTreeSet::new();
        for exposure in self
            .child_declarations(view)
            .iter()
            .copied()
            .filter(|candidate| {
                self.storage
                    .declaration(*candidate)
                    .is_some_and(|value| value.kind == DeclarationKind::Expose)
            })
        {
            let Some(exposure_symbol) = self.symbol_id(exposure) else {
                return self.query_outcome(QueryAnswer::Unsupported);
            };
            let references = self
                .outgoing_reference_ids(exposure)
                .iter()
                .copied()
                .filter(|reference| {
                    self.storage.references[reference.index()].kind == ReferenceKind::ViewExpose
                })
                .collect::<Vec<_>>();
            let [reference_id] = references.as_slice() else {
                obstacles.insert(ViewExposureObstacle::ExposureUnsupported {
                    exposure: exposure_symbol,
                });
                continue;
            };
            let reference = &self.storage.references[reference_id.index()];
            if reference.flags.filtered {
                obstacles.insert(ViewExposureObstacle::ExposureUnsupported {
                    exposure: exposure_symbol,
                });
                continue;
            }
            match self.resolution.outcome(*reference_id) {
                // Every Type is a Namespace, so `vehicle::*` on a part usage exposes its members
                // just as `Catalog::*` does on a package. An alias target is not expanded here.
                Some(ResolutionStatus::Resolved(target))
                    if self
                        .storage
                        .declaration(target)
                        .is_none_or(|value| value.kind == DeclarationKind::Alias)
                        && (reference.flags.wildcard || reference.flags.recursive) =>
                {
                    obstacles.insert(ViewExposureObstacle::ExposureUnsupported {
                        exposure: exposure_symbol,
                    });
                }
                Some(ResolutionStatus::Resolved(target)) if reference.flags.wildcard => {
                    namespaces.extend(self.symbol_id(target));
                    self.collect_exposed_namespace_members(
                        target,
                        reference.flags.recursive,
                        &mut candidates,
                    );
                }
                Some(ResolutionStatus::Resolved(target)) => {
                    candidates.insert(target);
                    if reference.flags.recursive {
                        namespaces.extend(self.symbol_id(target));
                        self.collect_exposed_namespace_members(target, true, &mut candidates);
                    }
                }
                Some(ResolutionStatus::Ambiguous(range)) => {
                    let values = range
                        .slice(&self.resolution.ambiguous_candidates)
                        .unwrap_or_default()
                        .iter()
                        .filter_map(|candidate| self.symbol_id(*candidate))
                        .collect::<Vec<_>>()
                        .into_boxed_slice();
                    obstacles.insert(ViewExposureObstacle::ExposureAmbiguous {
                        exposure: exposure_symbol,
                        candidates: values,
                    });
                }
                Some(ResolutionStatus::Unresolved) => {
                    obstacles.insert(ViewExposureObstacle::ExposureUnresolved {
                        exposure: exposure_symbol,
                    });
                }
                Some(ResolutionStatus::Unsupported | ResolutionStatus::NonConverged) | None => {
                    obstacles.insert(ViewExposureObstacle::ExposureUnsupported {
                        exposure: exposure_symbol,
                    });
                }
            }
        }

        let mut elements = Vec::new();
        for candidate in candidates {
            let Some(candidate_symbol) = self.symbol_id(candidate) else {
                continue;
            };
            match self.view_selection(symbol, candidate_symbol).answer {
                QueryAnswer::Resolved(selection) => match selection.outcome {
                    ViewSelectionOutcome::Included => elements.push(candidate_symbol),
                    ViewSelectionOutcome::Excluded => {}
                    ViewSelectionOutcome::Indeterminate(selection_obstacles) => {
                        for obstacle in selection_obstacles {
                            obstacles.insert(match obstacle {
                                ViewSelectionObstacle::UnresolvedPredicate => {
                                    ViewExposureObstacle::FilterUnresolved {
                                        candidate: candidate_symbol,
                                    }
                                }
                                ViewSelectionObstacle::AmbiguousPredicate(predicates) => {
                                    ViewExposureObstacle::FilterAmbiguous {
                                        candidate: candidate_symbol,
                                        predicates,
                                    }
                                }
                                ViewSelectionObstacle::UnsupportedPredicate => {
                                    ViewExposureObstacle::FilterUnsupported {
                                        candidate: candidate_symbol,
                                    }
                                }
                            });
                        }
                    }
                },
                QueryAnswer::Unresolved => {
                    obstacles.insert(ViewExposureObstacle::FilterUnresolved {
                        candidate: candidate_symbol,
                    });
                }
                QueryAnswer::Ambiguous(_)
                | QueryAnswer::Unsupported
                | QueryAnswer::Recovery
                | QueryAnswer::Incomplete => {
                    obstacles.insert(ViewExposureObstacle::FilterUnsupported {
                        candidate: candidate_symbol,
                    });
                }
            }
        }
        self.resolved_outcome(ViewExposedElements {
            view: symbol,
            elements: elements.into_boxed_slice(),
            namespaces: namespaces
                .into_iter()
                .collect::<Vec<_>>()
                .into_boxed_slice(),
            obstacles: obstacles.into_iter().collect::<Vec<_>>().into_boxed_slice(),
        })
    }

    /// The visible members of a Namespace: its public owned members (an unauthored visibility is
    /// public), plus its public imports. Every Type is a Namespace, so this covers
    /// `vehicle::*` on a part usage as well as `Catalog::*` on a package. A recursive expose
    /// descends into each such member. Inherited memberships are not expanded: through the
    /// library specialization chain they would expose every standard feature of `Part`.
    fn collect_exposed_namespace_members(
        &self,
        target: DeclarationId,
        recursive: bool,
        into: &mut std::collections::BTreeSet<DeclarationId>,
    ) {
        let exposable = |member: DeclarationId| self.memberships.is_public(member);
        let mut pending = vec![target];
        let mut visited = std::collections::BTreeSet::new();
        while let Some(namespace) = pending.pop() {
            if !visited.insert(namespace) {
                continue;
            }
            for (_, imported) in self.exported_imports.entries_for_owner(Some(namespace)) {
                into.extend(imported.iter().copied());
            }
            for (_, named) in self.direct_names.entries_for_owner(Some(namespace)) {
                for member in named.iter().copied().filter(|member| exposable(*member)) {
                    into.insert(member);
                    if recursive {
                        pending.push(member);
                    }
                }
            }
        }
    }

    /// Projects `deriveNamespaceImportImportedElement` for every direct authored NamespaceImport
    /// owned by a Namespace. The concrete grammar gives an import no authorable name, so the
    /// owner-scoped result carries its canonical identity rather than asking callers to infer one
    /// from rendered source. Each value retains the same typed target outcome as inspection.
    pub(crate) fn namespace_import_derived_elements(
        &self,
        symbol: SymbolId,
    ) -> QueryOutcome<Box<[NamespaceImportDerivedElement]>> {
        let namespace = match self.single_declaration(symbol) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        let Some(rule) = namespace_import_derived_element_rule() else {
            return self.query_outcome(QueryAnswer::Unsupported);
        };
        if rule.metaclass != "NamespaceImport"
            || rule.kind != NamespaceImportDerivedElementKind::ImportedElement
            || self
                .storage
                .declaration(namespace)
                .is_none_or(|value| !DeclarationDomain::Namespace.accepts(value.kind))
        {
            return self.query_outcome(QueryAnswer::Unsupported);
        }
        let _rule_id = rule.rule_id;
        let mut values = Vec::new();
        // The namespace's own members, from the settled owner->member index.
        for import in self.child_declarations(namespace).iter().copied() {
            if self
                .storage
                .declaration(import)
                .is_none_or(|declaration| declaration.kind != DeclarationKind::Import)
            {
                continue;
            }
            let relationships =
                self.relationships_of_kinds(import, &[ReferenceKind::NamespaceImport]);
            let relationship = match relationships.as_ref() {
                [] => continue,
                [relationship] => relationship,
                _ => return self.query_outcome(QueryAnswer::Unsupported),
            };
            let Some(import) = self.symbol_id(import) else {
                return self.query_outcome(QueryAnswer::Unsupported);
            };
            values.push(NamespaceImportDerivedElement {
                import,
                relationship: relationship.clone(),
            });
        }
        values.sort_by_key(|left| left.import);
        self.resolved_outcome(values.into_boxed_slice())
    }

    pub(crate) fn requirement_usage_typing(
        &self,
        symbol: SymbolId,
    ) -> QueryOutcome<RequirementUsageTyping> {
        let declaration = match self.single_declaration(symbol) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        if self.storage.declaration(declaration).is_none_or(|value| {
            !matches!(
                value.kind,
                DeclarationKind::RequirementUsage | DeclarationKind::ObjectiveRequirement
            )
        }) {
            return self.query_outcome(QueryAnswer::Unsupported);
        }
        let relationships = self.relationships(declaration);
        let mut typings = relationships
            .iter()
            .filter(|relationship| relationship.kind == "featureTyping");
        let value = match (typings.next(), typings.next()) {
            (None, _) => RequirementUsageTyping::Missing,
            (Some(_), Some(_)) => {
                let candidates = self
                    .types
                    .direct_types(declaration)
                    .iter()
                    .filter_map(|(target, _)| self.symbol_id(*target))
                    .collect::<Vec<_>>();
                RequirementUsageTyping::Ambiguous(candidates.into_boxed_slice())
            }
            (Some(relationship), None) => match &relationship.target {
                RelationshipTarget::Resolved(target) => {
                    let target_is_requirement_definition =
                        self.declaration_of(*target).is_some_and(|target| {
                            self.storage.declaration(target).is_some_and(|declaration| {
                                declaration.kind == DeclarationKind::RequirementDefinition
                            })
                        });
                    if target_is_requirement_definition {
                        RequirementUsageTyping::Resolved(TypeReference {
                            symbol: *target,
                            provenance: relationship.provenance,
                        })
                    } else {
                        RequirementUsageTyping::Unsupported
                    }
                }
                RelationshipTarget::Ambiguous(values) => {
                    RequirementUsageTyping::Ambiguous(values.clone())
                }
                RelationshipTarget::Unresolved => RequirementUsageTyping::Unresolved,
                RelationshipTarget::Unsupported => RequirementUsageTyping::Unsupported,
            },
        };
        self.resolved_outcome(value)
    }

    pub(crate) fn satisfy_relationships(&self) -> QueryOutcome<Box<[SatisfyRelationship]>> {
        // A dotted operand (`by a.b`) is walked hop by hop; with every hop resolved it is
        // published as the chain, otherwise it reports the chain's status like a plain reference.
        let feature_chain = |reference: AuthoredReferenceId| -> Option<SatisfyEndpoint> {
            let authored = self.storage.references.get(reference.index())?;
            if !authored.flags.dotted {
                return None;
            }
            let path = self
                .resolution
                .member_access_paths
                .get(&reference)?
                .iter()
                .map(|status| match status {
                    ResolutionStatus::Resolved(target) => self.symbol_id(*target),
                    _ => None,
                })
                .collect::<Option<Box<[SymbolId]>>>()?;
            (!path.is_empty()).then(|| SatisfyEndpoint::FeatureChain {
                path,
                authored: self.authored_path(authored.path).into(),
            })
        };
        let plain_endpoint = |reference: Option<AuthoredReferenceId>| match reference
            .as_ref()
            .and_then(|reference| self.resolution.outcome(*reference))
        {
            Some(ResolutionStatus::Resolved(target)) => self
                .symbol_id(target)
                .map(SatisfyEndpoint::Resolved)
                .unwrap_or(SatisfyEndpoint::Unresolved),
            Some(ResolutionStatus::Ambiguous(candidates)) => SatisfyEndpoint::Ambiguous(
                self.resolution
                    .ambiguous_candidates(candidates)
                    .iter()
                    .filter_map(|candidate| self.symbol_id(*candidate))
                    .collect(),
            ),
            Some(ResolutionStatus::Unsupported) => SatisfyEndpoint::Unsupported,
            Some(ResolutionStatus::Unresolved) | Some(ResolutionStatus::NonConverged) => {
                SatisfyEndpoint::Unresolved
            }
            None => SatisfyEndpoint::Unsupported,
        };
        let endpoint = |reference: Option<AuthoredReferenceId>| {
            if let Some(chain) = reference.and_then(feature_chain) {
                return chain;
            }
            plain_endpoint(reference)
        };
        let mut values = self
            .storage
            .declarations
            .iter()
            .enumerate()
            .filter_map(|(index, declaration)| {
                let document = self.storage.document(declaration.document)?;
                if document.role != SourceRole::Workspace
                    || declaration.kind != DeclarationKind::Satisfy
                {
                    return None;
                }
                let id = DeclarationId::from_index(index).ok()?;
                let requirement = self
                    .storage
                    .references
                    .iter()
                    .enumerate()
                    .find(|(_, value)| {
                        value.source == id && value.kind == ReferenceKind::SatisfySource
                    })
                    .and_then(|(index, _)| AuthoredReferenceId::from_index(index).ok());
                let satisfying = self
                    .storage
                    .references
                    .iter()
                    .enumerate()
                    .find(|(_, value)| {
                        value.source == id && value.kind == ReferenceKind::SatisfyTarget
                    })
                    .and_then(|(index, _)| AuthoredReferenceId::from_index(index).ok());
                let facts = self.storage.declaration_facts(id)?;
                let identity = self.symbol_id(id)?;
                Some(SatisfyRelationship {
                    identity,
                    // Only the declaration form (`satisfy requirement r : R by x`) has no
                    // `SatisfySource`: the reference form always names one. There the satisfy
                    // usage is itself the satisfied requirement usage (8.4.17.3).
                    requirement: match requirement {
                        Some(_) => endpoint(requirement),
                        None => SatisfyEndpoint::Resolved(identity),
                    },
                    satisfying_element: endpoint(satisfying),
                    polarity: if facts.negated.unwrap_or(false) {
                        SatisfyPolarity::NotSatisfied
                    } else {
                        SatisfyPolarity::Satisfied
                    },
                    provenance: RelationshipProvenance::Authored,
                    location: self.source_location(id)?,
                })
            })
            .collect::<Vec<_>>();
        values.sort_by(|left, right| {
            self.document_order(left.location.document, right.location.document)
                .then_with(|| left.location.range.cmp(&right.location.range))
                .then_with(|| left.identity.cmp(&right.identity))
        });
        self.resolved_outcome(values.into_boxed_slice())
    }

    /// Every workspace requirement derivation (the `RequirementDerivation` domain library): a
    /// connection usage conforming to `DerivationConnections::Derivation` -- by `#derivation`
    /// metadata (its `SemanticMetadata` `baseType`) or by typing -- with its ends classified by
    /// what they specialize. Without the library in the publication there are no derivations.
    pub(crate) fn derivation_relationships(&self) -> QueryOutcome<Box<[DerivationRelationship]>> {
        let anchor = |name: &str| -> Option<DeclarationId> {
            match self.resolve_qualifier_scopes(None, name).ok()?.as_slice() {
                [declaration] => Some(*declaration),
                _ => None,
            }
        };
        let (Some(derivation), Some(original), Some(derived)) = (
            anchor("DerivationConnections::Derivation"),
            anchor("DerivationConnections::originalRequirements"),
            anchor("DerivationConnections::derivedRequirements"),
        ) else {
            return self.resolved_outcome(Box::default());
        };
        let conforms = |specific: DeclarationId, general: DeclarationId| {
            self.conformance(specific, general, SpecializationScope::AnySpecialization)
                == Conformance::Conforms
        };
        let target = |target: &RelationshipTarget| match target {
            RelationshipTarget::Resolved(symbol) => DerivationEndpoint::Resolved(*symbol),
            RelationshipTarget::Ambiguous(candidates) => {
                DerivationEndpoint::Ambiguous(candidates.clone())
            }
            RelationshipTarget::Unresolved => DerivationEndpoint::Unresolved,
            RelationshipTarget::Unsupported => DerivationEndpoint::Unsupported,
        };
        let endpoint = |endpoint: &ConnectorEndpoint| match endpoint {
            ConnectorEndpoint::Feature(value) => target(value),
            ConnectorEndpoint::FeatureChain {
                terminal,
                authored,
                path,
                ..
            } => path
                .iter()
                .map(|hop| match hop {
                    RelationshipTarget::Resolved(symbol) => Some(*symbol),
                    _ => None,
                })
                .collect::<Option<Box<[SymbolId]>>>()
                .filter(|path| !path.is_empty())
                .map(|path| DerivationEndpoint::FeatureChain {
                    path,
                    authored: authored.clone(),
                })
                .unwrap_or_else(|| match target(terminal) {
                    // A chain with a failed interior hop has no settled terminal either.
                    DerivationEndpoint::Resolved(_) => DerivationEndpoint::Unresolved,
                    other => other,
                }),
            ConnectorEndpoint::Unconnected => DerivationEndpoint::Unresolved,
        };
        let mut values = self
            .storage
            .declarations
            .iter()
            .enumerate()
            .filter_map(|(index, declaration)| {
                if declaration.kind != DeclarationKind::ConnectionUsage {
                    return None;
                }
                let id = DeclarationId::from_index(index).ok()?;
                if !conforms(id, derivation) {
                    return None;
                }
                let kind = connector_kind(declaration.kind)?;
                let connector = self.project_connector(id, declaration, kind)?;
                let (mut originals, mut deriveds, mut unclassified) =
                    (Vec::new(), Vec::new(), Vec::new());
                for end in connector.ends.iter() {
                    let role = end
                        .declaration
                        .and_then(|symbol| self.declaration_of(symbol));
                    let value = endpoint(&end.endpoint);
                    match role {
                        Some(end) if conforms(end, original) => originals.push(value),
                        Some(end) if conforms(end, derived) => deriveds.push(value),
                        _ => unclassified.push(value),
                    }
                }
                Some(DerivationRelationship {
                    identity: connector.identity,
                    original: originals.into_boxed_slice(),
                    derived: deriveds.into_boxed_slice(),
                    unclassified: unclassified.into_boxed_slice(),
                    provenance: RelationshipProvenance::Authored,
                    location: connector.location,
                })
            })
            .collect::<Vec<_>>();
        values.sort_by(|left, right| {
            self.document_order(left.location.document, right.location.document)
                .then_with(|| left.location.range.cmp(&right.location.range))
                .then_with(|| left.identity.cmp(&right.identity))
        });
        self.resolved_outcome(values.into_boxed_slice())
    }

    /// The publication-owned paired endpoints of every workspace-authored binding connector.
    ///
    /// `BindingConnectorIndex` is assembled at the barrier from the two directional reference
    /// slots. This projection only converts its settled declaration identities into public ones;
    /// it never searches references, so it cannot pair ends from distinct authored statements.
    pub(crate) fn binding_connectors(&self) -> QueryOutcome<Box<[BindingConnector]>> {
        let endpoint = |endpoint: &binding::BindingEndpointFact| match endpoint {
            binding::BindingEndpointFact::Resolved(target) => self
                .symbol_id(*target)
                .map(BindingEndpoint::Resolved)
                .unwrap_or(BindingEndpoint::Unresolved),
            binding::BindingEndpointFact::Ambiguous(candidates) => BindingEndpoint::Ambiguous(
                candidates
                    .iter()
                    .filter_map(|candidate| self.symbol_id(*candidate))
                    .collect(),
            ),
            binding::BindingEndpointFact::Unresolved => BindingEndpoint::Unresolved,
            binding::BindingEndpointFact::Unsupported => BindingEndpoint::Unsupported,
        };
        let path = |connector, kind| {
            let references: Vec<_> = self
                .outgoing_reference_ids(connector)
                .iter()
                .copied()
                .filter(|id| {
                    self.storage
                        .references
                        .get(id.index())
                        .is_some_and(|r| r.kind == kind)
                })
                .collect();
            if references.len() != 1 {
                return vec![RelationshipTarget::Unsupported].into_boxed_slice();
            }
            if let Some(path) = self.resolution.member_access_paths.get(&references[0]) {
                return path
                    .iter()
                    .map(|status| self.relationship_target_from_status(Some(*status)))
                    .collect();
            }
            match self.connector_endpoint(references[0]) {
                ConnectorEndpoint::Feature(target) => vec![target].into_boxed_slice(),
                ConnectorEndpoint::FeatureChain { path, .. } => path,
                ConnectorEndpoint::Unconnected => {
                    vec![RelationshipTarget::Unresolved].into_boxed_slice()
                }
            }
        };
        let mut values = self
            .bindings
            .facts()
            .iter()
            .filter_map(|fact| {
                // Implied connectors have no authored declaration; this projection lists the
                // workspace-authored ones, and the exact rule query evaluates the implied ones.
                let binding::BindingConnectorOrigin::Authored(connector) = fact.origin else {
                    return None;
                };
                let declaration = self.storage.declaration(connector)?;
                let document = self.storage.document(declaration.document)?;
                if document.role != SourceRole::Workspace {
                    return None;
                }
                Some(BindingConnector {
                    source_path: path(connector, ReferenceKind::BindSource),
                    target_path: path(connector, ReferenceKind::BindTarget),
                    identity: self.symbol_id(connector)?,
                    source: endpoint(&fact.source),
                    target: endpoint(&fact.target),
                    provenance: match fact.provenance {
                        types::FactProvenance::Authored => RelationshipProvenance::Authored,
                        types::FactProvenance::Implied => RelationshipProvenance::Implied,
                    },
                    location: self.source_location(connector)?,
                })
            })
            .collect::<Vec<_>>();
        values.sort_by(|left, right| {
            self.document_order(left.location.document, right.location.document)
                .then_with(|| left.location.range.cmp(&right.location.range))
                .then_with(|| left.identity.cmp(&right.identity))
        });
        self.resolved_outcome(values.into_boxed_slice())
    }

    /// Every metadata annotation bound to one element: how it was applied, the annotating
    /// definition, its `about` targets, and the resolved values its body redefines.
    ///
    /// An annotation with an `about` clause binds to each listed target rather than to its
    /// owner, so `@Tag about X, Y;` contributes one entry to `X` and one to `Y`. This projects
    /// facts lowering and resolution already settled -- the annotation-to-definition reference,
    /// the `about` references, and the body's redefining `AttributeUsage` members with their
    /// value expressions -- and performs no new analysis.
    pub(crate) fn metadata_annotation_details(
        &self,
        symbol: SymbolId,
    ) -> QueryOutcome<Box<[PublishedMetadataAnnotation]>> {
        let declaration = match self.single_declaration(symbol) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        let mut values = self
            .storage
            .metadata_annotations
            .iter()
            .filter_map(|record| {
                let about_references = self.metadata_annotation_about_references(record.annotation);
                if !self.metadata_annotation_binds_to(record, &about_references, declaration) {
                    return None;
                }
                let annotation = self.symbol_id(record.annotation)?;
                let definition_kind = Self::metadata_annotation_definition_kind(record.form);
                let definition = self
                    .outgoing_reference_ids(record.annotation)
                    .iter()
                    .find(|reference_id| {
                        self.storage
                            .references
                            .get(reference_id.index())
                            .is_some_and(|reference| reference.kind == definition_kind)
                    })
                    .map(|reference_id| self.settled_relationship_target(*reference_id))
                    .unwrap_or(RelationshipTarget::Unsupported);
                let about = about_references
                    .iter()
                    .map(|reference_id| self.settled_relationship_target(*reference_id))
                    .collect();
                Some(PublishedMetadataAnnotation {
                    annotated_element: symbol,
                    annotation,
                    form: match record.form {
                        LoweredMetadataAnnotationForm::PrefixKeyword => {
                            MetadataAnnotationForm::PrefixKeyword
                        }
                        LoweredMetadataAnnotationForm::AnnotatingMember => {
                            MetadataAnnotationForm::AnnotatingMember
                        }
                        LoweredMetadataAnnotationForm::Usage => MetadataAnnotationForm::Usage,
                    },
                    definition,
                    about,
                    body: self.metadata_annotation_body(record.annotation),
                    location: self.source_location(record.annotation)?,
                })
            })
            .collect::<Vec<_>>();
        values.sort_by(|left, right| {
            self.document_order(left.location.document, right.location.document)
                .then_with(|| left.location.range.cmp(&right.location.range))
                .then_with(|| left.annotation.cmp(&right.annotation))
        });
        self.resolved_outcome(values.into_boxed_slice())
    }

    /// The redefined feature values in one metadata annotation (or nested) body, in authored
    /// order. Each anonymous `AttributeUsage` child that `lower_metadata_body_usage` minted
    /// carries a `Redefinition` reference to the feature it redefines and, when a value was
    /// written, an evaluation fact the resolved-expression index already settled.
    fn metadata_annotation_body(&self, owner: DeclarationId) -> Box<[MetadataAnnotationValue]> {
        self.child_declarations(owner)
            .iter()
            .filter_map(|child| {
                let redefinition =
                    self.outgoing_reference_ids(*child)
                        .iter()
                        .find(|reference_id| {
                            self.storage
                                .references
                                .get(reference_id.index())
                                .is_some_and(|reference| {
                                    reference.kind == ReferenceKind::Redefinition
                                })
                        })?;
                let element = self.symbol_id(*child)?;
                let value_declaration = self.value_expression(*child).unwrap_or(*child);
                Some(MetadataAnnotationValue {
                    redefined_feature: self.settled_relationship_target(*redefinition),
                    value: self
                        .published_expression(value_declaration, element)
                        .unwrap_or(PublishedExpression {
                            element,
                            outcome: ExpressionOutcome::NotApplicable,
                            result_typing: crate::ExpressionResultTyping::Unresolved,
                            nodes: Box::default(),
                            root: None,
                        }),
                    nested: self.metadata_annotation_body(*child),
                })
            })
            .collect()
    }

    /// The `MetadataAnnotationAbout` references sourced at one annotation, in authored order.
    pub(crate) fn metadata_annotation_about_references(
        &self,
        annotation: DeclarationId,
    ) -> Vec<AuthoredReferenceId> {
        self.outgoing_reference_ids(annotation)
            .iter()
            .copied()
            .filter(|reference_id| {
                self.storage
                    .references
                    .get(reference_id.index())
                    .is_some_and(|reference| {
                        reference.kind == ReferenceKind::MetadataAnnotationAbout
                    })
            })
            .collect()
    }

    /// Which reference kind carries one annotation form's annotating definition: the distinct
    /// `MetadataAnnotation` reference for the `#`/`@` forms, the usage's own `FeatureTyping` for
    /// `metadata m : Tag;`.
    pub(crate) fn metadata_annotation_definition_kind(
        form: LoweredMetadataAnnotationForm,
    ) -> ReferenceKind {
        match form {
            LoweredMetadataAnnotationForm::Usage => ReferenceKind::FeatureTyping,
            _ => ReferenceKind::MetadataAnnotation,
        }
    }

    /// Whether one lowered annotation record binds to `element`, given its already-collected
    /// `about` references: to its owner with no `about` clause, or to each resolved `about`
    /// target when it has one. An `about` clause where nothing resolved still binds to the
    /// owner, so an annotation is never silently dropped from the published set.
    pub(crate) fn metadata_annotation_binds_to(
        &self,
        record: &MetadataAnnotationRecord,
        about: &[AuthoredReferenceId],
        element: DeclarationId,
    ) -> bool {
        let mut any_resolved = false;
        for reference_id in about {
            if let Some(ResolutionStatus::Resolved(target)) = self.resolution.outcome(*reference_id)
            {
                any_resolved = true;
                if target == element {
                    return true;
                }
            }
        }
        !any_resolved && record.annotated_element == element
    }

    /// One authored reference's settled target, as the public [`RelationshipTarget`].
    fn settled_relationship_target(&self, reference_id: AuthoredReferenceId) -> RelationshipTarget {
        self.relationship_target_from_status(self.resolution.outcome(reference_id))
    }

    fn relationship_target_from_status(
        &self,
        status: Option<ResolutionStatus>,
    ) -> RelationshipTarget {
        match status {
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
            Some(ResolutionStatus::Unresolved) | Some(ResolutionStatus::NonConverged) | None => {
                RelationshipTarget::Unresolved
            }
        }
    }

    fn elements_for_projection<'a>(
        &self,
        elements: &'a [crate::PublishedElement],
        inclusion: LibraryElementInclusion,
    ) -> Vec<&'a crate::PublishedElement> {
        match inclusion {
            LibraryElementInclusion::None => elements
                .iter()
                .filter(|element| element.source == ElementSource::Workspace)
                .collect(),
            LibraryElementInclusion::All => elements
                .iter()
                .filter(|element| element.source != ElementSource::StandardLibrary)
                .collect(),
            LibraryElementInclusion::Referenced => {
                let selected = self.referenced_projection_symbols(elements);
                elements
                    .iter()
                    .filter(|element| selected.contains(&element.entry.identity))
                    .collect()
            }
        }
    }

    /// Workspace elements plus the transitive closure of their relationship targets.
    ///
    /// Owned members are included for library and external targets, so a referenced definition's
    /// features are in the same projection. A named standard-library element is included alone:
    /// following its owned members would pull the standard library into the export.
    fn referenced_projection_symbols(
        &self,
        elements: &[crate::PublishedElement],
    ) -> BTreeSet<SymbolId> {
        let mut selected = elements
            .iter()
            .filter(|element| element.source == ElementSource::Workspace)
            .map(|element| element.entry.identity)
            .collect::<BTreeSet<_>>();
        let source_of = elements
            .iter()
            .map(|element| (element.entry.identity, element.source))
            .collect::<BTreeMap<_, _>>();
        let mut pending = selected.iter().copied().collect::<Vec<_>>();
        while let Some(symbol) = pending.pop() {
            let QueryAnswer::Resolved(details) = self.element_details(symbol).answer else {
                continue;
            };
            for family in [
                &details.typing,
                &details.specialization,
                &details.subsetting,
                &details.redefinition,
            ] {
                for target in &family.targets {
                    let Some(source) = source_of.get(&target.identity).copied() else {
                        continue;
                    };
                    if source == ElementSource::Workspace || !selected.insert(target.identity) {
                        continue;
                    }
                    if matches!(source, ElementSource::Library | ElementSource::External) {
                        pending.push(target.identity);
                        if let Some(declaration) = self.declaration_of(target.identity) {
                            self.collect_owned_symbols(declaration, &mut selected, &mut pending);
                        }
                    }
                }
            }
        }
        selected
    }

    fn collect_owned_symbols(
        &self,
        root: crate::model::DeclarationId,
        into: &mut BTreeSet<SymbolId>,
        referenced: &mut Vec<SymbolId>,
    ) {
        let mut pending = self.child_declarations(root).to_vec();
        while let Some(child) = pending.pop() {
            if let Some(symbol) = self.symbol_id(child) {
                if into.insert(symbol) {
                    referenced.push(symbol);
                }
            }
            pending.extend(self.child_declarations(child).iter().copied());
        }
    }

    /// The whole-workspace projection: every selected element with its full details and composed
    /// resolved facts, every connector, and a publication envelope.
    ///
    /// Adds no analysis -- it composes [`Self::all_elements`], [`Self::element_details`],
    /// [`Self::resolved_expression`], [`Self::metadata_annotation_details`] and
    /// [`Self::all_connectors`], each of which reads facts the publication already settled.
    /// Per-element composition is bounded by `max_nodes`, but [`Self::all_elements`] itself
    /// enumerates every admitted declaration (workspace and libraries) before that bound is
    /// applied, so the cost is not proportional to a small `max_nodes` on a library-heavy
    /// workspace.
    pub(crate) fn model_projection(
        &self,
        max_nodes: usize,
        source_digest: RootDigest,
        model_digest: PublicationModelDigest,
        inclusion: LibraryElementInclusion,
    ) -> QueryOutcome<PublishedModelProjection> {
        let published_elements = match self.all_elements().answer {
            QueryAnswer::Resolved(elements) => elements,
            _ => return self.query_outcome(QueryAnswer::Incomplete),
        };
        let selected = self.elements_for_projection(&published_elements, inclusion);
        let elements_total = selected.len();

        let mut elements = Vec::new();
        let mut qualified_names = BTreeMap::new();
        let mut elements_incomplete = 0usize;
        for published in selected.into_iter().take(max_nodes) {
            let symbol = published.entry.identity;
            let details = match self.element_details(symbol).answer {
                QueryAnswer::Resolved(details) => details,
                // A workspace declaration with no settled details only happens for a publication
                // that did not converge; the outcome completeness carries that. Tracked
                // separately from `max_nodes` truncation so a consumer does not mistake one for
                // the other -- see `ProjectionTruncation::is_truncated`.
                _ => {
                    elements_incomplete += 1;
                    continue;
                }
            };
            let expression = match self.resolved_expression(symbol).answer {
                QueryAnswer::Resolved(expression) => expression,
                _ => PublishedExpression {
                    element: symbol,
                    outcome: ExpressionOutcome::NotApplicable,
                    result_typing: crate::ExpressionResultTyping::Unresolved,
                    nodes: Box::default(),
                    root: None,
                },
            };
            let metadata_annotations = match self.metadata_annotation_details(symbol).answer {
                QueryAnswer::Resolved(annotations) => annotations,
                _ => Box::default(),
            };
            let effective_name = self.effective_name_for_projection(symbol);
            let effective_qualified_name =
                self.effective_qualified_name_for_projection(symbol, &mut qualified_names);
            let multiplicity_expressions = self.multiplicity_for_projection(symbol);
            let exposure = self.declaration_of(symbol).and_then(|declaration| {
                self.authored_references(declaration, &[ReferenceKind::ViewExpose])
                    .first()
                    .map(|(_, reference)| crate::projection::ProjectedExposure {
                        namespace: reference.flags.wildcard,
                        recursive: reference.flags.recursive,
                        filtered: reference.flags.filtered,
                    })
            });
            elements.push(ProjectedElement {
                identity: symbol,
                source: published.source,
                details,
                effective_name,
                effective_qualified_name,
                multiplicity_expressions,
                exposure,
                expression,
                contextual_evaluations: self.contextual_evaluations_for_projection(symbol),
                metadata_annotations,
            });
        }
        let elements_returned = elements.len();

        let envelope = ProjectionEnvelope {
            phase: match self.metadata.phase {
                PublicationPhase::Resolved => ProjectionPhase::Resolved,
            },
            completeness: self.metadata.completeness,
            has_evaluation: self.metadata.has_evaluation,
            source_digest,
            model_digest,
            admitted: self.admitted_source_counts(),
        };

        self.resolved_outcome(PublishedModelProjection {
            schema_version: MODEL_PROJECTION_SCHEMA_VERSION,
            envelope,
            elements: elements.into_boxed_slice(),
            connectors: self.projected_connectors(true, |_| true),
            truncation: ProjectionTruncation {
                elements_total,
                elements_returned,
                elements_incomplete,
            },
        })
    }

    pub(crate) fn contextual_evaluations_for_projection(
        &self,
        symbol: SymbolId,
    ) -> Box<[crate::ProjectedContextualEvaluation]> {
        use crate::index::resolved_expressions::ContextualExpressionResult;
        use crate::{ContextualEvaluationOutcome, ProjectedContextualEvaluation};
        let Some(context) = self.declaration_of(symbol) else {
            return Box::default();
        };
        self.resolved_expressions
            .contextual
            .range((context, DeclarationId(0))..=(context, DeclarationId(u32::MAX)))
            .filter_map(|((_, element), contextual)| {
                Some(ProjectedContextualEvaluation {
                    element: self.symbol_id(*element)?,
                    authored_element: self.symbol_id(contextual.authored)?,
                    effective_element: self.symbol_id(contextual.effective)?,
                    resolved_unit: contextual.resolved_unit().and_then(|id| self.symbol_id(id)),
                    unbound_inputs: self.project_unbound_inputs(contextual)?,
                    outcome: match &contextual.result {
                        ContextualExpressionResult::Resolved(_) => {
                            ContextualEvaluationOutcome::Resolved(contextual.evaluation().clone())
                        }
                        ContextualExpressionResult::Unresolved => {
                            ContextualEvaluationOutcome::Unresolved
                        }
                        ContextualExpressionResult::Ambiguous(candidates) => {
                            ContextualEvaluationOutcome::Ambiguous(
                                candidates
                                    .iter()
                                    .map(|id| self.symbol_id(*id))
                                    .collect::<Option<_>>()?,
                            )
                        }
                    },
                })
            })
            .collect()
    }

    fn effective_name_for_projection(&self, symbol: SymbolId) -> Option<Box<str>> {
        let QueryAnswer::Resolved(identification) = self.effective_identification(symbol).answer
        else {
            return None;
        };
        match identification.name {
            crate::EffectiveName::Resolved(name) => Some(name.into()),
            _ => None,
        }
    }

    fn effective_qualified_name_for_projection(
        &self,
        symbol: SymbolId,
        cache: &mut BTreeMap<DeclarationId, Option<Box<str>>>,
    ) -> Option<Box<str>> {
        let declaration = self.declaration_of(symbol)?;
        let mut current = declaration;
        let mut pending = Vec::new();
        while !cache.contains_key(&current) {
            pending.push(current);
            let Some(owner) = self.storage.declaration(current)?.owner else {
                break;
            };
            current = owner;
        }
        // Owners precede their children in this local memo, including absent/unresolved names.
        // The memo belongs to this immutable publication and this projection call only.
        for current in pending.into_iter().rev() {
            let name = self
                .symbol_id(current)
                .and_then(|symbol| self.effective_name_for_projection(symbol));
            let qualified = name.and_then(|name| match self.storage.declaration(current)?.owner {
                Some(owner) => cache
                    .get(&owner)?
                    .as_ref()
                    .map(|prefix| format!("{prefix}::{name}").into_boxed_str()),
                None => Some(name),
            });
            cache.insert(current, qualified);
        }
        cache.get(&declaration).cloned().flatten()
    }
    fn multiplicity_for_projection(
        &self,
        symbol: SymbolId,
    ) -> Option<crate::projection::ProjectedMultiplicity> {
        let QueryAnswer::Resolved(crate::TypeDerivedFactOutcome::Values(values)) = self
            .type_derived_fact(symbol, TypeDerivedFactCollection::Multiplicity)
            .answer
        else {
            return None;
        };
        let [crate::TypeDerivedFactValue::Multiplicity { element }] = values.as_ref() else {
            return None;
        };
        let bound = |collection| match self.action_derived_fact(*element, collection).answer {
            QueryAnswer::Resolved(crate::ActionDerivedFactOutcome::Values(values)) => {
                values.first().copied()
            }
            _ => None,
        };
        Some(crate::projection::ProjectedMultiplicity {
            range: *element,
            lower: bound(ActionDerivedFactCollection::MultiplicityRangeLowerBound),
            upper: bound(ActionDerivedFactCollection::MultiplicityRangeUpperBound),
        })
    }

    /// How many admitted documents are non-workspace, by provenance. Mirrors the tally
    /// `render::write_admitted_sources` renders for the SMG section.
    fn admitted_source_counts(&self) -> AdmittedSourceCounts {
        let mut counts = AdmittedSourceCounts::default();
        for document in self.storage.documents.iter() {
            match document.role {
                SourceRole::Workspace => counts.workspace += 1,
                SourceRole::StandardLibrary => counts.standard_library += 1,
                SourceRole::Library => counts.library += 1,
                SourceRole::External => counts.external += 1,
            }
        }
        counts
    }

    /// One workspace connector and its resolved ends, or `None` when `symbol` is not a connector.
    ///
    /// The same projection [`Self::all_connectors`] publishes for each connector. A named end that
    /// reuses the connection-usage kind, and a connector outside the workspace, are not connectors
    /// of this query.
    pub(crate) fn connector(&self, symbol: SymbolId) -> QueryOutcome<Option<PublishedConnector>> {
        let declaration = match self.single_declaration(symbol) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        let Some(record) = self.storage.declaration(declaration) else {
            return self.query_outcome(QueryAnswer::Unresolved);
        };
        let Some(kind) = connector_kind(record.kind) else {
            return self.resolved_outcome(None);
        };
        self.resolved_outcome(self.project_connector(declaration, record, kind))
    }

    /// The `connect` / `interface` topology reachable from one element: every connector it owns
    /// (directly or transitively), each with its `:` type and resolved ends.
    ///
    /// Sibling of [`Self::binding_connectors`]. This projects authored connector-end references
    /// resolution already settled -- no new analysis. A dotted end (`a.b.port`) carries the
    /// resolved terminal feature plus the path as authored; the intermediate hops are not
    /// resolved to identities.
    pub(crate) fn connection_graph(
        &self,
        root: SymbolId,
    ) -> QueryOutcome<PublishedConnectionGraph> {
        let root_declaration = match self.single_declaration(root) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        let connectors =
            self.projected_connectors(false, |id| self.is_descendant_or_self(root_declaration, id));
        self.resolved_outcome(PublishedConnectionGraph { root, connectors })
    }

    /// The states and transitions one state usage or state definition owns directly.
    ///
    /// `Ok(None)` when `symbol` is not a state. Nested states are their own machines.
    /// This projects facts already settled: it does not reconstruct a trigger, guard or
    /// effect from child order or from a state-transition view.
    pub(crate) fn state_machine(
        &self,
        symbol: SymbolId,
    ) -> QueryOutcome<Option<PublishedStateMachine>> {
        let declaration = match self.single_declaration(symbol) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        let Some(record) = self.storage.declaration(declaration) else {
            return self.query_outcome(QueryAnswer::Unresolved);
        };
        if !is_state_machine(record.kind) {
            return self.resolved_outcome(None);
        }
        let mut initial = None;
        let mut states = Vec::new();
        let mut transitions = Vec::new();
        for child in self.child_declarations(declaration).iter().copied() {
            let Some(child_record) = self.storage.declaration(child) else {
                continue;
            };
            match child_record.kind {
                DeclarationKind::InitialState if initial.is_none() => {
                    initial = Some(self.reference_target(child, ReferenceKind::InitialState));
                }
                kind if is_state_machine(kind) => {
                    if let Some(state) = self.project_state(child) {
                        states.push(state);
                    }
                }
                DeclarationKind::Transition => {
                    if let Some(transition) = self.project_transition(child) {
                        transitions.push(transition);
                    }
                }
                _ => {}
            }
        }
        self.resolved_outcome(Some(PublishedStateMachine {
            identity: symbol,
            name: self.symbol_name(symbol).map(Into::into),
            initial,
            states: states.into(),
            transitions: transitions.into(),
        }))
    }

    fn project_state(&self, declaration: DeclarationId) -> Option<PublishedState> {
        let identity = self.symbol_id(declaration)?;
        let subaction = |kind| {
            self.child_declarations(declaration)
                .iter()
                .copied()
                .find(|child| {
                    self.effective_membership_role(*child)
                        == Some(crate::MembershipRole::StateSubaction(kind))
                })
                .and_then(|child| self.symbol_id(child))
        };
        Some(PublishedState {
            identity,
            name: self.symbol_name(identity).map(Into::into),
            entry: subaction(crate::StateSubactionKind::Entry),
            do_action: subaction(crate::StateSubactionKind::Do),
            exit: subaction(crate::StateSubactionKind::Exit),
        })
    }

    fn project_transition(&self, declaration: DeclarationId) -> Option<PublishedTransition> {
        let identity = self.symbol_id(declaration)?;
        let mut source = self.reference_target(declaration, ReferenceKind::TransitionSource);
        if source == RelationshipTarget::Unresolved {
            if let Some(implicit) = self
                .storage
                .declaration_facts(declaration)
                .and_then(|facts| facts.rare().implicit_transition_source)
                .and_then(|source| self.symbol_id(source))
            {
                source = RelationshipTarget::Resolved(implicit);
            }
        }
        Some(PublishedTransition {
            identity,
            name: self.symbol_name(identity).map(Into::into),
            source,
            target: self.reference_target(declaration, ReferenceKind::TransitionTarget),
            trigger: self.transition_trigger(declaration, identity),
            guard: self.succession_guard(identity).map(published_guard),
            effect: self.transition_effect(declaration),
        })
    }

    pub(crate) fn reference_target(
        &self,
        declaration: DeclarationId,
        kind: ReferenceKind,
    ) -> RelationshipTarget {
        self.relationships_of_kinds(declaration, &[kind])
            .first()
            .map(|relationship| relationship.target.clone())
            .unwrap_or(RelationshipTarget::Unresolved)
    }

    fn transition_effect(&self, declaration: DeclarationId) -> PublishedEffect {
        let owned = self
            .child_declarations(declaration)
            .iter()
            .copied()
            .find(|child| {
                self.storage
                    .declaration_facts(*child)
                    .and_then(|facts| facts.transition_feature_role)
                    == Some(crate::lower::facts::TransitionFeatureRole::Effect)
            })
            .and_then(|child| self.symbol_id(child));
        if let Some(identity) = owned {
            return PublishedEffect::Resolved(identity);
        }
        // No owned effect, and no authored effect reference, is absence. A reference
        // that was written and did not settle is not absence.
        let Some(relationship) = self
            .relationships_of_kinds(declaration, &[ReferenceKind::TransitionEffect])
            .first()
            .cloned()
        else {
            return PublishedEffect::Absent;
        };
        match relationship.target {
            RelationshipTarget::Resolved(identity) => PublishedEffect::Resolved(identity),
            RelationshipTarget::Unresolved => PublishedEffect::Unresolved,
            RelationshipTarget::Ambiguous(_) => PublishedEffect::Ambiguous,
            RelationshipTarget::Unsupported => PublishedEffect::Unsupported,
        }
    }

    /// The transition's accepting feature.
    ///
    /// `accept when` / `at` / `after` and `accept name : Type` are the trigger action's
    /// settled facts. `accept Name` is a trigger reference on the transition itself; the
    /// payload parameter of that form is untyped, so it is not a missing type.
    fn transition_trigger(
        &self,
        declaration: DeclarationId,
        identity: SymbolId,
    ) -> PublishedTrigger {
        use crate::diagram_query::DiagramTransitionFeature as Feature;
        let feature = self.owned_transition_trigger(identity);
        match &feature {
            Feature::Absent => return PublishedTrigger::Absent,
            Feature::Resolved { label, target, .. } => {
                return PublishedTrigger::Accept {
                    label: label.clone(),
                    target: *target,
                };
            }
            Feature::Ambiguous => return PublishedTrigger::Ambiguous,
            Feature::Unresolved | Feature::Unsupported => {}
        }
        let Some(relationship) = self
            .relationships_of_kinds(declaration, &[ReferenceKind::TransitionTrigger])
            .first()
            .cloned()
        else {
            return match feature {
                Feature::Unsupported => PublishedTrigger::Unsupported,
                _ => PublishedTrigger::Unresolved,
            };
        };
        match relationship.target {
            RelationshipTarget::Resolved(target) => {
                let Some(label) = self
                    .symbol_name(target)
                    .map(Box::<str>::from)
                    .or(relationship.authored)
                else {
                    return PublishedTrigger::Unresolved;
                };
                PublishedTrigger::Accept { label, target }
            }
            RelationshipTarget::Unresolved => PublishedTrigger::Unresolved,
            RelationshipTarget::Ambiguous(_) => PublishedTrigger::Ambiguous,
            RelationshipTarget::Unsupported => PublishedTrigger::Unsupported,
        }
    }

    /// Every workspace `connect` / `interface` connector in the publication, canonically ordered.
    ///
    /// The whole-workspace form of [`Self::connection_graph`], for the model projection. Not
    /// root-scoped: every connector, each with the same resolved ends `connection_graph` reports.
    pub(crate) fn all_connectors(&self) -> Box<[PublishedConnector]> {
        self.projected_connectors(false, |_| true)
    }

    /// Projects every connector declaration that `keep` admits, in canonical order.
    ///
    /// `with_bindings` adds the `bind` statements, each with its two ends in authored order. The
    /// structural queries and the diagram routes leave them out: a binding is not a wire, and a
    /// view would draw an edge for each one.
    fn projected_connectors(
        &self,
        with_bindings: bool,
        keep: impl Fn(DeclarationId) -> bool,
    ) -> Box<[PublishedConnector]> {
        let mut connectors = self
            .storage
            .declarations
            .iter()
            .enumerate()
            .filter_map(|(index, declaration)| {
                let kind = connector_kind(declaration.kind).or_else(|| {
                    (with_bindings && is_binding_declaration(declaration.kind))
                        .then_some(ConnectorKind::Binding)
                })?;
                let id = DeclarationId::from_index(index).ok()?;
                keep(id).then_some(())?;
                self.project_connector(id, declaration, kind)
            })
            .collect::<Vec<_>>();
        connectors.sort_by(|left, right| {
            self.document_order(left.location.document, right.location.document)
                .then_with(|| left.location.range.cmp(&right.location.range))
                .then_with(|| left.identity.cmp(&right.identity))
        });
        connectors.into_boxed_slice()
    }

    /// One connector's type and resolved ends, or `None` for a declaration that is not a
    /// projectable workspace connector (a named end reusing `DeclarationKind::ConnectionUsage`,
    /// or a non-workspace document). `declaration` and `kind` are the caller's own lookup for
    /// `id`, passed in rather than refetched.
    fn project_connector(
        &self,
        id: DeclarationId,
        declaration: &Declaration,
        kind: ConnectorKind,
    ) -> Option<PublishedConnector> {
        // A named connector end reuses `DeclarationKind::ConnectionUsage`; it is not itself a
        // connector.
        if self
            .storage
            .declaration_facts(id)
            .and_then(|facts| facts.positional_end)
            .is_some()
        {
            return None;
        }
        if self.storage.document(declaration.document)?.role != SourceRole::Workspace {
            return None;
        }
        Some(PublishedConnector {
            identity: self.symbol_id(id)?,
            kind,
            declared_type: self
                .outgoing_reference_ids(id)
                .iter()
                .find(|reference_id| {
                    self.storage
                        .references
                        .get(reference_id.index())
                        .is_some_and(|reference| reference.kind == ReferenceKind::FeatureTyping)
                })
                .map(|reference_id| self.settled_relationship_target(*reference_id))
                .unwrap_or(RelationshipTarget::Unsupported),
            ends: self.connector_ends(id),
            location: self.source_location(id)?,
        })
    }

    /// The ends of one connector, in authored order.
    ///
    /// Wired ends retain their authored order, followed by declared-but-unwired participant
    /// slots in declaration order.
    fn connector_ends(&self, connector: DeclarationId) -> Box<[PublishedConnectorEnd]> {
        use ends::ConnectorEndSource;

        self.connector_end_sources(connector)
            .into_iter()
            .map(|source| match source {
                ConnectorEndSource::Bare(id) => PublishedConnectorEnd {
                    declaration: None,
                    multiplicity: MultiplicityFacts::Absent,
                    endpoint: self.connector_endpoint(id),
                },
                ConnectorEndSource::Declared {
                    declaration,
                    reference,
                } => PublishedConnectorEnd {
                    declaration: self.symbol_id(declaration),
                    multiplicity: self.multiplicity(declaration),
                    endpoint: reference
                        .map(|id| self.connector_endpoint(id))
                        .unwrap_or(ConnectorEndpoint::Unconnected),
                },
            })
            .collect()
    }

    fn connector_endpoint(&self, reference_id: AuthoredReferenceId) -> ConnectorEndpoint {
        let Some(reference) = self.storage.references.get(reference_id.index()) else {
            return ConnectorEndpoint::Feature(RelationshipTarget::Unsupported);
        };
        // A dotted `bind` end keeps its `BindSource` / `BindTarget` role, so it is a chain by
        // the per-hop outcomes the resolver published for it rather than by its kind.
        let dotted = reference.kind == ReferenceKind::MemberAccessOperand
            || reference.flags.dotted
            || self
                .resolution
                .member_access_paths
                .get(&reference_id)
                .is_some_and(|path| path.len() > 1);
        let terminal = self.settled_relationship_target(reference_id);
        if !dotted {
            return ConnectorEndpoint::Feature(terminal);
        }
        ConnectorEndpoint::FeatureChain {
            root: self.connector_end_root(reference_id),
            terminal,
            authored: self.authored_path(reference.path).into(),
            path: self
                .resolution
                .member_access_paths
                .get(&reference_id)
                .into_iter()
                .flat_map(|path| path.iter())
                .map(|status| self.relationship_target_from_status(Some(*status)))
                .collect(),
        }
    }

    /// The resolved first segment of a dotted connector end (`component` in `component.port`).
    fn connector_end_root(&self, reference_id: AuthoredReferenceId) -> RelationshipTarget {
        self.relationship_target_from_status(
            self.resolution
                .member_access_paths
                .get(&reference_id)
                .and_then(|path| path.first())
                .copied(),
        )
    }

    /// Whether `node` is `ancestor`, or is owned by it directly or transitively.
    fn is_descendant_or_self(&self, ancestor: DeclarationId, node: DeclarationId) -> bool {
        let mut cursor = Some(node);
        let mut guard = self.storage.declarations.len();
        while let Some(current) = cursor {
            if current == ancestor {
                return true;
            }
            guard = match guard.checked_sub(1) {
                Some(remaining) => remaining,
                None => return false,
            };
            cursor = self
                .storage
                .declaration(current)
                .and_then(|declaration| declaration.owner);
        }
        false
    }

    /// The explicit applicability state of one closed binding-connector validation rule.
    ///
    /// The rule reads the binding index, but its FeatureReferenceExpression target/result inputs
    /// are not yet canonical facts. Returning a typed unsupported result preserves that boundary
    /// instead of guessing an endpoint from a name or source expression.
    pub(crate) fn binding_connector_validation(
        &self,
        rule: BindingConnectorCheckKind,
    ) -> QueryOutcome<BindingConnectorValidationOutcome> {
        let Some(contract) = binding_connector_check_rule(rule) else {
            return self.resolved_outcome(BindingConnectorValidationOutcome::Unsupported {
                prerequisite: crate::BindingConnectorValidationPrerequisite::RuleNotPublished,
            });
        };
        // Both fields are manifest-owned contract data. Touch them here so a generated table
        // cannot quietly become a kind-only lookalike while the query retains no rule-ID map.
        let _normative_rule = (contract.rule_id, contract.metaclass);
        self.resolved_outcome(
            self.bindings
                .validation(&self.storage, &self.resolution, rule),
        )
    }

    pub(crate) fn requirement_verifications(&self) -> QueryOutcome<Box<[RequirementVerification]>> {
        let endpoint = |reference: Option<AuthoredReferenceId>| match reference
            .and_then(|reference| self.resolution.outcome(reference))
        {
            Some(ResolutionStatus::Resolved(target)) => self
                .symbol_id(target)
                .map(VerificationRequirement::Resolved)
                .unwrap_or(VerificationRequirement::Unresolved),
            Some(ResolutionStatus::Ambiguous(candidates)) => VerificationRequirement::Ambiguous(
                self.resolution
                    .ambiguous_candidates(candidates)
                    .iter()
                    .filter_map(|candidate| self.symbol_id(*candidate))
                    .collect(),
            ),
            Some(ResolutionStatus::Unsupported) => VerificationRequirement::Unsupported,
            Some(ResolutionStatus::Unresolved) | Some(ResolutionStatus::NonConverged) => {
                VerificationRequirement::Unresolved
            }
            None => VerificationRequirement::Unsupported,
        };
        let mut values = Vec::new();
        // Workspace-scoped: the settled per-document declaration slices, so an authored-workspace
        // projection never walks the bundled standard library.
        let workspace = (0..self.storage.documents.len())
            .filter_map(|index| DocumentIdx::from_index(index).ok())
            .filter(|document| {
                self.storage
                    .document(*document)
                    .is_some_and(|record| record.role == SourceRole::Workspace)
            })
            .flat_map(|document| {
                self.documents
                    .document_declarations(document)
                    .iter()
                    .copied()
            });
        for id in workspace {
            let Some(declaration) = self.storage.declaration(id) else {
                continue;
            };
            if declaration.kind != DeclarationKind::VerifyRequirement {
                continue;
            }
            let Some(objective) = declaration
                .owner
                .and_then(|id| self.storage.declaration(id))
            else {
                continue;
            };
            if objective.kind != DeclarationKind::ObjectiveRequirement {
                continue;
            }
            let Some(case_id) = objective.owner else {
                continue;
            };
            let Some(case) = self.storage.declaration(case_id) else {
                continue;
            };
            if !matches!(
                case.kind,
                DeclarationKind::VerificationCaseDefinition
                    | DeclarationKind::VerificationCaseUsage
            ) {
                continue;
            }
            let reference = self
                .storage
                .references
                .iter()
                .enumerate()
                .find(|(_, reference)| {
                    reference.source == id
                        && reference.kind == ReferenceKind::VerifyRequirementTarget
                })
                .and_then(|(index, _)| AuthoredReferenceId::from_index(index).ok());
            let (Some(identity), Some(verification_case), Some(location)) = (
                self.symbol_id(id),
                self.symbol_id(case_id),
                self.source_location(id),
            ) else {
                continue;
            };
            values.push(RequirementVerification {
                identity,
                verification_case,
                requirement: endpoint(reference),
                provenance: RelationshipProvenance::Authored,
                location,
                outcome: VerificationOutcome::Unsupported,
            });
        }
        values.sort_by(|left, right| {
            self.document_order(left.location.document, right.location.document)
                .then_with(|| left.location.range.cmp(&right.location.range))
                .then_with(|| left.identity.cmp(&right.identity))
        });
        self.resolved_outcome(values.into_boxed_slice())
    }

    pub(crate) fn effective_types(&self, symbol: SymbolId) -> QueryOutcome<Box<[EffectiveType]>> {
        let declaration = match self.single_declaration(symbol) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        let mut types = self
            .types
            .effective_types(declaration)
            .iter()
            .filter_map(|(target, source)| {
                Some(EffectiveType {
                    symbol: self.symbol_id(*target)?,
                    origin: match source {
                        types::EffectiveTypeSource::Direct => EffectiveTypeOrigin::Direct,
                        types::EffectiveTypeSource::Inherited(from) => {
                            EffectiveTypeOrigin::Inherited(self.symbol_id(*from)?)
                        }
                    },
                })
            })
            .collect::<Vec<_>>();
        types.sort_by_key(|left| left.symbol);
        self.resolved_outcome(types.into_boxed_slice())
    }

    /// The settled standard-library anchor used by `checkPartDefinitionSpecialization`.
    ///
    /// A missing anchor remains `Unresolved`; multiple standard-library candidates remain
    /// `Ambiguous` with every canonical identity. Callers therefore never need to recover the
    /// anchor from a rendered name or substitute a workspace declaration.
    pub(crate) fn part_definition_specialization_anchor(&self) -> QueryOutcome<SymbolId> {
        self.library_specialization_anchor("sysml-2.0:8.3.11.2:checkPartDefinitionSpecialization")
    }

    pub(crate) fn library_specialization_anchor(&self, rule_id: &str) -> QueryOutcome<SymbolId> {
        self.library_rule_anchor(rule_id)
    }

    /// The canonical anchor outcome for one explicitly selected branch of a generated
    /// specialization rule. `Default` preserves the legacy single-anchor projection.
    pub(crate) fn library_specialization_anchor_branch(
        &self,
        rule_id: &str,
        branch: LibrarySpecializationAnchorBranch,
    ) -> QueryOutcome<SymbolId> {
        self.library_anchor_outcome(
            self.resolution
                .library_specialization_anchors
                .outcome_for(rule_id, branch),
        )
    }

    /// The canonical standard-library anchor outcome for any generated exact library rule.
    ///
    /// The stable manifest rule ID selects the fact; this intentionally does not infer a rule from
    /// a metaclass, display name, or anchor text.
    pub(crate) fn library_rule_anchor(&self, rule_id: &str) -> QueryOutcome<SymbolId> {
        self.library_anchor_outcome(self.resolution.library_specialization_anchor(rule_id))
    }

    pub(crate) fn library_anchor_outcome(
        &self,
        outcome: Option<&LibrarySpecializationAnchor>,
    ) -> QueryOutcome<SymbolId> {
        match outcome {
            Some(LibrarySpecializationAnchor::Resolved(anchor)) => self
                .symbol_id(*anchor)
                .map_or(self.query_outcome(QueryAnswer::Unresolved), |anchor| {
                    self.resolved_outcome(anchor)
                }),
            Some(LibrarySpecializationAnchor::Ambiguous(candidates)) => {
                self.query_outcome(QueryAnswer::Ambiguous(
                    candidates
                        .iter()
                        .filter_map(|candidate| self.symbol_id(*candidate))
                        .collect(),
                ))
            }
            Some(LibrarySpecializationAnchor::Missing) | None => {
                self.query_outcome(QueryAnswer::Unresolved)
            }
        }
    }

    /// Whether an exact unconditional `redefinesFromLibrary` contract can be applied to a
    /// lowered declaration in this publication.
    ///
    /// This is deliberately separate from [`Self::library_rule_anchor`]: the latter reports the
    /// normative library fact even when the parser has not yet lowered the rule's source
    /// metaclass. Returning `Unsupported` here makes that boundary observable instead of silently
    /// treating an unavailable source projection as an absent implied edge.
    pub(crate) fn library_redefinition_applicability(&self, rule_id: &str) -> QueryOutcome<()> {
        let Some(rule) = GENERATED_LIBRARY_REDEFINITION_RULES
            .iter()
            .find(|rule| rule.rule_id == rule_id)
        else {
            return self.query_outcome(QueryAnswer::Unresolved);
        };
        if lowered_redefinition_source_kind(rule.metaclass).is_some() {
            self.resolved_outcome(())
        } else {
            self.query_outcome(QueryAnswer::Unsupported)
        }
    }

    pub(crate) fn direct_supertypes(
        &self,
        symbol: SymbolId,
        scope: SpecializationScope,
    ) -> QueryOutcome<Box<[SymbolId]>> {
        let declaration = match self.single_declaration(symbol) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        let bit = internal_scope(scope);
        let symbols = self.symbols(
            self.types
                .supertypes(declaration)
                .iter()
                .filter(|(_, scopes)| types::scopes_of(*scopes).any(|candidate| candidate == bit))
                .map(|(target, _)| *target),
        );
        self.resolved_outcome(symbols)
    }

    /// Every supertype of `symbol`, including `symbol` itself.
    ///
    /// Reflexive, matching the Pilot's `allSupertypes() = OrderedSet{self}->closure(supertypes)`.
    /// A caller that wants the strict set removes itself; a caller that expected reflexivity and
    /// did not get it would silently answer "does not conform" for a type against itself.
    pub(crate) fn all_supertypes(
        &self,
        symbol: SymbolId,
        scope: SpecializationScope,
    ) -> QueryOutcome<Box<[SymbolId]>> {
        let declaration = match self.single_declaration(symbol) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        let bit = internal_scope(scope);
        let symbols = self.symbols(
            std::iter::once(declaration).chain(
                self.types
                    .specialization()
                    .scoped_ancestors(declaration)
                    .filter(move |(_, scopes)| scopes.contains(&bit))
                    .map(|(ancestor, _)| ancestor),
            ),
        );
        self.resolved_outcome(symbols)
    }

    pub(crate) fn direct_subtypes(
        &self,
        symbol: SymbolId,
        scope: SpecializationScope,
    ) -> QueryOutcome<Box<[SymbolId]>> {
        let declaration = match self.single_declaration(symbol) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        let bit = internal_scope(scope);
        let symbols = self.symbols(
            self.types
                .subtypes(declaration)
                .iter()
                .filter(|(_, scopes)| types::scopes_of(*scopes).any(|candidate| candidate == bit))
                .map(|(source, _)| *source),
        );
        self.resolved_outcome(symbols)
    }

    pub(crate) fn featuring_type(&self, symbol: SymbolId) -> QueryOutcome<Option<SymbolId>> {
        let declaration = match self.single_declaration(symbol) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        if self.types.featuring_requires_snapshots(declaration) {
            return self.query_outcome(QueryAnswer::Unsupported);
        }
        let featuring = self
            .types
            .featuring_types(declaration)
            .iter()
            .filter_map(|(owner, _)| self.symbol_id(*owner))
            .collect::<Vec<_>>();
        match featuring.as_slice() {
            [] => self.resolved_outcome(None),
            [owner] => self.resolved_outcome(Some(*owner)),
            _ => self.query_outcome(QueryAnswer::Ambiguous(
                featuring.into_iter().map(Some).collect(),
            )),
        }
    }

    /// Every effective featuring type produced by the canonical TypeFeaturing/FeatureChaining
    /// fact family, retaining authored versus implied provenance.
    pub(crate) fn featuring_types(&self, symbol: SymbolId) -> QueryOutcome<Box<[TypeReference]>> {
        let declaration = match self.single_declaration(symbol) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        let values = self
            .types
            .featuring_types(declaration)
            .iter()
            .filter_map(|(target, provenance)| {
                self.symbol_id(*target).map(|symbol| TypeReference {
                    symbol,
                    provenance: match provenance {
                        types::FactProvenance::Authored => RelationshipProvenance::Authored,
                        types::FactProvenance::Implied => RelationshipProvenance::Implied,
                    },
                })
            })
            .collect::<Vec<_>>();
        let values = values.into_boxed_slice();
        if self.types.featuring_requires_snapshots(declaration) {
            if values.is_empty() {
                self.query_outcome(QueryAnswer::Unsupported)
            } else {
                self.query_outcome(QueryAnswer::Resolved(values))
            }
        } else {
            self.resolved_outcome(values)
        }
    }

    pub(crate) fn conforms_to(
        &self,
        specific: SymbolId,
        general: SymbolId,
        scope: SpecializationScope,
    ) -> QueryOutcome<Conformance> {
        let specific = match self.single_declaration(specific) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        let general = match self.single_declaration(general) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        self.resolved_outcome(self.conformance(specific, general, scope))
    }

    pub(crate) fn conformance(
        &self,
        specific: DeclarationId,
        general: DeclarationId,
        scope: SpecializationScope,
    ) -> Conformance {
        if specific == general {
            return Conformance::Conforms;
        }
        // An entirely closed cycle that omits Anything is a modelling error. Other cycles are
        // shared extent (KerML 7.3.2.3); answering from their complete closure is the fact.
        if self
            .types
            .specialization()
            .is_invalid_closed_cycle(specific)
        {
            return Conformance::Indeterminate(ConformanceObstacle::CyclicSpecialization);
        }
        if self
            .types
            .specialization()
            .reaches(specific, general, internal_scope(scope))
        {
            return Conformance::Conforms;
        }
        // Specialization did not reach it. Conformance is a question about what a type
        // *classifies*, and KerML's type relationships constrain that without stating a
        // generalization, so the set entailments are consulted before concluding.
        if self.set_inclusion(specific, general, scope, &mut Vec::new()) {
            return Conformance::Conforms;
        }
        Conformance::DoesNotConform
    }

    /// Whether an unresolved authored specialization edge could still change a negative
    /// conformance answer for `specific`.
    ///
    /// The specialization closure intentionally contains only settled single-target edges. Exact
    /// checks that turn a failed reachability probe into a violation use this companion query so
    /// an unresolved, ambiguous, unsupported, or non-converged edge on the reachable hierarchy is
    /// not mistaken for proof of non-conformance.
    pub(crate) fn specialization_hierarchy_is_unsettled(&self, specific: DeclarationId) -> bool {
        std::iter::once(specific)
            .chain(
                self.types
                    .specialization()
                    .scoped_ancestors(specific)
                    .map(|(ancestor, _)| ancestor),
            )
            .any(|declaration| {
                self.outgoing_reference_ids(declaration)
                    .iter()
                    .any(|reference_id| {
                        let reference = &self.storage.references[reference_id.index()];
                        types::edge_scopes(reference.kind).is_some()
                            && !matches!(
                                self.resolution.outcome(*reference_id),
                                Some(ResolutionStatus::Resolved(_))
                            )
                    })
            })
    }

    /// Whether `specific`'s instances are all `general`'s, following only entailments that are
    /// sound for KerML's four type relationships.
    ///
    /// Each is one direction of one relationship's set meaning, and nothing here is symmetric:
    ///
    /// - a union owner is included in `general` only when *every* operand is, since it classifies
    ///   whatever any operand does;
    /// - an intersection owner is included in `general` when *any* operand is, since it classifies
    ///   only what every operand does;
    /// - a difference owner is included in `general` when its *first* operand is -- the remaining
    ///   operands are exclusions and carry no positive inclusion;
    /// - `general` being a union owner admits `specific` when `specific` is included in any of its
    ///   operands, since each operand is included in the union;
    /// - `Disjoint` states that two types share no instances and entails no inclusion at all, so
    ///   it appears nowhere below.
    ///
    /// `visiting` bounds the recursion. A malformed model can make these relationships mutually
    /// recursive, and the answer for a type currently being decided is "not established by this
    /// path" rather than a second attempt.
    pub(crate) fn set_inclusion(
        &self,
        specific: DeclarationId,
        general: DeclarationId,
        scope: SpecializationScope,
        visiting: &mut Vec<DeclarationId>,
    ) -> bool {
        if specific == general {
            return true;
        }
        if visiting.contains(&specific) {
            return false;
        }
        if self
            .types
            .specialization()
            .reaches(specific, general, internal_scope(scope))
        {
            return true;
        }
        visiting.push(specific);
        let included = self.set_inclusion_uncached(specific, general, scope, visiting);
        visiting.pop();
        included
    }

    pub(crate) fn set_inclusion_uncached(
        &self,
        specific: DeclarationId,
        general: DeclarationId,
        scope: SpecializationScope,
        visiting: &mut Vec<DeclarationId>,
    ) -> bool {
        let mut union_operands = self
            .types
            .operands_of(specific, types::SetOperator::Union)
            .peekable();
        if union_operands.peek().is_some()
            && union_operands.all(|operand| self.set_inclusion(operand, general, scope, visiting))
        {
            return true;
        }
        if self
            .types
            .operands_of(specific, types::SetOperator::Intersection)
            .any(|operand| self.set_inclusion(operand, general, scope, visiting))
        {
            return true;
        }
        if self
            .types
            .operands_of(specific, types::SetOperator::Difference)
            .next()
            .is_some_and(|reduced| self.set_inclusion(reduced, general, scope, visiting))
        {
            return true;
        }
        self.types
            .operands_of(general, types::SetOperator::Union)
            .any(|operand| self.set_inclusion(specific, operand, scope, visiting))
    }

    /// KerML §8.3.3.3.10: the co-domain (intersection of the types) of the specific Feature must
    /// specialize the co-domain of the general Feature.
    ///
    /// An untyped side conforms: a feature that declares no typing of its own takes the other's,
    /// so there is nothing to violate. Effective types are used rather than declared ones, so a
    /// feature that inherits its typing along a redefinition chain is not mistaken for untyped.
    pub(crate) fn feature_typing_conforms(
        &self,
        specific: SymbolId,
        general: SymbolId,
    ) -> QueryOutcome<Conformance> {
        let specific = match self.single_declaration(specific) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        let general = match self.single_declaration(general) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        self.resolved_outcome(self.typing_conformance(specific, general))
    }

    pub(crate) fn typing_conformance(
        &self,
        specific: DeclarationId,
        general: DeclarationId,
    ) -> Conformance {
        // A Feature's co-domain is the intersection of all its effective types. Direct typing
        // adds another constraint; it does not replace a type inherited through Subsetting.
        // Consequently the inherited types are normative inputs to this comparison. Removing the
        // type inherited through `general` changes intersection semantics into replacement
        // semantics and incorrectly rejects Features that subset/redefine multiple generals.
        let specific_types = self.types.effective_types(specific);
        let general_types = self.types.effective_types(general);
        if specific_types.is_empty() || general_types.is_empty() {
            return Conformance::Conforms;
        }
        let mut obstacle = None;
        for (general_type, _) in general_types {
            // Effective-type rows are canonicalized by type identity first. A type inherited
            // through this very Subsetting/Redefinition is therefore the common case, and a
            // logarithmic exact-membership probe avoids repeatedly traversing the specialization
            // graph before considering the genuinely narrower intersection members below.
            let exact =
                specific_types.partition_point(|(specific_type, _)| specific_type < general_type);
            if specific_types
                .get(exact)
                .is_some_and(|(specific_type, _)| specific_type == general_type)
            {
                continue;
            }
            let mut satisfied = false;
            for (specific_type, _) in specific_types {
                match self.conformance(
                    *specific_type,
                    *general_type,
                    SpecializationScope::AnySpecialization,
                ) {
                    Conformance::Conforms => {
                        satisfied = true;
                        break;
                    }
                    Conformance::Indeterminate(reason) => obstacle = Some(reason),
                    Conformance::DoesNotConform => {}
                }
            }
            if !satisfied {
                // An unanswerable pair cannot be reported as a violation: the rule was never
                // evaluated for it.
                return match obstacle {
                    Some(reason) => Conformance::Indeterminate(reason),
                    None => Conformance::DoesNotConform,
                };
            }
        }
        Conformance::Conforms
    }

    /// KerML §8.4.3.4, with its two halves kept apart.
    pub(crate) fn subsetting_conforms(
        &self,
        subsetting: SymbolId,
        subsetted: SymbolId,
    ) -> QueryOutcome<SubsettingConformance> {
        let subsetting = match self.single_declaration(subsetting) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        let subsetted = match self.single_declaration(subsetted) {
            Ok(declaration) => declaration,
            Err(outcome) => return outcome,
        };
        // A feature owned only by namespaces has no featuring type, so the domain half of the rule
        // has nothing to compare and cannot be violated.
        let featuring = match (
            self.types.featuring_type(subsetting),
            self.types.featuring_type(subsetted),
        ) {
            (Some(specific), Some(general)) => {
                self.conformance(specific, general, SpecializationScope::AnySpecialization)
            }
            _ => Conformance::Conforms,
        };
        self.resolved_outcome(SubsettingConformance {
            featuring,
            types: self.typing_conformance(subsetting, subsetted),
        })
    }
}

pub(crate) fn internal_scope(scope: SpecializationScope) -> types::ScopeBits {
    match scope {
        SpecializationScope::AnySpecialization => types::ScopeBits::AnySpecialization,
        SpecializationScope::Subclassification => types::ScopeBits::Subclassification,
        SpecializationScope::FeatureSpecialization => types::ScopeBits::FeatureSpecialization,
    }
}

pub(crate) fn range_contains(range: TextRange, position: TextPosition) -> bool {
    range.start <= position && position <= range.end
}

/// The connector family of a declaration kind, or `None` when it is not a `connect` / `interface`
/// connector. Binding, flow, allocate and succession are deliberately excluded: `bind` has
/// [`crate::PublishedResolution::binding_connectors`], and the others are distinct families.
pub(crate) fn connector_kind(kind: DeclarationKind) -> Option<ConnectorKind> {
    match kind {
        DeclarationKind::ConnectionUsage
        | DeclarationKind::ConnectionDefinition
        | DeclarationKind::BareConnect
        | DeclarationKind::KermlConnector => Some(ConnectorKind::Connection),
        DeclarationKind::InterfaceUsage | DeclarationKind::InterfaceDefinition => {
            Some(ConnectorKind::Interface)
        }
        _ => None,
    }
}

/// A `bind` statement or a KerML `binding` member: two ends asserted to be the same feature.
fn is_binding_declaration(kind: DeclarationKind) -> bool {
    matches!(kind, DeclarationKind::Bind | DeclarationKind::KermlBinding)
}

fn is_state_machine(kind: DeclarationKind) -> bool {
    matches!(
        kind,
        DeclarationKind::StateUsage
            | DeclarationKind::StateDefinition
            | DeclarationKind::ExhibitStateUsage
    )
}

fn published_guard(guard: crate::diagram_query::DiagramSuccessionGuard) -> PublishedGuard {
    use crate::diagram_query::DiagramSuccessionGuard as Guard;
    match guard {
        Guard::Condition(text) => PublishedGuard::Condition(text),
        Guard::Else => PublishedGuard::Else,
    }
}

#[cfg(test)]
mod inherited_query_tests {
    use super::*;

    const SOURCE: &str = r#"
        part def Root { private part hidden; part slot; }
        part def Left :> Root { part redefines slot; }
        part def Right :> Root;
        part def Diamond :> Left, Right;
        part def CycleA :> CycleB { part a; }
        part def CycleB :> CycleA { part b; }
        part def CycleUser :> CycleA;
        part firstUse : Diamond;
        part secondUse : Diamond;
    "#;

    #[test]
    fn inherited_queries_agree_cold_warm_and_in_reverse_order_for_each_model() {
        // These sources exercise cache mechanics, not another implementation of inheritance.
        // The existing typed snapshot corpus owns the semantic expectations. Changing visibility
        // while keeping declaration ordinals also catches accidental cross-model memo sharing.
        for source in [
            SOURCE.to_owned(),
            SOURCE.replace("private part", "public part"),
        ] {
            let request = crate::BuildRequest::new(
                vec![crate::SourceInput::new(
                    "memory://inherited-cache.sysml",
                    source,
                    crate::SourceKind::Workspace,
                )],
                crate::ConstructionSchedule::Sequential,
                sysml_contract::SEMANTIC_CONTRACT_VERSION.as_str(),
            )
            .unwrap();
            let publication = crate::build(request).unwrap();
            let model = &publication.model;
            let declarations: Vec<_> = (0..model.storage.declarations.len())
                .map(|index| DeclarationId(u32::try_from(index).unwrap()))
                .collect();
            let cold: Vec<_> = declarations
                .iter()
                .map(|declaration| model.inherited_feature_members(*declaration))
                .collect();
            let mut queries = model.inherited_feature_queries();
            for declaration in declarations.iter().chain(declarations.iter().rev()) {
                assert_eq!(queries.members(*declaration), cold[declaration.index()]);
            }
            assert!(!queries.memo.is_empty(), "the warm path must be exercised");
            let cyclic: Vec<_> = declarations
                .iter()
                .filter(|declaration| model.types.specialization().is_cyclic(**declaration))
                .collect();
            assert!(
                !cyclic.is_empty(),
                "the cycle exclusion path must be exercised"
            );
            for declaration in cyclic {
                assert!(!queries.memo.contains_key(declaration));
            }
        }
    }
}
