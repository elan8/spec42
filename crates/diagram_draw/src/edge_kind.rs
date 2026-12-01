//! Relationship edge kinds the renderer draws with a notation of their own. The diagram product
//! carries an edge's kind as text; these are the values the semantic vocabulary publishes for the
//! SysML use-case shorthand edges (Table 23). The renderer reads the product, not the vocabulary
//! crate, so it names them here, as it names `"satisfy"` or `"dependency"`.
//!
//! `general_use_case_view_only_draws_projected_parameters_and_include_ends` in the view goldens
//! counts each of these in products the semantic layer generated, so a renamed kind fails it.

/// A use case's actor parameter.
pub const CASE_ACTOR: &str = "case-actor";
/// A use case's subject parameter.
pub const CASE_SUBJECT: &str = "case-subject";
/// An `include use case`.
pub const INCLUDE_USE_CASE: &str = "include-use-case";
