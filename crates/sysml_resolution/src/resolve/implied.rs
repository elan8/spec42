//! Phase 4: specialization anchors and implied-relationship synthesis.

use crate::lower::facts::AuthoredReference;
use crate::lower::facts::Declaration;
use crate::lower::facts::MembershipRecord;
use crate::lower::facts::OwnedEndFeature;
use crate::lower::facts::PortionKind;
use crate::lower::facts::TransitionFeatureRole;
use crate::lower::storage::SemanticModelStorage;
use crate::model::element_kind;
use crate::model::AuthoredReferenceId;
use crate::model::DeclarationId;
use crate::model::DeclarationKind;
use crate::model::DocumentIdx;
use crate::model::MembershipKind;
use crate::model::ReferenceKind;
use crate::namespace_query::NamespaceDerivedElementCollection;
use crate::redefinition_query::RedefinitionCheckKind;
use crate::requirement_query::RequirementDerivedFactCollection;
use crate::resolve::build_ancestor_closures;
use crate::resolve::effective_types::EffectiveTypes;
use crate::resolve::names::NameIndex;
use crate::resolve::results::ConstructorExpressionProjection;
use crate::resolve::results::ConstructorExpressionProjectionStatus;
use crate::resolve::results::ConstructorExpressionSpecializationStatus;
use crate::resolve::results::ControlNodeSuccession;
use crate::resolve::results::ControlNodeSuccessionEnd;
use crate::resolve::results::EffectiveNameFacts;
use crate::resolve::results::EffectiveNameProvenance;
use crate::resolve::results::ExpressionArgumentProjectionStatus;
use crate::resolve::results::FeatureChainExpressionProjection;
use crate::resolve::results::FeatureChainExpressionSpecializationStatus;
use crate::resolve::results::FeatureReferenceExpressionProjection;
use crate::resolve::results::FeatureReferenceExpressionSpecializationStatus;
use crate::resolve::results::ImpliedRelationship;
use crate::resolve::results::InvocationExpressionProjection;
use crate::resolve::results::InvocationExpressionProjectionStatus;
use crate::resolve::results::InvocationInstantiatedTypeKind;
use crate::resolve::results::ResolutionError;
use crate::resolve::results::ResolutionResults;
use crate::resolve::results::ResolutionStatus;
use crate::resolve::results::SemanticMetadataProjection;
use crate::resolve::results::SemanticMetadataProjectionStatus;
use crate::resolve::results::SolverStatus;
use crate::resolve::results::SuccessionEndpointSubsettingKind;
use crate::resolve::results::SuccessionEndpointSubsettingProjection;
use crate::resolve::results::SuccessionEndpointSubsettingStatus;
use crate::resolve::results::TransitionFeatureSpecializationProjection;
use crate::resolve::results::TransitionFeatureSpecializationStatus;
use crate::resolve::results::TransitionPayloadSubsettingProjection;
use crate::resolve::results::TransitionPayloadSubsettingStatus;
use crate::resolve::results::TransitionSuccessionSourceProjection;
use crate::resolve::results::TransitionSuccessionSourceStatus;
use crate::resolve::role_redefinitions::synthesize_library_role_redefinitions;
use crate::resolve::role_redefinitions::LibraryRedefinitionRole;
use crate::resolve::role_redefinitions::LibraryRoleAnchors;
use crate::resolve::ResolutionReferenceFact;
use crate::specialization_query::SpecializationCheckKind;
use crate::traceability::BindingConnectorCheckKind;
use crate::type_query::TypeDerivedElementCollection;
use crate::type_query::TypeDerivedFactCollection;
use crate::type_query::TypeDerivedRelationshipCollection;
use crate::type_query::TypeFeaturingCheckKind;
use crate::ActionDerivedFactCollection;
use crate::DefinitionUsageDerivedKind;
use crate::ElementDerivedDocumentationCollection;
use crate::FeatureDerivedRelationshipCollection;
use crate::LibrarySpecializationAnchorBranch;
use crate::MembershipRole;
use crate::RequirementConstraintKind;
use source_identity::SourceRole;
use spec42_constraint_manifest::ElementDerivedOwnerKind;
use spec42_constraint_manifest::LibrarySpecializationPredicate;
use spec42_constraint_manifest::NamespaceImportDerivedElementKind;

/// One exact unconditional `specializesFromLibrary` check extracted from the pinned XMI through
/// `specifications/constraint_manifest.toml`. Conditional OCL bodies never enter this table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct LibrarySpecializationRuleKey(&'static str);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct LibrarySpecializationAnchorKey {
    pub(crate) rule: LibrarySpecializationRuleKey,
    pub(crate) branch: LibrarySpecializationAnchorBranch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LibrarySpecializationRule {
    pub(crate) rule_id: &'static str,
    pub(crate) metaclass: &'static str,
    pub(crate) anchor: &'static str,
}

include!(concat!(env!("OUT_DIR"), "/library_specialization_rules.rs"));

/// One exact conditional `specializesFromLibrary` check whose predicate is a closed manifest
/// contract. The resolver evaluates the predicate from its owned declaration facts; it never
/// reparses OCL or infers applicability from a rule name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ConditionalLibrarySpecializationRule {
    pub(crate) rule_id: &'static str,
    pub(crate) metaclass: &'static str,
    pub(crate) predicate: LibrarySpecializationPredicate,
    pub(crate) owner_metaclasses: &'static [&'static str],
    pub(crate) true_anchor: Option<&'static str>,
    pub(crate) anchor: &'static str,
}

include!(concat!(
    env!("OUT_DIR"),
    "/conditional_library_specialization_rules.rs"
));

/// One exact unconditional `redefinesFromLibrary` check extracted from the pinned XMI. Rules are
/// generated separately from specializations: the function name is a distinct normative contract
/// and a consumer must not reinterpret one as the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LibraryRedefinitionRule {
    pub(crate) rule_id: &'static str,
    pub(crate) metaclass: &'static str,
    pub(crate) anchor: &'static str,
}

include!(concat!(env!("OUT_DIR"), "/library_redefinition_rules.rs"));

/// One closed exact Feature relationship-collection derivation emitted from the pinned manifest.
/// The generated table, rather than a query-side rule-name convention, decides which collection
/// exists and which source metaclass owns it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FeatureDerivedRelationshipRule {
    pub(crate) rule_id: &'static str,
    pub(crate) metaclass: &'static str,
    pub(crate) collection: FeatureDerivedRelationshipCollection,
}

include!(concat!(
    env!("OUT_DIR"),
    "/feature_derived_relationship_rules.rs"
));

/// One closed Type relationship derivation emitted from the pinned manifest. The exact rule ID
/// determines the query collection; consumers never infer it from a display name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TypeDerivedRelationshipRule {
    pub(crate) rule_id: &'static str,
    pub(crate) metaclass: &'static str,
    pub(crate) collection: TypeDerivedRelationshipCollection,
}

include!(concat!(
    env!("OUT_DIR"),
    "/type_derived_relationship_rules.rs"
));

/// One exact final element-valued Type derivation emitted from the pinned manifest. Intermediate
/// Membership relationship identities remain private; this table therefore admits only element
/// projections that canonical owner and membership facts can answer losslessly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TypeDerivedElementRule {
    pub(crate) rule_id: &'static str,
    pub(crate) metaclass: &'static str,
    pub(crate) collection: TypeDerivedElementCollection,
}

include!(concat!(env!("OUT_DIR"), "/type_derived_element_rules.rs"));

/// One exact Type derivation that cannot yet return values because its canonical fact owner is
/// intentionally absent. The generated table preserves rule identity and result category.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TypeDerivedFactRule {
    pub(crate) rule_id: &'static str,
    pub(crate) metaclass: &'static str,
    pub(crate) collection: TypeDerivedFactCollection,
}

include!(concat!(env!("OUT_DIR"), "/type_derived_fact_rules.rs"));

/// A complete Definition/Usage derivation selected only by the generated manifest projection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DefinitionUsageDerivedRule {
    pub(crate) rule_id: &'static str,
    pub(crate) metaclass: &'static str,
    pub(crate) kind: DefinitionUsageDerivedKind,
}

include!(concat!(
    env!("OUT_DIR"),
    "/definition_usage_derived_rules.rs"
));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ActionDerivedFactRule {
    pub(crate) rule_id: &'static str,
    pub(crate) metaclass: &'static str,
    pub(crate) collection: ActionDerivedFactCollection,
}

include!(concat!(env!("OUT_DIR"), "/action_derived_fact_rules.rs"));

/// One exact Systems::Requirements derivation emitted by the manifest. The query collection is
/// closed and rule-keyed; it is not an interpretation of arbitrary membership names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RequirementDerivedFactRule {
    pub(crate) rule_id: &'static str,
    pub(crate) metaclass: &'static str,
    pub(crate) collection: RequirementDerivedFactCollection,
}

include!(concat!(
    env!("OUT_DIR"),
    "/requirement_derived_fact_rules.rs"
));

/// One exact TypeFeaturing check emitted from the manifest. The table owns the normative rule
/// identity and metaclass; the resolver consumes only canonical FeatureMembership and effective
/// TypeFeaturing facts to decide it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TypeFeaturingCheckRule {
    pub(crate) rule_id: &'static str,
    pub(crate) metaclass: &'static str,
    pub(crate) kind: TypeFeaturingCheckKind,
}

include!(concat!(env!("OUT_DIR"), "/type_featuring_check_rules.rs"));

/// One exact redefinition check body emitted from the manifest. This only identifies a normative
/// predicate; it never acts as a second relationship store or an OCL interpreter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RedefinitionCheckRule {
    pub(crate) rule_id: &'static str,
    pub(crate) metaclass: &'static str,
    pub(crate) kind: RedefinitionCheckKind,
}

include!(concat!(env!("OUT_DIR"), "/redefinition_check_rules.rs"));

/// One exact specialization predicate emitted from the manifest.  This generated table is the
/// sole rule-to-kind binding; it never contains semantic relationship values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SpecializationCheckRule {
    pub(crate) rule_id: &'static str,
    pub(crate) metaclass: &'static str,
    pub(crate) kind: SpecializationCheckKind,
}

include!(concat!(env!("OUT_DIR"), "/specialization_check_rules.rs"));

/// The closed exact `Element::owner` derivation emitted from the pinned manifest.
///
/// The table is deliberately separate from relationship collections: `owner` is a derived
/// scalar over canonical declaration structure, not a synthetic relationship or a path lookup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ElementDerivedOwnerRule {
    pub(crate) rule_id: &'static str,
    pub(crate) metaclass: &'static str,
    pub(crate) kind: ElementDerivedOwnerKind,
}

include!(concat!(env!("OUT_DIR"), "/element_derived_owner_rules.rs"));

/// One exact Element documentation-form derivation emitted from the pinned manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ElementDerivedDocumentationRule {
    pub(crate) rule_id: &'static str,
    pub(crate) metaclass: &'static str,
    pub(crate) collection: ElementDerivedDocumentationCollection,
}

include!(concat!(
    env!("OUT_DIR"),
    "/element_derived_documentation_rules.rs"
));

/// One exact Namespace element-valued derivation emitted from the pinned manifest. The table
/// selects which direct canonical structural projection is available; query callers do not map
/// rule names to declaration filters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NamespaceDerivedElementRule {
    pub(crate) rule_id: &'static str,
    pub(crate) metaclass: &'static str,
    pub(crate) collection: NamespaceDerivedElementCollection,
}

include!(concat!(
    env!("OUT_DIR"),
    "/namespace_derived_element_rules.rs"
));

/// The closed exact `NamespaceImport::importedElement` projection emitted from the pinned
/// manifest. It is deliberately separate from Namespace collections because its source is one
/// anonymous import declaration and its target retains the canonical reference outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NamespaceImportDerivedElementRule {
    pub(crate) rule_id: &'static str,
    pub(crate) metaclass: &'static str,
    pub(crate) kind: NamespaceImportDerivedElementKind,
}

include!(concat!(
    env!("OUT_DIR"),
    "/namespace_import_derived_element_rules.rs"
));

/// One exact BindingConnector validation body emitted from the pinned manifest.
///
/// The generated contract proves that a caller-selected rule kind has a single normative rule
/// and metaclass. The binding index remains the sole owner of connector facts and validation
/// prerequisites.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BindingConnectorCheckRule {
    pub(crate) rule_id: &'static str,
    pub(crate) metaclass: &'static str,
    pub(crate) kind: BindingConnectorCheckKind,
}

include!(concat!(
    env!("OUT_DIR"),
    "/binding_connector_check_rules.rs"
));

pub(crate) fn feature_derived_relationship_rule(
    collection: FeatureDerivedRelationshipCollection,
) -> Option<&'static FeatureDerivedRelationshipRule> {
    GENERATED_FEATURE_DERIVED_RELATIONSHIP_RULES
        .iter()
        .find(|rule| rule.collection == collection)
}

pub(crate) fn namespace_derived_element_rule(
    collection: NamespaceDerivedElementCollection,
) -> Option<&'static NamespaceDerivedElementRule> {
    GENERATED_NAMESPACE_DERIVED_ELEMENT_RULES
        .iter()
        .find(|rule| rule.collection == collection)
}

pub(crate) fn namespace_import_derived_element_rule(
) -> Option<&'static NamespaceImportDerivedElementRule> {
    match GENERATED_NAMESPACE_IMPORT_DERIVED_ELEMENT_RULES {
        [rule] => Some(rule),
        _ => None,
    }
}

pub(crate) fn binding_connector_check_rule(
    kind: BindingConnectorCheckKind,
) -> Option<&'static BindingConnectorCheckRule> {
    GENERATED_BINDING_CONNECTOR_CHECK_RULES
        .iter()
        .find(|rule| rule.kind == kind)
}

pub(crate) fn feature_derived_relationship_kinds(
    collection: FeatureDerivedRelationshipCollection,
) -> &'static [ReferenceKind] {
    match collection {
        FeatureDerivedRelationshipCollection::OwnedFeatureChaining => {
            &[ReferenceKind::FeatureChaining]
        }
        FeatureDerivedRelationshipCollection::OwnedRedefinition => &[ReferenceKind::Redefinition],
        // KerML `Redefinition` is a subtype of `Subsetting`, so its owned relationship belongs in
        // `ownedSubsetting` as well. The storage preserves its more specific reference kind.
        FeatureDerivedRelationshipCollection::OwnedSubsetting => {
            &[ReferenceKind::Subsetting, ReferenceKind::Redefinition]
        }
        FeatureDerivedRelationshipCollection::OwnedTyping => &[ReferenceKind::FeatureTyping],
        FeatureDerivedRelationshipCollection::OwnedTypeFeaturing => &[ReferenceKind::TypeFeaturing],
        FeatureDerivedRelationshipCollection::ChainingFeature => &[ReferenceKind::FeatureChaining],
        FeatureDerivedRelationshipCollection::OwnedFeatureInverting => {
            &[ReferenceKind::FeatureInverting]
        }
        FeatureDerivedRelationshipCollection::OwnedReferenceSubsetting => {
            &[ReferenceKind::References]
        }
        FeatureDerivedRelationshipCollection::OwnedCrossSubsetting => &[ReferenceKind::Crosses],
    }
}

pub(crate) fn type_derived_relationship_rule(
    collection: TypeDerivedRelationshipCollection,
) -> Option<&'static TypeDerivedRelationshipRule> {
    GENERATED_TYPE_DERIVED_RELATIONSHIP_RULES
        .iter()
        .find(|rule| rule.collection == collection)
}

pub(crate) fn type_derived_element_rule(
    collection: TypeDerivedElementCollection,
) -> Option<&'static TypeDerivedElementRule> {
    GENERATED_TYPE_DERIVED_ELEMENT_RULES
        .iter()
        .find(|rule| rule.collection == collection)
}

pub(crate) fn type_derived_fact_rule(
    collection: TypeDerivedFactCollection,
) -> Option<&'static TypeDerivedFactRule> {
    GENERATED_TYPE_DERIVED_FACT_RULES
        .iter()
        .find(|rule| rule.collection == collection)
}

pub(crate) fn definition_usage_derived_rule(
    kind: DefinitionUsageDerivedKind,
) -> Option<&'static DefinitionUsageDerivedRule> {
    GENERATED_DEFINITION_USAGE_DERIVED_RULES
        .iter()
        .find(|rule| rule.kind == kind)
}

pub(crate) fn action_derived_fact_rule(
    collection: ActionDerivedFactCollection,
) -> Option<&'static ActionDerivedFactRule> {
    GENERATED_ACTION_DERIVED_FACT_RULES
        .iter()
        .find(|rule| rule.collection == collection)
}

pub(crate) fn requirement_derived_fact_rule(
    collection: RequirementDerivedFactCollection,
) -> Option<&'static RequirementDerivedFactRule> {
    GENERATED_REQUIREMENT_DERIVED_FACT_RULES
        .iter()
        .find(|rule| rule.collection == collection)
}

pub(crate) fn type_featuring_check_rule(
    kind: TypeFeaturingCheckKind,
) -> Option<&'static TypeFeaturingCheckRule> {
    GENERATED_TYPE_FEATURING_CHECK_RULES
        .iter()
        .find(|rule| rule.kind == kind)
}

pub(crate) fn redefinition_check_rule(
    kind: RedefinitionCheckKind,
) -> Option<&'static RedefinitionCheckRule> {
    GENERATED_REDEFINITION_CHECK_RULES
        .iter()
        .find(|rule| rule.kind == kind)
}

pub(crate) fn specialization_check_rule(
    kind: SpecializationCheckKind,
) -> Option<&'static SpecializationCheckRule> {
    GENERATED_SPECIALIZATION_CHECK_RULES
        .iter()
        .find(|rule| rule.kind == kind)
}

pub(crate) fn element_derived_owner_rule() -> Option<&'static ElementDerivedOwnerRule> {
    GENERATED_ELEMENT_DERIVED_OWNER_RULES.first()
}

pub(crate) fn element_derived_documentation_rule(
    collection: ElementDerivedDocumentationCollection,
) -> Option<&'static ElementDerivedDocumentationRule> {
    GENERATED_ELEMENT_DERIVED_DOCUMENTATION_RULES
        .iter()
        .find(|rule| rule.collection == collection)
}

