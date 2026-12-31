//! Phase 3: name resolution, run to convergence under an explicit bound.

pub(crate) mod components;
pub(crate) mod constructor_features;
pub(crate) mod effective_types;
pub(crate) mod end_features;
pub(crate) mod implied;
pub(crate) mod inherited_members;
pub(crate) mod library_seed;
pub(crate) mod names;
pub(crate) mod objective_redefinitions;
pub(crate) mod parameter_positions;
pub(crate) mod reflective_metaclasses;
pub(crate) mod result_parameters;
pub(crate) mod results;
pub(crate) mod role_redefinitions;
pub(crate) mod role_specializations;
pub(crate) mod usage_composition;

use crate::lower::facts::AuthoredReference;
use crate::lower::facts::Declaration;
use crate::lower::facts::DeclarationFacts;
use crate::lower::facts::MembershipRecord;
use crate::lower::facts::OwnedEndRecord;
use crate::lower::facts::RelationshipFlags;
use crate::lower::intern::SymbolPathArena;
use crate::model::AuthoredReferenceId;
use crate::model::DeclarationId;
use crate::model::DeclarationKind;
use crate::model::ReferenceKind;
use crate::model::SymbolPathId;
use crate::requirement_query::RequirementDerivedFactCollection;
use crate::resolve::implied::detect_cyclic_alias_bindings;
use crate::resolve::implied::synthesize_implied_alias_bindings;
use crate::resolve::implied::synthesize_implied_redefinitions;
use crate::resolve::implied::LibrarySpecializationAnchorFacts;
use crate::resolve::names::build_direct_name_index;
use crate::resolve::names::build_effective_import_indexes;
use crate::resolve::names::build_inherited_name_index;
use crate::resolve::names::build_inherited_name_index_for_scopes;
use crate::resolve::names::lookup_lexical_into;
use crate::resolve::names::CandidateRange;
use crate::resolve::names::EffectiveVisibility;
use crate::resolve::names::FirstScopePolicy;
use crate::resolve::names::ImportNameSources;
use crate::resolve::names::InheritedNameIndex;
use crate::resolve::names::LookupTarget;
use crate::resolve::names::MembershipIndex;
use crate::resolve::names::NameIndex;
use crate::resolve::results::EffectiveNameFacts;
use crate::resolve::results::EffectiveNameOutcome;
use crate::resolve::results::EffectiveNameProvenance;
use crate::resolve::results::ImpliedRelationship;
use crate::resolve::results::ResolutionError;
use crate::resolve::results::ResolutionResults;
use crate::resolve::results::ResolutionStatus;
use crate::resolve::results::ResolutionWork;
use crate::resolve::results::SolverStatus;
use crate::DefinitionUsageDerivedKind;
use crate::MembershipRole;
use crate::RequirementConstraintKind;

pub(crate) trait ResolutionReferenceFact {
    fn source(&self) -> DeclarationId;
    fn kind(&self) -> ReferenceKind;
    fn path(&self) -> SymbolPathId;
    fn flags(&self) -> RelationshipFlags;
    fn member_access_narrowings(&self) -> &[crate::lower::facts::MemberAccessNarrowing] {
        &[]
    }
}

impl ResolutionReferenceFact for AuthoredReference {
    fn source(&self) -> DeclarationId {
        self.source
    }

    fn kind(&self) -> ReferenceKind {
        self.kind
    }

    fn path(&self) -> SymbolPathId {
        self.path
    }

    fn flags(&self) -> RelationshipFlags {
        self.flags
    }

    fn member_access_narrowings(&self) -> &[crate::lower::facts::MemberAccessNarrowing] {
        &self.member_access_narrowings
    }
}

#[derive(Clone, Copy, Default)]
pub(crate) struct ResolutionStartingState<'a> {
    pub provisional_relationships: &'a [ImpliedRelationship],
    pub settled_outcomes: Option<&'a [ResolutionStatus]>,
    pub settled_ambiguous_candidates: &'a [DeclarationId],
    /// Standard-library root declarations a workspace root of the same name shadows. They stay in
    /// storage for role-filtered anchor resolution but must not be bare-name lexical candidates, or
    /// an explicit `import <Name>::*` over the workspace package resolves to both and is reported
    /// ambiguous. Sorted ascending. See [`build_direct_name_index`].
    pub shadowed_library_roots: &'a [DeclarationId],
    /// The canonical owned end collection, sorted by owner, whose positions the provisional
    /// positional end redefinitions pair.
    pub owned_end_features: &'a [OwnedEndRecord],
    /// Canonical last-chaining-feature typing dependencies, not specialization edges.
    pub feature_type_dependencies: &'a [(DeclarationId, DeclarationId)],
    /// Ephemeral private imports for an editor transaction; never published.
    pub proposed_imports: &'a [(names::NameKey, DeclarationId)],
    /// Inherited scopes from the preceding construction pass. Imports and inheritance
    /// must reach the same fixed point before publication.
    pub inherited_import_scopes: Option<&'a InheritedNameIndex>,
    /// Effective identification for those same scopes: anonymous owned redefinitions
    /// must keep their names when the next pass decides which inherited names are hidden.
    pub effective_import_names: Option<&'a [EffectiveNameFacts]>,
}

/// The settled direct specialization edges `(specific, general)` over resolved `references` and
/// `implied` relationships, and the authored Redefinitions `(source, target)` among them.
///
/// The input every role-pairing synthesis (positional ends, objectives) reads, so each pairs over
/// one edge set.
pub(crate) struct SettledTypeEdges {
    pub(crate) edges: Vec<(DeclarationId, DeclarationId)>,
    pub(crate) authored_redefinitions: std::collections::BTreeSet<(DeclarationId, DeclarationId)>,
}

impl SettledTypeEdges {
    pub(crate) fn collect<R: ResolutionReferenceFact>(
        references: &[R],
        outcomes: &[ResolutionStatus],
        implied: &[ImpliedRelationship],
    ) -> Result<Self, ResolutionError> {
        if outcomes.len() != references.len() {
            return Err(ResolutionError::InvalidStorage);
        }
        let mut edges = Vec::new();
        let mut authored_redefinitions = std::collections::BTreeSet::new();
        for (reference, outcome) in references.iter().zip(outcomes) {
            let ResolutionStatus::Resolved(target) = *outcome else {
                continue;
            };
            if reference.kind().is_specialization() {
                edges.push((reference.source(), target));
            }
            if reference.kind() == ReferenceKind::Redefinition {
                authored_redefinitions.insert((reference.source(), target));
            }
        }
        edges.extend(
            implied
                .iter()
                .filter(|relationship| relationship.kind.is_specialization())
                .map(|relationship| (relationship.source, relationship.target)),
        );
        Ok(Self {
            edges,
            authored_redefinitions,
        })
    }
}

/// The positional end redefinitions implied over `references` and `implied` type edges.
///
/// Shared by the solver's provisional passes and phase 4's settled synthesis so both pair ends
/// from the same derivation; see [`end_features::synthesize_positional_end_redefinitions`].
pub(crate) fn positional_end_redefinitions<R: ResolutionReferenceFact>(
    count: usize,
    owned_end_features: &[OwnedEndRecord],
    references: &[R],
    outcomes: &[ResolutionStatus],
    implied: &[ImpliedRelationship],
) -> Result<Vec<ImpliedRelationship>, ResolutionError> {
    if owned_end_features.is_empty() {
        return Ok(Vec::new());
    }
    let settled = SettledTypeEdges::collect(references, outcomes, implied)?;
    end_features::synthesize_positional_end_redefinitions(
        count,
        owned_end_features,
        settled.edges,
        &settled.authored_redefinitions,
    )
}

pub(crate) fn resolve_dense<R: ResolutionReferenceFact>(
    declarations: &[Declaration],
    declaration_facts: Option<&[DeclarationFacts]>,
    memberships: &[MembershipRecord],
    paths: &SymbolPathArena,
    references: &[R],
    starting_state: ResolutionStartingState<'_>,
) -> Result<
    (
        NameIndex,
        NameIndex,
        NameIndex,
        MembershipIndex,
        ResolutionResults,
    ),
    ResolutionError,
> {
    let supported_import_count = references
        .iter()
        .filter(|reference| supported_import_domain(*reference).is_some())
        .count();
    // Each effective edge is drawn from a finite declaration/import product. The deliberately
    // conservative bound makes failure explicit without assuming acyclic imports or relying on a
    // machine-dependent timeout.
    let pass_limit = declarations
        .len()
        .checked_mul(supported_import_count.saturating_add(1))
        .and_then(|limit| limit.checked_add(1))
        .ok_or(ResolutionError::Capacity)?
        .max(1);
    resolve_dense_with_limit(
        declarations,
        declaration_facts,
        memberships,
        paths,
        references,
        pass_limit,
        starting_state,
    )
}

pub(crate) fn resolve_dense_with_limit<R: ResolutionReferenceFact>(
    declarations: &[Declaration],
    declaration_facts: Option<&[DeclarationFacts]>,
    memberships: &[MembershipRecord],
    paths: &SymbolPathArena,
    references: &[R],
    pass_limit: usize,
    starting_state: ResolutionStartingState<'_>,
) -> Result<
    (
        NameIndex,
        NameIndex,
        NameIndex,
        MembershipIndex,
        ResolutionResults,
    ),
    ResolutionError,
