//! Runtime-neutral contracts used by generator runtimes and other read-only consumers.

mod artifacts;
mod diagnostics;
mod model;
mod path;

pub use artifacts::{Artifact, ArtifactError, ArtifactLimits, ArtifactSet};
pub use diagnostics::{GeneratorDiagnostic, GeneratorDiagnosticLevel};
pub use model::{
    DerivationEndpointSummary, DerivationRelationshipSummary, DiagramMatrix,
    DiagramMatrixCellRelationship, DiagramNodeAddress, ElementDetail, ElementSummary,
    GeneratorModelView, ModelQueryError, MultiplicitySummary, NonstandardViewSummary, QueryLimits,
    RelationshipSummary, RelationshipTargetSummary, RequirementUsageTypingSummary,
    RequirementVerificationSummary, SatisfyEndpointSummary, SatisfyPolaritySummary,
    SatisfyRelationshipSummary, SourceRange, TypingProvenanceSummary, VerificationOutcomeSummary,
    VerificationRequirementSummary, GENERATOR_SEMANTIC_API_VERSION,
};
pub type GeneratorPublicationCompleteness = sysml_query::resolved_slice::PublicationCompleteness;
pub use path::{
    ArtifactPath, ArtifactPathError, MAX_ARTIFACT_PATH_BYTES, MAX_ARTIFACT_SEGMENT_BYTES,
    RESERVED_MANIFEST_NAME,
};
pub use spec42_generator_protocol::{
    DiagramBrowserMembers, DiagramBrowserRow, DiagramEdge, DiagramEdgeKind, DiagramElement,
    DiagramElementTable, DiagramIncompleteReason, DiagramMembership, DiagramRelationship,
    DiagramRelationshipTarget, DiagramRendering, DiagramRenderingKind, DiagramSemanticReference,
    DiagramSourceDomain, DiagramTableColumn, DiagramTableRow, DiagramViewKind, DiagramViewMetadata,
    DiagramViewProjection, DiagramViewSummary,
};
