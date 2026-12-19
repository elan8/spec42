//! Phase 7: conformance rules, evaluated over the assembled model.

pub(crate) mod conformance;
pub(crate) mod control_nodes;
pub(crate) mod ends;
pub(crate) mod expression;
pub(crate) mod features;
pub(crate) mod host;
pub(crate) mod owners;
pub(crate) mod structural;

/// Pre-bucketed per-document slices and corpus-wide lookup tables built once at the
/// diagnostic barrier so individual conformance rules never re-scan whole storage collections
/// once per reported document.
pub(crate) struct DocumentCheckBuckets<'a> {
    pub(crate) references: &'a [(
        crate::model::AuthoredReferenceId,
        &'a crate::lower::facts::AuthoredReference,
    )],
    pub(crate) feature_ref_operands: &'a [(
        crate::model::AuthoredReferenceId,
        &'a crate::lower::facts::AuthoredReference,
    )],
    pub(crate) feature_values: &'a [&'a crate::lower::facts::FeatureValueRecord],
    pub(crate) implied_relationships: &'a [&'a crate::resolve::results::ImpliedRelationship],
    pub(crate) documentation: &'a [&'a crate::lower::facts::DocumentationRecord],
    pub(crate) variant_members: &'a [bool],
    pub(crate) conjugated_declarations: &'a std::collections::BTreeSet<crate::model::DeclarationId>,
    pub(crate) valuations_by_declaration: &'a std::collections::BTreeMap<
        crate::model::DeclarationId,
        &'a crate::lower::facts::FeatureValueRecord,
    >,
    pub(crate) named_arg_parameters: &'a std::collections::BTreeMap<
        crate::model::DeclarationId,
        crate::model::AuthoredReferenceId,
    >,
}