> {
    let ResolutionStartingState {
        provisional_relationships,
        settled_outcomes: seed,
        settled_ambiguous_candidates,
        shadowed_library_roots,
        owned_end_features,
        feature_type_dependencies,
        proposed_imports,
        inherited_import_scopes,
        effective_import_names,
    } = starting_state;
    let membership_records = memberships;
    let memberships = MembershipIndex::build(declarations, memberships)?;
    let mut outcomes = vec![ResolutionStatus::Unsupported; references.len()];
    let mut member_access_paths: std::collections::BTreeMap<
        AuthoredReferenceId,
        Vec<ResolutionStatus>,
    > = std::collections::BTreeMap::new();
    // A settled library's outcomes are installed before the first pass and its references are then
    // left out of every slot list below, so no pass re-evaluates them. They are still *read* --
    // by the name, import and inheritance indexes each pass rebuilds -- which is what makes the
    // workspace resolve against a library that is already settled rather than against nothing.
    let settled = seed.map_or(0, <[ResolutionStatus]>::len);
    if let Some(seed) = seed {
        outcomes[..settled].copy_from_slice(seed);
    }
    let mut effective_names = if let Some(names) = effective_import_names {
        if names.len() != declarations.len() {
            return Err(ResolutionError::InvalidStorage);
        }
        // This is only a seed. The relationship loop re-derives names before declaring its
        // fixed point, so stale effective names cannot escape this pass as settled facts.
        names.to_vec()
    } else {
        derive_effective_names(declarations, declaration_facts, references, &outcomes)?
    };
    let mut direct_names = build_direct_name_index(
        declarations,
        declaration_facts,
        Some(&effective_names),
        None,
        shadowed_library_roots,
    )?;
    let mut exported_names = build_direct_name_index(
        declarations,
        declaration_facts,
        Some(&effective_names),
        Some(&memberships),
        shadowed_library_roots,
    )?;
    let all_import_slots: Vec<usize> = references
        .iter()
        .enumerate()
        .filter_map(|(index, reference)| supported_import_domain(reference).map(|_| index))
        .collect();
    let import_slots: Vec<usize> = all_import_slots
        .iter()
        .copied()
        .filter(|index| *index >= settled)
        .collect();
    // Subclassification and Conjugation are resolved first. KerML 8.3.3.1 builds
    // `Type::inheritedMemberships` from generalizations and from the owned conjugator's
    // `originalType`, and the ancestor-scoped name index used by every later reference is built
    // directly from those settled outcomes. A conjugation target may itself be a qualified name
    // through a conjugated type (`feature g ~ B::f`), so Conjugation is resolved again once that
    // index exists. KerML's other type relationships are not inheritance edges and may themselves
    // name inherited members, so resolving them in this early pass would deny them that scope.
    let subclass_slots: Vec<usize> = references
        .iter()
        .enumerate()
        .filter(|(index, _)| *index >= settled)
        .filter_map(|(index, reference)| {
            (reference.kind() == ReferenceKind::Subclassification).then_some(index)
        })
        .collect();
    let conjugation_slots: Vec<usize> = references
        .iter()
        .enumerate()
        .filter(|(index, _)| *index >= settled)
        .filter_map(|(index, reference)| {
            (reference.kind() == ReferenceKind::Conjugation).then_some(index)
        })
        .collect();
    let type_relationship_slots: Vec<usize> = references
        .iter()
        .enumerate()
        .filter(|(index, _)| *index >= settled)
        .filter_map(|(index, reference)| {
            (matches!(
                reference.kind(),
                ReferenceKind::Conjugation
                    | ReferenceKind::Unioning
                    | ReferenceKind::Intersecting
                    | ReferenceKind::Differencing
                    | ReferenceKind::Disjoining
            ) && !reference.flags().dotted)
                .then_some(index)
        })
        .collect();
    let typing_slots: Vec<usize> = references
        .iter()
        .enumerate()
        .filter(|(index, _)| *index >= settled)
        .filter_map(|(index, reference)| {
            matches!(
                reference.kind(),
                ReferenceKind::FeatureTyping | ReferenceKind::TypeFeaturing
            )
            .then_some(index)
        })
        .collect();
    // A metadata annotation's target (`@Safety{...}`'s `Safety`) must be a type -- specifically a
    // metadata def -- exactly like `FeatureTyping`, so `MetadataAnnotation` joins the same
    // `DeclarationDomain::Type`/ancestor-scoped lexical lookup as `typing_slots` below, kept as its
    // own slot list (and its own `ReferenceKind`) purely so the annotation relationship stays
    // distinct from ordinary typing/specialization in query output.
    // A filter condition's `@Name` metadata-classification test (`ReferenceKind::
    // FilterMetadataTest`, e.g. `filter @Safety;`'s `Safety`) names a metadata def exactly like a
    // `MetadataAnnotation` target, so it joins the same `DeclarationDomain::Type` slot list rather
    // than a separate one -- both resolve through the identical lexical lookup fixed point, kept
    // as a distinct `ReferenceKind` purely so filter and annotation relationships stay distinct in
    // query output.
    let metadata_annotation_slots: Vec<usize> = references
        .iter()
        .enumerate()
        .filter(|(index, _)| *index >= settled)
        .filter_map(|(index, reference)| {
            matches!(
                reference.kind(),
                ReferenceKind::MetadataAnnotation
                    | ReferenceKind::FilterMetadataTest
                    | ReferenceKind::AcceptPayloadType
                    | ReferenceKind::TypeCheckTarget
                    | ReferenceKind::MetaCastTarget
                    | ReferenceKind::FlowPayloadType
            )
            .then_some(index)
        })
        .collect();
    // `Subsetting` (`:>`) and `Redefinition` (`:>>`) targets are always features, never types, so
    // they resolve against `DeclarationDomain::Any` -- like `AliasBinding`/`ConnectorEnd` -- rather
    // than joining the Subclassification/FeatureTyping `Type` domain pass. They do read the same
    // ancestor-scoped `inherited_names` index as `FeatureTyping` (built from settled
    // Subclassification outcomes below), because both explicit redefinition (`:>> status = ...;`)
    // and subsetting of an inherited feature must be able to reach a same-named or differently-named
    // feature owned by an ancestor, not just a directly owned member.
    // `ReferenceSubsetting` (`::>`/`references`), `CrossSubsetting` (`crosses`), a feature's
    // `intersects` clause and `FeatureInverting` (`inverse of`) all name a feature through the
    // same lexical lookup a `subsets` clause uses, so they share this pass; each keeps its own
    // `ReferenceKind` so the published relationship never collapses into a plain subsetting.
    let subsetting_slots: Vec<usize> = references
        .iter()
        .enumerate()
        .filter(|(index, _)| *index >= settled)
        .filter_map(|(index, reference)| {
            (matches!(
                reference.kind(),
                ReferenceKind::Subsetting
                    | ReferenceKind::References
                    | ReferenceKind::Crosses
                    | ReferenceKind::Intersects
                    | ReferenceKind::FeatureInverting
                    // A satisfy usage reference-subsets the requirement it satisfies, so its
                    // members are inherited by the usage's body: `satisfy R by x { requirement
                    // r :>> r { ... } }` redefines the nested `r` of `R`. The redefinition can
                    // only resolve once this edge has settled, so it joins this fixed point.
                    | ReferenceKind::SatisfySource
            ) && !reference.flags().dotted)
                .then_some(index)
        })
        .collect();
    let redefinition_slots: Vec<usize> = references
        .iter()
        .enumerate()
        .filter(|(index, _)| *index >= settled)
        .filter_map(|(index, reference)| {
            (reference.kind() == ReferenceKind::Redefinition
                && !reference.flags().dotted
                && root_narrowing(reference).is_none())
            .then_some(index)
        })
        .collect();
    // An alias target can be any element (not just a Type), so `AliasBinding` resolves against
    // `DeclarationDomain::Any` rather than joining the Subclassification/FeatureTyping `Type`
    // domain passes; it does not read inherited scope either, so it can settle alongside
    // Subclassification, independently of the ancestor closures built below.
    let alias_slots: Vec<usize> = references
        .iter()
        .enumerate()
        .filter(|(index, _)| *index >= settled)
        .filter_map(|(index, reference)| {
            (reference.kind() == ReferenceKind::AliasBinding).then_some(index)
        })
        .collect();
    // A connector end can reference any feature (not just a Type), exactly like an alias target,
    // so `ConnectorEnd` resolves against `DeclarationDomain::Any` alongside `AliasBinding` rather
    // than joining the Subclassification/FeatureTyping `Type` domain passes; it does not read
    // inherited scope either.
    let connector_end_slots: Vec<usize> = references
        .iter()
        .enumerate()
        .filter(|(index, _)| *index >= settled)
        .filter_map(|(index, reference)| {
            (reference.kind() == ReferenceKind::ConnectorEnd).then_some(index)
        })
        .collect();
    // A succession end (`first`/`then` in a `FirstStmt`) can reference any owned action feature
    // (not just a Type), exactly like a connector end, so `Succession` resolves against
    // `DeclarationDomain::Any` alongside `ConnectorEnd` rather than joining the Subclassification/
    // FeatureTyping `Type` domain passes; it does not read inherited scope either.
    let succession_slots: Vec<usize> = references
        .iter()
        .enumerate()
        .filter(|(index, _)| *index >= settled)
        .filter_map(|(index, reference)| {
            (reference.kind() == ReferenceKind::Succession).then_some(index)
        })
        .collect();
    // Entry/do/exit action bindings, a state's initial-state (`then`) target, and a constraint/
    // calc expression's feature-reference operands (`ExpressionOperand`) can each reference any
    // owned feature (not just a Type), exactly like `Succession`, so they resolve against
    // `DeclarationDomain::Any` alongside it rather than joining the Subclassification/FeatureTyping
    // `Type` domain passes; none of them read inherited scope either.
    // A `satisfy <requirement> by <element>;` statement's source/target operands can each
    // reference any owned feature (not just a Type), exactly like `Succession`/`TransitionSource`,
    // so they join `state_binding_slots`'s `DeclarationDomain::Any` pass rather than the
    // Subclassification/FeatureTyping `Type` domain passes.
    // An `Expression::Invocation`/`Constructor` callee (`InvocationCallee`) can likewise name any
    // owned feature (a calc/function) or a type (a constructor), not just a Type, so it joins this
    // same `DeclarationDomain::Any` pass.
    // A metadata annotation's `about` target (`MetadataAnnotationAbout`) is an arbitrary element,
    // resolved through the same `DeclarationDomain::Any` lexical lookup, so it joins here too.
    let state_binding_slots: Vec<usize> = references
        .iter()
        .enumerate()
        .filter(|(index, _)| *index >= settled)
        .filter_map(|(index, reference)| {
            matches!(
                reference.kind(),
                ReferenceKind::EntryActionBinding
                    | ReferenceKind::DoActionBinding
                    | ReferenceKind::ExitActionBinding
                    | ReferenceKind::InitialState
                    | ReferenceKind::ExpressionOperand
                    | ReferenceKind::QuantityUnit
                    | ReferenceKind::TransitionSource
                    | ReferenceKind::TransitionTarget
                    | ReferenceKind::TransitionTrigger
                    | ReferenceKind::TransitionEffect
                    | ReferenceKind::SatisfySource
                    | ReferenceKind::SatisfyTarget
                    | ReferenceKind::BindSource
                    | ReferenceKind::BindTarget
                    | ReferenceKind::IncludeUseCase
                    | ReferenceKind::ViewExpose
                    | ReferenceKind::InvocationCallee
                    | ReferenceKind::MetadataAccessTarget
                    | ReferenceKind::ThenTarget
                    | ReferenceKind::AcceptVia
                    | ReferenceKind::SendTarget
                    | ReferenceKind::TerminateTarget
                    | ReferenceKind::FlowSource
                    | ReferenceKind::FlowTarget
                    | ReferenceKind::StakeholderTarget
                    | ReferenceKind::PurposeTarget
                    | ReferenceKind::VerifyRequirementTarget
                    | ReferenceKind::AssignTarget
                    | ReferenceKind::DependencyClient
                    | ReferenceKind::DependencySupplier
                    | ReferenceKind::PerformParameterTarget
                    | ReferenceKind::MetadataAnnotationAbout
                    | ReferenceKind::Annotation
                    | ReferenceKind::FeatureChaining
                    | ReferenceKind::ExplicitRelationshipEndpoint
            )
            // Dotted feature chains are resolved hop by hop below.
            .then(|| {
                !(matches!(
                    reference.kind(),
                    ReferenceKind::FeatureChaining
                        | ReferenceKind::ExplicitRelationshipEndpoint
                        | ReferenceKind::SatisfySource
                        | ReferenceKind::SatisfyTarget
                        | ReferenceKind::TransitionSource
                        | ReferenceKind::TransitionTarget
                        | ReferenceKind::TransitionTrigger
                        | ReferenceKind::TransitionEffect
                ) && reference.flags().dotted)
            })
            .unwrap_or(false)
            .then_some(index)
        })
        .collect();
    // `MemberAccessOperand` (a dotted feature-chain access, e.g. `t.bead`, `f.a`) must run after
    // effective typing has settled and `inherited_names` has been extended with effective-type
    // entries below (`extend_inherited_names_with_effective_types`), because its interior segments are looked
    // up as members of each hop's resolved *type*, not the hop's own declaration -- exactly the
    // index that extension builds. It cannot join `state_binding_slots` above, which runs before
    // that extension exists.
    let member_access_slots: Vec<usize> = references
        .iter()
        .enumerate()
        .filter(|(index, _)| *index >= settled)
        .filter_map(|(index, reference)| {
            // A dotted subsetting-family target (`subsets a.b`, `crosses a.b`, `inverse of
            // a.b`, `chains a.b`) is a KerML `FeatureChain`, walked hop by hop exactly like a
            // member access; its `ReferenceKind` stays the authored relationship.
            // A named argument's parameter Redefinition is looked up among the members of the
            // invocation's settled callee, which is its root narrowing.
            (matches!(
                reference.kind(),
                ReferenceKind::MemberAccessOperand
                    | ReferenceKind::ExplicitRelationshipEndpoint
                    | ReferenceKind::AllocateSource
                    | ReferenceKind::AllocateTarget
                    | ReferenceKind::BindSource
                    | ReferenceKind::BindTarget
            ) || (reference.kind() == ReferenceKind::Redefinition
                && root_narrowing(reference).is_some())
                || (reference.flags().dotted
                    && matches!(
                        reference.kind(),
                        ReferenceKind::Subsetting
                            | ReferenceKind::References
                            | ReferenceKind::Crosses
                            | ReferenceKind::Redefinition
                            | ReferenceKind::FeatureInverting
                            | ReferenceKind::FeatureChaining
                            | ReferenceKind::SatisfySource
                            | ReferenceKind::SatisfyTarget
                            | ReferenceKind::TransitionSource
                            | ReferenceKind::TransitionTarget
                            | ReferenceKind::TransitionTrigger
                            | ReferenceKind::TransitionEffect
                            // A feature's type relationship operand may be an
                            // `OwnedFeatureChain` (`differences b.f`, KerML 8.2.4.3.1).
                            | ReferenceKind::Unioning
                            | ReferenceKind::Intersecting
                            | ReferenceKind::Differencing
                            | ReferenceKind::Disjoining
                    )))
            .then_some(index)
        })
        .collect();
    let mut work = ResolutionWork {
        direct_index_entries: u64::try_from(direct_names.candidates.len())
            .map_err(|_| ResolutionError::Capacity)?,
        ..ResolutionWork::default()
    };
    let mut effective_imports = NameIndex::build(proposed_imports.to_vec())?;
    let mut exported_imports = NameIndex::build(Vec::new())?;
    let mut ambiguous_candidates = settled_ambiguous_candidates.to_vec();
    let mut candidates = Vec::new();
    let mut next_candidates = Vec::new();
    let mut converged = false;
    let mut import_cycle = crate::resolve::results::FeedbackCycle::default();

    for _ in 0..pass_limit {
        work.passes = work
            .passes
            .checked_add(1)
            .ok_or(ResolutionError::Capacity)?;
        ambiguous_candidates.clear();
        ambiguous_candidates.extend_from_slice(settled_ambiguous_candidates);
        for index in import_slots.iter().copied() {
            work.import_evaluations = work
                .import_evaluations
                .checked_add(1)
                .ok_or(ResolutionError::Capacity)?;
            let reference = &references[index];
            outcomes[index] = resolve_reference(
                declarations,
                paths,
                reference,
                supported_import_domain(reference).ok_or(ResolutionError::InvalidStorage)?,
                ResolutionIndexes {
                    direct_names: &direct_names,
                    exported_names: &exported_names,
                    memberships: Some(&memberships),
                    effective_imports: Some(&effective_imports),
                    exported_imports: Some(&exported_imports),
                    inherited_names: inherited_import_scopes,
                },
                ResolutionScratch {
                    ambiguous_candidates: &mut ambiguous_candidates,
                    candidates: &mut candidates,
                    next_candidates: &mut next_candidates,
                    work: &mut work,
                },
            )?;
        }
        let (next_effective_imports, next_exported_imports) = build_effective_import_indexes(
            declarations,
            declaration_facts,
            &memberships,
            references,
            &all_import_slots,
            ImportNameSources {
                direct_names: &direct_names,
                exported_names: &exported_names,
                effective_imports: &effective_imports,
                exported_imports: &exported_imports,
                inherited_names: inherited_import_scopes,
            },
            &outcomes,
        )?;
        let next_effective_imports = next_effective_imports.with_additional(proposed_imports)?;
        if next_effective_imports == effective_imports && next_exported_imports == exported_imports
        {
            effective_imports = next_effective_imports;
            exported_imports = next_exported_imports;
            converged = true;
            break;
        }
        let repeated = import_cycle.repeats((
            next_effective_imports.clone(),
            next_exported_imports.clone(),
        ));
        effective_imports = next_effective_imports;
        exported_imports = next_exported_imports;
        if repeated {
            break;
        }
    }

    let mut solver_status = if converged {
        SolverStatus::Converged
    } else {
        for index in import_slots
            .iter()
            .chain(&subclass_slots)
            .chain(&conjugation_slots)
            .chain(&type_relationship_slots)
            .chain(&typing_slots)
            .chain(&state_binding_slots)
            .chain(&subsetting_slots)
            .chain(&redefinition_slots)
            .chain(&alias_slots)
            .chain(&connector_end_slots)
            .chain(&succession_slots)
            .chain(&metadata_annotation_slots)
            .chain(&member_access_slots)
            .copied()
        {
            outcomes[index] = ResolutionStatus::NonConverged;
        }
        ambiguous_candidates.clear();
        ambiguous_candidates.extend_from_slice(settled_ambiguous_candidates);
        SolverStatus::NonConverged
    };

    let mut inherited_names = InheritedNameIndex::empty()?;
    if converged {
        for index in subclass_slots.iter().chain(&conjugation_slots).copied() {
            work.downstream_evaluations = work
                .downstream_evaluations
                .checked_add(1)
                .ok_or(ResolutionError::Capacity)?;
            outcomes[index] = resolve_reference(
                declarations,
                paths,
                &references[index],
                reference_target_domain(references[index].kind()),
                ResolutionIndexes {
                    direct_names: &direct_names,
                    exported_names: &exported_names,
                    memberships: Some(&memberships),
                    effective_imports: Some(&effective_imports),
                    exported_imports: Some(&exported_imports),
                    inherited_names: None,
                },
                ResolutionScratch {
                    ambiguous_candidates: &mut ambiguous_candidates,
                    candidates: &mut candidates,
                    next_candidates: &mut next_candidates,
                    work: &mut work,
                },
            )?;
        }

        // Ancestor-scoped inherited-member lookup is built once here, over the now-settled
        // Subclassification and Conjugation outcomes above, as its own bounded fixed point:
        // diamond ancestry (Left -> Base and Right -> Base) is visited once per declaration
        // because the closure is a set, and a specialization cycle is detected explicitly rather
        // than looped forever. Cyclic ancestry stays subclassification-only; conjugation is an
        // inheritance source, not a specialization cycle.
        let (_, cyclic_ancestry) = build_ancestor_closures_with_implied(
            declarations,
            references,
            &outcomes,
            provisional_relationships,
        )?;
        let (inheritance_closures, _) = build_member_inheritance_closures(
            declarations,
            references,
            &outcomes,
            provisional_relationships,
        )?;
        inherited_names =
            build_inherited_name_index(declarations, &direct_names, &inheritance_closures)?;

        for index in typing_slots.iter().copied() {
            work.downstream_evaluations = work
                .downstream_evaluations
                .checked_add(1)
                .ok_or(ResolutionError::Capacity)?;
            let reference = &references[index];
            if owner_chain_is_cyclic(declarations, reference.source(), &cyclic_ancestry)? {
                outcomes[index] = ResolutionStatus::NonConverged;
                continue;
            }
            outcomes[index] = resolve_reference(
                declarations,
                paths,
                reference,
                DeclarationDomain::Type,
                ResolutionIndexes {
                    direct_names: &direct_names,
                    exported_names: &exported_names,
                    memberships: Some(&memberships),
                    effective_imports: Some(&effective_imports),
                    exported_imports: Some(&exported_imports),
                    inherited_names: Some(&inherited_names),
                },
                ResolutionScratch {
                    ambiguous_candidates: &mut ambiguous_candidates,
                    candidates: &mut candidates,
                    next_candidates: &mut next_candidates,
                    work: &mut work,
                },
            )?;
        }

        for index in metadata_annotation_slots.iter().copied() {
            work.downstream_evaluations = work
                .downstream_evaluations
                .checked_add(1)
                .ok_or(ResolutionError::Capacity)?;
            let reference = &references[index];
            if owner_chain_is_cyclic(declarations, reference.source(), &cyclic_ancestry)? {
                outcomes[index] = ResolutionStatus::NonConverged;
                continue;
            }
            outcomes[index] = resolve_reference(
                declarations,
                paths,
                reference,
                DeclarationDomain::Type,
                ResolutionIndexes {
                    direct_names: &direct_names,
                    exported_names: &exported_names,
                    memberships: Some(&memberships),
                    effective_imports: Some(&effective_imports),
                    exported_imports: Some(&exported_imports),
                    inherited_names: Some(&inherited_names),
                },
                ResolutionScratch {
                    ambiguous_candidates: &mut ambiguous_candidates,
                    candidates: &mut candidates,
                    next_candidates: &mut next_candidates,
                    work: &mut work,
                },
            )?;
        }

        // Settle aliases against the already-complete import, subclassification, and typing
        // scopes before entering the mutually recursive subsetting/redefinition solver. Most
        // aliases are package members and are final here; only an unresolved alias nested in a
        // Type needs another evaluation when that Type's relationship-derived ancestry changes.
        for index in alias_slots.iter().copied() {
            work.downstream_evaluations = work
                .downstream_evaluations
                .checked_add(1)
                .ok_or(ResolutionError::Capacity)?;
            outcomes[index] = resolve_reference(
                declarations,
                paths,
                &references[index],
                DeclarationDomain::Any,
                ResolutionIndexes {
                    direct_names: &direct_names,
                    exported_names: &exported_names,
                    memberships: Some(&memberships),
                    effective_imports: Some(&effective_imports),
                    exported_imports: Some(&exported_imports),
                    inherited_names: Some(&inherited_names),
                },
                ResolutionScratch {
                    ambiguous_candidates: &mut ambiguous_candidates,
                    candidates: &mut candidates,
                    next_candidates: &mut next_candidates,
                    work: &mut work,
                },
            )?;
        }
        let cyclic_alias_sources =
            detect_cyclic_alias_bindings(declarations, references, &outcomes)?;
        for index in alias_slots.iter().copied() {
            if cyclic_alias_sources.contains(&references[index].source()) {
                outcomes[index] = ResolutionStatus::NonConverged;
            }
        }

        // A Feature's supertypes include its FeatureTyping, Subsetting, and Redefinition generals.
        // Since Subsetting and Redefinition themselves use that inherited member scope, settle the
        // specialization closure and those two relationship families together at a deterministic
        // pass barrier. This
        // is required for nested redefinitions such as `:>> quantityDimension { :>>
        // quantityPowerFactors = ...; }`: the outer redefinition first inherits
        // `QuantityDimension`, which makes the inner redefinition's target visible on the next
        // pass.
        let relationship_pass_limit = declarations
            .len()
            .checked_add(1)
            .ok_or(ResolutionError::Capacity)?;
        let mut relationships_converged = false;
        let mut relationship_scopes = std::collections::BTreeSet::new();
        for index in subsetting_slots.iter().chain(&redefinition_slots) {
            let mut owner = declarations
                .get(references[*index].source().index())
                .ok_or(ResolutionError::InvalidStorage)?
                .owner;
            while let Some(current) = owner {
                relationship_scopes.insert(current);
                owner = declarations
                    .get(current.index())
                    .ok_or(ResolutionError::InvalidStorage)?
                    .owner;
            }
        }
        // An alias can consume inherited names only when it is nested in a Type. Top-level and
        // package aliases use direct/imported namespace lookup, so adding all their package owner
        // chains would expand the scoped inherited-name index without changing any lookup.
        for index in &alias_slots {
            let mut owner = declarations
                .get(references[*index].source().index())
                .ok_or(ResolutionError::InvalidStorage)?
                .owner;
            while let Some(current) = owner {
                let declaration = declarations
                    .get(current.index())
                    .ok_or(ResolutionError::InvalidStorage)?;
                if DeclarationDomain::Type.accepts(declaration.kind) {
                    relationship_scopes.insert(current);
                }
                owner = declaration.owner;
            }
        }
        // Qualified relationship targets can traverse a named intermediate Feature. Add every
        // declaration whose authored or effective long/short name occurs before the final
        // segment. KerML 7.3.4.5 makes an unnamed redefining Feature's first redefined Feature its
        // effective name and requires that implicit name to participate in resolution exactly as
        // an authored name does. SysML `PerformActionUsage::namingFeature` does the same for an
        // anonymous `perform Pkg::action`. Omitting those declarations here makes paths such as
        // `Mid::faces::edge` or `:>> providePower::generate` stop at the anonymous feature.
        //
        // Only those two families acquire an effective name during this fixed point, so track that
        // bounded candidate set rather than rescanning every declaration on every relationship
        // pass. The final publication index is still rebuilt without a filter after the
        // relationships converge.
        let mut relationship_intermediate_names = std::collections::BTreeSet::new();
        for index in subsetting_slots.iter().chain(&redefinition_slots) {
            let (segments, _) = paths
                .get(references[*index].path())
                .ok_or(ResolutionError::InvalidStorage)?;
            relationship_intermediate_names.extend(
                segments
                    .get(..segments.len().saturating_sub(1))
                    .unwrap_or_default()
                    .iter()
                    .copied(),
            );
        }
        let mut effective_scope_candidates = std::collections::BTreeSet::new();
        for reference in references.iter().filter(|reference| {
            reference.kind() == ReferenceKind::Redefinition
                || (reference.kind() == ReferenceKind::References
                    && declarations
                        .get(reference.source().index())
                        .is_some_and(|source| source.kind == DeclarationKind::PerformActionUsage))
        }) {
            effective_scope_candidates.insert(reference.source());
        }
        for (index, declaration) in declarations.iter().enumerate() {
            let long_name_matches = declaration
                .name
                .resolved()
                .is_some_and(|name| relationship_intermediate_names.contains(&name));
            let short_name_matches = declaration_facts
                .and_then(|facts| facts.get(index))
                .and_then(|facts| facts.short_name.resolved())
                .is_some_and(|name| relationship_intermediate_names.contains(&name));
            if long_name_matches || short_name_matches {
                relationship_scopes.insert(
                    DeclarationId::from_index(index).map_err(|_| ResolutionError::Capacity)?,
                );
            }
        }
        let add_matching_effective_scopes =
            |names: &[EffectiveNameFacts],
             scopes: &mut std::collections::BTreeSet<DeclarationId>| {
                for declaration in effective_scope_candidates.iter().copied() {
                    let Some(facts) = names.get(declaration.index()) else {
                        continue;
                    };
                    if [facts.name, facts.short_name].into_iter().any(|outcome| {
                        matches!(
                            outcome,
                            EffectiveNameOutcome::Resolved(name)
                                if relationship_intermediate_names.contains(&name)
                        )
                    }) {
                        scopes.insert(declaration);
                    }
                }
            };
        add_matching_effective_scopes(&effective_names, &mut relationship_scopes);
        let mut settled_specialization_closures: Option<Vec<Box<[DeclarationId]>>> = None;
        let mut aliases_require_full_resolution = false;
        for _ in 0..relationship_pass_limit {
            let previous = subsetting_slots
                .iter()
                .chain(&redefinition_slots)
                .chain(&alias_slots)
                .filter_map(|index| match outcomes[*index] {
                    ResolutionStatus::Resolved(target) => Some((
                        references[*index].source(),
                        target,
                        references[*index].kind(),
                    )),
                    _ => None,
                })
                .collect::<Vec<_>>();
            // Same-name implicit Redefinitions are semantic Specializations too. Derive the
            // current pass's exact owner-local edges before building inherited scope so nested
            // body references can consume their enclosing Feature's inherited members in this
            // pass. The derivation is indexed by direct owner/name and bounded by the same solver
            // pass limit; it is not a recursive query from each nested reference.
            let mut pass_provisional_relationships = provisional_relationships.to_vec();
            pass_provisional_relationships.extend(
                synthesize_implied_redefinitions(
                    declarations,
                    membership_records,
                    references,
                    &direct_names,
                    &outcomes,
                    &effective_names,
                )?
                .into_vec(),
            );
            let positional_ends = positional_end_redefinitions(
                declarations.len(),
                owned_end_features,
                references,
                &outcomes,
                &pass_provisional_relationships,
            )?;
            pass_provisional_relationships.extend(positional_ends);
            pass_provisional_relationships.sort_by_key(|relationship| {
                (
                    relationship.kind,
                    relationship.source.0,
                    relationship.target.0,
                )
            });
            pass_provisional_relationships.dedup();
            let (specialization_closures, _) = build_specialization_ancestor_closures(
                declarations,
                references,
                &outcomes,
                &pass_provisional_relationships,
                feature_type_dependencies,
            )?;
            let alias_scope_changed = |source: DeclarationId| -> Result<bool, ResolutionError> {
                let Some(previous) = settled_specialization_closures.as_ref() else {
                    return Ok(true);
                };
                let mut scope = declarations
                    .get(source.index())
                    .ok_or(ResolutionError::InvalidStorage)?
                    .owner;
                while let Some(current) = scope {
                    if previous.get(current.index()) != specialization_closures.get(current.index())
                    {
                        return Ok(true);
                    }
                    scope = declarations
                        .get(current.index())
                        .ok_or(ResolutionError::InvalidStorage)?
                        .owner;
                }
                Ok(false)
            };
            let mut aliases_to_resolve = Vec::new();
            for index in alias_slots.iter().copied() {
                if aliases_require_full_resolution
                    || (!matches!(
                        outcomes[index],
                        ResolutionStatus::Resolved(_) | ResolutionStatus::NonConverged
                    ) && alias_scope_changed(references[index].source())?)
                {
                    aliases_to_resolve.push(index);
                }
            }
            // Release the previous index before building its replacement, so the two never
            // coexist.
            drop(std::mem::replace(
                &mut inherited_names,
                InheritedNameIndex::empty()?,
            ));
            inherited_names = build_inherited_name_index_for_scopes(
                declarations,
                &direct_names,
                &specialization_closures,
                Some(&relationship_scopes),
            )?;
            settled_specialization_closures = Some(specialization_closures);
            aliases_require_full_resolution = false;

            // KerML AliasMember is a Membership of the aliased memberElement, not a semantic
            // wrapper around it. Resolve aliases inside this same fixed point so specialization
            // scope can traverse an alias target on the following pass. This also covers aliases
            // nested in typed/redefined Features without depending on source order.
            for index in aliases_to_resolve {
                work.downstream_evaluations = work
                    .downstream_evaluations
                    .checked_add(1)
                    .ok_or(ResolutionError::Capacity)?;
                let reference = &references[index];
                outcomes[index] = resolve_reference(
                    declarations,
                    paths,
                    reference,
                    DeclarationDomain::Any,
                    ResolutionIndexes {
                        direct_names: &direct_names,
                        exported_names: &exported_names,
                        memberships: Some(&memberships),
                        effective_imports: Some(&effective_imports),
                        exported_imports: Some(&exported_imports),
                        inherited_names: Some(&inherited_names),
                    },
                    ResolutionScratch {
                        ambiguous_candidates: &mut ambiguous_candidates,
                        candidates: &mut candidates,
                        next_candidates: &mut next_candidates,
                        work: &mut work,
                    },
                )?;
            }
            let cyclic_alias_sources =
                detect_cyclic_alias_bindings(declarations, references, &outcomes)?;
            for index in alias_slots.iter().copied() {
                if cyclic_alias_sources.contains(&references[index].source()) {
                    outcomes[index] = ResolutionStatus::NonConverged;
                }
            }

            for index in subsetting_slots.iter().chain(&redefinition_slots).copied() {
                work.downstream_evaluations = work
                    .downstream_evaluations
                    .checked_add(1)
                    .ok_or(ResolutionError::Capacity)?;
                let reference = &references[index];
                if owner_chain_is_cyclic(declarations, reference.source(), &cyclic_ancestry)? {
                    outcomes[index] = ResolutionStatus::NonConverged;
                    continue;
                }
                outcomes[index] = resolve_reference(
                    declarations,
                    paths,
                    reference,
                    DeclarationDomain::Any,
                    ResolutionIndexes {
                        direct_names: &direct_names,
                        exported_names: &exported_names,
                        memberships: Some(&memberships),
                        effective_imports: Some(&effective_imports),
                        exported_imports: Some(&exported_imports),
                        inherited_names: Some(&inherited_names),
                    },
                    ResolutionScratch {
                        ambiguous_candidates: &mut ambiguous_candidates,
                        candidates: &mut candidates,
                        next_candidates: &mut next_candidates,
                        work: &mut work,
                    },
                )?;
            }
            let current = subsetting_slots
                .iter()
                .chain(&redefinition_slots)
                .chain(&alias_slots)
                .filter_map(|index| match outcomes[*index] {
                    ResolutionStatus::Resolved(target) => Some((
                        references[*index].source(),
                        target,
                        references[*index].kind(),
                    )),
                    _ => None,
                })
                .collect::<Vec<_>>();
            // Effective identification can only settle after its first Redefinition does. Derive
            // it at the relationship barrier, rather than rescanning the full declaration and
            // reference tables after every intermediate pass. If names change, publish fresh name
            // indexes and give relationships another pass; otherwise both fact families have
            // reached the same fixed point.
            if current == previous {
                let next_effective_names =
                    derive_effective_names(declarations, declaration_facts, references, &outcomes)?;
                if next_effective_names == effective_names {
                    relationships_converged = true;
                    break;
                }
                effective_names = next_effective_names;
                aliases_require_full_resolution = true;
                add_matching_effective_scopes(&effective_names, &mut relationship_scopes);
                direct_names = build_direct_name_index(
                    declarations,
                    declaration_facts,
                    Some(&effective_names),
                    None,
                    shadowed_library_roots,
                )?;
                exported_names = build_direct_name_index(
                    declarations,
                    declaration_facts,
                    Some(&effective_names),
                    Some(&memberships),
                    shadowed_library_roots,
                )?;
            }
        }
        if !relationships_converged {
            for index in subsetting_slots
                .iter()
                .chain(&redefinition_slots)
                .chain(&type_relationship_slots)
                .chain(&member_access_slots)
                .copied()
            {
                outcomes[index] = ResolutionStatus::NonConverged;
            }
            converged = false;
            solver_status = SolverStatus::NonConverged;
        } else {
            // The converged relationship pass just built this closure from the same settled
            // outcomes. Reuse that immutable result at the barrier instead of repeating the
            // whole transitive closure over every authored and provisional specialization edge.
            let specialization_closures = settled_specialization_closures
                .as_deref()
                .ok_or(ResolutionError::InvalidStorage)?;
            // Release the previous index before building its replacement, so the two never
            // coexist.
            drop(std::mem::replace(
                &mut inherited_names,
                InheritedNameIndex::empty()?,
            ));
            inherited_names =
                build_inherited_name_index(declarations, &direct_names, specialization_closures)?;
            // Non-ancestry type relationships use ordinary KerML local resolution. A Feature is a
            // Type, so operands of `unions`, `intersects`, `differences`, `disjoint from`, and
            // conjugation may be memberships inherited by the relationship owner's scope.
            for index in type_relationship_slots.iter().copied() {
                work.downstream_evaluations = work
                    .downstream_evaluations
                    .checked_add(1)
                    .ok_or(ResolutionError::Capacity)?;
                let reference = &references[index];
                if owner_chain_is_cyclic(declarations, reference.source(), &cyclic_ancestry)? {
                    outcomes[index] = ResolutionStatus::NonConverged;
                    continue;
                }
                outcomes[index] = resolve_reference(
                    declarations,
                    paths,
                    reference,
                    reference_target_domain(reference.kind()),
                    ResolutionIndexes {
                        direct_names: &direct_names,
                        exported_names: &exported_names,
                        memberships: Some(&memberships),
                        effective_imports: Some(&effective_imports),
                        exported_imports: Some(&exported_imports),
                        inherited_names: Some(&inherited_names),
                    },
                    ResolutionScratch {
                        ambiguous_candidates: &mut ambiguous_candidates,
                        candidates: &mut candidates,
                        next_candidates: &mut next_candidates,
                        work: &mut work,
                    },
                )?;
            }
            // KerML 8.2.3.5.3 local resolution includes a Type's inherited memberships. These
            // ordinary Any-domain references have no role in settling imports, ancestry, or
            // effective typing, so resolve them exactly once against the final canonical scope.
            // This is one indexed pass over authored references, not a query-time search. Dotted
            // spellings are feature chains and therefore use the same type-directed hop resolver
            // as expression member access.
            for index in state_binding_slots
                .iter()
                .chain(&connector_end_slots)
                .chain(&succession_slots)
                .copied()
            {
                work.downstream_evaluations = work
                    .downstream_evaluations
                    .checked_add(1)
                    .ok_or(ResolutionError::Capacity)?;
                let reference = &references[index];
                if owner_chain_is_cyclic(declarations, reference.source(), &cyclic_ancestry)? {
                    outcomes[index] = ResolutionStatus::NonConverged;
                    continue;
                }
                let indexes = ResolutionIndexes {
                    direct_names: &direct_names,
                    exported_names: &exported_names,
                    memberships: Some(&memberships),
                    effective_imports: Some(&effective_imports),
                    exported_imports: Some(&exported_imports),
                    inherited_names: Some(&inherited_names),
                };
                let scratch = ResolutionScratch {
                    ambiguous_candidates: &mut ambiguous_candidates,
                    candidates: &mut candidates,
                    next_candidates: &mut next_candidates,
                    work: &mut work,
                };
                let mut path = Vec::new();
                outcomes[index] = if reference.flags().dotted {
                    resolve_member_access_reference_with_path(
                        declarations,
                        paths,
                        reference,
                        &outcomes,
                        indexes,
                        scratch,
                        Some(&mut path),
                    )?
                } else {
                    resolve_reference(
                        declarations,
                        paths,
                        reference,
                        DeclarationDomain::Any,
                        indexes,
                        scratch,
                    )?
                };
                if reference.flags().dotted {
                    member_access_paths.insert(
                        AuthoredReferenceId::from_index(index)
                            .map_err(|_| ResolutionError::Capacity)?,
                        path,
                    );
                }
            }
            // Dotted member access consumes the final effective member scope.
            for index in member_access_slots.iter().copied() {
                work.downstream_evaluations = work
                    .downstream_evaluations
                    .checked_add(1)
                    .ok_or(ResolutionError::Capacity)?;
                let mut path = Vec::new();
                let outcome = resolve_member_access_reference_with_path(
                    declarations,
                    paths,
                    &references[index],
                    &outcomes,
                    ResolutionIndexes {
                        direct_names: &direct_names,
                        exported_names: &exported_names,
                        memberships: Some(&memberships),
                        effective_imports: Some(&effective_imports),
                        exported_imports: Some(&exported_imports),
                        inherited_names: Some(&inherited_names),
                    },
                    ResolutionScratch {
                        ambiguous_candidates: &mut ambiguous_candidates,
                        candidates: &mut candidates,
                        next_candidates: &mut next_candidates,
                        work: &mut work,
                    },
                    Some(&mut path),
                )?;
                outcomes[index] = outcome;
                member_access_paths.insert(
                    AuthoredReferenceId::from_index(index)
                        .map_err(|_| ResolutionError::Capacity)?,
                    path,
                );
            }
        }
    }
    #[cfg(test)]
    {
        work.effective_index_entries = u64::try_from(effective_imports.candidates.len())
            .map_err(|_| ResolutionError::Capacity)?;
    }

    // Publish the same canonical implied-redefinition derivation used provisionally by the
    // relationship fixed point above. The provisional edges were isolated pass inputs; only this
    // settled result enters the publication.
    let implied_relationships = if converged {
        let mut implied = synthesize_implied_redefinitions(
            declarations,
            membership_records,
            references,
            &direct_names,
            &outcomes,
            &effective_names,
        )?
        .into_vec();
        // Positional end redefinitions are not settled here: their pairing reads the owning
        // Type's implied library supertypes, which phase 4 settles
        // (`synthesize_implied_relationships`). The provisional pairing above only scoped name
        // resolution.
        let cyclic_alias_sources =
            detect_cyclic_alias_bindings(declarations, references, &outcomes)?;
        implied.extend(
            synthesize_implied_alias_bindings(
                declarations,
                references,
                &outcomes,
                &cyclic_alias_sources,
            )?
            .into_vec(),
        );
        implied.sort_by_key(|relationship| {
            (
                relationship.kind,
                relationship.source.0,
                relationship.target.0,
            )
        });
        implied.dedup();
        implied.into_boxed_slice()
    } else {
        Box::default()
    };

    // A qualified workspace reference names each qualifier segment, but publishes only its last
    // target. Replay the traversal over the final scopes to learn what each prefix named, so a
    // rename or a search for uses of `P` finds `P::Foo`. A settled library's references are left
    // out: nothing edits a library, and its qualifiers are the bulk of the corpus.
    let mut qualifier_paths = std::collections::BTreeMap::new();
    for (index, reference) in references.iter().enumerate().skip(settled) {
        if reference.flags().dotted
            || reference.kind() == ReferenceKind::MemberAccessOperand
            || matches!(outcomes[index], ResolutionStatus::NonConverged)
            || paths
                .get(reference.path())
                .is_none_or(|(segments, _)| segments.len() < 2)
        {
            continue;
        }
        let mut hops = Vec::new();
        resolve_reference_with_path(
            declarations,
            paths,
            reference,
            DeclarationDomain::Any,
            ResolutionIndexes {
                direct_names: &direct_names,
                exported_names: &exported_names,
                memberships: Some(&memberships),
                effective_imports: Some(&effective_imports),
                exported_imports: Some(&exported_imports),
                inherited_names: Some(&inherited_names),
            },
            ResolutionScratch {
                ambiguous_candidates: &mut ambiguous_candidates,
                candidates: &mut candidates,
                next_candidates: &mut next_candidates,
                work: &mut work,
            },
            Some(&mut hops),
        )?;
        qualifier_paths.insert(
            AuthoredReferenceId::from_index(index).map_err(|_| ResolutionError::Capacity)?,
            hops.into_boxed_slice(),
        );
    }

    for (index, reference) in references.iter().enumerate() {
        // Every dotted reference is a feature chain whose per-hop outcomes are its chaining
        // features, so the path is published for each of them, seeded or not.
        if reference.kind() != ReferenceKind::MemberAccessOperand && !reference.flags().dotted {
            continue;
        }
        let reference_id =
            AuthoredReferenceId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
        // Seeded library outcomes skip the downstream solver slots. Capture their paths by
        // replaying the same canonical traversal over the final immutable scopes; no outcome
        // or relationship is changed. This keeps cold and seeded publications equivalent.
        if index < settled
            && !member_access_paths.contains_key(&reference_id)
            && !matches!(outcomes[index], ResolutionStatus::NonConverged)
        {
            let mut path = Vec::new();
            resolve_member_access_reference_with_path(
                declarations,
                paths,
                reference,
                &outcomes,
                ResolutionIndexes {
                    direct_names: &direct_names,
                    exported_names: &exported_names,
                    memberships: Some(&memberships),
                    effective_imports: Some(&effective_imports),
                    exported_imports: Some(&exported_imports),
                    inherited_names: Some(&inherited_names),
                },
                ResolutionScratch {
                    ambiguous_candidates: &mut ambiguous_candidates,
                    candidates: &mut candidates,
                    next_candidates: &mut next_candidates,
                    work: &mut work,
                },
                Some(&mut path),
            )?;
            member_access_paths.insert(reference_id, path);
        }
        let path = member_access_paths
            .entry(AuthoredReferenceId::from_index(index).map_err(|_| ResolutionError::Capacity)?)
            .or_default();
        if path.is_empty() && matches!(outcomes[index], ResolutionStatus::NonConverged) {
            path.push(ResolutionStatus::NonConverged);
        }
        let count = paths
            .get(reference.path())
            .ok_or(ResolutionError::InvalidStorage)?
            .0
            .len();
        path.resize(count, ResolutionStatus::Unresolved);
    }

    Ok((
        direct_names,
        effective_imports,
        exported_imports,
        memberships,
        ResolutionResults {
            alias_failures: std::collections::BTreeSet::new(),
            member_access_paths: member_access_paths
                .into_iter()
                .map(|(reference, path)| (reference, path.into_boxed_slice()))
                .collect(),
            qualifier_paths,
            outcomes: outcomes.into_boxed_slice(),
            ambiguous_candidates: ambiguous_candidates.into_boxed_slice(),
            inherited_names: std::sync::Arc::new(inherited_names),
            effective_names: effective_names.into_boxed_slice(),
            solver_status,
            implied_relationships,
            authored_relationships: Box::default(),
            library_specialization_anchors: LibrarySpecializationAnchorFacts::default(),
            semantic_metadata_projections: Box::default(),
            semantic_metadata_projection_status: Default::default(),
            select_expression_projection_status: Default::default(),
            index_expression_projection_status: Default::default(),
            index_expression_array_anchor: None,
            constructor_expression_projection_status: Default::default(),
            constructor_expression_projections: Box::default(),
            constructor_expression_specialization_status: Default::default(),
            constructor_expression_anchor: None,
            feature_chain_expression_specialization_status: Default::default(),
            feature_chain_expression_projections: Box::default(),
            feature_reference_expression_status: Default::default(),
            feature_reference_expression_projections: Box::default(),
            invocation_expression_projection_status: Default::default(),
            invocation_expression_projections: Box::default(),
            succession_endpoint_subsetting_projections: Box::default(),
            decision_outgoing_subsetting_status: Default::default(),
            merge_incoming_subsetting_status: Default::default(),
            control_node_successions: Box::default(),
            transition_payload_subsetting_projections: Box::default(),
            transition_payload_subsetting_status: Default::default(),
            transition_succession_source_projections: Box::default(),
            transition_succession_source_status: Default::default(),
            transition_feature_specialization_projections: Box::default(),
            transition_feature_specialization_status: Default::default(),
            #[cfg(test)]
            work,
        },
    ))
}

