//! Relationship edge kinds the renderer draws with a notation of their own. The diagram product
//! carries an edge's kind as text; these are the values the semantic vocabulary publishes for the
//! SysML use-case shorthand edges (Table 23). The renderer reads the product, not the vocabulary
//! crate, so it names them here, as it names `"satisfy"` or `"dependency"`.

/// A use case's actor parameter.
pub const CASE_ACTOR: &str = "case-actor";
/// A use case's subject parameter.
pub const CASE_SUBJECT: &str = "case-subject";
/// An `include use case`.
pub const INCLUDE_USE_CASE: &str = "include-use-case";