pub(crate) fn type_derived_relationship_kinds(
    collection: TypeDerivedRelationshipCollection,
) -> &'static [ReferenceKind] {
    match collection {
        TypeDerivedRelationshipCollection::OwnedSpecialization => &[
            ReferenceKind::Subclassification,
            ReferenceKind::Subsetting,
            ReferenceKind::Redefinition,
            ReferenceKind::FeatureTyping,
        ],
        TypeDerivedRelationshipCollection::OwnedUnioning
        | TypeDerivedRelationshipCollection::UnioningType => &[ReferenceKind::Unioning],
        TypeDerivedRelationshipCollection::OwnedIntersecting
        | TypeDerivedRelationshipCollection::IntersectingType => &[ReferenceKind::Intersecting],
        TypeDerivedRelationshipCollection::OwnedDifferencing
        | TypeDerivedRelationshipCollection::DifferencingType => &[ReferenceKind::Differencing],
        TypeDerivedRelationshipCollection::OwnedDisjoining => &[ReferenceKind::Disjoining],
        TypeDerivedRelationshipCollection::OwnedSubclassification => {
            &[ReferenceKind::Subclassification]
        }
    }
}

/// Metaclasses whose library rules apply to one lowered declaration.
///
/// An `event occurrence` is an `OccurrenceUsage` plus the event modifier. Its
/// `EventOccurrenceUsage` contracts are not visible from `OccurrenceUsage` alone.
pub(crate) fn applicable_library_metaclasses(
    storage: &SemanticModelStorage,
    source: DeclarationId,
    kind: crate::model::DeclarationKind,
) -> Vec<ApplicableRuleMetaclass> {
    let mut metaclasses = library_specialization_metaclasses(kind);
    if kind == crate::model::DeclarationKind::OccurrenceUsage
        && storage
            .declaration_facts(source)
            .is_some_and(|facts| facts.modifiers.event)
        && metaclasses
            .iter()
            .all(|metaclass| metaclass.metaclass != "EventOccurrenceUsage")
    {
        metaclasses.push(ApplicableRuleMetaclass::all("EventOccurrenceUsage"));
    }
    metaclasses
}

/// The generated rules of each [`applicable_library_metaclasses`] entry, in the same order.
type ApplicableRules = (
    Box<[&'static LibrarySpecializationRule]>,
    Box<[&'static ConditionalLibrarySpecializationRule]>,
);

/// [`applicable_library_metaclasses`] by the only facts it reads: the declaration kind and, for an
/// `OccurrenceUsage`, the event modifier.
#[derive(Default)]
struct ApplicableRulesByShape(
    std::collections::BTreeMap<(crate::model::DeclarationKind, bool), Box<[ApplicableRules]>>,
);

impl ApplicableRulesByShape {
    fn get(
        &mut self,
        storage: &SemanticModelStorage,
        source: DeclarationId,
        kind: crate::model::DeclarationKind,
    ) -> &[ApplicableRules] {
        let event = kind == crate::model::DeclarationKind::OccurrenceUsage
            && storage
                .declaration_facts(source)
                .is_some_and(|facts| facts.modifiers.event);
        self.0.entry((kind, event)).or_insert_with(|| {
            applicable_library_metaclasses(storage, source, kind)
                .into_iter()
                .map(|metaclass| {
                    (
                        metaclass.rules().collect(),
                        metaclass.conditional_rules().collect(),
                    )
                })
                .collect()
        })
    }
}

/// Metaclasses whose generated `specializesFromLibrary` rules apply to `kind`.
///
/// A `specializesFromLibrary` constraint holds for every instance of its metaclass, including
/// instances of its metaclass specializations. As the Pilot's `ImplicitGeneralizationMap` does
/// (its lookup walks from the element's metaclass up to the nearest one carrying a default
/// supertype), the rules applied are those of the nearest metaclass along each generalization
/// path ([`sysml_contract::ElementKind::direct_generals`]) that declares any generated rule: a
/// metaclass with its own rule shadows its generals, whose anchors its own anchor already
/// specializes in the library (`Actions::Action::forks :> controls`). So a `SuccessionAsUsage`,
/// which declares none, takes `checkSuccessionSpecialization` from `Succession`, and a
/// `BindingConnectorAsUsage` takes `checkBindingConnectorSpecialization`.
///
/// The walk does not enter the KerML root metaclasses `Type`, `Classifier` and `Feature`:
/// applying `checkFeatureSpecialization` (`Base::things`) to every Feature is deferred, since it
/// currently adds `Anything` to effective types and fails subsetting conformance. The one
/// exception is `SatisfyRequirementUsage`, which inherits `things::that` for `satisfy … by that`.
/// `Flow` keeps its extra generated alias.
pub(crate) fn library_specialization_metaclasses(
    kind: crate::model::DeclarationKind,
) -> Vec<ApplicableRuleMetaclass> {
    use sysml_contract::ElementKind;
    let declares_rules = |metaclass: &str| {
        library_specialization_rules(metaclass).next().is_some()
            || conditional_library_specialization_rules(metaclass)
                .next()
                .is_some()
    };
    let is_root = |general: ElementKind| {
        matches!(
            general,
            ElementKind::Type | ElementKind::Classifier | ElementKind::Feature
        )
    };
    let primary = library_rule_metaclass(kind);
    let mut metaclasses = vec![ApplicableRuleMetaclass::all(primary)];
    if !declares_rules(primary) {
        let mut pending = element_kind::element_kind(kind).direct_generals().to_vec();
        let mut visited = std::collections::BTreeSet::new();
        while let Some(general) = pending.pop() {
            if is_root(general) || !visited.insert(general) {
                continue;
            }
            if declares_rules(general.as_str()) {
                metaclasses.push(ApplicableRuleMetaclass::all(general.as_str()));
            } else {
                pending.extend_from_slice(general.direct_generals());
            }
        }
    }
    // The default ("base") supertype is its own key: a metaclass whose rules are all
    // non-default conditional keys (`ExhibitStateUsage`'s `performedAction`,
    // `PerformActionUsage`'s, `EventOccurrenceUsage`'s `suboccurrence`, `OccurrenceDefinition`'s
    // `life`) does not shadow the nearest general's default, exactly as the Pilot's
    // `ImplicitGeneralizationMap.getDefaultSupertypeFor(class, "base")` walks past it. Of the
    // defaults so found, one whose metaclass another found metaclass specializes is shadowed by
    // it (`ExhibitStateUsage` takes `StateUsage`'s `stateActions`, not `ActionUsage`'s `actions`
    // through `PerformActionUsage`).
    let mut defaults = Vec::<ElementKind>::new();
    if !metaclasses
        .iter()
        .any(|metaclass| metaclass_declares_default_rule(metaclass.metaclass))
    {
        let mut pending = element_kind::element_kind(kind).direct_generals().to_vec();
        let mut visited = std::collections::BTreeSet::new();
        while let Some(general) = pending.pop() {
            if is_root(general) || !visited.insert(general) {
                continue;
            }
            if metaclass_declares_default_rule(general.as_str()) {
                defaults.push(general);
            } else {
                pending.extend_from_slice(general.direct_generals());
            }
        }
    }
    let shadowed = defaults
        .iter()
        .filter(|general| {
            defaults
                .iter()
                .any(|other| other != *general && other.conforms_to(**general))
        })
        .copied()
        .collect::<Vec<_>>();
    metaclasses.extend(
        defaults
            .into_iter()
            .filter(|general| !shadowed.contains(general))
            .map(|general| ApplicableRuleMetaclass {
                metaclass: general.as_str(),
                default_only: true,
            }),
    );
    if kind == crate::model::DeclarationKind::Satisfy && primary != "Feature" {
        metaclasses.push(ApplicableRuleMetaclass::all("Feature"));
    }
    match kind {
        crate::model::DeclarationKind::Flow => {
            metaclasses.push(ApplicableRuleMetaclass::all("Flow"))
        }
        crate::model::DeclarationKind::SuccessionFlow => {
            metaclasses.push(ApplicableRuleMetaclass::all("SuccessionFlow"))
        }
        _ => {}
    }
    // An occurrence definition of any family takes OccurrenceDefinition's rules (its `individual`
    // `life` key), as the Pilot's definition adapters inherit `OccurrenceDefinitionAdapter`.
    if crate::model::metaclass::is_occurrence_definition(kind) && primary != "OccurrenceDefinition"
    {
        metaclasses.push(ApplicableRuleMetaclass::all("OccurrenceDefinition"));
    }
    metaclasses.sort_unstable();
    metaclasses.dedup();
    metaclasses
}

/// One metaclass whose generated library rules apply to a declaration, and which of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ApplicableRuleMetaclass {
    pub(crate) metaclass: &'static str,
    /// Only the rules selecting the metaclass's default supertype apply: the declaration's own
    /// metaclass declares no default and its other keys shadow this general's.
    pub(crate) default_only: bool,
}

impl ApplicableRuleMetaclass {
    fn all(metaclass: &'static str) -> Self {
        Self {
            metaclass,
            default_only: false,
        }
    }

    /// The unconditional rules that apply; every one selects the default supertype.
    pub(crate) fn rules(self) -> impl Iterator<Item = &'static LibrarySpecializationRule> {
        library_specialization_rules(self.metaclass)
    }

    /// The conditional rules that apply.
    pub(crate) fn conditional_rules(
        self,
    ) -> impl Iterator<Item = &'static ConditionalLibrarySpecializationRule> {
        library_specialization_rules_conditional_filtered(self)
    }
}

fn library_specialization_rules_conditional_filtered(
    applicable: ApplicableRuleMetaclass,
) -> impl Iterator<Item = &'static ConditionalLibrarySpecializationRule> {
    GENERATED_CONDITIONAL_LIBRARY_SPECIALIZATION_RULES
        .iter()
        .filter(move |rule| {
            rule.metaclass == applicable.metaclass
                && (!applicable.default_only || predicate_selects_default_supertype(rule.predicate))
        })
}

/// Whether a metaclass declares a rule for its default ("base") supertype.
fn metaclass_declares_default_rule(metaclass: &str) -> bool {
    library_specialization_rules(metaclass).next().is_some()
        || conditional_library_specialization_rules(metaclass)
            .any(|rule| predicate_selects_default_supertype(rule.predicate))
}

/// Whether a conditional rule chooses between branches of the default supertype, as the Pilot's
/// adapters replace the `base` key (`AssertConstraintUsage` negated, `IfActionUsage`
/// `ifThenElse`, `AcceptActionUsage` trigger), rather than adding a further supertype under a
/// key of its own.
fn predicate_selects_default_supertype(predicate: LibrarySpecializationPredicate) -> bool {
    use LibrarySpecializationPredicate as P;
    match predicate {
        P::PolarityBranch | P::HasElseActionBranch | P::IsNotTriggerAction | P::IsTriggerAction => {
            true
        }
        P::IsIndividual
        | P::PortionKindSnapshot
        | P::PortionKindTimeslice
        | P::CompositeOwnedBy
        | P::OwnedEndFeatureCountIsTwo
        | P::ConnectorEndCountIsTwo
        | P::AssociationEndCountIsTwo
        | P::EndFeatureCountIsTwo
        | P::FlowEndCountIsTwo
        | P::OwnedEndFeaturesNotEmpty
        | P::OwnedTypingDataType
        | P::OwnedTypingClass
        | P::OwnedTypingStructure
        | P::EndOwnedByAssociationOrConnector
        | P::ConnectorAssociationStructure
        | P::ConnectorBinaryAssociationStructure
        | P::OwnedBy
        | P::IsSubactionUsage
        | P::IsSubactionUsageAndNotTriggerAction
        | P::FramedConcernMembership
        | P::RequirementConstraintMembershipKind
        | P::ActorMembershipOwningRequirement
        | P::StakeholderMembership
        | P::RequirementVerificationMembership => false,
    }
}

pub(crate) fn library_specialization_rules(
    metaclass: &str,
) -> impl Iterator<Item = &'static LibrarySpecializationRule> + '_ {
    GENERATED_LIBRARY_SPECIALIZATION_RULES
        .iter()
        .filter(move |rule| rule.metaclass == metaclass)
}

pub(crate) fn conditional_library_specialization_rules(
    metaclass: &str,
) -> impl Iterator<Item = &'static ConditionalLibrarySpecializationRule> + '_ {
    GENERATED_CONDITIONAL_LIBRARY_SPECIALIZATION_RULES
        .iter()
        .filter(move |rule| rule.metaclass == metaclass)
}

pub(crate) fn library_redefinition_rules(
    metaclass: &str,
) -> impl Iterator<Item = &'static LibraryRedefinitionRule> + '_ {
    GENERATED_LIBRARY_REDEFINITION_RULES
        .iter()
        .filter(move |rule| rule.metaclass == metaclass)
}

/// The root standard-library packages every generated library rule anchors into, deduplicated
/// and sorted. The library-closure authority seeds these so that a publication always admits
/// the documents its implied specializations and redefinitions resolve against.
pub(crate) fn library_anchor_packages() -> Vec<&'static str> {
    let mut packages = GENERATED_LIBRARY_SPECIALIZATION_RULES
        .iter()
        .map(|rule| rule.anchor)
        .chain(
            GENERATED_CONDITIONAL_LIBRARY_SPECIALIZATION_RULES
                .iter()
                .flat_map(|rule| [Some(rule.anchor), rule.true_anchor].into_iter().flatten()),
        )
        .chain(
            GENERATED_LIBRARY_REDEFINITION_RULES
                .iter()
                .map(|rule| rule.anchor),
        )
        .chain(std::iter::once(INDIVIDUAL_MULTIPLICITY_ANCHOR))
        .filter_map(|anchor| anchor.split("::").next())
        .chain(LibraryRedefinitionRole::anchor_packages())
        .chain(crate::resolve::role_specializations::LibrarySpecializationRole::anchor_packages())
        .collect::<Vec<_>>();
    packages.sort_unstable();
    packages.dedup();
    packages
}

/// Maps an exact XMI source metaclass to the parser's owned declaration projection.
///
/// `PayloadFeature` is currently not a lowered declaration kind. Keeping that absence explicit
/// is intentional: a same-named feature, a generic `Feature`, or an enclosing declaration must
/// never be substituted as the source of a normative implied redefinition. Extend this adapter
/// only when lowering publishes an exact `PayloadFeature` projection.
pub(crate) fn lowered_redefinition_source_kind(metaclass: &str) -> Option<DeclarationKind> {
    match metaclass {
        "PayloadFeature" => None,
        _ => None,
    }
}

#[cfg(test)]
pub(crate) fn generated_library_specialization_rule_count() -> usize {
    GENERATED_LIBRARY_SPECIALIZATION_RULES.len()
}

#[cfg(test)]
pub(crate) fn generated_conditional_library_specialization_rule_count() -> usize {
    GENERATED_CONDITIONAL_LIBRARY_SPECIALIZATION_RULES.len()
}

#[cfg(test)]
pub(crate) fn generated_library_redefinition_rule_count() -> usize {
    GENERATED_LIBRARY_REDEFINITION_RULES.len()
}

/// The canonical standard-library target named by one `specializesFromLibrary` check.
///
/// Anchor outcomes are an owned semantic fact. A workspace declaration with matching spelling can
/// never substitute for a language anchor, and several standard-library candidates remain an
/// explicit ambiguity rather than an accidental traversal choice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LibrarySpecializationAnchor {
    Resolved(DeclarationId),
    Missing,
    Ambiguous(Box<[DeclarationId]>),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct LibrarySpecializationAnchorFacts {
    /// Every generated rule branch receives exactly one outcome at the semantic publication
    /// barrier. The typed `(rule, branch)` identity, rather than rendered anchor or metaclass,
    /// owns identity: an anchor can be deliberately shared by independent normative rules.
    pub(crate) by_rule:
        std::collections::BTreeMap<LibrarySpecializationAnchorKey, LibrarySpecializationAnchor>,
    /// The library feature of every library-anchored redefinition role, settled at the same
    /// barrier.
    pub(crate) roles: LibraryRoleAnchors,
    /// The library feature of every library-anchored specialization role, settled at the same
    /// barrier.
    pub(crate) specialization_roles:
        crate::resolve::role_specializations::LibrarySpecializationRoleAnchors,
    /// The reflective library metaclass of every element kind, settled at the same barrier.
    pub(crate) reflective_metaclasses:
        crate::resolve::reflective_metaclasses::ReflectiveMetaclassAnchors,
}

impl LibrarySpecializationAnchorFacts {
    /// Whether any generated specialization rule has a usable standard-library anchor.
    ///
    /// Workspaces compiled without the standard library have no possible provisional library
    /// edges. Detect that once instead of scanning every declaration against every generated
    /// rule; this is only a phase guard, not a cache or an alternate semantic path.
    pub(crate) fn has_resolved_anchor(&self) -> bool {
        self.by_rule
            .values()
            .any(|outcome| matches!(outcome, LibrarySpecializationAnchor::Resolved(_)))
    }

    /// Compatibility projection for legacy single-anchor rules and the `else` branch of exact
    /// polarity contracts.
    pub(crate) fn outcome(&self, rule_id: &str) -> Option<&LibrarySpecializationAnchor> {
        self.outcome_for(rule_id, LibrarySpecializationAnchorBranch::Default)
    }

    fn generated_outcome(&self, rule_id: &'static str) -> Option<&LibrarySpecializationAnchor> {
        self.generated_outcome_for(rule_id, LibrarySpecializationAnchorBranch::Default)
    }

    fn generated_outcome_for(
        &self,
        rule_id: &'static str,
        branch: LibrarySpecializationAnchorBranch,
    ) -> Option<&LibrarySpecializationAnchor> {
        self.by_rule.get(&LibrarySpecializationAnchorKey {
            rule: LibrarySpecializationRuleKey(rule_id),
            branch,
        })
    }