/// Settles the two components of KerML `Feature::effectiveName` without changing syntax-owned
/// identification. An anonymous Feature delegates to the first Feature named by an owned
/// Redefinition; reverse edges make a chain linear in declarations plus references, while any
/// dependency left after propagation is an explicit naming cycle.
///
/// SysML `PerformActionUsage::namingFeature` overrides the delegate: a perform usage whose
/// `performedAction` is another action (`perform Pkg::a;`) is named by that action, and only
/// otherwise by its first Redefinition. That is what lets `perform action :>> a { ... }` in a
/// specializing part find the inherited, anonymous `perform Pkg::a;`.
fn derive_effective_names<R: ResolutionReferenceFact>(
    declarations: &[Declaration],
    declaration_facts: Option<&[DeclarationFacts]>,
    references: &[R],
    outcomes: &[ResolutionStatus],
) -> Result<Vec<EffectiveNameFacts>, ResolutionError> {
    if outcomes.len() != references.len()
        || declaration_facts.is_some_and(|facts| facts.len() != declarations.len())
    {
        return Err(ResolutionError::InvalidStorage);
    }

    let absent = EffectiveNameFacts {
        name: EffectiveNameOutcome::Absent,
        short_name: EffectiveNameOutcome::Absent,
        provenance: EffectiveNameProvenance::Declared,
    };
    let mut facts = vec![absent; declarations.len()];
    let mut settled = vec![false; declarations.len()];
    let mut dependency = vec![None; declarations.len()];
    let mut dependants = vec![Vec::new(); declarations.len()];
    let mut queue = std::collections::VecDeque::new();
    let mut provenance = vec![EffectiveNameProvenance::FirstRedefinition; declarations.len()];
    let mut first_redefinition = vec![None; declarations.len()];
    let mut performed_action = vec![None; declarations.len()];
    for (reference_index, reference) in references.iter().enumerate() {
        let source = reference.source().index();
        let slot = match reference.kind() {
            ReferenceKind::Redefinition => first_redefinition.get_mut(source),
            ReferenceKind::References
                if declarations
                    .get(source)
                    .is_some_and(|source| source.kind == DeclarationKind::PerformActionUsage) =>
            {
                performed_action.get_mut(source)
            }
            _ => continue,
        }
        .ok_or(ResolutionError::InvalidStorage)?;
        if slot.is_none() {
            *slot = Some(reference_index);
        }
    }

    for (index, declaration) in declarations.iter().enumerate() {
        if let Some(derived) = declaration_facts
            .and_then(|facts| facts.get(index))
            .and_then(|facts| facts.derived_name)
        {
            // A never-authored element's effective name is its derived name; it declares none.
            facts[index].name = EffectiveNameOutcome::Resolved(derived);
            facts[index].provenance = EffectiveNameProvenance::OriginalPortDefinition;
            settled[index] = true;
            queue.push_back(index);
            continue;
        }
        let short_name = declaration_facts
            .and_then(|facts| facts.get(index))
            .map_or(crate::lower::facts::DeclaredName::Absent, |facts| {
                facts.short_name
            });
        let declared_outcome = |name| match name {
            crate::lower::facts::DeclaredName::Absent => EffectiveNameOutcome::Absent,
            crate::lower::facts::DeclaredName::Resolved(name) => {
                EffectiveNameOutcome::Resolved(name)
            }
            crate::lower::facts::DeclaredName::Malformed => EffectiveNameOutcome::Unresolved,
        };
        if declaration.name != crate::lower::facts::DeclaredName::Absent
            || short_name != crate::lower::facts::DeclaredName::Absent
        {
            facts[index] = EffectiveNameFacts {
                name: declared_outcome(declaration.name),
                short_name: declared_outcome(short_name),
                provenance: EffectiveNameProvenance::Declared,
            };
            settled[index] = true;
            queue.push_back(index);
            continue;
        }
        if !is_feature_declaration(declaration.kind) {
            settled[index] = true;
            queue.push_back(index);
            continue;
        }
        let (naming_reference, naming_provenance) = match performed_action[index] {
            Some(reference_index) => (
                Some(reference_index),
                EffectiveNameProvenance::PerformedAction,
            ),
            None => (
                first_redefinition[index],
                EffectiveNameProvenance::FirstRedefinition,
            ),
        };
        provenance[index] = naming_provenance;
        let Some(reference_index) = naming_reference else {
            settled[index] = true;
            queue.push_back(index);
            continue;
        };
        match outcomes[reference_index] {
            ResolutionStatus::Resolved(target)
                if declarations
                    .get(target.index())
                    .is_some_and(|target| is_feature_declaration(target.kind)) =>
            {
                dependency[index] = Some(target.index());
                dependants
                    .get_mut(target.index())
                    .ok_or(ResolutionError::InvalidStorage)?
                    .push(index);
            }
            ResolutionStatus::NonConverged => {
                facts[index].name = EffectiveNameOutcome::NonConverged;
                facts[index].short_name = EffectiveNameOutcome::NonConverged;
                facts[index].provenance = naming_provenance;
                settled[index] = true;
                queue.push_back(index);
            }
            _ => {
                facts[index].name = EffectiveNameOutcome::Unresolved;
                facts[index].short_name = EffectiveNameOutcome::Unresolved;
                facts[index].provenance = naming_provenance;
                settled[index] = true;
                queue.push_back(index);
            }
        }
    }

    while let Some(target) = queue.pop_front() {
        for source in std::mem::take(&mut dependants[target]) {
            if settled[source] {
                continue;
            }
            facts[source] = EffectiveNameFacts {
                name: facts[target].name,
                short_name: facts[target].short_name,
                provenance: provenance[source],
            };
            settled[source] = true;
            queue.push_back(source);
        }
    }
    for index in 0..declarations.len() {
        if dependency[index].is_some() && !settled[index] {
            facts[index] = EffectiveNameFacts {
                name: EffectiveNameOutcome::NonConverged,
                short_name: EffectiveNameOutcome::NonConverged,
                provenance: provenance[index],
            };
        }
    }
    Ok(facts)
}

/// Computes, for every declaration, the transitive set of Subclassification ancestors reached
/// through resolved Subclassification outcomes, as a bounded fixed point over the immutable
/// previous-pass state (mirroring the effective-import fixed point above): each pass reads the
/// prior complete closure array and writes a fresh next array, swapped only at the pass barrier.
///
/// A diamond (`Diamond :> Left, Right` where both specialize `Base`) naturally dedups to a single
/// `Base` entry because each declaration's closure is a set. A specialization cycle is detected
/// explicitly: if a declaration's own closure would come to include itself, that declaration is
/// reported as cyclic. KerML 7.3.2.3 treats the cycle as shared extent, so the published row is
/// still the strict ancestors (everything reached except `self`). Dropping the row would hide
/// inherited members such as `Anything::self` on the kernel SelfLink ends.
/// Because each pass only ever unions in previously-discovered ancestors, the closure array is
/// bounded by the total declaration count and this loop is guaranteed to reach a fixed point well
/// inside `declarations.len() + 1` passes even in the presence of a cycle; it never spins forever.
pub(crate) type AncestorClosures = (
    Vec<Box<[DeclarationId]>>,
    std::collections::BTreeSet<DeclarationId>,
);

pub(crate) fn build_ancestor_closures<R: ResolutionReferenceFact>(
    declarations: &[Declaration],
    references: &[R],
    outcomes: &[ResolutionStatus],
) -> Result<AncestorClosures, ResolutionError> {
    build_ancestor_closures_with_implied(declarations, references, outcomes, &[])
}