    pub(crate) fn outcome_for(
        &self,
        rule_id: &str,
        branch: LibrarySpecializationAnchorBranch,
    ) -> Option<&LibrarySpecializationAnchor> {
        self.by_rule.iter().find_map(|(key, outcome)| {
            (key.rule.0 == rule_id && key.branch == branch).then_some(outcome)
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct LibrarySpecializationDiagnosticKey {
    pub(crate) anchor: &'static str,
    pub(crate) document: DocumentIdx,
}

/// Synthesizes implied same-name inherited-member redefinition facts.
///
/// Scope: a feature member `f` directly owned by a Type `Child`, where `Child` has a resolved
/// `Subclassification` reference to `Parent`, and `Parent` directly (not transitively) owns
/// exactly one feature member also named `f`. This deliberately does not chase multi-level or
/// diamond ancestry: if the immediate parent has zero or more than one directly owned same-name
/// feature candidate, no implied fact is synthesized for that pair rather than guessing. A member
/// that already carries an explicit `:>>` redefinition to any target is left to that authored fact
/// and is never also given an implied one.
///
/// An anonymous perform usage is named by the action it performs. That name is not a second
/// feature competing with the performed action, so the perform does not also implied-redefine
/// that same action. A different inherited feature that merely shares the name still matches.
pub(crate) fn synthesize_implied_redefinitions<R: ResolutionReferenceFact>(
    declarations: &[Declaration],
    memberships: &[MembershipRecord],
    references: &[R],
    direct_names: &NameIndex,
    outcomes: &[ResolutionStatus],
    effective_names: &[EffectiveNameFacts],
) -> Result<Box<[ImpliedRelationship]>, ResolutionError> {
    let mut membership_kind: Vec<Option<MembershipKind>> = vec![None; declarations.len()];
    for membership in memberships {
        if let Some(slot) = membership_kind.get_mut(membership.member.index()) {
            *slot = Some(membership.kind);
        }
    }
    let is_feature = |id: DeclarationId| {
        membership_kind.get(id.index()).copied().flatten() == Some(MembershipKind::Feature)
    };

    let mut explicitly_redefines: std::collections::BTreeSet<DeclarationId> = Default::default();
    // The first `References` edge of a perform usage, matching `derive_effective_names`. A later
    // edge is not the name, including when the first edge did not resolve.
    let mut saw_performed_action = vec![false; declarations.len()];
    let mut performed_action_of: Vec<Option<DeclarationId>> = vec![None; declarations.len()];
    for (index, reference) in references.iter().enumerate() {
        if reference.kind() == ReferenceKind::Redefinition {
            explicitly_redefines.insert(reference.source());
        }
        if reference.kind() != ReferenceKind::References {
            continue;
        }
        let source_index = reference.source().index();
        let Some(seen) = saw_performed_action.get_mut(source_index) else {
            return Err(ResolutionError::InvalidStorage);
        };
        if *seen {
            continue;
        }
        let Some(declaration) = declarations.get(source_index) else {
            return Err(ResolutionError::InvalidStorage);
        };
        if declaration.kind != DeclarationKind::PerformActionUsage {
            continue;
        }
        *seen = true;
        if let Some(ResolutionStatus::Resolved(target)) = outcomes.get(index).copied() {
            let Some(slot) = performed_action_of.get_mut(source_index) else {
                return Err(ResolutionError::InvalidStorage);
            };
            *slot = Some(target);
        } else if outcomes.get(index).is_none() {
            return Err(ResolutionError::InvalidStorage);
        }
    }

    let mut implied = Vec::new();
    for (index, reference) in references.iter().enumerate() {
        if reference.kind() != ReferenceKind::Subclassification {
            continue;
        }
        let ResolutionStatus::Resolved(parent) = outcomes[index] else {
            continue;
        };
        let child = reference.source();
        for (name, member_candidates) in direct_names.entries_for_owner(Some(child)) {
            for &member in member_candidates {
                if !is_feature(member) || explicitly_redefines.contains(&member) {
                    continue;
                }
                let parent_candidates = direct_names.candidates(Some(parent), name);
                let mut matches = parent_candidates.iter().copied().filter(|c| is_feature(*c));
                let Some(single_match) = matches.next() else {
                    continue;
                };
                if matches.next().is_some() {
                    // Ambiguous immediate-parent candidates: leave unresolved rather than guess.
                    continue;
                }
                let named_by_performed_action =
                    effective_names.get(member.index()).is_some_and(|facts| {
                        facts.provenance == EffectiveNameProvenance::PerformedAction
                    }) && performed_action_of.get(member.index()).copied().flatten()
                        == Some(single_match);
                if named_by_performed_action {
                    continue;
                }
                implied.push(ImpliedRelationship {
                    kind: ReferenceKind::Redefinition,
                    source: member,
                    target: single_match,
                });
            }
        }
    }
    implied.sort_by_key(|relationship| (relationship.source.0, relationship.target.0));
    implied.dedup();
    Ok(implied.into_boxed_slice())
}

/// Detects `alias` targets that eventually cycle back to their own starting alias declaration
/// (`alias A for B; alias B for A;`). Alias bindings form a functional graph -- each alias
/// declaration has at most one outgoing edge, its own resolved `AliasBinding` target -- so a walk
/// from any alias source bounded by `declarations.len() + 1` hops either terminates at a non-alias
/// target, runs off an unresolved edge, or revisits its own start, which is the only case flagged
/// here. Only alias declarations that themselves author a resolved `AliasBinding` reference are
/// candidates, so the returned set is always a subset of alias declarations.
pub(crate) fn detect_cyclic_alias_bindings<R: ResolutionReferenceFact>(
    declarations: &[Declaration],
    references: &[R],
    outcomes: &[ResolutionStatus],
) -> Result<std::collections::BTreeSet<DeclarationId>, ResolutionError> {
    let mut direct_target: Vec<Option<DeclarationId>> = vec![None; declarations.len()];
    for (index, reference) in references.iter().enumerate() {
        if reference.kind() != ReferenceKind::AliasBinding {
            continue;
        }
        if let ResolutionStatus::Resolved(target) = outcomes[index] {
            if let Some(slot) = direct_target.get_mut(reference.source().index()) {
                *slot = Some(target);
            }
        }
    }
    let pass_limit = declarations
        .len()
        .checked_add(1)
        .ok_or(ResolutionError::Capacity)?;
    let mut cyclic = std::collections::BTreeSet::new();
    for index in 0..declarations.len() {
        let Some(mut current) = direct_target[index] else {
            continue;
        };
        let start = DeclarationId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
        let mut steps = 0usize;
        loop {
            if current == start {
                cyclic.insert(start);
                break;
            }
            let Some(next) = direct_target.get(current.index()).copied().flatten() else {
                break;
            };
            current = next;
            steps = steps.checked_add(1).ok_or(ResolutionError::Capacity)?;
            if steps > pass_limit {
                // Defensive only: a functional graph over a bounded declaration count cannot
                // require more hops than there are declarations without having already revisited
                // `start` above.
                cyclic.insert(start);
                break;
            }
        }
    }
    Ok(cyclic)
}

/// Synthesizes implied "typing/specialization/... through an alias" relationship facts: when an
/// authored reference (for example a `FeatureTyping` on `device : DeviceAlias`) resolves to an
/// alias declaration, this follows that alias's own resolved `AliasBinding` chain -- transitively,
/// through alias-of-alias -- to the ultimate non-alias target and publishes an `implied` (per
/// provenance) relationship of the *same* reference kind
/// straight from the original source to that ultimate target. This makes aliasing "transparent"
/// for downstream typing without weakening or replacing the alias's own authored `AliasBinding`
/// fact, which remains published as its own (authored-provenance) reference/relationship. A cycle
/// in the alias chain (already reported via `detect_cyclic_alias_bindings`) or an unresolved link
/// simply yields no implied fact for that source, rather than guessing.
pub(crate) fn synthesize_implied_alias_bindings<R: ResolutionReferenceFact>(
    declarations: &[Declaration],
    references: &[R],
    outcomes: &[ResolutionStatus],
    cyclic_alias_sources: &std::collections::BTreeSet<DeclarationId>,
) -> Result<Box<[ImpliedRelationship]>, ResolutionError> {
    let mut alias_target: std::collections::BTreeMap<DeclarationId, DeclarationId> =
        Default::default();
    for (index, reference) in references.iter().enumerate() {
        if reference.kind() != ReferenceKind::AliasBinding {
            continue;
        }
        if cyclic_alias_sources.contains(&reference.source()) {
            continue;
        }
        if let ResolutionStatus::Resolved(target) = outcomes[index] {
            alias_target.insert(reference.source(), target);
        }
    }
    let is_alias = |id: DeclarationId| {
        declarations
            .get(id.index())
            .is_some_and(|declaration| declaration.kind == DeclarationKind::Alias)
    };

    let mut implied = Vec::new();
    for (index, reference) in references.iter().enumerate() {
        if reference.kind() == ReferenceKind::AliasBinding {
            continue;
        }
        let ResolutionStatus::Resolved(mut current) = outcomes[index] else {
            continue;
        };
        if !is_alias(current) {
            continue;
        }
        let mut visited = std::collections::BTreeSet::new();
        let mut ultimate = None;
        loop {
            if !visited.insert(current) {
                // Cyclic alias chain: leave unresolved rather than guess.
                ultimate = None;
                break;
            }
            match alias_target.get(&current) {
                Some(&next) if is_alias(next) => current = next,
                Some(&next) => {
                    ultimate = Some(next);
                    break;
                }
                None => break,
            }
        }
        if let Some(target) = ultimate {
            implied.push(ImpliedRelationship {
                kind: reference.kind(),
                source: reference.source(),
                target,
            });
        }
    }
    implied.sort_by_key(|relationship| (relationship.source.0, relationship.target.0));
    implied.dedup();
    Ok(implied.into_boxed_slice())
}

/// Every implied relationship this publication settles, as one value.
///
/// Phase 4 reads the frozen phase-3 product and returns a complete store; it never writes back
/// into the value the solver returned, so no reader can observe a partially synthesized set.
/// Synthesis only runs on a converged solve: an unconverged one has no settled outcome to derive
/// an implied relationship from, and guessing one would publish a fact that is not resolved.
pub(crate) fn synthesize_implied_relationships(
    storage: &SemanticModelStorage,
    resolution: &ResolutionResults,
    anchors: &LibrarySpecializationAnchorFacts,
) -> Result<Box<[ImpliedRelationship]>, ResolutionError> {
    if !matches!(resolution.solver_status, SolverStatus::Converged) {
        return Ok(resolution.implied_relationships.clone());
    }
    let mut implied = resolution.implied_relationships.to_vec();
    // EnumeratedValue is an EnumerationUsage of its owning EnumerationDefinition
    // (SysML 8.3.8.2-3). Preserve that typing as implied, rather than teaching
    // expression consumers a special case for enumeration literals.
    for (index, declaration) in storage.declarations.iter().enumerate() {
        if declaration.kind == DeclarationKind::EnumerationLiteral {
            if let Some(owner) = declaration.owner.filter(|owner| {
                storage.declarations[owner.index()].kind == DeclarationKind::EnumerationDefinition
            }) {
                implied.push(ImpliedRelationship {
                    kind: ReferenceKind::FeatureTyping,
                    source: DeclarationId::from_index(index)
                        .map_err(|_| ResolutionError::Capacity)?,
                    target: owner,
                });
            }
        }
    }
    implied.extend(
        synthesize_generated_library_specializations(
            storage,
            &storage.references,
            &resolution.outcomes,
            anchors,
        )?
        .into_vec(),
    );
    implied.extend(
        synthesize_generated_library_redefinitions(storage, &storage.references, anchors)?
            .into_vec(),
    );
    // `checkFeatureEndRedefinition` pairs owned ends with the ends of every direct supertype,
    // including the implied library supertypes settled just above (`Links::BinaryLink` and its
    // SysML specializations), so it runs only once they are known.
    let positional_ends = crate::resolve::positional_end_redefinitions(
        storage.declarations.len(),
        &storage.owned_end_features,
        &storage.references,
        &resolution.outcomes,
        &implied,
    )?;
    implied.extend(positional_ends);
    // A case objective redefines the objective of each case its owner specializes, including the
    // implied library supertypes (`Cases::Case::obj`) settled above.
    let settled = crate::resolve::SettledTypeEdges::collect(
        &storage.references,
        &resolution.outcomes,
        &implied,
    )?;
    implied.extend(
        crate::resolve::objective_redefinitions::synthesize_objective_redefinitions(
            storage,
            settled.edges,
            &settled.authored_redefinitions,
        )?,
    );
    // An owned cross feature subsets the cross feature of every end its own end redefines, which
    // includes the positional redefinitions settled just above.
    let mut redefinitions = std::collections::BTreeSet::new();
    let mut authored_subsettings = std::collections::BTreeSet::new();
    for (reference, outcome) in storage.references.iter().zip(resolution.outcomes.iter()) {
        let ResolutionStatus::Resolved(target) = *outcome else {
            continue;
        };
        match reference.kind {
            ReferenceKind::Redefinition => {
                redefinitions.insert((reference.source, target));
                authored_subsettings.insert((reference.source, target));
            }
            ReferenceKind::Subsetting | ReferenceKind::References | ReferenceKind::Crosses => {
                authored_subsettings.insert((reference.source, target));
            }
            _ => {}
        }
    }
    redefinitions.extend(
        implied
            .iter()
            .filter(|relationship| relationship.kind == ReferenceKind::Redefinition)
            .map(|relationship| (relationship.source, relationship.target)),
    );
    implied.extend(
        crate::resolve::end_features::synthesize_owned_cross_feature_redefinition_subsettings(
            storage,
            &resolution.member_access_paths,
            &redefinitions,
            &authored_subsettings,
        )?,
    );
    let membership_featurings =
        synthesize_feature_membership_type_featurings(storage, &storage.references)?;
    implied.extend(synthesize_feature_value_expression_type_featurings(
        storage,
        &resolution.outcomes,
        &membership_featurings,
    )?);
    implied.extend(synthesize_multiplicity_type_featurings(
        storage,
        &resolution.outcomes,
        &membership_featurings,
    )?);
    implied.extend(membership_featurings.into_vec());
    implied.extend(synthesize_feature_valuation_specializations(storage)?.into_vec());
    implied.extend(synthesize_library_role_redefinitions(
        storage,
        resolution,
        &anchors.roles,
    )?);
    let role_specializations =
        crate::resolve::role_specializations::synthesize_library_role_specializations(
            storage,
            &resolution.outcomes,
            &implied,
            &anchors.specialization_roles,
        )?;
    implied.extend(role_specializations);
    implied.extend(
        crate::resolve::role_redefinitions::synthesize_assignment_referent_redefinitions(
            storage, resolution,
        )?,
    );
    implied.extend(synthesize_port_conjugations(storage, &resolution.outcomes)?);
    implied.extend(synthesize_then_successions(storage, resolution)?);
    for (index, facts) in storage.declaration_facts.iter().enumerate() {
        let member = DeclarationId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
        if let Some(source) = facts.rare().implicit_transition_source {
            implied.push(ImpliedRelationship {
                kind: ReferenceKind::TransitionSource,
                source: member,
                target: source,
            });
        }
        if facts.is_transition_succession {
            if let Some(source) = storage.declarations[index].owner.and_then(|transition| {
                storage.declaration_facts[transition.index()]
                    .rare()
                    .implicit_transition_source
            }) {
                implied.push(ImpliedRelationship {
                    kind: ReferenceKind::Succession,
                    source: member,
                    target: source,
                });
            }
        }
        if facts.transition_feature_role == Some(TransitionFeatureRole::Effect) {
            if let Some(transition) = storage.declarations[index].owner {
                implied.push(ImpliedRelationship {
                    kind: ReferenceKind::TransitionEffect,
                    source: transition,
                    target: member,
                });
            }
        }
    }
    implied.sort_by_key(|relationship| {
        (
            relationship.kind,
            relationship.source.0,
            relationship.target.0,
        )
    });
    implied.dedup();
    Ok(implied.into_boxed_slice())
}

/// The succession a `then` member declares (SysML 7.17.4).
///
/// Lowering records the predecessor on the member as [`crate::lower::facts::ThenSource`]. This
/// publishes that fact as an implied `succession` whose target is the predecessor: the member is
/// the succession's target end, and the relationship target is its source end. An initial-node
/// marker contributes the succession only when the node it names resolved.
fn synthesize_then_successions(
    storage: &SemanticModelStorage,
    resolution: &ResolutionResults,
) -> Result<Vec<ImpliedRelationship>, ResolutionError> {
    use crate::lower::facts::ThenSource;
    let mut implied = Vec::new();
    for index in 0..storage.declarations.len() {
        let source = DeclarationId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
        let Some(then_source) = storage
            .declaration_facts(source)
            .and_then(|facts| facts.then_source)
        else {
            continue;
        };
        let predecessor = match then_source {
            ThenSource::Declaration(predecessor) => predecessor,
            ThenSource::InitialNode(marker) => {
                let mut resolved = None;
                for (reference_index, reference) in storage.references.iter().enumerate() {
                    if reference.source != marker || reference.kind != ReferenceKind::Succession {
                        continue;
                    }
                    let reference_id = AuthoredReferenceId::from_index(reference_index)
                        .map_err(|_| ResolutionError::Capacity)?;
                    if let Some(ResolutionStatus::Resolved(target)) =
                        resolution.outcome(reference_id)
                    {
                        resolved = Some(target);
                        break;
                    }
                }
                let Some(predecessor) = resolved else {
                    continue;
                };
                predecessor
            }
        };
        implied.push(ImpliedRelationship {
            kind: ReferenceKind::Succession,
            source,
            target: predecessor,
        });
    }
    Ok(implied)
}

/// Publishes the `PortConjugation` of every minted `ConjugatedPortDefinition` and the
/// `ConjugatedPortTyping` type of every `~P` typing (SysML 8.3.12.2, 8.3.12.4).
///
/// A `ConjugatedPortDefinition`'s `ownedPortConjugator` targets its owning `PortDefinition`
/// (`validateConjugatedPortDefinitionOriginalPortDefinition`), so the conjugation is implied from
/// canonical ownership. A typing authored as `~P` keeps its authored reference to `P` (the
/// `ConjugatedPortTyping::portDefinition`); its `type` is the `conjugatedPortDefinition` of `P`,
/// published here as an implied FeatureTyping. A `~P` whose `P` is not a port definition with a
/// minted conjugate implies nothing.
pub(crate) fn synthesize_port_conjugations(
    storage: &SemanticModelStorage,
    outcomes: &[ResolutionStatus],
) -> Result<Vec<ImpliedRelationship>, ResolutionError> {
    let mut conjugate_of = std::collections::BTreeMap::new();
    let mut implied = Vec::new();
    for (index, declaration) in storage.declarations.iter().enumerate() {
        if declaration.kind != DeclarationKind::ConjugatedPortDefinition {
            continue;
        }
        let conjugated = DeclarationId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
        let original = declaration.owner.ok_or(ResolutionError::InvalidStorage)?;
        conjugate_of.insert(original, conjugated);
        implied.push(ImpliedRelationship {
            kind: ReferenceKind::Conjugation,
            source: conjugated,
            target: original,
        });
    }
    if conjugate_of.is_empty() {
        return Ok(implied);
    }
    for (reference, outcome) in storage.references.iter().zip(outcomes.iter()) {
        if reference.kind != ReferenceKind::FeatureTyping || !reference.flags.conjugated {
            continue;
        }
        let ResolutionStatus::Resolved(original) = *outcome else {
            continue;
        };
        if let Some(conjugated) = conjugate_of.get(&original) {
            implied.push(ImpliedRelationship {
                kind: ReferenceKind::FeatureTyping,
                source: reference.source,
                target: *conjugated,
            });
        }
    }
    Ok(implied)
}

/// Synthesizes `checkFeatureValuationSpecialization` (KerML 8.3.3.3.4): a non-default
/// FeatureValue on an undirected Feature with no explicit specialization subsets the canonical
/// result Feature of its owned value Expression.
pub(crate) fn synthesize_feature_valuation_specializations(
    storage: &SemanticModelStorage,
) -> Result<Box<[ImpliedRelationship]>, ResolutionError> {
    let mut implied = Vec::new();
    // One pass over the authored references instead of one per feature value.
    let mut specialized = vec![false; storage.declarations.len()];
    for reference in storage.references.iter() {
        if is_owned_specialization_reference(reference.kind) {
            *specialized
                .get_mut(reference.source.index())
                .ok_or(ResolutionError::InvalidStorage)? = true;
        }
    }
    for value in storage.feature_values.iter() {
        if !feature_valuation_specialization_applies_given(storage, value, |declaration| {
            specialized
                .get(declaration.index())
                .copied()
                .unwrap_or(false)
        })? {
            continue;
        }
        implied.push(ImpliedRelationship {
            kind: ReferenceKind::Subsetting,
            source: value.declaration,
            target: value.result,
        });
    }
    implied.sort_by_key(|relationship| (relationship.source.0, relationship.target.0));
    implied.dedup();
    Ok(implied.into_boxed_slice())
}

/// Canonical applicability predicate shared by synthesis and the exact rule query.
pub(crate) fn feature_valuation_specialization_applies(
    storage: &SemanticModelStorage,
    value: &crate::lower::facts::FeatureValueRecord,
) -> Result<bool, ResolutionError> {
    feature_valuation_specialization_applies_given(storage, value, |declaration| {
        storage.references.iter().any(|reference| {
            reference.source == declaration && is_owned_specialization_reference(reference.kind)
        })
    })
}

/// [`feature_valuation_specialization_applies`] over a caller-supplied answer to "does this
/// declaration author an owned specialization", so a synthesis over every feature value can
/// answer it from one pass over the references.
fn feature_valuation_specialization_applies_given(
    storage: &SemanticModelStorage,
    value: &crate::lower::facts::FeatureValueRecord,
    authors_owned_specialization: impl Fn(DeclarationId) -> bool,
) -> Result<bool, ResolutionError> {
    let facts = storage
        .declaration_facts(value.declaration)
        .ok_or(ResolutionError::InvalidStorage)?;
    Ok(!value.is_default
        && facts.direction.is_none()
        && !authors_owned_specialization(value.declaration))
}

/// The authored relationship kinds that are an owned specialization of their source.
fn is_owned_specialization_reference(kind: ReferenceKind) -> bool {
    matches!(
        kind,
        ReferenceKind::Subclassification
            | ReferenceKind::FeatureTyping
            | ReferenceKind::Subsetting
            | ReferenceKind::Redefinition
    )
}

/// The indices of the authored references of `kind`, grouped by source in authored order: one
/// pass over the references for a synthesis that looks up several sources.
fn reference_indices_by_source(
    storage: &SemanticModelStorage,
    kind: ReferenceKind,
) -> std::collections::HashMap<DeclarationId, Vec<usize>> {
    let mut by_source = std::collections::HashMap::<DeclarationId, Vec<usize>>::new();
    for (index, reference) in storage.references.iter().enumerate() {
        if reference.kind == kind {
            by_source.entry(reference.source).or_default().push(index);
        }
    }
    by_source
}

/// Synthesizes the FeatureTyping relationships required by
/// `checkFeatureOwnedCrossFeatureSpecialization` (KerML 8.3.3.3.4).
///
/// This runs after the first implied-relationship barrier because an owning end Feature's
/// effective types can themselves be inherited through an implied Redefinition. The `TypeIndex`
/// is the canonical owner of that closure; this derivation consumes it instead of rebuilding a
/// second effective-typing algorithm from references.
pub(crate) fn synthesize_owned_cross_feature_typings(
    storage: &SemanticModelStorage,
    types: &EffectiveTypes,
) -> Result<Box<[ImpliedRelationship]>, ResolutionError> {
    let mut implied = Vec::new();
    for (index, facts) in storage.declaration_facts.iter().enumerate() {
        let Some(projection) = facts.rare().cross_feature_projection else {
            continue;
        };
        let owner = DeclarationId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
        implied.extend(
            types
                .row(owner)
                .iter()
                .map(|(target, _)| ImpliedRelationship {
                    kind: ReferenceKind::FeatureTyping,
                    source: projection.owned_cross_feature,
                    target: *target,
                }),
        );
    }
    implied.sort_by_key(|relationship| (relationship.source.0, relationship.target.0));
    implied.dedup();
    Ok(implied.into_boxed_slice())
}

/// Synthesizes the TypeFeaturings required by `checkFeatureOwnedCrossFeatureTypeFeaturing`
/// (KerML 8.3.3.3.4) for the binary case, as the Pilot's
/// `FeatureAdapter.addOwnedCrossFeatureTypeFeaturing` adds them: an owned cross feature with no
/// authored TypeFeaturing is featured by the types of the other end of its end's owning Type.
///
/// With more than two ends the featuring type is a Cartesian-product Feature the Pilot mints;
/// this publication has no such element, so the n-ary featuring is not stated rather than
/// approximated. Ends are the owning Type's owned ends, which redefine inherited ones
/// positionally; a Type with fewer than two owned ends states nothing here.
pub(crate) fn synthesize_owned_cross_feature_type_featurings(
    storage: &SemanticModelStorage,
    types: &EffectiveTypes,
) -> Result<Box<[ImpliedRelationship]>, ResolutionError> {
    let authored_featuring = storage
        .references
        .iter()
        .filter(|reference| reference.kind == ReferenceKind::TypeFeaturing)
        .map(|reference| reference.source)
        .collect::<std::collections::BTreeSet<_>>();
    let mut implied = Vec::new();
    for (index, facts) in storage.declaration_facts.iter().enumerate() {
        let Some(projection) = facts.rare().cross_feature_projection else {
            continue;
        };
        if authored_featuring.contains(&projection.owned_cross_feature) {
            continue;
        }
        let end = DeclarationId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
        let Some(owning_type) = storage.declaration(end).and_then(|end| end.owner) else {
            continue;
        };
        let [first, second] = storage.owned_end_features(owning_type) else {
            continue;
        };
        let other = match (first.end, second.end) {
            (OwnedEndFeature::Declared(a), OwnedEndFeature::Declared(b)) if a == end => b,
            (OwnedEndFeature::Declared(a), OwnedEndFeature::Declared(b)) if b == end => a,
            _ => continue,
        };
        implied.extend(
            types
                .row(other)
                .iter()
                .map(|(target, _)| ImpliedRelationship {
                    kind: ReferenceKind::TypeFeaturing,
                    source: projection.owned_cross_feature,
                    target: *target,
                }),
        );
    }
    implied.sort_by_key(|relationship| (relationship.source.0, relationship.target.0));
    implied.dedup();
    Ok(implied.into_boxed_slice())
}

/// Publishes the joined semantic-metadata projection required by KerML 8.3.4.12.3 and the
/// implied specialization it denotes. Every endpoint comes from an owned typed fact: annotation
/// identity, annotated element, resolved metadata typing, resolved `baseType` redefinition,
/// expression operand, and effective feature typing.
pub(crate) struct SemanticMetadataSynthesis {
    pub(crate) projections: Box<[SemanticMetadataProjection]>,
    pub(crate) implied_relationships: Box<[ImpliedRelationship]>,
    pub(crate) status: SemanticMetadataProjectionStatus,
}

pub(crate) struct OperatorExpressionSynthesis {
    pub(crate) implied_relationships: Box<[ImpliedRelationship]>,
    pub(crate) select_status: ExpressionArgumentProjectionStatus,
    pub(crate) index_status: ExpressionArgumentProjectionStatus,
    pub(crate) array_anchor: Option<LibrarySpecializationAnchor>,
}

pub(crate) struct ConstructorExpressionSynthesis {
    pub(crate) implied_relationships: Box<[ImpliedRelationship]>,
    pub(crate) projections: Box<[ConstructorExpressionProjection]>,
    pub(crate) status: ConstructorExpressionProjectionStatus,
    pub(crate) specialization_status: ConstructorExpressionSpecializationStatus,
    pub(crate) anchor: LibrarySpecializationAnchor,
}

pub(crate) fn synthesize_constructor_expression_result_specializations(
    storage: &SemanticModelStorage,
    resolution: &ResolutionResults,
) -> Result<ConstructorExpressionSynthesis, ResolutionError> {
    let mut implied = Vec::new();
    let mut projections = Vec::new();
    let mut status = ConstructorExpressionProjectionStatus::Complete;
    let anchor =
        resolve_library_specialization_anchor(storage, "Performances::constructorEvaluations");
    let mut specialization_status = match &anchor {
        LibrarySpecializationAnchor::Resolved(_) => {
            ConstructorExpressionSpecializationStatus::Complete
        }
        LibrarySpecializationAnchor::Missing | LibrarySpecializationAnchor::Ambiguous(_) => {
            ConstructorExpressionSpecializationStatus::Unresolved
        }
    };
    for constructor in storage.constructor_expressions.iter() {
        if let LibrarySpecializationAnchor::Resolved(anchor) = &anchor {
            implied.push(ImpliedRelationship {
                kind: ReferenceKind::Subsetting,
                source: constructor.expression,
                target: *anchor,
            });
        } else {
            specialization_status = ConstructorExpressionSpecializationStatus::Unresolved;
        }
        let mut references = storage
            .references
            .iter()
            .enumerate()
            .filter(|(_, reference)| {
                reference.source == constructor.expression
                    && reference.kind == ReferenceKind::InvocationCallee
            });
        let Some((index, _)) = references.next() else {
            status = ConstructorExpressionProjectionStatus::Unresolved;
            continue;
        };
        if references.next().is_some() {
            return Err(ResolutionError::InvalidStorage);
        }
        let id = AuthoredReferenceId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
        let Some(ResolutionStatus::Resolved(instantiated_type)) = resolution.outcome(id) else {
            status = ConstructorExpressionProjectionStatus::Unresolved;
            continue;
        };
        let Some(target) = storage.declaration(instantiated_type) else {
            return Err(ResolutionError::InvalidStorage);
        };
        let kind = if crate::resolve::is_feature_declaration(target.kind) {
            ReferenceKind::Subsetting
        } else if crate::resolve::DeclarationDomain::Type.accepts(target.kind) {
            ReferenceKind::FeatureTyping
        } else {
            status = ConstructorExpressionProjectionStatus::Unresolved;
            continue;
        };
        implied.push(ImpliedRelationship {
            kind,
            source: constructor.result,
            target: instantiated_type,
        });
        projections.push(ConstructorExpressionProjection {
            expression: constructor.expression,
            result: constructor.result,
            instantiated_type,
        });
    }
    implied.sort_by_key(|relationship| {
        (
            relationship.kind,
            relationship.source.0,
            relationship.target.0,
        )
    });
    implied.dedup();
    projections.sort_by_key(|projection| projection.expression.0);
    Ok(ConstructorExpressionSynthesis {
        implied_relationships: implied.into_boxed_slice(),
        projections: projections.into_boxed_slice(),
        status,
        specialization_status,
        anchor,
    })
}

pub(crate) struct FeatureChainExpressionSynthesis {
    pub(crate) implied_relationships: Box<[ImpliedRelationship]>,
    pub(crate) projections: Box<[FeatureChainExpressionProjection]>,
    pub(crate) status: FeatureChainExpressionSpecializationStatus,
}

pub(crate) fn synthesize_feature_chain_expression_result_specializations(
    storage: &SemanticModelStorage,
    resolution: &ResolutionResults,
) -> Result<FeatureChainExpressionSynthesis, ResolutionError> {
    let mut implied = Vec::new();
    let mut projections = Vec::new();
    let mut status = FeatureChainExpressionSpecializationStatus::Complete;
    let mut operands = reference_indices_by_source(storage, ReferenceKind::MemberAccessOperand);
    // FeatureChainRef is the parser's compact dotted-reference form. Its existing operand
    // reference carries the same authored chain and settled endpoint as MemberAccessOperand;
    // consume that owned fact rather than requiring a second reference with another role.
    for (index, reference) in storage.references.iter().enumerate() {
        if reference.kind == ReferenceKind::ExpressionOperand && reference.flags.dotted {
            operands.entry(reference.source).or_default().push(index);
        }
    }
    for chain in storage.feature_chain_expressions.iter() {
        implied.extend([
            ImpliedRelationship {
                kind: ReferenceKind::FeatureChaining,
                source: chain.subsetting_chain,
                target: chain.input_parameter,
            },
            ImpliedRelationship {
                kind: ReferenceKind::FeatureChaining,
                source: chain.subsetting_chain,
                target: chain.source_target,
            },
            ImpliedRelationship {
                kind: ReferenceKind::Subsetting,
                source: chain.result,
                target: chain.subsetting_chain,
            },
        ]);
        let mut references = operands
            .get(&chain.expression)
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .copied();
        let Some(index) = references.next() else {
            status = FeatureChainExpressionSpecializationStatus::Unresolved;
            continue;
        };
        if references.next().is_some() {
            return Err(ResolutionError::InvalidStorage);
        }
        let id = AuthoredReferenceId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
        let Some(ResolutionStatus::Resolved(target_feature)) = resolution.outcome(id) else {
            status = FeatureChainExpressionSpecializationStatus::Unresolved;
            continue;
        };
        implied.push(ImpliedRelationship {
            kind: ReferenceKind::Redefinition,
            source: chain.source_target,
            target: target_feature,
        });
        projections.push(FeatureChainExpressionProjection {
            expression: chain.expression,
            result: chain.result,
            input_parameter: chain.input_parameter,
            source_target: chain.source_target,
            target_feature,
            subsetting_chain: chain.subsetting_chain,
        });
    }
    implied.sort_by_key(|relationship| {
        (
            relationship.kind,
            relationship.source.0,
            relationship.target.0,
        )
    });
    implied.dedup();
    projections.sort_by_key(|projection| projection.expression.0);
    Ok(FeatureChainExpressionSynthesis {
        implied_relationships: implied.into_boxed_slice(),
        projections: projections.into_boxed_slice(),
        status,
    })
}

pub(crate) struct FeatureReferenceExpressionSynthesis {
    pub(crate) implied_relationships: Box<[ImpliedRelationship]>,
    pub(crate) projections: Box<[FeatureReferenceExpressionProjection]>,
    pub(crate) status: FeatureReferenceExpressionSpecializationStatus,
}

pub(crate) fn synthesize_feature_reference_expression_result_specializations(
    storage: &SemanticModelStorage,
    resolution: &ResolutionResults,
) -> Result<FeatureReferenceExpressionSynthesis, ResolutionError> {
    let mut implied = Vec::new();
    let mut projections = Vec::new();
    let mut status = FeatureReferenceExpressionSpecializationStatus::Complete;
    let operands = reference_indices_by_source(storage, ReferenceKind::ExpressionOperand);
    for expression in storage.feature_reference_expressions.iter() {
        let mut references = operands
            .get(&expression.expression)
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .copied();
        let Some(index) = references.next() else {
            status = FeatureReferenceExpressionSpecializationStatus::Unresolved;
            continue;
        };
        if references.next().is_some() {
            return Err(ResolutionError::InvalidStorage);
        }
        let id = AuthoredReferenceId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
        let Some(ResolutionStatus::Resolved(referent)) = resolution.outcome(id) else {
            status = FeatureReferenceExpressionSpecializationStatus::Unresolved;
            continue;
        };
        let Some(target) = storage.declaration(referent) else {
            return Err(ResolutionError::InvalidStorage);
        };
        if !crate::resolve::is_feature_declaration(target.kind) {
            status = FeatureReferenceExpressionSpecializationStatus::Unresolved;
            continue;
        }
        implied.push(ImpliedRelationship {
            kind: ReferenceKind::Subsetting,
            source: expression.result,
            target: referent,
        });
        projections.push(FeatureReferenceExpressionProjection {
            expression: expression.expression,
            result: expression.result,
            referent,
        });
    }
    implied.sort_by_key(|relationship| {
        (
            relationship.kind,
            relationship.source.0,
            relationship.target.0,
        )
    });
    implied.dedup();
    projections.sort_by_key(|projection| projection.expression.0);
    Ok(FeatureReferenceExpressionSynthesis {
        implied_relationships: implied.into_boxed_slice(),
        projections: projections.into_boxed_slice(),
        status,
    })
}

pub(crate) struct InvocationExpressionSynthesis {
    pub(crate) implied_relationships: Box<[ImpliedRelationship]>,
    pub(crate) projections: Box<[InvocationExpressionProjection]>,
    pub(crate) status: InvocationExpressionProjectionStatus,
}

pub(crate) struct SuccessionEndpointSubsettingSynthesis {
    pub(crate) implied_relationships: Box<[ImpliedRelationship]>,
    pub(crate) projections: Box<[SuccessionEndpointSubsettingProjection]>,
    pub(crate) decision_status: SuccessionEndpointSubsettingStatus,
    pub(crate) merge_status: SuccessionEndpointSubsettingStatus,
    pub(crate) control_node_successions: Box<[ControlNodeSuccession]>,
}

pub(crate) struct TransitionPayloadSubsettingSynthesis {
    pub(crate) implied_relationships: Box<[ImpliedRelationship]>,
    pub(crate) projections: Box<[TransitionPayloadSubsettingProjection]>,
    pub(crate) status: TransitionPayloadSubsettingStatus,
}

pub(crate) struct TransitionSuccessionSourceSynthesis {
    pub(crate) projections: Box<[TransitionSuccessionSourceProjection]>,
    pub(crate) status: TransitionSuccessionSourceStatus,
}

pub(crate) struct TransitionFeatureSpecializationSynthesis {
    pub(crate) implied_relationships: Box<[ImpliedRelationship]>,
    pub(crate) projections: Box<[TransitionFeatureSpecializationProjection]>,
    pub(crate) status: TransitionFeatureSpecializationStatus,
}

/// Publishes the three role-specific specializations required for transition features. Each role
/// is a lowering-owned enum and each target is resolved by canonical standard-library identity.
/// The guard spelling is inherited by `Actions::TransitionAction` from
/// `TransitionPerformances::TransitionPerformance`, so the latter is the concrete declaration
/// identity named by the former qualified feature selection.
pub(crate) fn synthesize_transition_feature_specializations(
    storage: &SemanticModelStorage,
) -> Result<TransitionFeatureSpecializationSynthesis, ResolutionError> {
    let anchors = transition_feature_specialization_anchors(storage);
    let mut implied = Vec::new();
    let mut projections = Vec::new();
    let mut status = TransitionFeatureSpecializationStatus::Complete;
    for (index, declaration) in storage.declarations.iter().enumerate() {
        let Some(role) = storage.declaration_facts[index].transition_feature_role else {
            continue;
        };
        let feature = DeclarationId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
        let Some(transition) = declaration.owner.filter(|owner| {
            storage
                .declaration(*owner)
                .is_some_and(|owner| owner.kind == DeclarationKind::Transition)
        }) else {
            status = TransitionFeatureSpecializationStatus::Unresolved;
            continue;
        };
        let anchor = match role {
            TransitionFeatureRole::Trigger => &anchors[0],
            TransitionFeatureRole::Guard => &anchors[1],
            TransitionFeatureRole::Effect => &anchors[2],
        };
        let LibrarySpecializationAnchor::Resolved(library_anchor) = anchor else {
            status = TransitionFeatureSpecializationStatus::Unresolved;
            continue;
        };
        implied.push(ImpliedRelationship {
            kind: implied_library_specialization_kind(storage, feature, *library_anchor)?,
            source: feature,
            target: *library_anchor,
        });
        projections.push(TransitionFeatureSpecializationProjection {
            transition,
            feature,
            role,
            library_anchor: *library_anchor,
        });
    }
    implied.sort_by_key(|relationship| {
        (
            relationship.kind,
            relationship.source.0,
            relationship.target.0,
        )
    });
    implied.dedup();
    projections.sort_by_key(|projection| (projection.transition.0, projection.feature.0));
    Ok(TransitionFeatureSpecializationSynthesis {
        implied_relationships: implied.into_boxed_slice(),
        projections: projections.into_boxed_slice(),
        status,
    })
}

/// Resolves all three fixed transition-feature anchors in one declaration pass. The corpus builds
/// many small workspace publications over the same large standard library; repeating a full scan
/// once per role is needless work even though it is asymptotically linear.
fn transition_feature_specialization_anchors(
    storage: &SemanticModelStorage,
) -> [LibrarySpecializationAnchor; 3] {
    let mut candidates: [Vec<DeclarationId>; 3] = std::array::from_fn(|_| Vec::new());
    for (index, declaration) in storage.declarations.iter().enumerate() {
        if !storage
            .document(declaration.document)
            .is_some_and(|document| document.role == SourceRole::StandardLibrary)
        {
            continue;
        }
        let Some(name) = declaration
            .name
            .resolved()
            .and_then(|name| storage.symbol(name))
        else {
            continue;
        };
        let slot_and_owners: Option<(usize, &[&str])> = match name {
            "accepter" => Some((0, &["Actions", "TransitionAction"])),
            "guard" => Some((1, &["TransitionPerformances", "TransitionPerformance"])),
            "effect" => Some((2, &["Actions", "TransitionAction"])),
            _ => None,
        };
        let Some((slot, owners)) = slot_and_owners else {
            continue;
        };
        if anchor_owner_path_matches(storage, declaration.owner, owners) {
            if let Ok(id) = DeclarationId::from_index(index) {
                candidates[slot].push(id);
            }
        }
    }
    candidates.map(|mut candidates| {
        candidates.sort_unstable();
        candidates.dedup();
        match candidates.len() {
            0 => LibrarySpecializationAnchor::Missing,
            1 => LibrarySpecializationAnchor::Resolved(candidates[0]),
            _ => LibrarySpecializationAnchor::Ambiguous(candidates.into_boxed_slice()),
        }
    })
}

/// Joins each TransitionUsage's derived source with the source endpoint of its owned Succession.
/// Both endpoint families are indexed once by dense declaration identity, keeping construction
/// linear and retaining absence separately from an unresolved authored reference.
pub(crate) fn synthesize_transition_succession_sources(
    storage: &SemanticModelStorage,
    resolution: &ResolutionResults,
) -> Result<TransitionSuccessionSourceSynthesis, ResolutionError> {
    let mut succession_by_transition = vec![None; storage.declarations.len()];
    let mut transition_source = vec![None; storage.declarations.len()];
    let mut succession_source = vec![None; storage.declarations.len()];
    let mut transition_has_source = vec![false; storage.declarations.len()];
    let mut succession_has_source = vec![false; storage.declarations.len()];
    let mut status = TransitionSuccessionSourceStatus::Complete;

    for (index, declaration) in storage.declarations.iter().enumerate() {
        if !storage.declaration_facts[index].is_transition_succession {
            continue;
        }
        let succession = DeclarationId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
        let Some(transition) = declaration.owner else {
            status = TransitionSuccessionSourceStatus::Unresolved;
            continue;
        };
        if let Some(source) = storage.declaration_facts[transition.index()]
            .rare()
            .implicit_transition_source
        {
            transition_source[transition.index()] = Some(source);
            succession_source[succession.index()] = Some(source);
            transition_has_source[transition.index()] = true;
            succession_has_source[succession.index()] = true;
        }
        let slot = succession_by_transition
            .get_mut(transition.index())
            .ok_or(ResolutionError::InvalidStorage)?;
        if slot.replace(succession).is_some() {
            status = TransitionSuccessionSourceStatus::Unresolved;
        }
    }

    for (index, reference) in storage.references.iter().enumerate() {
        let source = reference.source;
        let is_transition_source = reference.kind == ReferenceKind::TransitionSource;
        let is_owned_succession_source = reference.kind == ReferenceKind::Succession
            && reference.ordinal == 0
            && storage
                .declaration_facts
                .get(source.index())
                .is_some_and(|facts| facts.is_transition_succession);
        if !is_transition_source && !is_owned_succession_source {
            continue;
        }
        let id = AuthoredReferenceId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
        let endpoint = match resolution.outcome(id) {
            Some(ResolutionStatus::Resolved(endpoint)) => endpoint,
            _ => {
                status = TransitionSuccessionSourceStatus::Unresolved;
                continue;
            }
        };
        let slots = if is_transition_source {
            transition_has_source[source.index()] = true;
            &mut transition_source
        } else {
            succession_has_source[source.index()] = true;
            &mut succession_source
        };
        let slot = slots
            .get_mut(source.index())
            .ok_or(ResolutionError::InvalidStorage)?;
        if slot.replace(endpoint).is_some() {
            status = TransitionSuccessionSourceStatus::Unresolved;
        }
    }

    let mut projections = Vec::new();
    for (transition_index, succession) in succession_by_transition.into_iter().enumerate() {
        let Some(succession) = succession else {
            continue;
        };
        let transition =
            DeclarationId::from_index(transition_index).map_err(|_| ResolutionError::Capacity)?;
        if transition_has_source[transition_index] != succession_has_source[succession.index()] {
            status = TransitionSuccessionSourceStatus::Unresolved;
            continue;
        }
        projections.push(TransitionSuccessionSourceProjection {
            transition,
            succession,
            transition_source: transition_source[transition_index],
            succession_source: succession_source[succession.index()],
        });
    }
    projections.sort_by_key(|projection| projection.transition.0);
    Ok(TransitionSuccessionSourceSynthesis {
        projections: projections.into_boxed_slice(),
        status,
    })
}

/// Publishes `checkTransitionUsagePayloadSpecialization` from the exact lowering-owned payload
/// chain records. Dense declaration-indexed presence flags keep this linear even for a model with
/// many triggered transitions.
pub(crate) fn synthesize_transition_payload_subsettings(
    storage: &SemanticModelStorage,
) -> Result<TransitionPayloadSubsettingSynthesis, ResolutionError> {
    let mut implied = Vec::new();
    let mut projections = Vec::new();
    let mut projected_trigger_actions = vec![false; storage.declarations.len()];
    let mut status = TransitionPayloadSubsettingStatus::Complete;
    let mut trigger_action_by_transition = vec![None; storage.declarations.len()];
    let mut trigger_payload_by_action = vec![None; storage.declarations.len()];
    let mut transition_payload_by_transition = vec![None; storage.declarations.len()];
    for (index, declaration) in storage.declarations.iter().enumerate() {
        let id = DeclarationId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
        let facts = &storage.declaration_facts[index];
        if declaration.kind == DeclarationKind::AcceptActionUsage
            && facts.is_trigger_action == Some(true)
        {
            if let Some(transition) = declaration.owner {
                let slot = trigger_action_by_transition
                    .get_mut(transition.index())
                    .ok_or(ResolutionError::InvalidStorage)?;
                if slot.replace(id).is_some() {
                    status = TransitionPayloadSubsettingStatus::Unresolved;
                }
            }
        }
        if facts.is_trigger_payload_parameter {
            if let Some(action) = declaration.owner {
                let slot = trigger_payload_by_action
                    .get_mut(action.index())
                    .ok_or(ResolutionError::InvalidStorage)?;
                if slot.replace(id).is_some() {
                    status = TransitionPayloadSubsettingStatus::Unresolved;
                }
            }
        }
        if facts.is_transition_payload_parameter {
            if let Some(transition) = declaration.owner {
                let slot = transition_payload_by_transition
                    .get_mut(transition.index())
                    .ok_or(ResolutionError::InvalidStorage)?;
                if slot.replace(id).is_some() {
                    status = TransitionPayloadSubsettingStatus::Unresolved;
                }
            }
        }
    }
    for (transition_index, transition_payload_parameter) in
        transition_payload_by_transition.into_iter().enumerate()
    {
        let Some(transition_payload_parameter) = transition_payload_parameter else {
            continue;
        };
        let transition =
            DeclarationId::from_index(transition_index).map_err(|_| ResolutionError::Capacity)?;
        let Some(trigger_action) = trigger_action_by_transition[transition_index] else {
            status = TransitionPayloadSubsettingStatus::Unresolved;
            continue;
        };
        let Some(trigger_payload_parameter) = trigger_payload_by_action[trigger_action.index()]
        else {
            status = TransitionPayloadSubsettingStatus::Unresolved;
            continue;
        };
        projected_trigger_actions[trigger_action.index()] = true;
        implied.push(ImpliedRelationship {
            kind: ReferenceKind::Subsetting,
            source: transition_payload_parameter,
            target: trigger_payload_parameter,
        });
        projections.push(TransitionPayloadSubsettingProjection {
            transition,
            transition_payload_parameter,
            trigger_action,
            trigger_payload_parameter,
        });
    }
    for (index, declaration) in storage.declarations.iter().enumerate() {
        if declaration.kind == DeclarationKind::AcceptActionUsage
            && storage.declaration_facts[index].is_trigger_action == Some(true)
            && storage.declaration_facts[index].accept_has_payload_argument == Some(true)
            && !projected_trigger_actions[index]
        {
            status = TransitionPayloadSubsettingStatus::Unresolved;
        }
    }
    implied.sort_by_key(|relationship| (relationship.source.0, relationship.target.0));
    implied.dedup();
    projections.sort_by_key(|projection| projection.transition.0);
    Ok(TransitionPayloadSubsettingSynthesis {
        implied_relationships: implied.into_boxed_slice(),
        projections: projections.into_boxed_slice(),
        status,
    })
}

/// Publishes the SysML 8.3.17.7/13 contextual `subsetsChain` facts in one linear pass over
/// declarations and references. The projection retains the selected endpoint (`self`) while the
/// ordinary implied Subsetting relationship targets the canonical library feature.
///
/// The same pass publishes [`ControlNodeSuccession`], the canonical incidence of Successions on
/// ControlNodes that the 8.3.17.6-13 succession validations consume.
pub(crate) fn synthesize_succession_endpoint_subsettings(
    storage: &SemanticModelStorage,
    resolution: &ResolutionResults,
) -> Result<SuccessionEndpointSubsettingSynthesis, ResolutionError> {
    let mut endpoints = vec![[None; 2]; storage.declarations.len()];
    let mut decision_status = SuccessionEndpointSubsettingStatus::Complete;
    let mut merge_status = SuccessionEndpointSubsettingStatus::Complete;
    for (index, reference) in storage.references.iter().enumerate() {
        if reference.kind != ReferenceKind::Succession {
            continue;
        }
        let Some(slot) = endpoints.get_mut(reference.source.index()) else {
            return Err(ResolutionError::InvalidStorage);
        };
        let ordinal = usize::try_from(reference.ordinal).map_err(|_| ResolutionError::Capacity)?;
        let Some(endpoint) = slot.get_mut(ordinal) else {
            return Err(ResolutionError::InvalidStorage);
        };
        let id = AuthoredReferenceId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
        *endpoint = resolution.outcome(id);
    }

    let decision_anchor = resolve_library_specialization_anchor(
        storage,
        "ControlPerformances::DecisionPerformance::outgoingHBLink",
    );
    let merge_anchor = resolve_library_specialization_anchor(
        storage,
        "ControlPerformances::MergePerformance::incomingHBLink",
    );
    let mut implied = Vec::new();
    let mut projections = Vec::new();
    let mut control_node_successions = Vec::new();
    for (index, declaration) in storage.declarations.iter().enumerate() {
        if declaration.kind != DeclarationKind::Succession {
            continue;
        }
        let succession = DeclarationId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
        let [source, target] = endpoints[index];
        for (endpoint, end) in [
            (target, ControlNodeSuccessionEnd::Incoming),
            (source, ControlNodeSuccessionEnd::Outgoing),
        ] {
            let Some(ResolutionStatus::Resolved(node)) = endpoint else {
                continue;
            };
            if storage
                .declaration(node)
                .is_some_and(|declaration| is_control_node_kind(declaration.kind))
            {
                control_node_successions.push(ControlNodeSuccession {
                    node,
                    end,
                    succession,
                });
            }
        }
        match source {
            Some(ResolutionStatus::Resolved(endpoint))
                if storage
                    .declaration(endpoint)
                    .is_some_and(|declaration| declaration.kind == DeclarationKind::Decide) =>
            {
                match decision_anchor {
                    LibrarySpecializationAnchor::Resolved(subsetting_target) => {
                        implied.push(ImpliedRelationship {
                            kind: ReferenceKind::Subsetting,
                            source: succession,
                            target: subsetting_target,
                        });
                        projections.push(SuccessionEndpointSubsettingProjection {
                            succession,
                            endpoint,
                            subsetting_target,
                            kind: SuccessionEndpointSubsettingKind::DecisionOutgoing,
                        });
                    }
                    _ => decision_status = SuccessionEndpointSubsettingStatus::Unresolved,
                }
            }
            _ => {}
        }
        match target {
            Some(ResolutionStatus::Resolved(endpoint))
                if storage
                    .declaration(endpoint)
                    .is_some_and(|declaration| declaration.kind == DeclarationKind::Merge) =>
            {
                match merge_anchor {
                    LibrarySpecializationAnchor::Resolved(subsetting_target) => {
                        implied.push(ImpliedRelationship {
                            kind: ReferenceKind::Subsetting,
                            source: succession,
                            target: subsetting_target,
                        });
                        projections.push(SuccessionEndpointSubsettingProjection {
                            succession,
                            endpoint,
                            subsetting_target,
                            kind: SuccessionEndpointSubsettingKind::MergeIncoming,
                        });
                    }
                    _ => merge_status = SuccessionEndpointSubsettingStatus::Unresolved,
                }
            }
            _ => {}
        }
    }
    implied.sort_by_key(|relationship| (relationship.source.0, relationship.target.0));
    implied.dedup();
    projections.sort_by_key(|projection| (projection.succession.0, projection.kind as u8));
    control_node_successions
        .sort_by_key(|incidence| (incidence.node.0, incidence.end, incidence.succession.0));
    Ok(SuccessionEndpointSubsettingSynthesis {
        implied_relationships: implied.into_boxed_slice(),
        projections: projections.into_boxed_slice(),
        decision_status,
        merge_status,
        control_node_successions: control_node_successions.into_boxed_slice(),
    })
}

/// The SysML ControlNode metaclasses (`DecisionNode`, `MergeNode`, `ForkNode`, `JoinNode`).
pub(crate) fn is_control_node_kind(kind: DeclarationKind) -> bool {
    matches!(
        kind,
        DeclarationKind::Decide
            | DeclarationKind::Merge
            | DeclarationKind::Fork
            | DeclarationKind::Join
    )
}

/// Publishes the InvocationExpression's instantiated type, its own specialization, result
/// specialization, and Function classification as one phase-4 fact. This is the sole derivation
/// of the OCL `is Function` predicate: a type is a Function when its concrete declaration or a
/// Subclassification ancestor is one, while a Feature is Function-valued when any canonical
/// effective type has that classification.
pub(crate) fn synthesize_invocation_expression_specializations(
    storage: &SemanticModelStorage,
    resolution: &ResolutionResults,
    effective_types: &EffectiveTypes,
) -> Result<InvocationExpressionSynthesis, ResolutionError> {
    let (ancestors, cyclic) = build_ancestor_closures(
        &storage.declarations,
        &storage.references,
        &resolution.outcomes,
    )?;
    let is_function_type = |target: DeclarationId| {
        if cyclic.contains(&target) {
            return None;
        }
        // A Function is any declaration whose metaclass conforms to KerML `Function`: a KerML
        // `function` or `predicate`, and a SysML calculation or constraint definition.
        let is_function = |declaration: DeclarationId| {
            storage.declaration(declaration).is_some_and(|declaration| {
                crate::model::element_kind::element_kind(declaration.kind)
                    .conforms_to(crate::ElementKind::Function)
            })
        };
        let direct = is_function(target);
        let inherited = ancestors
            .get(target.index())
            .is_some_and(|values| values.iter().any(|ancestor| is_function(*ancestor)));
        Some(direct || inherited)
    };

    let mut implied = Vec::new();
    let mut projections = Vec::new();
    let mut status = InvocationExpressionProjectionStatus::Complete;
    for invocation in storage.invocations.iter() {
        let expression = invocation.declaration;
        let Some(result) = storage
            .declaration_facts(expression)
            .and_then(|facts| facts.expression_result)
        else {
            status = InvocationExpressionProjectionStatus::Unresolved;
            continue;
        };
        let Some(ResolutionStatus::Resolved(instantiated_type)) =
            resolution.outcome(invocation.callee)
        else {
            status = InvocationExpressionProjectionStatus::Unresolved;
            continue;
        };
        let Some(target) = storage.declaration(instantiated_type) else {
            return Err(ResolutionError::InvalidStorage);
        };
        let feature = crate::resolve::is_feature_declaration(target.kind);
        let instantiated_type_kind = if feature {
            let mut typed_by_function = false;
            let mut classification_complete = true;
            for (effective_type, _) in effective_types.row(instantiated_type) {
                match is_function_type(*effective_type) {
                    Some(true) => typed_by_function = true,
                    Some(false) => {}
                    None => classification_complete = false,
                }
            }
            if !classification_complete {
                status = InvocationExpressionProjectionStatus::Unresolved;
                continue;
            }
            if typed_by_function {
                InvocationInstantiatedTypeKind::FeatureTypedByFunction
            } else {
                InvocationInstantiatedTypeKind::NonFunctionFeature
            }
        } else if !crate::resolve::DeclarationDomain::Type.accepts(target.kind) {
            status = InvocationExpressionProjectionStatus::Unresolved;
            continue;
        } else {
            match is_function_type(instantiated_type) {
                Some(true) => InvocationInstantiatedTypeKind::Function,
                Some(false) => InvocationInstantiatedTypeKind::NonFunctionType,
                None => {
                    status = InvocationExpressionProjectionStatus::Unresolved;
                    continue;
                }
            }
        };
        implied.push(ImpliedRelationship {
            kind: if feature {
                ReferenceKind::Subsetting
            } else {
                ReferenceKind::FeatureTyping
            },
            source: expression,
            target: instantiated_type,
        });
        if !instantiated_type_kind.is_function() {
            implied.push(ImpliedRelationship {
                kind: if feature {
                    ReferenceKind::Subsetting
                } else {
                    ReferenceKind::FeatureTyping
                },
                source: result,
                target: instantiated_type,
            });
        }
        projections.push(InvocationExpressionProjection {
            expression,
            result,
            instantiated_type,
            instantiated_type_kind,
        });
    }
    implied.sort_by_key(|relationship| {
        (
            relationship.kind,
            relationship.source.0,
            relationship.target.0,
        )
    });
    implied.dedup();
    projections.sort_by_key(|projection| projection.expression.0);
    Ok(InvocationExpressionSynthesis {
        implied_relationships: implied.into_boxed_slice(),
        projections: projections.into_boxed_slice(),
        status,
    })
}

pub(crate) fn synthesize_operator_expression_result_specializations(
    storage: &SemanticModelStorage,
    resolution: &ResolutionResults,
) -> Result<OperatorExpressionSynthesis, ResolutionError> {
    let has_index = storage
        .operator_expressions
        .iter()
        .any(|record| record.kind == crate::lower::facts::OperatorExpressionKind::Index);
    let array =
        has_index.then(|| resolve_library_specialization_anchor(storage, "Collections::Array"));
    let specializations = if has_index {
        Some(SettledSpecializationGraph::new(storage, resolution)?)
    } else {
        None
    };
    let mut implied = Vec::new();
    let mut select_status = ExpressionArgumentProjectionStatus::Complete;
    let mut index_status = ExpressionArgumentProjectionStatus::Complete;
    for operator in storage.operator_expressions.iter() {
        let mut first = storage
            .expression_arguments
            .iter()
            .filter(|argument| argument.expression == operator.expression && argument.ordinal == 0);
        let Some(argument) = first.next() else {
            match operator.kind {
                crate::lower::facts::OperatorExpressionKind::Index => {
                    index_status = ExpressionArgumentProjectionStatus::Unresolved
                }
                crate::lower::facts::OperatorExpressionKind::Select => {
                    select_status = ExpressionArgumentProjectionStatus::Unresolved
                }
            }
            continue;
        };
        if first.next().is_some() {
            return Err(ResolutionError::InvalidStorage);
        }
        if operator.kind == crate::lower::facts::OperatorExpressionKind::Index {
            match array.as_ref() {
                Some(LibrarySpecializationAnchor::Resolved(array)) => {
                    match specializations
                        .as_ref()
                        .ok_or(ResolutionError::InvalidStorage)?
                        .specializes(argument.result, *array)?
                    {
                        SettledSpecialization::Conforms => continue,
                        SettledSpecialization::DoesNotConform => {}
                        SettledSpecialization::Unresolved => {
                            index_status = ExpressionArgumentProjectionStatus::Unresolved;
                            continue;
                        }
                    }
                }
                _ => {
                    index_status = ExpressionArgumentProjectionStatus::Unresolved;
                    continue;
                }
            }
        }
        implied.push(ImpliedRelationship {
            kind: ReferenceKind::Subsetting,
            source: operator.result,
            target: argument.result,
        });
    }
    implied.sort_by_key(|relationship| (relationship.source.0, relationship.target.0));
    implied.dedup();
    Ok(OperatorExpressionSynthesis {
        implied_relationships: implied.into_boxed_slice(),
        select_status,
        index_status,
        array_anchor: array,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettledSpecialization {
    Conforms,
    DoesNotConform,
    Unresolved,
}

/// A publication-local adjacency index over the settled facts consumed by this synthesis.
/// Build once per derivation, rather than rescanning all references at every reachable node.
struct SettledSpecializationGraph {
    parents: Vec<Vec<DeclarationId>>,
    unresolved: Vec<bool>,
}

impl SettledSpecializationGraph {
    fn new(
        storage: &SemanticModelStorage,
        resolution: &ResolutionResults,
    ) -> Result<Self, ResolutionError> {
        let mut parents = vec![Vec::new(); storage.declarations.len()];
        let mut unresolved = vec![false; storage.declarations.len()];
        for (index, reference) in storage.references.iter().enumerate() {
            if !matches!(
                reference.kind,
                ReferenceKind::Subclassification
                    | ReferenceKind::Subsetting
                    | ReferenceKind::Redefinition
                    | ReferenceKind::FeatureTyping
            ) {
                continue;
            }
            let id =
                AuthoredReferenceId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
            match resolution.outcome(id) {
                Some(ResolutionStatus::Resolved(target)) => parents
                    .get_mut(reference.source.index())
                    .ok_or(ResolutionError::InvalidStorage)?
                    .push(target),
                _ => {
                    *unresolved
                        .get_mut(reference.source.index())
                        .ok_or(ResolutionError::InvalidStorage)? = true
                }
            }
        }
        for edge in resolution.implied_relationships.iter() {
            parents
                .get_mut(edge.source.index())
                .ok_or(ResolutionError::InvalidStorage)?
                .push(edge.target);
        }
        Ok(Self {
            parents,
            unresolved,
        })
    }

    fn specializes(
        &self,
        specific: DeclarationId,
        general: DeclarationId,
    ) -> Result<SettledSpecialization, ResolutionError> {
        let mut pending = vec![specific];
        let mut visited = std::collections::BTreeSet::new();
        let mut unresolved = false;
        while let Some(current) = pending.pop() {
            if current == general {
                return Ok(SettledSpecialization::Conforms);
            }
            if !visited.insert(current) {
                continue;
            }
            unresolved |= self
                .unresolved
                .get(current.index())
                .copied()
                .ok_or(ResolutionError::InvalidStorage)?;
            pending.extend(
                self.parents
                    .get(current.index())
                    .ok_or(ResolutionError::InvalidStorage)?
                    .iter()
                    .copied(),
            );
        }
        Ok(if unresolved {
            SettledSpecialization::Unresolved
        } else {
            SettledSpecialization::DoesNotConform
        })
    }
}

pub(crate) fn synthesize_semantic_metadata_specializations(
    storage: &SemanticModelStorage,
    resolution: &ResolutionResults,
    types: &EffectiveTypes,
) -> Result<SemanticMetadataSynthesis, ResolutionError> {
    if storage.metadata_annotations.is_empty() {
        return Ok(SemanticMetadataSynthesis {
            projections: Box::default(),
            implied_relationships: Box::default(),
            status: SemanticMetadataProjectionStatus::Complete,
        });
    }
    let LibrarySpecializationAnchor::Resolved(semantic_metadata) =
        resolve_library_specialization_anchor(storage, "Metaobjects::SemanticMetadata")
    else {
        return Ok(SemanticMetadataSynthesis {
            projections: Box::default(),
            implied_relationships: Box::default(),
            status: SemanticMetadataProjectionStatus::Unresolved,
        });
    };
    let LibrarySpecializationAnchor::Resolved(base_type) =
        resolve_library_specialization_anchor(storage, "Metaobjects::SemanticMetadata::baseType")
    else {
        return Ok(SemanticMetadataSynthesis {
            projections: Box::default(),
            implied_relationships: Box::default(),
            status: SemanticMetadataProjectionStatus::Unresolved,
        });
    };

    // Only values that redefine SemanticMetadata::baseType can supply the projection.
    // Select them once before testing owner conformance: walking the specialization graph
    // for every unrelated library feature value, for every annotation, dominates large models.
    // Preserve feature-value order so the first applicable value remains the canonical choice.
    let base_type_redefinitions = storage
        .references
        .iter()
        .enumerate()
        .filter_map(|(index, reference)| {
            (reference.kind == ReferenceKind::Redefinition
                && AuthoredReferenceId::from_index(index)
                    .ok()
                    .is_some_and(|id| {
                        resolution.outcome(id) == Some(ResolutionStatus::Resolved(base_type))
                    }))
            .then_some(reference.source)
        })
        .collect::<std::collections::BTreeSet<_>>();
    let base_type_values = storage
        .feature_values
        .iter()
        .filter(|candidate| base_type_redefinitions.contains(&candidate.declaration))
        .collect::<Vec<_>>();
    let specializations = SettledSpecializationGraph::new(storage, resolution)?;
    let mut annotation_references = None;
    let mut operand_references = None;
    let mut projections = Vec::new();
    let mut implied = Vec::new();
    let mut status = SemanticMetadataProjectionStatus::Complete;
    for record in storage.metadata_annotations.iter() {
        // Only `@Tag` / `#Tag` annotation *applications* carry a `MetadataAnnotation` typing
        // reference and can project semantic metadata. A `metadata m : T;` usage record has no
        // such reference (its type is an ordinary `FeatureTyping`); it is not a semantic-metadata
        // candidate, so skip it rather than reporting the whole projection as unresolved.
        let Some(annotation_reference) = annotation_references
            .get_or_insert_with(|| {
                reference_indices_by_source(storage, ReferenceKind::MetadataAnnotation)
            })
            .get(&record.annotation)
            .and_then(|indices| indices.first().copied())
        else {
            continue;
        };
        let metadata_type = AuthoredReferenceId::from_index(annotation_reference)
            .ok()
            .and_then(|id| match resolution.outcome(id) {
                Some(ResolutionStatus::Resolved(target)) => Some(target),
                _ => None,
            });
        let Some(metadata_type) = metadata_type else {
            status = SemanticMetadataProjectionStatus::Unresolved;
            continue;
        };
        match specializations.specializes(metadata_type, semantic_metadata)? {
            SettledSpecialization::Conforms => {}
            SettledSpecialization::DoesNotConform => continue,
            SettledSpecialization::Unresolved => {
                status = SemanticMetadataProjectionStatus::Unresolved;
                continue;
            }
        }
        let mut value = None;
        for candidate in base_type_values.iter().copied() {
            let Some(owner) = storage
                .declaration(candidate.declaration)
                .and_then(|decl| decl.owner)
            else {
                continue;
            };
            if matches!(
                specializations.specializes(metadata_type, owner)?,
                SettledSpecialization::Conforms
            ) {
                value = Some(candidate);
                break;
            }
        }
        let Some(value) = value else {
            status = SemanticMetadataProjectionStatus::Unresolved;
            continue;
        };
        let syntax_element = operand_references
            .get_or_insert_with(|| {
                reference_indices_by_source(storage, ReferenceKind::ExpressionOperand)
            })
            .get(&value.value)
            .into_iter()
            .flatten()
            .find_map(|&index| {
                let id = AuthoredReferenceId::from_index(index).ok()?;
                match resolution.outcome(id) {
                    Some(ResolutionStatus::Resolved(target)) => Some(target),
                    _ => None,
                }
            });
        let Some(syntax_element) = syntax_element else {
            status = SemanticMetadataProjectionStatus::Unresolved;
            continue;
        };
        let is_feature = |declaration: DeclarationId| {
            storage.declaration(declaration).is_some_and(|decl| {
                crate::resolve::is_usage_declaration(decl.kind)
                    || matches!(
                        element_kind::element_kind(decl.kind),
                        crate::ElementKind::Feature
                            | crate::ElementKind::Step
                            | crate::ElementKind::Expression
                            | crate::ElementKind::BooleanExpression
                            | crate::ElementKind::Connector
                            | crate::ElementKind::BindingConnector
                            | crate::ElementKind::Invariant
                            | crate::ElementKind::MetadataFeature
                    )
            })
        };
        let annotated_is_feature = is_feature(record.annotated_element);
        let syntax_is_feature = is_feature(syntax_element);
        let targets = if !annotated_is_feature && syntax_is_feature {
            types
                .row(syntax_element)
                .iter()
                .map(|(target, _)| *target)
                .collect::<Vec<_>>()
        } else {
            vec![syntax_element]
        };
        if targets.is_empty() {
            status = SemanticMetadataProjectionStatus::Unresolved;
        }
        for target in targets {
            projections.push(SemanticMetadataProjection {
                annotation: record.annotation,
                annotated_element: record.annotated_element,
                syntax_element,
                specialization_target: target,
            });
            implied.push(ImpliedRelationship {
                kind: if annotated_is_feature {
                    ReferenceKind::Subsetting
                } else {
                    ReferenceKind::Subclassification
                },
                source: record.annotated_element,
                target,
            });
        }
    }
    projections
        .sort_by_key(|projection| (projection.annotation.0, projection.specialization_target.0));
    implied.sort_by_key(|relationship| {
        (
            relationship.kind,
            relationship.source.0,
            relationship.target.0,
        )
    });
    implied.dedup();
    Ok(SemanticMetadataSynthesis {
        projections: projections.into_boxed_slice(),
        implied_relationships: implied.into_boxed_slice(),
        status,
    })
}

/// SysML 8.3.9.3, checkOccurrenceDefinitionMultiplicitySpecialization.
pub(crate) const INDIVIDUAL_MULTIPLICITY_ANCHOR: &str = "Base::zeroOrOne";

pub(crate) fn library_specialization_anchors(
    storage: &SemanticModelStorage,
) -> LibrarySpecializationAnchorFacts {
    let names = LibraryAnchorNames::new(storage);
    let anchors = GENERATED_LIBRARY_SPECIALIZATION_RULES
        .iter()
        .map(|rule| {
            (
                rule.rule_id,
                LibrarySpecializationAnchorBranch::Default,
                rule.anchor,
            )
        })
        .chain(
            GENERATED_CONDITIONAL_LIBRARY_SPECIALIZATION_RULES
                .iter()
                .flat_map(|rule| {
                    std::iter::once((
                        rule.rule_id,
                        LibrarySpecializationAnchorBranch::Default,
                        rule.anchor,
                    ))
                    .chain(rule.true_anchor.map(|anchor| {
                        (
                            rule.rule_id,
                            LibrarySpecializationAnchorBranch::PredicateTrue,
                            anchor,
                        )
                    }))
                }),
        )
        .chain(GENERATED_LIBRARY_REDEFINITION_RULES.iter().map(|rule| {
            (
                rule.rule_id,
                LibrarySpecializationAnchorBranch::Default,
                rule.anchor,
            )
        }))
        .chain(
            specialization_check_rule(SpecializationCheckKind::OccurrenceDefinitionMultiplicity)
                .map(|rule| {
                    (
                        rule.rule_id,
                        LibrarySpecializationAnchorBranch::Default,
                        INDIVIDUAL_MULTIPLICITY_ANCHOR,
                    )
                }),
        )
        .map(|(rule_id, branch, anchor)| {
            (
                LibrarySpecializationAnchorKey {
                    rule: LibrarySpecializationRuleKey(rule_id),
                    branch,
                },
                names.resolve(anchor),
            )
        })
        .collect();
    LibrarySpecializationAnchorFacts {
        by_rule: anchors,
        roles: LibraryRoleAnchors::resolve(&names),
        specialization_roles:
            crate::resolve::role_specializations::LibrarySpecializationRoleAnchors::resolve(&names),
        reflective_metaclasses:
            crate::resolve::reflective_metaclasses::ReflectiveMetaclassAnchors::resolve(&names),
    }
}

pub(crate) fn resolve_library_specialization_anchor(
    storage: &SemanticModelStorage,
    anchor: &'static str,
) -> LibrarySpecializationAnchor {
    let parts = anchor.split("::").collect::<Vec<_>>();
    resolve_library_anchor_path(storage, &parts)
}

/// Resolves one standard-library declaration by its structural path of decoded names, outermost
/// first. A path segment may be any decoded name, including one (`'.'`) that a `::`-joined
/// spelling could not carry unambiguously.
pub(crate) fn resolve_library_anchor_path(
    storage: &SemanticModelStorage,
    parts: &[&str],
) -> LibrarySpecializationAnchor {
    let Some((&last, owners)) = parts.split_last() else {
        return LibrarySpecializationAnchor::Missing;
    };
    // Names are interned once each, so comparing the interned id is comparing the decoded name.
    let Some(last) = storage.symbols.find(last) else {
        return LibrarySpecializationAnchor::Missing;
    };
    library_anchor_from_candidates(
        storage,
        owners,
        storage
            .declarations
            .iter()
            .enumerate()
            .filter(|(_, declaration)| declaration.name.resolved() == Some(last))
            .filter_map(|(index, _)| DeclarationId::from_index(index).ok()),
    )
}

/// The one acceptance rule for a library anchor: a standard-library declaration whose
/// structural owner path matches `owners`. Both the single-anchor scan and
/// [`LibraryAnchorNames`] feed it the declarations bearing the anchor's final name.
fn library_anchor_from_candidates(
    storage: &SemanticModelStorage,
    owners: &[&str],
    named: impl Iterator<Item = DeclarationId>,
) -> LibrarySpecializationAnchor {
    let mut candidates = named
        .filter(|id| {
            storage.declaration(*id).is_some_and(|declaration| {
                storage
                    .document(declaration.document)
                    .is_some_and(|document| document.role == SourceRole::StandardLibrary)
                    && anchor_owner_path_matches(storage, declaration.owner, owners)
            })
        })
        .collect::<Vec<_>>();
    candidates.sort_unstable();
    candidates.dedup();
    match candidates.len() {
        0 => LibrarySpecializationAnchor::Missing,
        1 => LibrarySpecializationAnchor::Resolved(candidates[0]),
        _ => LibrarySpecializationAnchor::Ambiguous(candidates.into_boxed_slice()),
    }
}

/// A transient by-name view of the declarations, for resolving a batch of library anchors with
/// one pass over the declaration arena instead of one pass per anchor.
///
/// Scoped to one call over one immutable storage and never retained, so it is not a cache: every
/// anchor it answers is exactly what [`resolve_library_anchor_path`] answers for that storage.
pub(crate) struct LibraryAnchorNames<'a> {
    storage: &'a SemanticModelStorage,
    by_name: std::collections::HashMap<crate::model::NameId, Vec<DeclarationId>>,
}

impl<'a> LibraryAnchorNames<'a> {
    pub(crate) fn new(storage: &'a SemanticModelStorage) -> Self {
        let mut by_name =
            std::collections::HashMap::<crate::model::NameId, Vec<DeclarationId>>::new();
        for (index, declaration) in storage.declarations.iter().enumerate() {
            let Some(name) = declaration.name.resolved() else {
                continue;
            };
            if let Ok(id) = DeclarationId::from_index(index) {
                by_name.entry(name).or_default().push(id);
            }
        }
        Self { storage, by_name }
    }

    pub(crate) fn storage(&self) -> &'a SemanticModelStorage {
        self.storage
    }

    /// [`resolve_library_anchor_path`] over this view.
    pub(crate) fn resolve_path(&self, parts: &[&str]) -> LibrarySpecializationAnchor {
        let Some((&last, owners)) = parts.split_last() else {
            return LibrarySpecializationAnchor::Missing;
        };
        let Some(last) = self.storage.symbols.find(last) else {
            return LibrarySpecializationAnchor::Missing;
        };
        library_anchor_from_candidates(
            self.storage,
            owners,
            self.by_name
                .get(&last)
                .map(Vec::as_slice)
                .unwrap_or_default()
                .iter()
                .copied(),
        )
    }

    /// [`resolve_library_specialization_anchor`] over this view.
    pub(crate) fn resolve(&self, anchor: &str) -> LibrarySpecializationAnchor {
        let parts = anchor.split("::").collect::<Vec<_>>();
        self.resolve_path(&parts)
    }
}

/// Checks the structural containment path of a normative anchor, outermost first.
///
/// This deliberately stops at the source root and therefore cannot treat an arbitrary nested
/// package named `Parts` as the language-owned library namespace.
pub(crate) fn anchor_owner_path_matches(
    storage: &SemanticModelStorage,
    owner: Option<DeclarationId>,
    expected: &[&str],
) -> bool {
    let mut cursor = owner;
    for name in expected.iter().rev() {
        let Some(current) = cursor else {
            return false;
        };
        let Some(declaration) = storage.declaration(current) else {
            return false;
        };
        if !declaration
            .name
            .resolved()
            .is_some_and(|id| storage.symbol(id) == Some(*name))
        {
            return false;
        }
        cursor = declaration.owner;
    }
    cursor.is_none()
}

/// Applies every exact unconditional manifest rule through the typed declaration-kind projection.
/// The generated table is the authority for both applicability metaclass and library anchor.
pub(crate) fn synthesize_generated_library_specializations(
    storage: &SemanticModelStorage,
    references: &[AuthoredReference],
    outcomes: &[ResolutionStatus],
    anchor_facts: &LibrarySpecializationAnchorFacts,
) -> Result<Box<[ImpliedRelationship]>, ResolutionError> {
    let (ancestors, cyclic) = build_ancestor_closures(&storage.declarations, references, outcomes)?;
    let owned_typings =
        OwnedTypingTargets::collect(storage.declarations.len(), references, outcomes);
    let variant_members = crate::resolve::usage_composition::variant_member_flags(storage)?;
    let conjugated = conjugated_types(storage);
    let mut applicable = ApplicableRulesByShape::default();
    let mut implied = Vec::new();
    for (index, declaration) in storage.declarations.iter().enumerate() {
        let source = DeclarationId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
        if conjugated.contains(&source) {
            continue;
        }
        for (rules, conditional_rules) in applicable.get(storage, source, declaration.kind) {
            for rule in rules.iter() {
                let Some(LibrarySpecializationAnchor::Resolved(anchor)) =
                    anchor_facts.generated_outcome(rule.rule_id)
                else {
                    continue;
                };
                if source == *anchor
                    || cyclic.contains(&source)
                    || ancestors
                        .get(source.index())
                        .is_some_and(|set| set.contains(anchor))
                {
                    continue;
                }
                implied.push(ImpliedRelationship {
                    kind: implied_library_specialization_kind(storage, source, *anchor)?,
                    source,
                    target: *anchor,
                });
            }
            for rule in conditional_rules.iter() {
                if !conditional_library_specialization_predicate_holds_with_resolution(
                    storage,
                    &variant_members,
                    source,
                    rule,
                    &owned_typings,
                ) {
                    continue;
                }
                let branch =
                    conditional_library_specialization_anchor_branch(storage, source, rule);
                let Some(LibrarySpecializationAnchor::Resolved(anchor)) =
                    anchor_facts.generated_outcome_for(rule.rule_id, branch)
                else {
                    continue;
                };
                if source == *anchor
                    || cyclic.contains(&source)
                    || ancestors
                        .get(source.index())
                        .is_some_and(|set| set.contains(anchor))
                {
                    continue;
                }
                implied.push(ImpliedRelationship {
                    kind: implied_library_specialization_kind(storage, source, *anchor)?,
                    source,
                    target: *anchor,
                });
            }
        }
    }
    if let Some(LibrarySpecializationAnchor::Resolved(anchor)) =
        specialization_check_rule(SpecializationCheckKind::OccurrenceDefinitionMultiplicity)
            .and_then(|rule| anchor_facts.outcome(rule.rule_id))
    {
        for source in storage.individual_multiplicities() {
            implied.push(ImpliedRelationship {
                kind: ReferenceKind::Subsetting,
                source,
                target: *anchor,
            });
        }
    }
    implied.sort_by_key(|relationship| (relationship.source.0, relationship.target.0));
    implied.dedup();
    Ok(implied.into_boxed_slice())
}

/// Dependency-complete library edges whose prerequisites are settled before authored names resolve.
///
/// These are provisional solver inputs, not a second published relationship store. The final
/// synthesis below re-evaluates necessity against settled authored ancestry and publishes the
/// canonical implied set. Conditional rules whose predicates require resolved relationships stay
/// absent here; predicates owned entirely by lowered declaration facts participate immediately.
pub(crate) fn provisional_library_specializations(
    storage: &SemanticModelStorage,
    anchor_facts: &LibrarySpecializationAnchorFacts,
) -> Result<Box<[ImpliedRelationship]>, ResolutionError> {
    if !anchor_facts.has_resolved_anchor() {
        return Ok(Box::default());
    }
    let variant_members = crate::resolve::usage_composition::variant_member_flags(storage)?;
    let conjugated = conjugated_types(storage);
    let mut applicable = ApplicableRulesByShape::default();
    let mut implied = Vec::new();
    for (index, declaration) in storage.declarations.iter().enumerate() {
        let source = DeclarationId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
        if conjugated.contains(&source) {
            continue;
        }
        for (rules, conditional_rules) in applicable.get(storage, source, declaration.kind) {
            for rule in rules.iter() {
                let Some(LibrarySpecializationAnchor::Resolved(anchor)) =
                    anchor_facts.generated_outcome(rule.rule_id)
                else {
                    continue;
                };
                if source == *anchor {
                    continue;
                }
                implied.push(ImpliedRelationship {
                    kind: implied_library_specialization_kind(storage, source, *anchor)?,
                    source,
                    target: *anchor,
                });
            }
            for rule in conditional_rules.iter() {
                if !conditional_library_specialization_predicate_holds_with_variants(
                    storage,
                    &variant_members,
                    source,
                    rule,
                ) {
                    continue;
                }
                let branch =
                    conditional_library_specialization_anchor_branch(storage, source, rule);
                let Some(LibrarySpecializationAnchor::Resolved(anchor)) =
                    anchor_facts.generated_outcome_for(rule.rule_id, branch)
                else {
                    continue;
                };
                if source == *anchor {
                    continue;
                }
                implied.push(ImpliedRelationship {
                    kind: implied_library_specialization_kind(storage, source, *anchor)?,
                    source,
                    target: *anchor,
                });
            }
        }
    }
    implied.sort_by_key(|relationship| {
        (
            relationship.kind,
            relationship.source.0,
            relationship.target.0,
        )
    });
    implied.dedup();
    Ok(implied.into_boxed_slice())
}

/// The Types that own a `Conjugation`: every minted `ConjugatedPortDefinition` (its
/// `PortConjugation`) and every Type authoring `conjugates`. A conjugated Type takes its general
/// types from its original type alone, so it gets no implicit library specialization (KerML
/// `validateSpecializationSpecificNotConjugated`; Pilot `TypeAdapter` computes implicit general
/// types only for a Type that is not conjugated).
fn conjugated_types(storage: &SemanticModelStorage) -> std::collections::BTreeSet<DeclarationId> {
    let mut conjugated = storage
        .references
        .iter()
        .filter(|reference| reference.kind == ReferenceKind::Conjugation)
        .map(|reference| reference.source)
        .collect::<std::collections::BTreeSet<_>>();
    conjugated.extend(
        storage
            .declarations
            .iter()
            .enumerate()
            .filter(|(_, declaration)| {
                declaration.kind == DeclarationKind::ConjugatedPortDefinition
            })
            .filter_map(|(index, _)| DeclarationId::from_index(index).ok()),
    );
    conjugated
}

/// The concrete specialization relationship required by the source and target metaclasses.
///
/// KerML Table 10 does not make every `specializesFromLibrary` constraint a
/// Subclassification: Feature-to-Feature specialization is Subsetting, while Classifier-to-
/// Classifier specialization is Subclassification. A Feature specialized by a Classifier is
/// typed by it. Keeping that distinction on the canonical edge is what lets feature inheritance
/// and effective typing consume the generated rule without a private reinterpretation.
fn implied_library_specialization_kind(
    storage: &SemanticModelStorage,
    source: DeclarationId,
    target: DeclarationId,
) -> Result<ReferenceKind, ResolutionError> {
    let source = storage
        .declaration(source)
        .ok_or(ResolutionError::InvalidStorage)?;
    let target = storage
        .declaration(target)
        .ok_or(ResolutionError::InvalidStorage)?;
    match (
        crate::resolve::is_feature_declaration(source.kind),
        crate::resolve::is_feature_declaration(target.kind),
    ) {
        (true, true) => Ok(ReferenceKind::Subsetting),
        (true, false) => Ok(ReferenceKind::FeatureTyping),
        (false, false) => Ok(ReferenceKind::Subclassification),
        // A Classifier cannot specialize a Feature with one direct relationship. The only
        // normative form needing that shape specializes the Classifier by the Feature's types and
        // is synthesized by its dedicated metadata rule, not this one-anchor contract.
        (false, true) => Err(ResolutionError::InvalidStorage),
    }
}

/// The ownership half of SysML `ActionUsage::isSubactionUsage()`: the owning type is an
/// ActionDefinition or ActionUsage (`oclIsKindOf`, so state, calculation and case definitions and
/// `if`, `while` and `for` actions count), and the usage is not the entry or exit action of a state
/// (a `do` action is a subaction). The composite half is checked by the caller.
fn owned_as_subaction(storage: &SemanticModelStorage, declaration: &Declaration) -> bool {
    if matches!(
        declaration.kind,
        DeclarationKind::EntryActionBinding | DeclarationKind::ExitActionBinding
    ) {
        return false;
    }
    declaration.owner.is_some_and(|owner| {
        storage.declaration(owner).is_some_and(|owner| {
            let kind = crate::model::element_kind::element_kind(owner.kind);
            kind.conforms_to(sysml_contract::ElementKind::ActionDefinition)
                || kind.conforms_to(sysml_contract::ElementKind::ActionUsage)
        })
    })
}

/// Evaluates only the exact predicate vocabulary emitted by the pinned-manifest extractor.
/// The predicate is the manifest's closed enum, so adding a contract requires an exhaustive
/// resolver decision rather than falling through a similarly spelled string label.
#[cfg(test)]
pub(crate) fn conditional_library_specialization_predicate_holds(
    storage: &SemanticModelStorage,
    source: DeclarationId,
    rule: &ConditionalLibrarySpecializationRule,
) -> bool {
    let Ok(variant_members) = crate::resolve::usage_composition::variant_member_flags(storage)
    else {
        return false;
    };
    conditional_library_specialization_predicate_holds_with_variants(
        storage,
        &variant_members,
        source,
        rule,
    )
}

pub(crate) fn conditional_library_specialization_predicate_holds_with_variants(
    storage: &SemanticModelStorage,
    variant_members: &[bool],
    source: DeclarationId,
    rule: &ConditionalLibrarySpecializationRule,
) -> bool {
    let Some(declaration) = storage.declaration(source) else {
        return false;
    };
    let Some(facts) = storage.declaration_facts(source) else {
        return false;
    };
    match rule.predicate {
        LibrarySpecializationPredicate::IsIndividual => {
            crate::model::metaclass::is_occurrence_definition(declaration.kind)
                && facts.modifiers.individual
        }
        LibrarySpecializationPredicate::PortionKindSnapshot => {
            declaration.kind == DeclarationKind::OccurrenceUsage
                && facts.portion_kind == Some(PortionKind::Snapshot)
        }
        LibrarySpecializationPredicate::PortionKindTimeslice => {
            declaration.kind == DeclarationKind::OccurrenceUsage
                && facts.portion_kind == Some(PortionKind::Timeslice)
        }
        LibrarySpecializationPredicate::CompositeOwnedBy => {
            crate::resolve::usage_composition::feature_is_composite(
                storage,
                variant_members,
                source,
            ) && declaration.owner.is_some_and(|owner| {
                storage.declaration(owner).is_some_and(|owner| {
                    rule.owner_metaclasses
                        .contains(&library_rule_metaclass(owner.kind))
                })
            })
        }
        LibrarySpecializationPredicate::OwnedBy => declaration.owner.is_some_and(|owner| {
            storage.declaration(owner).is_some_and(|owner| {
                rule.owner_metaclasses
                    .contains(&library_rule_metaclass(owner.kind))
            })
        }),
        LibrarySpecializationPredicate::IsSubactionUsage => {
            crate::resolve::usage_composition::feature_is_composite(
                storage,
                variant_members,
                source,
            ) && owned_as_subaction(storage, declaration)
        }
        LibrarySpecializationPredicate::IsNotTriggerAction => {
            declaration.kind == DeclarationKind::AcceptActionUsage
                && facts.is_trigger_action == Some(false)
        }
        LibrarySpecializationPredicate::IsSubactionUsageAndNotTriggerAction => {
            declaration.kind == DeclarationKind::AcceptActionUsage
                && facts.is_trigger_action == Some(false)
                && crate::resolve::usage_composition::feature_is_composite(
                    storage,
                    variant_members,
                    source,
                )
                && owned_as_subaction(storage, declaration)
        }
        LibrarySpecializationPredicate::IsTriggerAction => {
            declaration.kind == DeclarationKind::AcceptActionUsage
                && facts.is_trigger_action == Some(true)
        }
        LibrarySpecializationPredicate::HasElseActionBranch => {
            declaration.kind == DeclarationKind::If && facts.has_else_action.is_some()
        }
        LibrarySpecializationPredicate::OwnedEndFeatureCountIsTwo => {
            facts.owned_end_feature_count == Some(2)
        }
        LibrarySpecializationPredicate::ConnectorEndCountIsTwo
        | LibrarySpecializationPredicate::AssociationEndCountIsTwo
        | LibrarySpecializationPredicate::EndFeatureCountIsTwo => {
            positional_end_count(storage, source) == 2
        }
        LibrarySpecializationPredicate::FlowEndCountIsTwo => {
            declaration.kind == DeclarationKind::FlowDefinition
                && positional_end_count(storage, source) == 2
        }
        LibrarySpecializationPredicate::OwnedEndFeaturesNotEmpty => {
            matches!(
                declaration.kind,
                DeclarationKind::Flow | DeclarationKind::SuccessionFlow
            ) && facts.owned_end_feature_count.is_some_and(|count| count > 0)
        }
        LibrarySpecializationPredicate::OwnedTypingDataType
        | LibrarySpecializationPredicate::OwnedTypingClass
        | LibrarySpecializationPredicate::OwnedTypingStructure
        | LibrarySpecializationPredicate::EndOwnedByAssociationOrConnector
        | LibrarySpecializationPredicate::ConnectorAssociationStructure
        | LibrarySpecializationPredicate::ConnectorBinaryAssociationStructure => false,
        LibrarySpecializationPredicate::PolarityBranch => facts.negated.is_some(),
        LibrarySpecializationPredicate::FramedConcernMembership => {
            element_kind::membership_role(declaration.kind) == Some(MembershipRole::FramedConcern)
        }
        LibrarySpecializationPredicate::RequirementConstraintMembershipKind => matches!(
            element_kind::membership_role(declaration.kind),
            Some(MembershipRole::RequirementConstraint(
                RequirementConstraintKind::Assumption | RequirementConstraintKind::Requirement
            ))
        ),
        LibrarySpecializationPredicate::ActorMembershipOwningRequirement => {
            element_kind::membership_role(declaration.kind) == Some(MembershipRole::Actor)
        }
        LibrarySpecializationPredicate::StakeholderMembership => {
            element_kind::membership_role(declaration.kind) == Some(MembershipRole::Stakeholder)
        }
        LibrarySpecializationPredicate::RequirementVerificationMembership => {
            element_kind::membership_role(declaration.kind)
                == Some(MembershipRole::RequirementVerification)
        }
    }
}

/// Evaluates the exact predicates whose prerequisite is a direct, already-settled
/// `FeatureTyping` relationship. The relationship and its target are canonical authored and
/// resolved facts; this owner never rereads syntax or derives a type from a display name.
pub(crate) fn conditional_library_specialization_predicate_holds_with_resolution(
    storage: &SemanticModelStorage,
    variant_members: &[bool],
    source: DeclarationId,
    rule: &ConditionalLibrarySpecializationRule,
    owned_typings: &OwnedTypingTargets,
) -> bool {
    match rule.predicate {
        LibrarySpecializationPredicate::OwnedTypingDataType => {
            owned_typings.of(storage, source).any(|target| {
                storage
                    .declaration(target)
                    .is_some_and(|declaration| declaration.kind == DeclarationKind::KermlDataType)
            })
        }
        LibrarySpecializationPredicate::OwnedTypingClass => {
            owned_typings.of(storage, source).any(|target| {
                storage
                    .declaration(target)
                    .is_some_and(|declaration| declaration_kind_is_class(declaration.kind))
            })
        }
        LibrarySpecializationPredicate::OwnedTypingStructure => {
            owned_typings.of(storage, source).any(|target| {
                storage
                    .declaration(target)
                    .is_some_and(|declaration| declaration_kind_is_structure(declaration.kind))
            })
        }
        LibrarySpecializationPredicate::EndOwnedByAssociationOrConnector => storage
            .declaration(source)
            .zip(storage.declaration_facts(source))
            .is_some_and(|(declaration, facts)| {
                facts.modifiers.end
                    && declaration.owner.is_some_and(|owner| {
                        storage.declaration(owner).is_some_and(|owner| {
                            matches!(
                                owner.kind,
                                DeclarationKind::KermlAssociation | DeclarationKind::KermlConnector
                            )
                        })
                    })
            }),
        LibrarySpecializationPredicate::ConnectorAssociationStructure => {
            declaration_has_direct_association_structure_typing(storage, source, owned_typings)
        }
        LibrarySpecializationPredicate::ConnectorBinaryAssociationStructure => {
            positional_end_count(storage, source) == 2
                && declaration_has_direct_association_structure_typing(
                    storage,
                    source,
                    owned_typings,
                )
        }
        _ => conditional_library_specialization_predicate_holds_with_variants(
            storage,
            variant_members,
            source,
            rule,
        ),
    }
}

/// `Connector::association` is a derived subset of the connector's `type` collection constrained
/// to `Association`. The canonical direct `FeatureTyping` relationship already owns that source
/// collection; filtering its settled target by the exact `AssociationStructure` metaclass here
/// gives the two closed Connector predicates their sole semantic input without inspecting syntax.
pub(crate) fn declaration_has_direct_association_structure_typing(
    storage: &SemanticModelStorage,
    source: DeclarationId,
    owned_typings: &OwnedTypingTargets,
) -> bool {
    storage
        .declaration(source)
        .is_some_and(|declaration| declaration.kind == DeclarationKind::KermlConnector)
        && owned_typings.of(storage, source).any(|target| {
            storage.declaration(target).is_some_and(|declaration| {
                declaration.kind == DeclarationKind::KermlAssociationStructure
            })
        })
}

/// The settled targets of every declaration's direct authored `FeatureTyping`s, in authored
/// order, indexed by source once per synthesis rather than rescanned per predicate.
pub(crate) struct OwnedTypingTargets {
    by_source: Vec<Vec<DeclarationId>>,
}

impl OwnedTypingTargets {
    pub(crate) fn collect(
        declaration_count: usize,
        references: &[AuthoredReference],
        outcomes: &[ResolutionStatus],
    ) -> Self {
        let mut by_source = vec![Vec::new(); declaration_count];
        for (reference, outcome) in references.iter().zip(outcomes) {
            if reference.kind != ReferenceKind::FeatureTyping {
                continue;
            }
            if let (ResolutionStatus::Resolved(target), Some(slot)) =
                (outcome, by_source.get_mut(reference.source.index()))
            {
                slot.push(*target);
            }
        }
        Self { by_source }
    }

    fn of<'a>(
        &'a self,
        storage: &'a SemanticModelStorage,
        source: DeclarationId,
    ) -> impl Iterator<Item = DeclarationId> + 'a {
        self.by_source
            .get(source.index())
            .into_iter()
            .flatten()
            .copied()
            .filter(move |target| storage.declaration(*target).is_some())
    }
}

/// KerML's static metaclass test for the concrete declaration kinds represented by this model.
/// This is language schema, not model typing: it must not be inferred from a declaration name or
/// from whichever library happens to be admitted.
pub(crate) const fn declaration_kind_is_class(kind: DeclarationKind) -> bool {
    matches!(
        kind,
        DeclarationKind::ClassDefinition
            | DeclarationKind::KermlStructure
            | DeclarationKind::KermlAssociationStructure
            | DeclarationKind::KermlBehavior
            | DeclarationKind::KermlFunction
            | DeclarationKind::KermlPredicate
            | DeclarationKind::KermlInteraction
    )
}

/// KerML `Structure` and its represented concrete subtype `AssociationStructure`.
pub(crate) const fn declaration_kind_is_structure(kind: DeclarationKind) -> bool {
    matches!(
        kind,
        DeclarationKind::KermlStructure | DeclarationKind::KermlAssociationStructure
    )
}

/// Selects the already-published branch of a closed conditional contract. The `then` branch is a
/// typed key shared by exact polarity and membership-role contracts; every other predicate retains
/// the compatibility default anchor. A missing canonical fact was rejected by predicate
/// evaluation above, rather than silently selecting a branch.
pub(crate) fn conditional_library_specialization_anchor_branch(
    storage: &SemanticModelStorage,
    source: DeclarationId,
    rule: &ConditionalLibrarySpecializationRule,
) -> LibrarySpecializationAnchorBranch {
    let predicate_true = match rule.predicate {
        LibrarySpecializationPredicate::PolarityBranch => storage
            .declaration_facts(source)
            .is_some_and(|facts| facts.negated == Some(true)),
        LibrarySpecializationPredicate::HasElseActionBranch => storage
            .declaration_facts(source)
            .is_some_and(|facts| facts.has_else_action == Some(true)),
        LibrarySpecializationPredicate::RequirementConstraintMembershipKind => {
            storage.declaration(source).is_some_and(|declaration| {
                element_kind::membership_role(declaration.kind)
                    == Some(MembershipRole::RequirementConstraint(
                        RequirementConstraintKind::Assumption,
                    ))
            })
        }
        LibrarySpecializationPredicate::ActorMembershipOwningRequirement => storage
            .declaration(source)
            .and_then(|declaration| declaration.owner)
            .and_then(|owner| storage.declaration(owner))
            .is_some_and(|owner| {
                matches!(
                    owner.kind,
                    DeclarationKind::RequirementDefinition
                        | DeclarationKind::RequirementUsage
                        | DeclarationKind::ObjectiveRequirement
                )
            }),
        LibrarySpecializationPredicate::IsIndividual
        | LibrarySpecializationPredicate::PortionKindSnapshot
        | LibrarySpecializationPredicate::PortionKindTimeslice
        | LibrarySpecializationPredicate::CompositeOwnedBy
        | LibrarySpecializationPredicate::OwnedEndFeatureCountIsTwo
        | LibrarySpecializationPredicate::ConnectorEndCountIsTwo
        | LibrarySpecializationPredicate::AssociationEndCountIsTwo
        | LibrarySpecializationPredicate::EndFeatureCountIsTwo
        | LibrarySpecializationPredicate::FlowEndCountIsTwo
        | LibrarySpecializationPredicate::OwnedEndFeaturesNotEmpty
        | LibrarySpecializationPredicate::OwnedTypingDataType
        | LibrarySpecializationPredicate::OwnedTypingClass
        | LibrarySpecializationPredicate::OwnedTypingStructure
        | LibrarySpecializationPredicate::EndOwnedByAssociationOrConnector
        | LibrarySpecializationPredicate::ConnectorAssociationStructure
        | LibrarySpecializationPredicate::ConnectorBinaryAssociationStructure
        | LibrarySpecializationPredicate::OwnedBy
        | LibrarySpecializationPredicate::IsSubactionUsage
        | LibrarySpecializationPredicate::IsNotTriggerAction
        | LibrarySpecializationPredicate::IsSubactionUsageAndNotTriggerAction
        | LibrarySpecializationPredicate::IsTriggerAction
        | LibrarySpecializationPredicate::FramedConcernMembership
        | LibrarySpecializationPredicate::StakeholderMembership
        | LibrarySpecializationPredicate::RequirementVerificationMembership => false,
    };
    if predicate_true {
        LibrarySpecializationAnchorBranch::PredicateTrue
    } else {
        LibrarySpecializationAnchorBranch::Default
    }
}

/// The size of `owner`'s owned end collection, read from the canonical
/// [`SemanticModelStorage::owned_end_features`]. The generated rule's metaclass and closed
/// predicate still distinguish `connectorEnd`, `associationEnd`, `endFeature`, and
/// `ownedEndFeature`; each is evaluated on the owned ends, which redefine any inherited ends
/// positionally, so the owned collection is the one this resolution phase can state before the
/// specialization closure it feeds exists.
pub(crate) fn positional_end_count(storage: &SemanticModelStorage, owner: DeclarationId) -> usize {
    storage.owned_end_features(owner).len()
}

/// Applies exact unconditional `redefinesFromLibrary` rules after authored references have
/// settled. An authored redefinition always suppresses the generated edge for that source, so an
/// implied fact never disguises or competes with source intent. Rules whose metaclass has no
/// lowered declaration projection produce no edge; their canonical anchor remains queryable by
/// stable rule ID rather than being guessed from a similarly named declaration.
pub(crate) fn synthesize_generated_library_redefinitions(
    storage: &SemanticModelStorage,
    references: &[AuthoredReference],
    anchor_facts: &LibrarySpecializationAnchorFacts,
) -> Result<Box<[ImpliedRelationship]>, ResolutionError> {
    let authored_sources: std::collections::BTreeSet<_> = references
        .iter()
        .filter(|reference| reference.kind == ReferenceKind::Redefinition)
        .map(|reference| reference.source)
        .collect();
    let mut implied = Vec::new();
    for (index, declaration) in storage.declarations.iter().enumerate() {
        let source = DeclarationId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
        if authored_sources.contains(&source) {
            continue;
        }
        for metaclass in std::iter::once(library_rule_metaclass(declaration.kind)).chain(
            match declaration.kind {
                DeclarationKind::Flow => Some("Flow"),
                DeclarationKind::SuccessionFlow => Some("SuccessionFlow"),
                _ => None,
            },
        ) {
            for rule in library_redefinition_rules(metaclass) {
                let Some(LibrarySpecializationAnchor::Resolved(anchor)) =
                    anchor_facts.generated_outcome(rule.rule_id)
                else {
                    continue;
                };
                if source != *anchor {
                    implied.push(ImpliedRelationship {
                        kind: ReferenceKind::Redefinition,
                        source,
                        target: *anchor,
                    });
                }
            }
        }
    }
    implied.sort_by_key(|relationship| (relationship.source.0, relationship.target.0));
    implied.dedup();
    Ok(implied.into_boxed_slice())
}

/// Materializes KerML's `checkFeatureFeatureMembershipTypeFeaturing` semantic consequence.
///
/// A non-`var` Feature owned through a FeatureMembership is featured by that membership's owning
/// Type. This runs after reference convergence and writes the same canonical relationship store as
/// authored `featured by` clauses. Any authored TypeFeaturing for the source suppresses the
/// boilerplate edge, preserving explicit source intent and avoiding a second competing fact.
///
/// `var` Features have a different normative target (the owning type's `snapshots` feature). That
/// prerequisite is not lowered yet, so this function publishes no guessed edge; the type-featuring
/// query reports the corresponding explicit unsupported outcome.
pub(crate) fn synthesize_feature_membership_type_featurings(
    storage: &SemanticModelStorage,
    references: &[AuthoredReference],
) -> Result<Box<[ImpliedRelationship]>, ResolutionError> {
    let authored_sources = references
        .iter()
        .filter(|reference| reference.kind == ReferenceKind::TypeFeaturing)
        .map(|reference| reference.source)
        .collect::<std::collections::BTreeSet<_>>();
    let mut implied = Vec::new();
    for membership in storage.memberships.iter() {
        if membership.kind != MembershipKind::Feature
            || authored_sources.contains(&membership.member)
        {
            continue;
        }
        let Some(feature) = storage.declaration(membership.member) else {
            return Err(ResolutionError::InvalidStorage);
        };
        if storage
            .declaration_facts(membership.member)
            .is_some_and(|facts| facts.modifiers.var)
        {
            continue;
        }
        let Some(owner) = feature.owner else {
            continue;
        };
        let Some(owner_declaration) = storage.declaration(owner) else {
            return Err(ResolutionError::InvalidStorage);
        };
        if !is_owning_type_kind(owner_declaration.kind) {
            continue;
        }
        implied.push(ImpliedRelationship {
            kind: ReferenceKind::TypeFeaturing,
            source: membership.member,
            target: owner,
        });
    }
    implied.sort_by_key(|relationship| (relationship.source.0, relationship.target.0));
    implied.dedup();
    Ok(implied.into_boxed_slice())
}

/// Whether a declaration of this kind is a Type, and so the `owningType` of the features it owns.
/// Packages and the other non-Type namespace members are not.
pub(crate) fn is_owning_type_kind(kind: DeclarationKind) -> bool {
    !matches!(
        kind,
        DeclarationKind::Namespace
            | DeclarationKind::Package
            | DeclarationKind::LibraryPackage
            | DeclarationKind::Import
            | DeclarationKind::Alias
    )
}

/// Materializes KerML's `checkExpressionTypeFeaturing` semantic consequence (8.3.4.7.3).
///
/// An Expression owned by a FeatureValue has the featuring types of that FeatureValue's
/// `featureWithValue`, as the Pilot's `ExpressionAdapter.addImplicitFeaturingTypesIfNecessary`
/// adds them. The featureWithValue's featuring types are its settled authored TypeFeaturings and
/// the FeatureMembership featurings published by
/// [`synthesize_feature_membership_type_featurings`]; a featureWithValue with neither (for example
/// a `var` Feature, whose `snapshots` featuring is not lowered) implies nothing rather than a
/// guessed featuring type.
/// The settled `featuringType`s of every Feature that has one, from authored `featured by`
/// references and the FeatureMembership featurings, plus the Features that author any
/// `featured by` (whose featuring is then never implied).
struct SettledFeaturings {
    featuring: std::collections::BTreeMap<DeclarationId, Vec<DeclarationId>>,
    authored_sources: std::collections::BTreeSet<DeclarationId>,
}

impl SettledFeaturings {
    fn collect(
        storage: &SemanticModelStorage,
        outcomes: &[ResolutionStatus],
        membership_featurings: &[ImpliedRelationship],
    ) -> Self {
        let mut featuring = std::collections::BTreeMap::<DeclarationId, Vec<DeclarationId>>::new();
        let mut authored_sources = std::collections::BTreeSet::new();
        for (reference, outcome) in storage.references.iter().zip(outcomes.iter()) {
            if reference.kind != ReferenceKind::TypeFeaturing {
                continue;
            }
            authored_sources.insert(reference.source);
            if let ResolutionStatus::Resolved(target) = *outcome {
                featuring.entry(reference.source).or_default().push(target);
            }
        }
        for relationship in membership_featurings {
            featuring
                .entry(relationship.source)
                .or_default()
                .push(relationship.target);
        }
        Self {
            featuring,
            authored_sources,
        }
    }
}

/// `checkMultiplicityTypeFeaturing` (KerML 8.3.3.1.9) and
/// `checkMultiplicityRangeExpressionTypeFeaturing` (8.3.4.11.2): a Multiplicity owned by a
/// Feature, and each `bound` Expression of a MultiplicityRange so owned, is featured by that
/// Feature's `featuringType`s (Pilot `MultiplicityAdapter`, `ExpressionAdapter.
/// addImplicitFeaturingTypesIfNecessary`). A Multiplicity outside a Feature has none.
pub(crate) fn synthesize_multiplicity_type_featurings(
    storage: &SemanticModelStorage,
    outcomes: &[ResolutionStatus],
    membership_featurings: &[ImpliedRelationship],
) -> Result<Box<[ImpliedRelationship]>, ResolutionError> {
    let settled = SettledFeaturings::collect(storage, outcomes, membership_featurings);
    let owning_feature = |multiplicity: DeclarationId| {
        let owner = storage.declaration(multiplicity)?.owner?;
        crate::resolve::is_feature_declaration(storage.declaration(owner)?.kind).then_some(owner)
    };
    let mut implied = Vec::new();
    for (index, declaration) in storage.declarations.iter().enumerate() {
        let source = DeclarationId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
        if settled.authored_sources.contains(&source) {
            continue;
        }
        let multiplicity = match declaration.kind {
            DeclarationKind::KermlMultiplicity | DeclarationKind::KermlMultiplicityRange => source,
            kind if element_kind::element_kind(kind)
                .conforms_to(sysml_contract::ElementKind::Expression) =>
            {
                match declaration.owner {
                    Some(range)
                        if storage.declaration(range).is_some_and(|range| {
                            range.kind == DeclarationKind::KermlMultiplicityRange
                        }) =>
                    {
                        range
                    }
                    _ => continue,
                }
            }
            _ => continue,
        };
        let Some(types) =
            owning_feature(multiplicity).and_then(|feature| settled.featuring.get(&feature))
        else {
            continue;
        };
        implied.extend(types.iter().map(|target| ImpliedRelationship {
            kind: ReferenceKind::TypeFeaturing,
            source,
            target: *target,
        }));
    }
    implied.sort_by_key(|relationship| (relationship.source.0, relationship.target.0));
    implied.dedup();
    Ok(implied.into_boxed_slice())
}

pub(crate) fn synthesize_feature_value_expression_type_featurings(
    storage: &SemanticModelStorage,
    outcomes: &[ResolutionStatus],
    membership_featurings: &[ImpliedRelationship],
) -> Result<Box<[ImpliedRelationship]>, ResolutionError> {
    let SettledFeaturings {
        featuring,
        authored_sources,
    } = SettledFeaturings::collect(storage, outcomes, membership_featurings);
    let mut implied = Vec::new();
    for value in storage.feature_values.iter() {
        if authored_sources.contains(&value.value) {
            continue;
        }
        let Some(types) = featuring.get(&value.declaration) else {
            continue;
        };
        implied.extend(types.iter().map(|target| ImpliedRelationship {
            kind: ReferenceKind::TypeFeaturing,
            source: value.value,
            target: *target,
        }));
    }
    implied.sort_by_key(|relationship| (relationship.source.0, relationship.target.0));
    implied.dedup();
    Ok(implied.into_boxed_slice())
}

/// The generated schema-v3 metaclass spelling for a lowered declaration.
///
/// The public kind is the canonical projection for ordinary declarations. Two source forms retain
/// a more descriptive public spelling (`FlowConnection*` and `Calculation*`) while the XMI uses
/// the shorter abstract-syntax names; normalize those at this semantic boundary once rather than
/// letting generated-rule consumers maintain aliases.
pub(crate) fn library_rule_metaclass(kind: DeclarationKind) -> &'static str {
    match kind {
        DeclarationKind::FlowDefinition => "FlowDefinition",
        DeclarationKind::Flow => "FlowUsage",
        DeclarationKind::SuccessionFlow => "SuccessionFlowUsage",
        DeclarationKind::CalcDefinition => "CalculationDefinition",
        DeclarationKind::CalcUsage => "CalculationUsage",
        _ => element_kind::element_kind(kind).as_str(),
    }
}

/// Feed the canonical expression-result derivations into name resolution when a member
/// lookup starts from an owned expression result. These are the same derivation owners
/// used at final settlement; iteration changes prerequisites, never their meaning.
pub(crate) fn synthesize_access_expression_result_relationships(
    storage: &SemanticModelStorage,
    resolution: &ResolutionResults,
) -> Result<Vec<ImpliedRelationship>, ResolutionError> {
    let mut relationships =
        synthesize_feature_reference_expression_result_specializations(storage, resolution)?
            .implied_relationships
            .into_vec();
    relationships.extend(
        synthesize_feature_chain_expression_result_specializations(storage, resolution)?
            .implied_relationships,
    );
    relationships.extend(
        synthesize_operator_expression_result_specializations(storage, resolution)?
            .implied_relationships,
    );
    relationships.sort_by_key(|relationship| {
        (
            relationship.kind,
            relationship.source.0,
            relationship.target.0,
        )
    });
    relationships.dedup();
    Ok(relationships)
}