fn build_ancestor_closures_with_implied<R: ResolutionReferenceFact>(
    declarations: &[Declaration],
    references: &[R],
    outcomes: &[ResolutionStatus],
    implied: &[ImpliedRelationship],
) -> Result<AncestorClosures, ResolutionError> {
    build_ancestor_closures_for(
        declarations,
        references,
        outcomes,
        implied,
        &[],
        false,
        |kind| kind == ReferenceKind::Subclassification,
    )
}

/// Computes the full Type-generalization closure used by inherited-membership lookup after all
/// authored specialization families have settled. KerML 8.3.1.8 defines `Type::supertypes` from
/// every owned Specialization, not only Subclassification: FeatureTyping, Subsetting, and
/// Redefinition therefore contribute the visible members of their general Types too. AliasMember
/// transparency is represented by giving an alias a traversal row to its `memberElement` while
/// linking each specialization source directly to the ultimate non-alias target. AliasBinding is
/// therefore a lookup bridge here, not a competing authored Type-generalization fact.
///
/// `MetadataAnnotation` (`@Concern { ... }`) is the FeatureTyping of the annotation's implicit
/// MetadataUsage in all but spelling, so the annotated metadata definition's features are
/// inherited members of the annotation. Without this, a metadata body redefinition
/// (`concern = purpose;`) has no general Type to scope its redefined feature from and reports
/// `unresolved_reference`.
///
/// Conjugation is not a specialization. It is included because this closure feeds inherited-member
/// lookup, and KerML 8.3.3.1 also draws `inheritedMemberships` from the owned conjugator's
/// `originalType`. The published specialization relation is unchanged, and name lookup uses the
/// original member; direction facts do not yet reverse for a member inherited this way.
fn build_specialization_ancestor_closures<R: ResolutionReferenceFact>(
    declarations: &[Declaration],
    references: &[R],
    outcomes: &[ResolutionStatus],
    implied: &[ImpliedRelationship],
    feature_type_dependencies: &[(DeclarationId, DeclarationId)],
) -> Result<AncestorClosures, ResolutionError> {
    build_ancestor_closures_for(
        declarations,
        references,
        outcomes,
        implied,
        feature_type_dependencies,
        true,
        |kind| {
            matches!(
                kind,
                ReferenceKind::Subclassification
                    | ReferenceKind::FeatureTyping
                    | ReferenceKind::Subsetting
                    | ReferenceKind::Redefinition
                    | ReferenceKind::References
                    | ReferenceKind::Crosses
                    | ReferenceKind::SatisfySource
                    | ReferenceKind::MetadataAnnotation
                    | ReferenceKind::Conjugation
            )
        },
    )
}

/// Subclassification plus conjugation, the two edges that contribute owned members to a type
/// before any other relationship family has settled.
fn build_member_inheritance_closures<R: ResolutionReferenceFact>(
    declarations: &[Declaration],
    references: &[R],
    outcomes: &[ResolutionStatus],
    implied: &[ImpliedRelationship],
) -> Result<AncestorClosures, ResolutionError> {
    build_ancestor_closures_for(
        declarations,
        references,
        outcomes,
        implied,
        &[],
        false,
        |kind| {
            matches!(
                kind,
                ReferenceKind::Subclassification | ReferenceKind::Conjugation
            )
        },
    )
}

pub(crate) fn reference_target_domain(kind: ReferenceKind) -> DeclarationDomain {
    if kind == ReferenceKind::Conjugation {
        // `originalType` is any KerML Type, including a Feature (`feature g ~ B::f`).
        // `DeclarationDomain::Type` admits definition-like types only.
        DeclarationDomain::MetamodelType
    } else {
        DeclarationDomain::Type
    }
}

fn build_ancestor_closures_for<R: ResolutionReferenceFact>(
    declarations: &[Declaration],
    references: &[R],
    outcomes: &[ResolutionStatus],
    implied: &[ImpliedRelationship],
    feature_type_dependencies: &[(DeclarationId, DeclarationId)],
    expand_alias_targets: bool,
    includes: impl Fn(ReferenceKind) -> bool,
) -> Result<AncestorClosures, ResolutionError> {
    let mut alias_targets = std::collections::BTreeMap::new();
    if expand_alias_targets {
        for (index, reference) in references.iter().enumerate() {
            if reference.kind() == ReferenceKind::AliasBinding {
                if let ResolutionStatus::Resolved(target) = outcomes[index] {
                    alias_targets.insert(reference.source(), target);
                }
            }
        }
    }
    let mut direct_parents: Vec<Vec<DeclarationId>> = vec![Vec::new(); declarations.len()];
    if expand_alias_targets {
        for (source, target) in &alias_targets {
            direct_parents
                .get_mut(source.index())
                .ok_or(ResolutionError::InvalidStorage)?
                .push(*target);
        }
    }
    for (index, reference) in references.iter().enumerate() {
        if !includes(reference.kind()) {
            continue;
        }
        if let ResolutionStatus::Resolved(target) = outcomes[index] {
            let slot = direct_parents
                .get_mut(reference.source().index())
                .ok_or(ResolutionError::InvalidStorage)?;
            if expand_alias_targets
                && declarations
                    .get(target.index())
                    .is_some_and(|declaration| declaration.kind == DeclarationKind::Alias)
            {
                let mut current = target;
                let mut visited = std::collections::BTreeSet::new();
                while declarations
                    .get(current.index())
                    .is_some_and(|declaration| declaration.kind == DeclarationKind::Alias)
                    && visited.insert(current)
                {
                    let Some(next) = alias_targets.get(&current).copied() else {
                        break;
                    };
                    current = next;
                }
                if declarations
                    .get(current.index())
                    .is_some_and(|declaration| declaration.kind != DeclarationKind::Alias)
                {
                    slot.push(current);
                }
            } else {
                slot.push(target);
            }
        }
    }
    for relationship in implied {
        if !includes(relationship.kind) {
            continue;
        }
        let slot = direct_parents
            .get_mut(relationship.source.index())
            .ok_or(ResolutionError::InvalidStorage)?;
        if relationship.target.index() >= declarations.len() {
            return Err(ResolutionError::InvalidStorage);
        }
        slot.push(relationship.target);
    }

    // A chain's effective types include its final chaining feature's types. These lookup
    // bridges use the canonical dependency owner, like alias transparency above; they never
    // become published specialization relationships or participate in subclass cycle checks.
    for (source, target) in feature_type_dependencies {
        direct_parents
            .get_mut(source.index())
            .ok_or(ResolutionError::InvalidStorage)?
            .push(*target);
    }

    close_direct_parents(direct_parents)
}

/// The strict transitive closure of `direct_parents`, and the declarations that reach themselves.
fn close_direct_parents(
    mut direct_parents: Vec<Vec<DeclarationId>>,
) -> Result<AncestorClosures, ResolutionError> {
    let count = direct_parents.len();
    for parents in &mut direct_parents {
        parents.sort_unstable();
        parents.dedup();
    }
    if direct_parents
        .iter()
        .flatten()
        .any(|parent| parent.index() >= count)
    {
        return Err(ResolutionError::InvalidStorage);
    }

    // Components are completed parents-first, so every closure outside the current component is
    // final when it is read. All members of a component reach the same ancestors; a cyclic
    // component also reaches each of its own members, which is what marks them cyclic.
    let mut cyclic = std::collections::BTreeSet::new();
    let mut closures: Vec<Box<[DeclarationId]>> = vec![Box::default(); count];
    let mut shared = Vec::new();
    crate::resolve::components::visit_components_targets_first(
        &direct_parents,
        |component, component_of| {
            let is_cyclic = component.len() > 1
                || direct_parents[component[0]]
                    .iter()
                    .any(|parent| parent.index() == component[0]);
            shared.clear();
            for member in component.iter().copied() {
                for parent in &direct_parents[member] {
                    if component_of[parent.index()] == component_of[member] {
                        continue;
                    }
                    shared.push(*parent);
                    shared.extend_from_slice(&closures[parent.index()]);
                }
                if is_cyclic {
                    shared.push(
                        DeclarationId::from_index(member).map_err(|_| ResolutionError::Capacity)?,
                    );
                }
            }
            shared.sort_unstable();
            shared.dedup();
            for member in component.iter().copied() {
                let id =
                    DeclarationId::from_index(member).map_err(|_| ResolutionError::Capacity)?;
                closures[member] = if is_cyclic {
                    cyclic.insert(id);
                    shared
                        .iter()
                        .copied()
                        .filter(|ancestor| *ancestor != id)
                        .collect()
                } else {
                    shared.as_slice().into()
                };
            }
            Ok(())
        },
    )?;
    Ok((closures, cyclic))
}

/// True when `source`'s owning namespace chain passes through a declaration whose Subclassification
/// ancestry was found to be cyclic. A FeatureTyping reference owned (directly or via an enclosing
/// scope) by such a declaration cannot have its inherited scope computed and is published as an
/// explicit `NonConverged` outcome rather than silently falling back to local/import-only lookup or
/// looping.
pub(crate) fn owner_chain_is_cyclic(
    declarations: &[Declaration],
    source: DeclarationId,
    cyclic_ancestry: &std::collections::BTreeSet<DeclarationId>,
) -> Result<bool, ResolutionError> {
    let mut owner = declarations
        .get(source.index())
        .ok_or(ResolutionError::InvalidStorage)?
        .owner;
    while let Some(current) = owner {
        if cyclic_ancestry.contains(&current) {
            return Ok(true);
        }
        owner = declarations
            .get(current.index())
            .ok_or(ResolutionError::InvalidStorage)?
            .owner;
    }
    Ok(false)
}

pub(crate) fn supported_import_domain(
    reference: &impl ResolutionReferenceFact,
) -> Option<DeclarationDomain> {
    match reference.kind() {
        // A view's `expose` names any member, so it resolves through the same lookup an ordinary
        // reference does rather than the import domains.
        ReferenceKind::ViewExpose => Some(DeclarationDomain::Any),
        // `import A::B::*` and its recursive `import A::B::*::**` form both denote a namespace
        // whose members (the latter also every nested namespace's members) are brought into scope.
        ReferenceKind::NamespaceImport if reference.flags().wildcard => {
            Some(DeclarationDomain::Namespace)
        }
        // `import A::B::**` names a namespace whose own membership plus every nested namespace's
        // members are brought into scope, so its target is a namespace, not an arbitrary member.
        ReferenceKind::MembershipImport if reference.flags().recursive => {
            Some(DeclarationDomain::Namespace)
        }
        ReferenceKind::MembershipImport if !reference.flags().wildcard => {
            Some(DeclarationDomain::Any)
        }
        ReferenceKind::NamespaceImport
        | ReferenceKind::ExplicitRelationshipEndpoint
        | ReferenceKind::MembershipImport
        | ReferenceKind::FilterImport
        | ReferenceKind::FeatureTyping
        | ReferenceKind::TypeFeaturing
        | ReferenceKind::FeatureChaining
        | ReferenceKind::Subclassification
        | ReferenceKind::Conjugation
        | ReferenceKind::FeatureInverting
        | ReferenceKind::Subsetting
        | ReferenceKind::Redefinition
        | ReferenceKind::References
        | ReferenceKind::Crosses
        | ReferenceKind::Intersects
        | ReferenceKind::Unioning
        | ReferenceKind::Intersecting
        | ReferenceKind::Differencing
        | ReferenceKind::Disjoining
        | ReferenceKind::AliasBinding
        | ReferenceKind::ConnectorEnd
        | ReferenceKind::Succession
        | ReferenceKind::EntryActionBinding
        | ReferenceKind::DoActionBinding
        | ReferenceKind::ExitActionBinding
        | ReferenceKind::InitialState
        | ReferenceKind::ExpressionOperand
        | ReferenceKind::QuantityUnit
        | ReferenceKind::TransitionSource
        | ReferenceKind::TransitionTarget
        | ReferenceKind::TransitionTrigger
        | ReferenceKind::TransitionEffect
        | ReferenceKind::MetadataAnnotation
        | ReferenceKind::FilterMetadataTest
        | ReferenceKind::SatisfySource
        | ReferenceKind::SatisfyTarget
        | ReferenceKind::AllocateSource
        | ReferenceKind::AllocateTarget
        | ReferenceKind::BindSource
        | ReferenceKind::BindTarget
        | ReferenceKind::IncludeUseCase
        | ReferenceKind::MemberAccessOperand
        | ReferenceKind::InvocationCallee
        | ReferenceKind::ThenTarget
        | ReferenceKind::AcceptVia
        | ReferenceKind::SendTarget
        | ReferenceKind::AcceptPayloadType
        | ReferenceKind::TerminateTarget
        | ReferenceKind::FlowSource
        | ReferenceKind::FlowTarget
        | ReferenceKind::TypeCheckTarget
        | ReferenceKind::MetaCastTarget
        | ReferenceKind::MetadataAccessTarget
        | ReferenceKind::StakeholderTarget
        | ReferenceKind::PurposeTarget
        | ReferenceKind::VerifyRequirementTarget
        | ReferenceKind::AssignTarget
        | ReferenceKind::DependencyClient
        | ReferenceKind::DependencySupplier
        | ReferenceKind::PerformParameterTarget
        | ReferenceKind::MetadataAnnotationAbout
        | ReferenceKind::Annotation
        | ReferenceKind::FlowPayloadType => None,
    }
}

/// Exact Definition/Usage metaclass applicability over the lowering's canonical kind fact.
///
/// These are deliberately not display-name checks. A new lowered declaration kind makes this
/// policy reviewable here rather than silently appearing in a broad derived collection.
pub(crate) fn definition_usage_source_matches(metaclass: &str, kind: DeclarationKind) -> bool {
    match metaclass {
        "Definition" => matches!(
            kind,
            DeclarationKind::PartDefinition
                | DeclarationKind::AttributeDefinition
                | DeclarationKind::EnumerationDefinition
                | DeclarationKind::RequirementDefinition
                | DeclarationKind::PortDefinition
                | DeclarationKind::ConjugatedPortDefinition
                | DeclarationKind::ItemDefinition
                | DeclarationKind::ActionDefinition
                | DeclarationKind::StateDefinition
                | DeclarationKind::MetadataDefinition
                | DeclarationKind::ConnectionDefinition
                | DeclarationKind::OccurrenceDefinition
                | DeclarationKind::AnalysisCaseDefinition
                | DeclarationKind::InterfaceDefinition
                | DeclarationKind::ViewDefinition
                | DeclarationKind::CaseDefinition
                | DeclarationKind::VerificationCaseDefinition
                | DeclarationKind::UseCaseDefinition
                | DeclarationKind::ViewpointDefinition
                | DeclarationKind::RenderingDefinition
                | DeclarationKind::AllocationDefinition
                | DeclarationKind::FlowDefinition
                | DeclarationKind::ConstraintDefinition
                | DeclarationKind::ConcernDefinition
                | DeclarationKind::CalcDefinition
                | DeclarationKind::ClassDefinition
                | DeclarationKind::ExtendedDefinition
        ),
        "Usage" => is_usage_declaration(kind),
        _ => false,
    }
}

pub(crate) fn requirement_derived_source_matches(metaclass: &str, kind: DeclarationKind) -> bool {
    matches!(
        (metaclass, kind),
        (
            "RequirementDefinition",
            DeclarationKind::RequirementDefinition
        ) | (
            "RequirementUsage",
            DeclarationKind::RequirementUsage | DeclarationKind::ObjectiveRequirement
        ) | ("CaseDefinition", DeclarationKind::CaseDefinition)
            | ("CaseUsage", DeclarationKind::CaseUsage)
    )
}

pub(crate) fn requirement_derived_membership_role(
    collection: RequirementDerivedFactCollection,
) -> Option<MembershipRole> {
    use RequirementDerivedFactCollection as Collection;
    match collection {
        Collection::DefinitionActorParameter
        | Collection::UsageActorParameter
        | Collection::CaseDefinitionActorParameter
        | Collection::CaseUsageActorParameter => Some(MembershipRole::Actor),
        Collection::DefinitionSubjectParameter
        | Collection::UsageSubjectParameter
        | Collection::CaseDefinitionSubjectParameter
        | Collection::CaseUsageSubjectParameter => Some(MembershipRole::Subject),
        Collection::CaseDefinitionObjectiveRequirement
        | Collection::CaseUsageObjectiveRequirement => Some(MembershipRole::Objective),
        Collection::DefinitionRequiredConstraint | Collection::UsageRequiredConstraint => Some(
            MembershipRole::RequirementConstraint(RequirementConstraintKind::Requirement),
        ),
        Collection::DefinitionAssumedConstraint | Collection::UsageAssumedConstraint => Some(
            MembershipRole::RequirementConstraint(RequirementConstraintKind::Assumption),
        ),
        Collection::DefinitionFramedConcern | Collection::UsageFramedConcern => {
            Some(MembershipRole::FramedConcern)
        }
        Collection::DefinitionText | Collection::UsageText => None,
    }
}

/// The currently lowered SysML `Usage` subtypes. This is a semantic applicability table, not a
/// fallback: the private declaration kind is the canonical lowering fact and the match remains
/// exhaustive enough to force review when a new usage form is admitted.
pub(crate) fn is_usage_declaration(kind: DeclarationKind) -> bool {
    matches!(
        kind,
        DeclarationKind::PartUsage
            | DeclarationKind::AttributeUsage
            | DeclarationKind::EnumerationUsage
            | DeclarationKind::EnumerationLiteral
            | DeclarationKind::RequirementUsage
            | DeclarationKind::ObjectiveRequirement
            | DeclarationKind::PortUsage
            | DeclarationKind::ItemUsage
            | DeclarationKind::ActionUsage
            | DeclarationKind::AcceptActionUsage
            | DeclarationKind::SendActionUsage
            | DeclarationKind::TerminateActionUsage
            | DeclarationKind::StateUsage
            | DeclarationKind::ExhibitStateUsage
            | DeclarationKind::MetadataUsage
            | DeclarationKind::ConnectionUsage
            | DeclarationKind::OccurrenceUsage
            | DeclarationKind::AnalysisCaseUsage
            | DeclarationKind::ViewUsage
            | DeclarationKind::CaseUsage
            | DeclarationKind::VerificationCaseUsage
            | DeclarationKind::UseCaseUsage
            | DeclarationKind::ViewpointUsage
            | DeclarationKind::RenderingUsage
            | DeclarationKind::InterfaceUsage
            | DeclarationKind::ConstraintUsage
            | DeclarationKind::AssertConstraintUsage
            | DeclarationKind::AssumeConstraintUsage
            | DeclarationKind::RequireConstraintUsage
            | DeclarationKind::ConcernUsage
            | DeclarationKind::CalcUsage
            | DeclarationKind::ReferenceUsage
            | DeclarationKind::DefaultReferenceUsage
            | DeclarationKind::ExtendedUsage
            | DeclarationKind::ParameterUsage
            | DeclarationKind::SubjectUsage
            | DeclarationKind::PerformActionUsage
            | DeclarationKind::Transition
            | DeclarationKind::Satisfy
            | DeclarationKind::Allocate
            | DeclarationKind::Bind
            | DeclarationKind::Assign
            | DeclarationKind::While
            | DeclarationKind::Loop
            | DeclarationKind::If
            | DeclarationKind::ForLoop
            | DeclarationKind::ForLoopVariable
            | DeclarationKind::Decide
            | DeclarationKind::Merge
            | DeclarationKind::Fork
            | DeclarationKind::Join
            | DeclarationKind::Succession
            | DeclarationKind::ThenContinuation
            | DeclarationKind::Flow
            | DeclarationKind::SuccessionFlow
            | DeclarationKind::StakeholderUsage
            | DeclarationKind::RequirementActor
            | DeclarationKind::CaseActor
            | DeclarationKind::Frame
            | DeclarationKind::VerifyRequirement
            | DeclarationKind::BareConnect
            | DeclarationKind::EntryActionBinding
            | DeclarationKind::DoActionBinding
            | DeclarationKind::ExitActionBinding
            | DeclarationKind::InitialState
            | DeclarationKind::PerformParameterBinding
    )
}

/// Whether a declaration is a Connector (KerML connector or SysML connection/interface usage).
/// End-feature `references` and `ConnectorEnd` targets resolve in this declaration's owner.
pub(crate) fn is_connector_declaration(kind: DeclarationKind) -> bool {
    matches!(
        kind,
        DeclarationKind::KermlConnector
            | DeclarationKind::ConnectionUsage
            | DeclarationKind::InterfaceUsage
    )
}

/// Whether a lowered declaration is a KerML `Feature` (including every SysML usage). This is the
/// canonical metamodel-category predicate used by both resolution synthesis and structural checks.
pub(crate) fn is_feature_declaration(kind: DeclarationKind) -> bool {
    is_usage_declaration(kind)
        || matches!(
            crate::model::element_kind::element_kind(kind),
            sysml_contract::ElementKind::Feature
                | sysml_contract::ElementKind::Multiplicity
                | sysml_contract::ElementKind::MultiplicityRange
                | sysml_contract::ElementKind::Step
                | sysml_contract::ElementKind::Expression
                | sysml_contract::ElementKind::BooleanExpression
                | sysml_contract::ElementKind::LiteralBoolean
                | sysml_contract::ElementKind::LiteralInteger
                | sysml_contract::ElementKind::LiteralRational
                | sysml_contract::ElementKind::LiteralString
                | sysml_contract::ElementKind::LiteralInfinity
                | sysml_contract::ElementKind::NullExpression
                | sysml_contract::ElementKind::MetadataAccessExpression
                | sysml_contract::ElementKind::Connector
                | sysml_contract::ElementKind::BindingConnector
                | sysml_contract::ElementKind::Invariant
                | sysml_contract::ElementKind::MetadataFeature
        )
}

/// Whether a lowered Usage is an `ActionUsage` or one of its concrete SysML subtypes.
///
/// This is a metamodel predicate over canonical declaration kinds. It deliberately includes the
/// state and case families (`StateUsage :> ActionUsage`, `CaseUsage :> ActionUsage`) and the
/// syntax-specific action nodes that do not pass through the ordinary `action` production.
pub(crate) fn is_action_usage_declaration(kind: DeclarationKind) -> bool {
    kind.is_action_usage()
}

/// Whether a direct canonical member satisfies the exact selected `selectByKind` result.
pub(crate) fn definition_usage_candidate_matches(
    collection: DefinitionUsageDerivedKind,
    kind: DeclarationKind,
) -> bool {
    use DefinitionUsageDerivedKind as Collection;
    match collection {
        Collection::DefinitionOwnedAction | Collection::UsageNestedAction => matches!(
            kind,
            DeclarationKind::ActionUsage
                | DeclarationKind::AcceptActionUsage
                | DeclarationKind::SendActionUsage
                | DeclarationKind::TerminateActionUsage
                | DeclarationKind::PerformActionUsage
                | DeclarationKind::EntryActionBinding
                | DeclarationKind::DoActionBinding
                | DeclarationKind::ExitActionBinding
        ),
        Collection::DefinitionOwnedAllocation | Collection::UsageNestedAllocation => {
            matches!(kind, DeclarationKind::Allocate)
        }
        Collection::DefinitionOwnedAnalysisCase | Collection::UsageNestedAnalysisCase => {
            matches!(kind, DeclarationKind::AnalysisCaseUsage)
        }
        Collection::DefinitionOwnedAttribute | Collection::UsageNestedAttribute => {
            matches!(kind, DeclarationKind::AttributeUsage)
        }
        Collection::DefinitionOwnedCalculation | Collection::UsageNestedCalculation => {
            matches!(kind, DeclarationKind::CalcUsage)
        }
        Collection::DefinitionOwnedCase | Collection::UsageNestedCase => {
            matches!(kind, DeclarationKind::CaseUsage)
        }
        Collection::DefinitionOwnedConcern | Collection::UsageNestedConcern => {
            matches!(kind, DeclarationKind::ConcernUsage | DeclarationKind::Frame)
        }
        Collection::DefinitionOwnedConnection | Collection::UsageNestedConnection => matches!(
            kind,
            DeclarationKind::ConnectionUsage | DeclarationKind::BareConnect | DeclarationKind::Bind
        ),
        Collection::DefinitionOwnedConstraint | Collection::UsageNestedConstraint => matches!(
            kind,
            DeclarationKind::ConstraintUsage
                | DeclarationKind::AssertConstraintUsage
                | DeclarationKind::AssumeConstraintUsage
                | DeclarationKind::RequireConstraintUsage
        ),
        Collection::DefinitionOwnedEnumeration | Collection::UsageNestedEnumeration => matches!(
            kind,
            DeclarationKind::EnumerationUsage | DeclarationKind::EnumerationLiteral
        ),
        Collection::DefinitionOwnedFlow | Collection::UsageNestedFlow => {
            matches!(
                kind,
                DeclarationKind::Flow | DeclarationKind::SuccessionFlow
            )
        }
        // The pinned XMI body selects ReferenceUsage for both `ownedInterface` and
        // `nestedInterface`; the exact body, not the property suffix, is authoritative.
        Collection::DefinitionOwnedInterface
        | Collection::UsageNestedInterface
        | Collection::DefinitionOwnedReference
        | Collection::UsageNestedReference => matches!(
            kind,
            DeclarationKind::ReferenceUsage
                | DeclarationKind::DefaultReferenceUsage
                | DeclarationKind::ParameterUsage
                | DeclarationKind::SubjectUsage
                | DeclarationKind::PerformParameterBinding
        ),
        Collection::DefinitionOwnedItem | Collection::UsageNestedItem => {
            matches!(kind, DeclarationKind::ItemUsage)
        }
        Collection::DefinitionOwnedMetadata | Collection::UsageNestedMetadata => {
            matches!(kind, DeclarationKind::MetadataUsage)
        }
        Collection::DefinitionOwnedOccurrence | Collection::UsageNestedOccurrence => {
            matches!(kind, DeclarationKind::OccurrenceUsage)
        }
        Collection::DefinitionOwnedPart | Collection::UsageNestedPart => matches!(
            kind,
            DeclarationKind::PartUsage
                | DeclarationKind::StakeholderUsage
                | DeclarationKind::RequirementActor
                | DeclarationKind::CaseActor
        ),
        Collection::DefinitionOwnedPort | Collection::UsageNestedPort => {
            matches!(kind, DeclarationKind::PortUsage)
        }
        Collection::DefinitionOwnedRendering | Collection::UsageNestedRendering => {
            matches!(kind, DeclarationKind::RenderingUsage)
        }
        Collection::DefinitionOwnedRequirement | Collection::UsageNestedRequirement => matches!(
            kind,
            DeclarationKind::RequirementUsage
                | DeclarationKind::VerifyRequirement
                | DeclarationKind::ObjectiveRequirement
        ),
        Collection::DefinitionOwnedState | Collection::UsageNestedState => {
            matches!(
                kind,
                DeclarationKind::StateUsage | DeclarationKind::ExhibitStateUsage
            )
        }
        Collection::DefinitionOwnedTransition | Collection::UsageNestedTransition => {
            matches!(kind, DeclarationKind::Transition)
        }
        Collection::DefinitionOwnedUsage | Collection::UsageNestedUsage => {
            is_usage_declaration(kind)
        }
        Collection::DefinitionOwnedUseCase | Collection::UsageNestedUseCase => {
            matches!(kind, DeclarationKind::UseCaseUsage)
        }
        Collection::DefinitionOwnedVerificationCase | Collection::UsageNestedVerificationCase => {
            matches!(kind, DeclarationKind::VerificationCaseUsage)
        }
        Collection::DefinitionOwnedView | Collection::UsageNestedView => {
            matches!(kind, DeclarationKind::ViewUsage)
        }
        Collection::DefinitionOwnedViewpoint | Collection::UsageNestedViewpoint => {
            matches!(kind, DeclarationKind::ViewpointUsage)
        }
        // These variants are returned before candidate selection by the rule-scoped method.
        Collection::DefinitionDirectedUsage
        | Collection::DefinitionUsage
        | Collection::DefinitionVariant
        | Collection::DefinitionVariantMembership
        | Collection::UsageDirectedUsage
        | Collection::UsageIsReference
        | Collection::UsageMayTimeVary
        | Collection::UsageUsage
        | Collection::UsageVariant
        | Collection::UsageVariantMembership => false,
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum DeclarationDomain {
    Any,
    Namespace,
    Type,
    /// A KerML `Type`, including every `Feature`. Conjugation's `originalType` uses this rather
    /// than [`Self::Type`], which admits definition-like types only.
    MetamodelType,
}

impl DeclarationDomain {
    pub(crate) fn accepts(self, kind: DeclarationKind) -> bool {
        match self {
            Self::Any => true,
            // Every element whose metaclass is a KerML `Namespace`: packages, but also every
            // `Type` and `Feature`, whose memberships a NamespaceImport imports alike.
            Self::Namespace => crate::model::element_kind::element_kind(kind)
                .conforms_to(sysml_contract::ElementKind::Namespace),
            // An alias is a transparent proxy: whether it is Type-domain-compatible is a property
            // of its (possibly not-yet-resolved) ultimate target, not of the alias declaration
            // itself, so it is provisionally accepted here. `synthesize_implied_alias_bindings`
            // below chases the alias's own resolved `AliasBinding` reference to publish the real
            // (implied) typing/specialization fact against the ultimate non-alias target.
            Self::Type => matches!(
                kind,
                DeclarationKind::PartDefinition
                    | DeclarationKind::AttributeDefinition
                    | DeclarationKind::EnumerationDefinition
                    | DeclarationKind::RequirementDefinition
                    | DeclarationKind::PortDefinition
                    | DeclarationKind::ConjugatedPortDefinition
                    | DeclarationKind::ItemDefinition
                    | DeclarationKind::ActionDefinition
                    | DeclarationKind::StateDefinition
                    | DeclarationKind::MetadataDefinition
                    | DeclarationKind::ConnectionDefinition
                    | DeclarationKind::InterfaceDefinition
                    | DeclarationKind::OccurrenceDefinition
                    | DeclarationKind::AnalysisCaseDefinition
                    | DeclarationKind::ViewDefinition
                    | DeclarationKind::CaseDefinition
                    | DeclarationKind::VerificationCaseDefinition
                    | DeclarationKind::UseCaseDefinition
                    | DeclarationKind::ViewpointDefinition
                    | DeclarationKind::RenderingDefinition
                    | DeclarationKind::AllocationDefinition
                    | DeclarationKind::FlowDefinition
                    | DeclarationKind::ConstraintDefinition
                    | DeclarationKind::ConcernDefinition
                    | DeclarationKind::CalcDefinition
                    | DeclarationKind::ClassDefinition
                    // The KerML type metaclasses. Every one of these is a `Type` in the
                    // metamodel, so each is a legitimate FeatureTyping/Subclassification target;
                    // without them no reference into the KerML kernel libraries can resolve, and
                    // `attribute mass : ScalarValues::Real` fails against a `datatype` that is
                    // right there in the admitted standard library. `KermlMultiplicity` is
                    // deliberately absent: `Multiplicity <: Feature`, and this domain admits
                    // definition-like types only, exactly as it already excludes SysML usages.
                    | DeclarationKind::KermlClassifier
                    | DeclarationKind::KermlStructure
                    | DeclarationKind::KermlAssociation
                    | DeclarationKind::KermlAssociationStructure
                    | DeclarationKind::KermlDataType
                    | DeclarationKind::KermlMetaclass
                    | DeclarationKind::KermlBehavior
                    | DeclarationKind::KermlFunction
                    | DeclarationKind::KermlPredicate
                    | DeclarationKind::KermlInteraction
                    | DeclarationKind::KermlType
                    | DeclarationKind::Alias
            ),
            Self::MetamodelType => {
                kind == DeclarationKind::Alias
                    || crate::model::element_kind::element_kind(kind)
                        .conforms_to(sysml_contract::ElementKind::Type)
            }
        }
    }
}

pub(crate) struct ResolutionIndexes<'a> {
    pub(crate) direct_names: &'a NameIndex,
    pub(crate) exported_names: &'a NameIndex,
    pub(crate) effective_imports: Option<&'a NameIndex>,
    pub(crate) exported_imports: Option<&'a NameIndex>,
    /// Ancestor-scoped inherited-member lookup, keyed by `(child type declaration, name)`. Absent
    /// for the Subclassification pass itself (it is built from Subclassification's own settled
    /// outcomes) and present for reference kinds resolved afterward, such as FeatureTyping.
    pub(crate) inherited_names: Option<&'a InheritedNameIndex>,
    /// Effective membership visibility. When present, a qualified-name segment resolves only
    /// among the public memberships of the previous segment (KerML 8.2.3.5.3).
    pub(crate) memberships: Option<&'a MembershipIndex>,
}

pub(crate) struct ResolutionScratch<'a> {
    pub(crate) ambiguous_candidates: &'a mut Vec<DeclarationId>,
    pub(crate) candidates: &'a mut Vec<DeclarationId>,
    pub(crate) next_candidates: &'a mut Vec<DeclarationId>,
    pub(crate) work: &'a mut ResolutionWork,
}

pub(crate) fn resolve_reference<R: ResolutionReferenceFact>(
    declarations: &[Declaration],
    paths: &SymbolPathArena,
    reference: &R,
    domain: DeclarationDomain,
    indexes: ResolutionIndexes<'_>,
    scratch: ResolutionScratch<'_>,
) -> Result<ResolutionStatus, ResolutionError> {
    resolve_reference_with_path(
        declarations,
        paths,
        reference,
        domain,
        indexes,
        scratch,
        None,
    )
}

/// [`resolve_reference`], also recording what each prefix of the path names: `Resolved` when the
/// prefix names exactly one declaration, else `Unresolved`. The last entry is the last segment's
/// candidate before the domain filter, so it is not the reference's own outcome.
pub(crate) fn resolve_reference_with_path<R: ResolutionReferenceFact>(
    declarations: &[Declaration],
    paths: &SymbolPathArena,
    reference: &R,
    domain: DeclarationDomain,
    indexes: ResolutionIndexes<'_>,
    scratch: ResolutionScratch<'_>,
    mut hops: Option<&mut Vec<ResolutionStatus>>,
) -> Result<ResolutionStatus, ResolutionError> {
    let hop = |candidates: &[DeclarationId]| match candidates {
        [only] => ResolutionStatus::Resolved(*only),
        _ => ResolutionStatus::Unresolved,
    };
    let (segments, rooted) = paths
        .get(reference.path())
        .ok_or(ResolutionError::InvalidStorage)?;
    let source = declarations
        .get(reference.source().index())
        .ok_or(ResolutionError::InvalidStorage)?;
    // KerML Redefinition relates a Feature to a different, inherited Feature. The Pilot's
    // `KerMLScope` therefore starts a redefinition search with inherited members and excludes the
    // redefining Feature itself.
    //
    // Without this, `feature annotatedElement : Element[1..*] redefines annotatedElement;` -- the
    // shape the KerML abstract-syntax library uses throughout to narrow an inherited feature --
    // finds itself in its owner's owned tier, and that tier shadows the inherited one the author
    // meant. The feature then specializes itself, which makes its whole conformance hierarchy
    // cyclic and every conformance question about it unanswerable.
    //
    // Deliberately Redefinition alone. The anonymous subsetting shorthand `:> annotatedElement :
    // T;` has the same shape, but a metadata definition commonly authors several of them, and the
    // lowering gives each the subsetted feature's name as its *declared* name. Excluding only the
    // reference's own source there does not reach the inherited feature; it reaches the sibling
    // shorthand, so two of them resolve to each other and the self-loop becomes a two-cycle. That
    // is a lowering defect -- an unnamed member must not acquire a declared name -- and it is
    // recorded in planning/UPSTREAM_PARSER_GAPS.md rather than compensated for here.
    let excluded = (reference.kind() == ReferenceKind::Redefinition).then(|| reference.source());
    let inherited_redefinition_scope = reference.kind() == ReferenceKind::Redefinition
        && source.owner.is_some_and(|owner| {
            declarations.get(owner.index()).is_some_and(|declaration| {
                crate::model::element_kind::element_kind(declaration.kind)
                    .conforms_to(sysml_contract::ElementKind::Type)
            })
        });
    // The reference that names a perform usage's performed action does not see anonymous perform
    // usages, which are named by what they perform (see `is_anonymous_perform`).
    let excludes_anonymous_performs = reference.kind() == ReferenceKind::References
        && source.kind == DeclarationKind::PerformActionUsage;
    scratch.candidates.clear();
    scratch.next_candidates.clear();
    if rooted {
        record_lookup(scratch.work)?;
        scratch
            .candidates
            .extend_from_slice(indexes.exported_names.candidates(None, segments[0]));
        if let Some(hops) = hops.as_mut() {
            hops.push(hop(scratch.candidates));
        }
    } else {
        // When the first segment is also the last (a plain unqualified reference), the winning
        // precedence tier's candidates *are* the final resolution target, so domain compatibility
        // is applied per tier below (an incompatible-domain local binding still shadows a
        // compatible outer/imported one. When more
        // segments follow, this first segment denotes an intermediate namespace/type owner, not
        // the reference's final target, so no domain filtering applies here: `Any` accepts
        // everything and the tier logic degrades to plain name-presence shadowing.
        let first_segment_domain = if segments.len() == 1 {
            domain
        } else {
            DeclarationDomain::Any
        };
        // A nested redefinition can explicitly qualify through its enclosing Feature, as in
        // `ref :>> base::edges` inside a redefining `base`. That qualifier denotes the inherited
        // `base`, not the enclosing redefining Feature. Detect this from canonical direct-name
        // identity and begin at the enclosing Type's inherited tier. This is a constant number of
        // indexed lookups; it does not recursively query the candidate graph.
        let qualified_redefinition_owner =
            if reference.kind() == ReferenceKind::Redefinition && segments.len() > 1 {
                source.owner.and_then(|owner| {
                    declarations
                        .get(owner.index())
                        .and_then(|owner_declaration| owner_declaration.owner)
                        .filter(|grandowner| {
                            indexes
                                .direct_names
                                .candidates(Some(*grandowner), segments[0])
                                .contains(&owner)
                        })
                })
            } else {
                None
            };
        let lexical_scope = if let Some(owner) = qualified_redefinition_owner {
            Some(owner)
        } else if matches!(
            reference.kind(),
            ReferenceKind::ExpressionOperand
                | ReferenceKind::QuantityUnit
                | ReferenceKind::SatisfySource
                | ReferenceKind::SatisfyTarget
        ) {
            // A satisfy usage is a Feature, so `by that` names the inherited featuring instance
            // `things::that` on the usage itself. Starting at the owning Type would skip that
            // Feature-only membership.
            Some(reference.source())
        } else if (reference.kind() == ReferenceKind::ConnectorEnd
            || reference.kind() == ReferenceKind::References)
            && source.owner.is_some_and(|owner| {
                declarations
                    .get(owner.index())
                    .is_some_and(|declaration| is_connector_declaration(declaration.kind))
            })
        {
            // KerML 8.2.3.5.2 resolves the ReferenceSubsetting of an end Feature in the
            // owningNamespace of its Connector. The end itself is the semantic relationship
            // source, but neither it nor the Connector's owned end names form the lookup scope.
            // Starting at the Connector's owner also prevents `from self references self` from
            // resolving the target back to the newly declared end Feature, and stops an inherited
            // `BinaryLink::source` on `sourceOutputLink` from shadowing `Transfer::source` for
            // `end feature transferSource references source`.
            source
                .owner
                .and_then(|connector| declarations.get(connector.index()))
                .and_then(|connector| connector.owner)
        } else if reference.kind() == ReferenceKind::Succession
            && source.kind == DeclarationKind::Succession
            && source.owner.is_some_and(|owner| {
                declarations
                    .get(owner.index())
                    .is_some_and(|declaration| declaration.kind == DeclarationKind::Transition)
            })
        {
            // SysML scopes both ends of the Succession owned by a TransitionUsage in the
            // TransitionUsage's owning namespace. Starting inside the Transition would admit its
            // inherited/payload features ahead of the sibling state/action named by `first` or
            // `then`, making the succession endpoints disagree with Transition.source/target.
            source
                .owner
                .and_then(|transition| declarations.get(transition.index()))
                .and_then(|transition| transition.owner)
        } else {
            source.owner
        };
        lookup_lexical_into(
            declarations,
            &indexes,
            lexical_scope,
            segments[0],
            LookupTarget {
                domain: first_segment_domain,
                excluded,
                excludes_anonymous_performs,
                // KerML 8.2.3.5.1 starts a redefinedFeature lookup from the owning Type's
                // general Types. Excluding just the source Feature still admits its siblings:
                // same-named redefinitions would shadow that target, including anonymous
                // redefinitions named after their targets.
                first_scope: if inherited_redefinition_scope
                    || qualified_redefinition_owner.is_some()
                {
                    FirstScopePolicy::InheritedOnly
                } else {
                    FirstScopePolicy::OwnedThenInherited
                },
            },
            scratch.candidates,
            scratch.work,
        )?;
        if let Some(hops) = hops.as_mut() {
            hops.push(hop(scratch.candidates));
        }
    }

    for segment in &segments[1..] {
        scratch.next_candidates.clear();
        // `import all` names a membership without regard to its visibility; a namespace import
        // still reaches its namespace visibly and considers all of that namespace's memberships,
        // which `build_effective_import_indexes` owns.
        let regardless_of_visibility =
            reference.kind() == ReferenceKind::MembershipImport && reference.flags().import_all;
        for candidate in scratch.candidates.iter().copied() {
            visible_members_named(
                &indexes,
                candidate,
                *segment,
                regardless_of_visibility,
                scratch.next_candidates,
                scratch.work,
            )?;
        }
        scratch.next_candidates.sort_unstable();
        scratch.next_candidates.dedup();
        std::mem::swap(scratch.candidates, scratch.next_candidates);
        if let Some(hops) = hops.as_mut() {
            hops.push(hop(scratch.candidates));
        }
    }
    // The non-rooted, single-segment case already applied domain-aware tier selection inside
    // `lookup_lexical_into` above (including the incompatible-domain shadow rule), so re-filtering
    // here would silently discard a shadowed candidate and regress it to `Unresolved`. Every other
    // case (rooted lookups, and the final segment of a multi-segment qualified name) still needs
    // this domain check applied to its result.
    if rooted || segments.len() > 1 {
        scratch.candidates.retain(|candidate| {
            declarations
                .get(candidate.index())
                .is_some_and(|declaration| domain.accepts(declaration.kind))
        });
    }
    // A qualified or absolute path can name the specializing feature just as an unqualified one
    // can, and it is no more well-formed for having been spelled out.
    if let Some(excluded) = excluded {
        scratch
            .candidates
            .retain(|candidate| *candidate != excluded);
    }
    if excludes_anonymous_performs {
        scratch
            .candidates
            .retain(|candidate| !names::is_anonymous_perform(declarations, *candidate));
    }
    status_from_candidates(scratch.candidates, scratch.ambiguous_candidates)
}

/// Resolves a `ReferenceKind::MemberAccessOperand` reference (a dotted feature-chain access, e.g.
/// `t.bead`, `f.a`, chained `a.b.c`): the reference's `path()` is the flattened chain built by
/// `SemanticModelBuilder::push_member_access_reference` -- the root segment(s) followed by each
/// subsequent dotted member segment, all in one `SymbolPathId`.
///
/// The root segment resolves through `DeclarationDomain::Any` lexical lookup, beginning in the
/// source declaration's owned scope and then walking its enclosing-namespace chain. This lets a
/// constraint/calc expression reach its own parameters without changing the enclosing-scope result
/// for sources that own no declarations. Each subsequent segment first uses the previous segment's
/// directly owned members, then its effective-type members when no direct member shadows them,
/// then the members its public imports bring in.
/// The latter reuses `inherited_names`, which by the time this runs has already been extended from
/// canonical effective typing
/// (`extend_inherited_names_with_effective_types`): `inherited_names.candidates(Some(usage), name)`
/// contains every name owned (directly or by inheritance) by every effective type of `usage`.
///
/// If the root segment does not resolve to exactly one candidate, or any subsequent segment finds
/// no direct-or-typed member, the whole chain publishes `Unresolved`; if an intermediate or final
/// segment is ambiguous, the whole chain publishes `Ambiguous`. The chain never partially resolves
/// -- there is no way to publish "the first two segments resolved but the third didn't."
pub(crate) fn resolve_member_access_reference<R: ResolutionReferenceFact>(
    declarations: &[Declaration],
    paths: &SymbolPathArena,
    reference: &R,
    outcomes: &[ResolutionStatus],
    indexes: ResolutionIndexes<'_>,
    scratch: ResolutionScratch<'_>,
) -> Result<ResolutionStatus, ResolutionError> {
    resolve_member_access_reference_with_path(
        declarations,
        paths,
        reference,
        outcomes,
        indexes,
        scratch,
        None,
    )
}

pub(crate) fn resolve_member_access_reference_with_path<R: ResolutionReferenceFact>(
    declarations: &[Declaration],
    paths: &SymbolPathArena,
    reference: &R,
    outcomes: &[ResolutionStatus],
    indexes: ResolutionIndexes<'_>,
    scratch: ResolutionScratch<'_>,
    mut path: Option<&mut Vec<ResolutionStatus>>,
) -> Result<ResolutionStatus, ResolutionError> {
    let (segments, rooted) = paths
        .get(reference.path())
        .ok_or(ResolutionError::InvalidStorage)?;
    if rooted {
        // A dotted member-access chain is never `::`-absolute; defensive, not reachable from the
        if let Some(path) = path.as_mut() {
            path.push(ResolutionStatus::Unsupported);
        }
        // lowering side today.
        return Ok(ResolutionStatus::Unsupported);
    }
    let source = declarations
        .get(reference.source().index())
        .ok_or(ResolutionError::InvalidStorage)?;
    scratch.candidates.clear();
    scratch.next_candidates.clear();
    // A root narrowing replaces the lexical lookup of a first segment: every segment is then a
    // member of the narrowing target.
    let first_member_segment = if let Some(root) = root_narrowing(reference) {
        match member_access_target_outcome(root.target, outcomes).as_ref() {
            Some(ResolutionStatus::Resolved(target)) => scratch.candidates.push(*target),
            Some(ResolutionStatus::Ambiguous(range)) => {
                return Ok(ResolutionStatus::Ambiguous(*range));
            }
            Some(ResolutionStatus::NonConverged) => return Ok(ResolutionStatus::NonConverged),
            Some(ResolutionStatus::Unsupported) => return Ok(ResolutionStatus::Unsupported),
            Some(ResolutionStatus::Unresolved) | None => return Ok(ResolutionStatus::Unresolved),
        }
        0
    } else {
        1
    };
    // `interface lesConnection : LESInterface connect commandServiceModule.commandModule.
    // lesInterfacePort to launchEscapeSystem.cmInterfacePort;`: a dotted `ConnectorEnd` endpoint
    // is authored directly against the named interface/connection usage (`reference.source()` is
    // `lesConnection` itself, not the enclosing part), the same shape `push_reference` gives a
    // single-segment `connect a to b;` end. KerML 8.2.3.5.2 resolves a connector end's target in
    // the owningNamespace of its Connector, never the Connector's own scope -- mirroring
    // `resolve_reference`'s identically-motivated `ConnectorEnd` special case (which handles an
    // end *declaration*'s own `references` target; this handles the usage-level endpoint itself).
    // Without this, `LESInterface`'s own `end launchEscapeSystem : ...;` -- inherited through
    // `lesConnection`'s typing, and named to match the part it is meant to connect, an ordinary
    // interface-authoring idiom -- shadows the sibling part `launchEscapeSystem` the endpoint
    // actually names, and the chain's root segment resolves to the wrong declaration.
    let lexical_scope = if reference.kind() == ReferenceKind::ConnectorEnd
        && matches!(
            source.kind,
            DeclarationKind::InterfaceUsage | DeclarationKind::ConnectionUsage
        ) {
        source.owner
    } else if matches!(
        reference.kind(),
        ReferenceKind::Subsetting
            | ReferenceKind::References
            | ReferenceKind::Crosses
            | ReferenceKind::Redefinition
            | ReferenceKind::FeatureInverting
            | ReferenceKind::FeatureChaining
    ) {
        // The relationship is owned by `source`; its target is resolved in that Feature's owning
        // scope. Starting at the Feature itself lets members of its effective type shadow a
        // sibling root, e.g. a typed redefining `vertices` can hide the sibling `that` intended
        // by `subsets that.vertices`.
        source.owner
    } else if reference.kind() == ReferenceKind::Succession {
        // A succession's end is resolved like a connector end, in the owning namespace of the
        // Succession (KerML 8.2.3.5.2), never inside the Succession, whose own inherited
        // `HappensBefore` features (`self`, `earlierOccurrence`, ...) would otherwise shadow the
        // root of a chain such as `then self.endShot`. A TransitionUsage's succession resolves in
        // the transition's owning namespace, as its undotted ends do.
        source
            .owner
            .and_then(|owner| match declarations.get(owner.index()) {
                Some(owner_declaration)
                    if owner_declaration.kind == DeclarationKind::Transition =>
                {
                    owner_declaration.owner
                }
                _ => Some(owner),
            })
    } else {
        Some(reference.source())
    };
    if first_member_segment == 1 {
        lookup_lexical_into(
            declarations,
            &indexes,
            lexical_scope,
            segments[0],
            // A member-access chain is never a Redefinition reference.
            LookupTarget {
                domain: DeclarationDomain::Any,
                excluded: None,
                excludes_anonymous_performs: false,
                first_scope: FirstScopePolicy::OwnedThenInherited,
            },
            scratch.candidates,
            scratch.work,
        )?;
        if let Some(path) = path.as_mut() {
            path.push(status_from_candidates(
                scratch.candidates,
                scratch.ambiguous_candidates,
            )?);
        }
    }
    for (segment_index, segment) in segments.iter().enumerate().skip(first_member_segment) {
        for narrowing in reference
            .member_access_narrowings()
            .iter()
            .filter(|narrowing| {
                narrowing.segment_count != 0 && narrowing.segment_count as usize == segment_index
            })
        {
            scratch.candidates.clear();
            match member_access_target_outcome(narrowing.target, outcomes).as_ref() {
                Some(ResolutionStatus::Resolved(target)) => scratch.candidates.push(*target),
                Some(ResolutionStatus::Ambiguous(range)) => {
                    return Ok(ResolutionStatus::Ambiguous(*range));
                }
                Some(ResolutionStatus::NonConverged) => {
                    return Ok(ResolutionStatus::NonConverged);
                }
                Some(ResolutionStatus::Unsupported) => {
                    return Ok(ResolutionStatus::Unsupported);
                }
                Some(ResolutionStatus::Unresolved) | None => {
                    return Ok(ResolutionStatus::Unresolved);
                }
            }
        }
        if scratch.candidates.len() != 1 {
            // Zero candidates (Unresolved) or more than one (Ambiguous) -- either way the chain
            // cannot continue past this hop; publish that outcome directly rather than silently
            // dropping the remaining segments.
            return status_from_candidates(scratch.candidates, scratch.ambiguous_candidates);
        }
        let candidate = scratch.candidates[0];
        scratch.next_candidates.clear();
        record_lookup(scratch.work)?;
        // A hop names one of the previous hop's visible memberships, the same tiers a qualified
        // name traverses: owned, then inherited (including effective-type members), then the
        // namespace's public imports. Featured-within conformance is a separate rule over the
        // settled hop (`feature_chaining_not_featured_within_previous`), not a lookup filter.
        let direct = indexes.direct_names.candidates(Some(candidate), *segment);
        let inherited = indexes
            .inherited_names
            .map_or(&[][..], |names| names.candidates(Some(candidate), *segment));
        if !direct.is_empty() {
            scratch.next_candidates.extend_from_slice(direct);
        } else if !inherited.is_empty() {
            scratch.next_candidates.extend_from_slice(inherited);
        } else if let Some(imports) = indexes.exported_imports {
            record_lookup(scratch.work)?;
            scratch
                .next_candidates
                .extend_from_slice(imports.candidates(Some(candidate), *segment));
        }
        scratch.next_candidates.sort_unstable();
        scratch.next_candidates.dedup();
        std::mem::swap(scratch.candidates, scratch.next_candidates);
        if let Some(path) = path.as_mut() {
            path.push(status_from_candidates(
                scratch.candidates,
                scratch.ambiguous_candidates,
            )?);
        }
    }
    status_from_candidates(scratch.candidates, scratch.ambiguous_candidates)
}

/// The members named `segment` that a qualified name reaches through `owner`, appended to `out`.
///
/// KerML qualified-name traversal continues through the previous segment's visible memberships.
/// For a Type, those are its directly owned memberships followed by its inherited memberships; a
/// direct name shadows the inherited tier. The canonical `inherited_names` index also carries
/// effective-type members for Features, so paths such as `ConeOrCylinder::faces::edges` traverse
/// `faces` to the members of its type, and gives an alias a row to its member element. Import
/// fallback remains last for owners reached through an imported namespace. Only public
/// memberships are visible (KerML 8.2.3.5.3), wherever the reference is, unless
/// `regardless_of_visibility` (an `import all`).
pub(crate) fn visible_members_named(
    indexes: &ResolutionIndexes<'_>,
    owner: DeclarationId,
    segment: crate::model::NameId,
    regardless_of_visibility: bool,
    out: &mut Vec<DeclarationId>,
    work: &mut ResolutionWork,
) -> Result<(), ResolutionError> {
    record_lookup(work)?;
    let visible = |member: &DeclarationId| {
        regardless_of_visibility
            || indexes.memberships.is_none_or(|memberships| {
                memberships
                    .get(*member)
                    .is_none_or(|membership| membership.visibility == EffectiveVisibility::Public)
            })
    };
    let before = out.len();
    out.extend(
        indexes
            .direct_names
            .candidates(Some(owner), segment)
            .iter()
            .copied()
            .filter(visible),
    );
    if out.len() > before {
        return Ok(());
    }
    out.extend(
        indexes
            .inherited_names
            .map_or(&[][..], |names| names.candidates(Some(owner), segment))
            .iter()
            .copied()
            .filter(visible),
    );
    if out.len() > before {
        return Ok(());
    }
    if let Some(imports) = indexes.exported_imports {
        record_lookup(work)?;
        out.extend_from_slice(imports.candidates(Some(owner), segment));
    }
    Ok(())
}

pub(crate) fn record_lookup(work: &mut ResolutionWork) -> Result<(), ResolutionError> {
    work.indexed_name_lookups = work
        .indexed_name_lookups
        .checked_add(1)
        .ok_or(ResolutionError::Capacity)?;
    Ok(())
}

pub(crate) fn status_from_candidates(
    candidates: &[DeclarationId],
    ambiguous_candidates: &mut Vec<DeclarationId>,
) -> Result<ResolutionStatus, ResolutionError> {
    match candidates {
        [] => Ok(ResolutionStatus::Unresolved),
        [candidate] => Ok(ResolutionStatus::Resolved(*candidate)),
        _ => {
            let start = ambiguous_candidates.len();
            ambiguous_candidates.extend_from_slice(candidates);
            Ok(ResolutionStatus::Ambiguous(CandidateRange::from_bounds(
                start,
                ambiguous_candidates.len(),
            )?))
        }
    }
}

/// The narrowing that roots a reference's lookup at another reference's settled target, if any.
///
/// Several zero-segment narrowings are recorded innermost first: an indexed primary roots the
/// lookup at its owned expression result, and a cast applied directly to it
/// (`(edges#(i) as Edge).vertices`) narrows that same root again. The last one applies, so the
/// cast's target wins over the index result's type.
pub(crate) fn root_narrowing<R: ResolutionReferenceFact>(
    reference: &R,
) -> Option<crate::lower::facts::MemberAccessNarrowing> {
    reference
        .member_access_narrowings()
        .iter()
        .rfind(|narrowing| narrowing.segment_count == 0)
        .copied()
}

/// A cast/callee depends on a reference outcome; an expression primary argument supplies
/// its owned result Feature. Its effective members are derived from settled result typing,
/// never from a spelling or an unindexed substitute for the argument.
fn member_access_target_outcome(
    target: crate::lower::facts::MemberAccessTarget,
    outcomes: &[ResolutionStatus],
) -> Option<ResolutionStatus> {
    match target {
        crate::lower::facts::MemberAccessTarget::Reference(reference) => {
            outcomes.get(reference.index()).copied()
        }
        crate::lower::facts::MemberAccessTarget::ExpressionResult(result) => {
            Some(ResolutionStatus::Resolved(result))
        }
    }
}
