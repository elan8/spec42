//! Shared data types for Spec42's core WebAssembly generator ABI.
//!
//! The executable ABI is intentionally small: one Postcard query import plus
//! a diagnostic import. Generated artifacts are returned from the guest entrypoint.

use postcard_schema::Schema;
use serde::{Deserialize, Serialize};

mod contract;

pub use contract::{
    contract_manifest, query, Level, Operation, OperationSpec, Query, UnknownCode, ABI_VERSION,
    COMPATIBILITY_TOKEN, IMPORT_MODULE, SCHEMA_PATH, SEMANTIC_API_VERSION,
};

/// Structural fingerprint of the wire *types*.
///
/// Covers field order, names and shapes. It does not cover anything defined outside the type
/// definitions -- operation codes, level codes, semantics -- which is why it is an input to
/// [`COMPATIBILITY_TOKEN`] rather than the value guests report.
pub const SCHEMA_FINGERPRINT: u64 =
    u64::from_le_bytes(postcard_schema::key::hash::fnv1a64::hash_ty_path::<
        WireSchema,
    >(SCHEMA_PATH));

#[derive(Schema)]
#[allow(dead_code)]
struct WireSchema {
    artifact: Artifact,
    model_info: ModelInfo,
    element_summary: ElementSummary,
    metaclass: Metaclass,
    relationship_kind: RelationshipKind,
    element_detail: ElementDetail,
    source_range: SourceRange,
    multiplicity: Multiplicity,
    relationship: Relationship,
    expression_tree: ExpressionTree,
    connector_end: ConnectorEnd,
    relationship_target: RelationshipTarget,
    requirement_usage_typing: RequirementUsageTyping,
    satisfy_relationship: SatisfyRelationship,
    satisfy_endpoint: SatisfyEndpoint,
    requirement_verification: RequirementVerification,
    diagram_view_summary: DiagramViewSummary,
    diagram_view_projection: DiagramViewProjection,
    verification_requirement: VerificationRequirement,
    verification_outcome: VerificationOutcome,
    level: Level,
    /// Request payloads, which are part of the contract just as much as the responses.
    metaclass_filter: Option<String>,
    handle: String,
    /// The entrypoint's argument and result shapes.
    generator_args: Vec<String>,
    generator_result: Result<Vec<Artifact>, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct Artifact {
    pub file_path: String,
    pub contents: Vec<u8>,
}

/// SysML v2 metaclass of an element.
///
/// A closed enumeration rather than a string. The host already knows the full set -- it maps
/// every parser element kind onto one of these -- so publishing it as text discarded type
/// information that existed upstream and left guests unable to match exhaustively. Adding a
/// variant changes the wire schema fingerprint, so existing guests are refused at load with a
/// clear message instead of silently mishandling a value they cannot recognise.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Schema)]
pub enum Metaclass {
    ActionDefinition,
    ActionUsage,
    AllocationDefinition,
    AllocationUsage,
    AnalysisCaseDefinition,
    AnalysisCaseUsage,
    AttributeDefinition,
    AttributeUsage,
    CalculationDefinition,
    CalculationUsage,
    CaseDefinition,
    CaseUsage,
    Comment,
    ConcernDefinition,
    ConcernUsage,
    ConnectionDefinition,
    ConnectionUsage,
    ConstraintDefinition,
    ConstraintUsage,
    Documentation,
    EnumerationDefinition,
    EnumerationUsage,
    FlowDefinition,
    FlowUsage,
    IndividualDefinition,
    IndividualUsage,
    InterfaceDefinition,
    InterfaceUsage,
    ItemDefinition,
    ItemUsage,
    MetadataDefinition,
    MetadataUsage,
    OccurrenceDefinition,
    OccurrenceUsage,
    Package,
    PartDefinition,
    PartUsage,
    PortDefinition,
    PortUsage,
    ReferenceUsage,
    RenderingDefinition,
    RenderingUsage,
    RequirementDefinition,
    RequirementUsage,
    StateDefinition,
    StateUsage,
    UseCaseDefinition,
    UseCaseUsage,
    VerificationCaseDefinition,
    VerificationCaseUsage,
    ViewDefinition,
    ViewUsage,
    ViewpointDefinition,
    ViewpointUsage,
    TransitionUsage,
    TransitionTrigger,
    TransitionGuard,
    TransitionEffect,
    FinalState,
    ActorUsage,
    StakeholderUsage,
    SubjectUsage,
    PerformUsage,
    IncludeUseCaseUsage,
    ViewRendering,
    ViewColumn,
    Alias,
    KermlDeclaration,
    AnalysisResultUsage,
    AssertConstraintUsage,
    AssertUsage,
    AssignmentActionUsage,
    BindingConnectorUsage,
    ConjugatedPortDefinition,
    DecisionNode,
    Dependency,
    DerivationConnectorUsage,
    Diagnostic,
    ElseActionUsage,
    Expression,
    Feature,
    FilterUsage,
    FlowEnd,
    FlowPayload,
    ForLoopActionUsage,
    ForkNode,
    IfActionUsage,
    Import,
    InterfaceEndUsage,
    JoinNode,
    LiteralBoolean,
    LiteralInteger,
    LiteralRational,
    LiteralString,
    LiteralInfinity,
    MergeNode,
    MetadataAccessExpression,
    MultiplicityRange,
    NeedUsage,
    NullExpression,
    ObjectiveUsage,
    ParameterUsage,
    PurposeUsage,
    RequireConstraintUsage,
    SuccessionFlowUsage,
    TerminateActionUsage,
    TextualRepresentation,
    VerdictUsage,
    VerifyUsage,
    WhileLoopActionUsage,
    Namespace,
    LibraryPackage,
    AcceptActionUsage,
    SendActionUsage,
    ExhibitStateUsage,
    Definition,
    Usage,
    PerformActionUsage,
    ForLoopVariable,
    ControlNode,
    SuccessionAsUsage,
    SatisfyRequirementUsage,
    BindingConnectorAsUsage,
    Expose,
    AnnotatingElement,
    Type,
    Classifier,
    Class,
    Structure,
    Association,
    AssociationStructure,
    DataType,
    Metaclass,
    Behavior,
    Function,
    Predicate,
    Interaction,
    Multiplicity,
    Step,
    BooleanExpression,
    LiteralExpression,
    Connector,
    BindingConnector,
    Succession,
    Invariant,
    MetadataFeature,
    /// A value this Spec42 produced that the enumeration above does not name.
    ///
    /// Carrying it explicitly means a guest can tell "I have never heard of this"
    /// apart from "I forgot to handle this", which a bare string cannot express.
    /// `generator_api`'s tests assert every element kind the host publishes maps to a named
    /// variant, so seeing one means the guest is older than the host.
    Unrecognized(String),
}

impl Metaclass {
    pub fn as_str(&self) -> &str {
        match self {
            Self::ActionDefinition => "ActionDefinition",
            Self::ActionUsage => "ActionUsage",
            Self::AllocationDefinition => "AllocationDefinition",
            Self::AllocationUsage => "AllocationUsage",
            Self::AnalysisCaseDefinition => "AnalysisCaseDefinition",
            Self::AnalysisCaseUsage => "AnalysisCaseUsage",
            Self::AttributeDefinition => "AttributeDefinition",
            Self::AttributeUsage => "AttributeUsage",
            Self::CalculationDefinition => "CalculationDefinition",
            Self::CalculationUsage => "CalculationUsage",
            Self::CaseDefinition => "CaseDefinition",
            Self::CaseUsage => "CaseUsage",
            Self::ConcernDefinition => "ConcernDefinition",
            Self::ConcernUsage => "ConcernUsage",
            Self::ConnectionDefinition => "ConnectionDefinition",
            Self::ConnectionUsage => "ConnectionUsage",
            Self::ConstraintDefinition => "ConstraintDefinition",
            Self::ConstraintUsage => "ConstraintUsage",
            Self::Comment => "Comment",
            Self::Documentation => "Documentation",
            Self::EnumerationDefinition => "EnumerationDefinition",
            Self::EnumerationUsage => "EnumerationUsage",
            Self::FlowDefinition => "FlowDefinition",
            Self::FlowUsage => "FlowUsage",
            Self::IndividualDefinition => "IndividualDefinition",
            Self::IndividualUsage => "IndividualUsage",
            Self::InterfaceDefinition => "InterfaceDefinition",
            Self::InterfaceUsage => "InterfaceUsage",
            Self::ItemDefinition => "ItemDefinition",
            Self::ItemUsage => "ItemUsage",
            Self::MetadataDefinition => "MetadataDefinition",
            Self::MetadataUsage => "MetadataUsage",
            Self::OccurrenceDefinition => "OccurrenceDefinition",
            Self::OccurrenceUsage => "OccurrenceUsage",
            Self::Package => "Package",
            Self::PartDefinition => "PartDefinition",
            Self::PartUsage => "PartUsage",
            Self::PortDefinition => "PortDefinition",
            Self::PortUsage => "PortUsage",
            Self::ReferenceUsage => "ReferenceUsage",
            Self::RenderingDefinition => "RenderingDefinition",
            Self::RenderingUsage => "RenderingUsage",
            Self::RequirementDefinition => "RequirementDefinition",
            Self::RequirementUsage => "RequirementUsage",
            Self::StateDefinition => "StateDefinition",
            Self::StateUsage => "StateUsage",
            Self::UseCaseDefinition => "UseCaseDefinition",
            Self::UseCaseUsage => "UseCaseUsage",
            Self::VerificationCaseDefinition => "VerificationCaseDefinition",
            Self::VerificationCaseUsage => "VerificationCaseUsage",
            Self::ViewDefinition => "ViewDefinition",
            Self::ViewUsage => "ViewUsage",
            Self::ViewpointDefinition => "ViewpointDefinition",
            Self::ViewpointUsage => "ViewpointUsage",
            Self::TransitionUsage => "TransitionUsage",
            Self::TransitionTrigger => "TransitionTrigger",
            Self::TransitionGuard => "TransitionGuard",
            Self::TransitionEffect => "TransitionEffect",
            Self::FinalState => "FinalState",
            Self::ActorUsage => "ActorUsage",
            Self::StakeholderUsage => "StakeholderUsage",
            Self::SubjectUsage => "SubjectUsage",
            Self::PerformUsage => "PerformUsage",
            Self::IncludeUseCaseUsage => "IncludeUseCaseUsage",
            Self::ViewRendering => "ViewRendering",
            Self::ViewColumn => "ViewColumn",
            Self::Alias => "Alias",
            Self::KermlDeclaration => "KermlDeclaration",
            Self::AnalysisResultUsage => "AnalysisResultUsage",
            Self::AssertConstraintUsage => "AssertConstraintUsage",
            Self::AssertUsage => "AssertUsage",
            Self::AssignmentActionUsage => "AssignmentActionUsage",
            Self::BindingConnectorUsage => "BindingConnectorUsage",
            Self::ConjugatedPortDefinition => "ConjugatedPortDefinition",
            Self::DecisionNode => "DecisionNode",
            Self::Dependency => "Dependency",
            Self::DerivationConnectorUsage => "DerivationConnectorUsage",
            Self::Diagnostic => "Diagnostic",
            Self::ElseActionUsage => "ElseActionUsage",
            Self::Expression => "Expression",
            Self::Feature => "Feature",
            Self::FilterUsage => "FilterUsage",
            Self::FlowEnd => "FlowEnd",
            Self::FlowPayload => "FlowPayload",
            Self::ForLoopActionUsage => "ForLoopActionUsage",
            Self::ForkNode => "ForkNode",
            Self::IfActionUsage => "IfActionUsage",
            Self::Import => "Import",
            Self::InterfaceEndUsage => "InterfaceEndUsage",
            Self::JoinNode => "JoinNode",
            Self::LiteralBoolean => "LiteralBoolean",
            Self::LiteralInteger => "LiteralInteger",
            Self::LiteralRational => "LiteralRational",
            Self::LiteralString => "LiteralString",
            Self::LiteralInfinity => "LiteralInfinity",
            Self::MetadataAccessExpression => "MetadataAccessExpression",
            Self::NullExpression => "NullExpression",
            Self::MergeNode => "MergeNode",
            Self::MultiplicityRange => "MultiplicityRange",
            Self::NeedUsage => "NeedUsage",
            Self::ObjectiveUsage => "ObjectiveUsage",
            Self::ParameterUsage => "ParameterUsage",
            Self::PurposeUsage => "PurposeUsage",
            Self::RequireConstraintUsage => "RequireConstraintUsage",
            Self::SuccessionFlowUsage => "SuccessionFlowUsage",
            Self::TerminateActionUsage => "TerminateActionUsage",
            Self::TextualRepresentation => "TextualRepresentation",
            Self::VerdictUsage => "VerdictUsage",
            Self::VerifyUsage => "VerifyUsage",
            Self::WhileLoopActionUsage => "WhileLoopActionUsage",
            Self::Namespace => "Namespace",
            Self::LibraryPackage => "LibraryPackage",
            Self::AcceptActionUsage => "AcceptActionUsage",
            Self::SendActionUsage => "SendActionUsage",
            Self::ExhibitStateUsage => "ExhibitStateUsage",
            Self::Definition => "Definition",
            Self::Usage => "Usage",
            Self::PerformActionUsage => "PerformActionUsage",
            Self::ForLoopVariable => "ForLoopVariable",
            Self::ControlNode => "ControlNode",
            Self::SuccessionAsUsage => "SuccessionAsUsage",
            Self::SatisfyRequirementUsage => "SatisfyRequirementUsage",
            Self::BindingConnectorAsUsage => "BindingConnectorAsUsage",
            Self::Expose => "Expose",
            Self::AnnotatingElement => "AnnotatingElement",
            Self::Type => "Type",
            Self::Classifier => "Classifier",
            Self::Class => "Class",
            Self::Structure => "Structure",
            Self::Association => "Association",
            Self::AssociationStructure => "AssociationStructure",
            Self::DataType => "DataType",
            Self::Metaclass => "Metaclass",
            Self::Behavior => "Behavior",
            Self::Function => "Function",
            Self::Predicate => "Predicate",
            Self::Interaction => "Interaction",
            Self::Multiplicity => "Multiplicity",
            Self::Step => "Step",
            Self::BooleanExpression => "BooleanExpression",
            Self::LiteralExpression => "LiteralExpression",
            Self::Connector => "Connector",
            Self::BindingConnector => "BindingConnector",
            Self::Succession => "Succession",
            Self::Invariant => "Invariant",
            Self::MetadataFeature => "MetadataFeature",
            Self::Unrecognized(value) => value,
        }
    }

    /// Maps a Spec42-internal spelling onto this enumeration.
    pub fn parse(value: &str) -> Self {
        match value {
            "ActionDefinition" => Self::ActionDefinition,
            "ActionUsage" => Self::ActionUsage,
            "AllocationDefinition" => Self::AllocationDefinition,
            "AllocationUsage" => Self::AllocationUsage,
            "AnalysisCaseDefinition" => Self::AnalysisCaseDefinition,
            "AnalysisCaseUsage" => Self::AnalysisCaseUsage,
            "AttributeDefinition" => Self::AttributeDefinition,
            "AttributeUsage" => Self::AttributeUsage,
            "CalculationDefinition" => Self::CalculationDefinition,
            "CalculationUsage" => Self::CalculationUsage,
            "CaseDefinition" => Self::CaseDefinition,
            "CaseUsage" => Self::CaseUsage,
            "ConcernDefinition" => Self::ConcernDefinition,
            "ConcernUsage" => Self::ConcernUsage,
            "ConnectionDefinition" => Self::ConnectionDefinition,
            "ConnectionUsage" => Self::ConnectionUsage,
            "ConstraintDefinition" => Self::ConstraintDefinition,
            "ConstraintUsage" => Self::ConstraintUsage,
            "Comment" => Self::Comment,
            "Documentation" => Self::Documentation,
            "EnumerationDefinition" => Self::EnumerationDefinition,
            "EnumerationUsage" => Self::EnumerationUsage,
            "FlowDefinition" => Self::FlowDefinition,
            "FlowUsage" => Self::FlowUsage,
            "IndividualDefinition" => Self::IndividualDefinition,
            "IndividualUsage" => Self::IndividualUsage,
            "InterfaceDefinition" => Self::InterfaceDefinition,
            "InterfaceUsage" => Self::InterfaceUsage,
            "ItemDefinition" => Self::ItemDefinition,
            "ItemUsage" => Self::ItemUsage,
            "MetadataDefinition" => Self::MetadataDefinition,
            "MetadataUsage" => Self::MetadataUsage,
            "OccurrenceDefinition" => Self::OccurrenceDefinition,
            "OccurrenceUsage" => Self::OccurrenceUsage,
            "Package" => Self::Package,
            "PartDefinition" => Self::PartDefinition,
            "PartUsage" => Self::PartUsage,
            "PortDefinition" => Self::PortDefinition,
            "PortUsage" => Self::PortUsage,
            "ReferenceUsage" => Self::ReferenceUsage,
            "RenderingDefinition" => Self::RenderingDefinition,
            "RenderingUsage" => Self::RenderingUsage,
            "RequirementDefinition" => Self::RequirementDefinition,
            "RequirementUsage" => Self::RequirementUsage,
            "StateDefinition" => Self::StateDefinition,
            "StateUsage" => Self::StateUsage,
            "UseCaseDefinition" => Self::UseCaseDefinition,
            "UseCaseUsage" => Self::UseCaseUsage,
            "VerificationCaseDefinition" => Self::VerificationCaseDefinition,
            "VerificationCaseUsage" => Self::VerificationCaseUsage,
            "ViewDefinition" => Self::ViewDefinition,
            "ViewUsage" => Self::ViewUsage,
            "ViewpointDefinition" => Self::ViewpointDefinition,
            "ViewpointUsage" => Self::ViewpointUsage,
            "TransitionUsage" => Self::TransitionUsage,
            "TransitionTrigger" => Self::TransitionTrigger,
            "TransitionGuard" => Self::TransitionGuard,
            "TransitionEffect" => Self::TransitionEffect,
            "FinalState" => Self::FinalState,
            "ActorUsage" => Self::ActorUsage,
            "StakeholderUsage" => Self::StakeholderUsage,
            "SubjectUsage" => Self::SubjectUsage,
            "PerformUsage" => Self::PerformUsage,
            "IncludeUseCaseUsage" => Self::IncludeUseCaseUsage,
            "ViewRendering" => Self::ViewRendering,
            "ViewColumn" => Self::ViewColumn,
            "Alias" => Self::Alias,
            "KermlDeclaration" => Self::KermlDeclaration,
            "AnalysisResultUsage" => Self::AnalysisResultUsage,
            "AssertConstraintUsage" => Self::AssertConstraintUsage,
            "AssertUsage" => Self::AssertUsage,
            "AssignmentActionUsage" => Self::AssignmentActionUsage,
            "BindingConnectorUsage" => Self::BindingConnectorUsage,
            "ConjugatedPortDefinition" => Self::ConjugatedPortDefinition,
            "DecisionNode" => Self::DecisionNode,
            "Dependency" => Self::Dependency,
            "DerivationConnectorUsage" => Self::DerivationConnectorUsage,
            "Diagnostic" => Self::Diagnostic,
            "ElseActionUsage" => Self::ElseActionUsage,
            "Expression" => Self::Expression,
            "Feature" => Self::Feature,
            "FilterUsage" => Self::FilterUsage,
            "FlowEnd" => Self::FlowEnd,
            "FlowPayload" => Self::FlowPayload,
            "ForLoopActionUsage" => Self::ForLoopActionUsage,
            "ForkNode" => Self::ForkNode,
            "IfActionUsage" => Self::IfActionUsage,
            "Import" => Self::Import,
            "InterfaceEndUsage" => Self::InterfaceEndUsage,
            "JoinNode" => Self::JoinNode,
            "LiteralBoolean" => Self::LiteralBoolean,
            "LiteralInteger" => Self::LiteralInteger,
            "LiteralRational" => Self::LiteralRational,
            "LiteralString" => Self::LiteralString,
            "LiteralInfinity" => Self::LiteralInfinity,
            "MetadataAccessExpression" => Self::MetadataAccessExpression,
            "NullExpression" => Self::NullExpression,
            "MergeNode" => Self::MergeNode,
            "MultiplicityRange" => Self::MultiplicityRange,
            "NeedUsage" => Self::NeedUsage,
            "ObjectiveUsage" => Self::ObjectiveUsage,
            "ParameterUsage" => Self::ParameterUsage,
            "PurposeUsage" => Self::PurposeUsage,
            "RequireConstraintUsage" => Self::RequireConstraintUsage,
            "SuccessionFlowUsage" => Self::SuccessionFlowUsage,
            "TerminateActionUsage" => Self::TerminateActionUsage,
            "TextualRepresentation" => Self::TextualRepresentation,
            "VerdictUsage" => Self::VerdictUsage,
            "VerifyUsage" => Self::VerifyUsage,
            "WhileLoopActionUsage" => Self::WhileLoopActionUsage,
            "Namespace" => Self::Namespace,
            "LibraryPackage" => Self::LibraryPackage,
            "AcceptActionUsage" => Self::AcceptActionUsage,
            "SendActionUsage" => Self::SendActionUsage,
            "ExhibitStateUsage" => Self::ExhibitStateUsage,
            "Definition" => Self::Definition,
            "Usage" => Self::Usage,
            "PerformActionUsage" => Self::PerformActionUsage,
            "ForLoopVariable" => Self::ForLoopVariable,
            "ControlNode" => Self::ControlNode,
            "SuccessionAsUsage" => Self::SuccessionAsUsage,
            "SatisfyRequirementUsage" => Self::SatisfyRequirementUsage,
            "BindingConnectorAsUsage" => Self::BindingConnectorAsUsage,
            "Expose" => Self::Expose,
            "AnnotatingElement" => Self::AnnotatingElement,
            "Type" => Self::Type,
            "Classifier" => Self::Classifier,
            "Class" => Self::Class,
            "Structure" => Self::Structure,
            "Association" => Self::Association,
            "AssociationStructure" => Self::AssociationStructure,
            "DataType" => Self::DataType,
            "Metaclass" => Self::Metaclass,
            "Behavior" => Self::Behavior,
            "Function" => Self::Function,
            "Predicate" => Self::Predicate,
            "Interaction" => Self::Interaction,
            "Multiplicity" => Self::Multiplicity,
            "Step" => Self::Step,
            "BooleanExpression" => Self::BooleanExpression,
            "LiteralExpression" => Self::LiteralExpression,
            "Connector" => Self::Connector,
            "BindingConnector" => Self::BindingConnector,
            "Succession" => Self::Succession,
            "Invariant" => Self::Invariant,
            "MetadataFeature" => Self::MetadataFeature,
            other => Self::Unrecognized(other.to_owned()),
        }
    }

    /// Whether this value came through unmapped.
    pub fn is_unrecognized(&self) -> bool {
        matches!(self, Self::Unrecognized(_))
    }
}

impl std::fmt::Display for Metaclass {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Kind of a semantic relationship between two elements.
///
/// Mirrors the closed enumeration Spec42 uses internally, which was previously flattened to a
/// string purely to cross the ABI boundary.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Schema)]
pub enum RelationshipKind {
    Containment,
    Typing,
    Specializes,
    Subsetting,
    Redefinition,
    ReferenceSubsetting,
    CrossSubsetting,
    Connection,
    Bind,
    Flow,
    SuccessionFlow,
    Perform,
    Allocate,
    Dependency,
    Satisfy,
    Subject,
    Reference,
    Derivation,
    Transition,
    InitialState,
    ViewExposure,
    ConnectorEnd,
    FlowSource,
    FlowTarget,
    FlowPayloadType,
    Succession,
    TransitionSource,
    TransitionTarget,
    TransitionTrigger,
    TransitionGuard,
    TransitionEffect,
    Annotation,
    PortConjugation,
    AcceptPayloadType,
    AcceptVia,
    AliasBinding,
    AllocateSource,
    AllocateTarget,
    AssignTarget,
    BindSource,
    BindTarget,
    Conjugation,
    DependencyClient,
    DependencySupplier,
    Differencing,
    Disjoining,
    DoActionBinding,
    EntryActionBinding,
    ExitActionBinding,
    ExpressionOperand,
    FeatureChaining,
    FeatureInverting,
    FilterMetadataTest,
    IncludeUseCase,
    Intersecting,
    Intersects,
    InvocationCallee,
    MemberAccessOperand,
    MetaCastTarget,
    MetadataAccessTarget,
    MetadataAnnotation,
    MetadataAnnotationAbout,
    PerformParameterTarget,
    PurposeTarget,
    SatisfySource,
    SatisfyTarget,
    SendTarget,
    StakeholderTarget,
    TerminateTarget,
    ThenTarget,
    TypeCheckTarget,
    TypeFeaturing,
    Unioning,
    VerifyRequirementTarget,
    Verify,
    NotSatisfy,
    /// A value this Spec42 produced that the enumeration above does not name.
    ///
    /// Carrying it explicitly means a guest can tell "I have never heard of this"
    /// apart from "I forgot to handle this", which a bare string cannot express.
    /// `generator_api`'s tests assert every relationship kind the host publishes maps to a
    /// named variant, so seeing one means the guest is older than the host.
    Unrecognized(String),
}

impl RelationshipKind {
    pub fn as_str(&self) -> &str {
        match self {
            Self::Containment => "containment",
            Self::Typing => "typing",
            Self::Specializes => "specializes",
            Self::Subsetting => "subsetting",
            Self::Redefinition => "redefinition",
            Self::ReferenceSubsetting => "referenceSubsetting",
            Self::CrossSubsetting => "crossSubsetting",
            Self::Connection => "connection",
            Self::Bind => "bind",
            Self::Flow => "flow",
            Self::SuccessionFlow => "successionFlow",
            Self::Perform => "perform",
            Self::Allocate => "allocate",
            Self::Dependency => "dependency",
            Self::Satisfy => "satisfy",
            Self::Subject => "subject",
            Self::Reference => "reference",
            Self::Derivation => "derivation",
            Self::Transition => "transition",
            Self::InitialState => "initialState",
            Self::ViewExposure => "viewExpose",
            Self::ConnectorEnd => "connectorEnd",
            Self::FlowSource => "flowSource",
            Self::FlowTarget => "flowTarget",
            Self::FlowPayloadType => "flowPayloadType",
            Self::Succession => "succession",
            Self::TransitionSource => "transitionSource",
            Self::TransitionTarget => "transitionTarget",
            Self::TransitionTrigger => "transitionTrigger",
            Self::TransitionGuard => "transitionGuard",
            Self::TransitionEffect => "transitionEffect",
            Self::Annotation => "annotation",
            Self::PortConjugation => "portConjugation",
            Self::AcceptPayloadType => "acceptPayloadType",
            Self::AcceptVia => "acceptVia",
            Self::AliasBinding => "aliasBinding",
            Self::AllocateSource => "allocateSource",
            Self::AllocateTarget => "allocateTarget",
            Self::AssignTarget => "assignTarget",
            Self::BindSource => "bindSource",
            Self::BindTarget => "bindTarget",
            Self::Conjugation => "conjugation",
            Self::DependencyClient => "dependencyClient",
            Self::DependencySupplier => "dependencySupplier",
            Self::Differencing => "differencing",
            Self::Disjoining => "disjoining",
            Self::DoActionBinding => "doActionBinding",
            Self::EntryActionBinding => "entryActionBinding",
            Self::ExitActionBinding => "exitActionBinding",
            Self::ExpressionOperand => "expressionOperand",
            Self::FeatureChaining => "featureChaining",
            Self::FeatureInverting => "featureInverting",
            Self::FilterMetadataTest => "filterMetadataTest",
            Self::IncludeUseCase => "includeUseCase",
            Self::Intersecting => "intersecting",
            Self::Intersects => "intersects",
            Self::InvocationCallee => "invocationCallee",
            Self::MemberAccessOperand => "memberAccessOperand",
            Self::MetaCastTarget => "metaCastTarget",
            Self::MetadataAccessTarget => "metadataAccessTarget",
            Self::MetadataAnnotation => "metadataAnnotation",
            Self::MetadataAnnotationAbout => "metadataAnnotationAbout",
            Self::PerformParameterTarget => "performParameterTarget",
            Self::PurposeTarget => "purposeTarget",
            Self::SatisfySource => "satisfySource",
            Self::SatisfyTarget => "satisfyTarget",
            Self::SendTarget => "sendTarget",
            Self::StakeholderTarget => "stakeholderTarget",
            Self::TerminateTarget => "terminateTarget",
            Self::ThenTarget => "thenTarget",
            Self::TypeCheckTarget => "typeCheckTarget",
            Self::TypeFeaturing => "typeFeaturing",
            Self::Unioning => "unioning",
            Self::VerifyRequirementTarget => "verifyRequirementTarget",
            Self::Verify => "verify",
            Self::NotSatisfy => "not-satisfy",
            Self::Unrecognized(value) => value,
        }
    }

    /// Maps a Spec42-internal spelling onto this enumeration.
    pub fn parse(value: &str) -> Self {
        match value {
            "containment" => Self::Containment,
            "typing" => Self::Typing,
            "specializes" => Self::Specializes,
            "subsetting" => Self::Subsetting,
            "redefinition" => Self::Redefinition,
            "referenceSubsetting" => Self::ReferenceSubsetting,
            "crossSubsetting" => Self::CrossSubsetting,
            "connection" => Self::Connection,
            "bind" => Self::Bind,
            "flow" => Self::Flow,
            "successionFlow" => Self::SuccessionFlow,
            "perform" => Self::Perform,
            "allocate" => Self::Allocate,
            "dependency" => Self::Dependency,
            "satisfy" => Self::Satisfy,
            "subject" => Self::Subject,
            "reference" => Self::Reference,
            "derivation" => Self::Derivation,
            "transition" => Self::Transition,
            "initialState" => Self::InitialState,
            "viewExpose" => Self::ViewExposure,
            "connectorEnd" => Self::ConnectorEnd,
            "flowSource" => Self::FlowSource,
            "flowTarget" => Self::FlowTarget,
            "flowPayloadType" => Self::FlowPayloadType,
            "succession" => Self::Succession,
            "transitionSource" => Self::TransitionSource,
            "transitionTarget" => Self::TransitionTarget,
            "transitionTrigger" => Self::TransitionTrigger,
            "transitionGuard" => Self::TransitionGuard,
            "transitionEffect" => Self::TransitionEffect,
            "annotation" => Self::Annotation,
            "portConjugation" => Self::PortConjugation,
            "acceptPayloadType" => Self::AcceptPayloadType,
            "acceptVia" => Self::AcceptVia,
            "aliasBinding" => Self::AliasBinding,
            "allocateSource" => Self::AllocateSource,
            "allocateTarget" => Self::AllocateTarget,
            "assignTarget" => Self::AssignTarget,
            "bindSource" => Self::BindSource,
            "bindTarget" => Self::BindTarget,
            "conjugation" => Self::Conjugation,
            "dependencyClient" => Self::DependencyClient,
            "dependencySupplier" => Self::DependencySupplier,
            "differencing" => Self::Differencing,
            "disjoining" => Self::Disjoining,
            "doActionBinding" => Self::DoActionBinding,
            "entryActionBinding" => Self::EntryActionBinding,
            "exitActionBinding" => Self::ExitActionBinding,
            "expressionOperand" => Self::ExpressionOperand,
            "featureChaining" => Self::FeatureChaining,
            "featureInverting" => Self::FeatureInverting,
            "filterMetadataTest" => Self::FilterMetadataTest,
            "includeUseCase" => Self::IncludeUseCase,
            "intersecting" => Self::Intersecting,
            "intersects" => Self::Intersects,
            "invocationCallee" => Self::InvocationCallee,
            "memberAccessOperand" => Self::MemberAccessOperand,
            "metaCastTarget" => Self::MetaCastTarget,
            "metadataAccessTarget" => Self::MetadataAccessTarget,
            "metadataAnnotation" => Self::MetadataAnnotation,
            "metadataAnnotationAbout" => Self::MetadataAnnotationAbout,
            "performParameterTarget" => Self::PerformParameterTarget,
            "purposeTarget" => Self::PurposeTarget,
            "satisfySource" => Self::SatisfySource,
            "satisfyTarget" => Self::SatisfyTarget,
            "sendTarget" => Self::SendTarget,
            "stakeholderTarget" => Self::StakeholderTarget,
            "terminateTarget" => Self::TerminateTarget,
            "thenTarget" => Self::ThenTarget,
            "typeCheckTarget" => Self::TypeCheckTarget,
            "typeFeaturing" => Self::TypeFeaturing,
            "unioning" => Self::Unioning,
            "verifyRequirementTarget" => Self::VerifyRequirementTarget,
            "verify" => Self::Verify,
            "not-satisfy" => Self::NotSatisfy,
            other => Self::Unrecognized(other.to_owned()),
        }
    }

    /// Whether this value came through unmapped.
    pub fn is_unrecognized(&self) -> bool {
        matches!(self, Self::Unrecognized(_))
    }
}

impl std::fmt::Display for RelationshipKind {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct ModelInfo {
    pub model_digest: String,
    pub spec42_version: String,
    pub semantic_api_version: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct ElementSummary {
    pub handle: String,
    pub semantic_id: String,
    pub metaclass: Metaclass,
    pub name: Option<String>,
    pub qualified_name: String,
    pub library_element: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct SourceRange {
    pub start_line: u32,
    pub start_character: u32,
    pub end_line: u32,
    pub end_character: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct Multiplicity {
    pub lower: Option<String>,
    pub upper: Option<String>,
    pub ordered: bool,
    pub unique: Option<bool>,
    pub implied: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct ElementDetail {
    pub summary: ElementSummary,
    pub owner: Option<ElementSummary>,
    pub declared_name: Option<String>,
    pub effective_name: Option<String>,
    pub source_uri: String,
    pub source_range: SourceRange,
    pub definition: bool,
    pub documentation: Option<String>,
    pub short_name: Option<String>,
    pub direction: Option<String>,
    pub derived: bool,
    pub constant: bool,
    pub abstract_flag: bool,
    pub variation: bool,
    pub individual: bool,
    pub conjugated: bool,
    pub composite: Option<bool>,
    pub reference: Option<bool>,
    pub end: bool,
    pub ordered: Option<bool>,
    pub unique: Option<bool>,
    pub multiplicity: Option<Multiplicity>,
    pub evaluated_value: Option<String>,
}

/// Whether an element has a resolved expression tree.
///
/// `NotApplicable` is "this element authored no expression", distinct from `Unsupported`, which
/// is an authored expression whose shape is outside the published slice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum ExpressionStatus {
    NotApplicable,
    Resolved,
    Unsupported,
}

/// The resolved expression tree model-export publishes as `expression.root` / `expression.nodes`.
///
/// Nodes are a flat arena. `root` indexes [`ExpressionTree::nodes`]. Operand indexes are indexes
/// into that same arena, in authored order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Schema)]
pub struct ExpressionTree {
    pub outcome: ExpressionStatus,
    pub root: Option<u32>,
    pub nodes: Vec<ExpressionNode>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Schema)]
pub struct ExpressionNode {
    pub kind: ExpressionNodeKind,
    pub range: SourceRange,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Schema)]
pub enum ExpressionNodeKind {
    /// Typed literal value; strings remain distinct from booleans and numbers.
    Literal(ExpressionLiteral),
    /// `target` is absent when the reference did not resolve to one feature.
    FeatureReference {
        target: Option<ElementSummary>,
        authored: String,
    },
    Operator {
        operator: String,
        operands: Vec<u32>,
    },
    Unsupported {
        children: Vec<u32>,
    },
}

/// A literal value with each authored quantity wrapper retained.
///
/// `units` is empty for a scalar, otherwise ordered from the innermost quantity to
/// the outermost. The flat representation preserves nested quantities without a
/// recursive wire schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Schema)]
pub struct ExpressionLiteral {
    pub value: LiteralValue,
    pub units: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Schema)]
pub enum LiteralValue {
    Boolean(bool),
    Integer(i64),
    Real(f64),
    String(String),
}

/// One end of a workspace `connect` or `interface` connector, in authored order.
///
/// `index` is zero-based. For `connect a to b`, end 0 is `a` and end 1 is `b`. A dotted end
/// (`sensor.reading`) carries every hop in authored order, so two parts of the same type stay
/// distinguishable. A failed hop stays explicit; later hops are unresolved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct ConnectorEnd {
    pub index: u32,
    pub declaration: Option<ElementSummary>,
    pub endpoint: ConnectorEndEndpoint,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum ConnectorEndEndpoint {
    Feature(EndpointTarget),
    FeatureChain {
        path: Vec<EndpointTarget>,
        authored: String,
    },
    Unconnected,
}

/// One hop of a connector end, with the same outcome vocabulary as a relationship target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum EndpointTarget {
    Resolved(ElementSummary),
    Ambiguous(Vec<ElementSummary>),
    Unresolved,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct Relationship {
    pub kind: RelationshipKind,
    pub source: ElementSummary,
    pub target: RelationshipTarget,
    pub implied: bool,
    /// Where the reference was written, in the source element's document; `None` for an
    /// implied relationship. Orders references of one kind as authored: the `first` and `then`
    /// ends of a succession are both `Succession`, and only their positions say which is which.
    pub authored_at: Option<SourceRange>,
}

/// What resolution settled on for the target of one relationship.
///
/// Carried per relationship rather than failing the whole query, so an element with one
/// unsettled reference still reports the references that did settle. A model being edited has
/// unsettled references routinely; the state stays explicit and cannot be read as a target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum RelationshipTarget {
    Resolved(ElementSummary),
    /// Several candidates, none chosen, all retained in canonical order.
    Ambiguous(Vec<ElementSummary>),
    /// No candidate. `authored` is the reference as written, when it was written.
    Unresolved {
        authored: Option<String>,
    },
    /// The reference is written in a form outside the supported resolution slice.
    Unsupported {
        authored: Option<String>,
    },
}

impl RelationshipTarget {
    /// The target element, when resolution settled on exactly one.
    pub fn resolved(&self) -> Option<&ElementSummary> {
        match self {
            Self::Resolved(target) => Some(target),
            _ => None,
        }
    }
}

// An implied `succession` on a `then` member names the predecessor that succession starts from
// (SysML 7.17.4). The member is the succession's target; `target` is its source. Explicit
// successions keep both ends as authored `succession` relationships on the succession element.

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum TypingProvenance {
    Authored,
    Implied,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum RequirementUsageTyping {
    Resolved {
        definition: ElementSummary,
        provenance: TypingProvenance,
    },
    RecoveredResolved {
        definition: ElementSummary,
        provenance: TypingProvenance,
    },
    RecoveredMissing,
    RecoveredUnresolved,
    RecoveredAmbiguous {
        candidates: Vec<ElementSummary>,
    },
    RecoveredUnsupported,
    Missing,
    Unresolved,
    Ambiguous {
        candidates: Vec<ElementSummary>,
    },
    Unsupported,
    Recovery,
    Incomplete,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum SatisfyEndpoint {
    Resolved(ElementSummary),
    /// A feature chain (`satisfy R by a.b.c`), every hop resolved: the feature each authored
    /// segment resolves to, in order, and the authored segments `::`-joined (`a::b::c`). The
    /// chain as a whole is the satisfying feature; its last hop is only the declaration the chain
    /// ends at.
    FeatureChain {
        path: Vec<ElementSummary>,
        authored: String,
    },
    Ambiguous(Vec<ElementSummary>),
    Unresolved,
    Unsupported,
}

/// The target of one end of a requirement derivation connection; the same outcome shape as
/// [`SatisfyEndpoint`], kept distinct so a derivation end is never read as a satisfy claim.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum DerivationEndpoint {
    Resolved(ElementSummary),
    /// A feature chain end, every hop resolved, and the authored segments `::`-joined.
    FeatureChain {
        path: Vec<ElementSummary>,
        authored: String,
    },
    Ambiguous(Vec<ElementSummary>),
    Unresolved,
    Unsupported,
}

/// One requirement derivation (`RequirementDerivation` library): a connection usage that is a
/// `DerivationConnections::Derivation`, with its ends classified by what they specialize.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct DerivationRelationship {
    pub semantic_id: String,
    /// Original requirement ends; `Derivation` requires exactly one.
    pub original: Vec<DerivationEndpoint>,
    /// Derived requirement ends, in authored order.
    pub derived: Vec<DerivationEndpoint>,
    /// Ends that specialize neither.
    pub unclassified: Vec<DerivationEndpoint>,
    pub provenance: RelationshipProvenance,
    /// Whether the publication this relationship came from is incomplete.
    pub recovered: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum SatisfyPolarity {
    Satisfied,
    NotSatisfied,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum RelationshipProvenance {
    Authored,
    Implied,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct SatisfyRelationship {
    pub semantic_id: String,
    pub requirement: SatisfyEndpoint,
    pub satisfying_element: SatisfyEndpoint,
    pub polarity: SatisfyPolarity,
    pub provenance: RelationshipProvenance,
    /// Whether the publication this relationship came from is incomplete -- parser recovery or
    /// syntax the semantic model does not yet support, in the workspace or an admitted library.
    /// The relationship itself is settled either way; the flag tells a guest that the set may
    /// be smaller than the authored model.
    pub recovered: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum VerificationRequirement {
    Resolved(ElementSummary),
    Ambiguous(Vec<ElementSummary>),
    Unresolved,
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum VerificationOutcome {
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct RequirementVerification {
    pub semantic_id: String,
    pub verification_case: ElementSummary,
    pub requirement: VerificationRequirement,
    pub provenance: RelationshipProvenance,
    pub outcome: VerificationOutcome,
    /// See [`SatisfyRelationship::recovered`].
    pub recovered: bool,
}

/// Source provenance carried by notation-ready semantic projections.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct SourceReference {
    pub uri: String,
    pub range: SourceRange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "kebab-case")]
pub enum DiagramSourceDomain {
    Workspace,
    StandardLibrary,
    Library,
    External,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum DiagramSemanticReference {
    Qualified {
        document: String,
        qualified_name: String,
        source_domain: DiagramSourceDomain,
    },
    ToolingElementId {
        element_id: String,
        source_domain: DiagramSourceDomain,
    },
    SourceAnchor {
        document: String,
        owner_qualified_name: Option<String>,
        metaclass: Metaclass,
        source_domain: DiagramSourceDomain,
        range: SourceRange,
    },
    Relationship {
        document: String,
        source_qualified_name: String,
        relationship_kind: RelationshipKind,
        ordinal: u32,
        source_domain: DiagramSourceDomain,
    },
    /// A view the model does not author: the default view Spec42 offers for a workspace document,
    /// which exposes the document's named top-level members. Its kind is the view summary's.
    DefaultView { document: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "kebab-case")]
pub enum DiagramViewKind {
    GeneralView,
    InterconnectionView,
    ActionFlowView,
    StateTransitionView,
    SequenceView,
    BrowserView,
    GridView,
    GeometryView,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct DiagramViewSummary {
    pub handle: String,
    pub reference: DiagramSemanticReference,
    pub kind: DiagramViewKind,
    pub name: String,
    pub source: SourceReference,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum DiagramIncompleteReason {
    ParseRecovery,
    UnsupportedSyntax {
        diagnostics: Vec<DiagramSyntaxDiagnostic>,
    },
    NonConverged,
    ExposureUnresolved {
        exposure: DiagramSemanticReference,
    },
    ExposureAmbiguous {
        exposure: DiagramSemanticReference,
    },
    ExposureUnsupported {
        exposure: DiagramSemanticReference,
    },
    RelationshipUnresolved {
        relationship_kind: String,
    },
    RelationshipAmbiguous {
        relationship_kind: String,
    },
    RelationshipUnsupported {
        relationship_kind: String,
    },
    ViewFilterUnresolved,
    ViewFilterAmbiguous,
    ViewFilterUnsupported,
    GeometryFactsUnavailable,
    SequenceMessageEndpointOutsideLifeline,
    SequenceOrderingCycle {
        witness: Vec<SequenceCycleStep>,
    },
    SequenceContentOmitted {
        elements: Vec<DiagramOccurrenceIdentity>,
    },
    ViewRenderingUnresolved,
    ViewRenderingAmbiguous,
    ViewRenderingUnsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "kebab-case")]
pub enum DiagramRenderingKind {
    ElementTable,
    InterconnectionDiagram,
    TreeDiagram,
    TextualNotation,
    RelationshipMatrix,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum DiagramRendering {
    Supported {
        target: DiagramSemanticReference,
        kind: DiagramRenderingKind,
    },
    Unsupported {
        target: DiagramSemanticReference,
        kind: Option<DiagramRenderingKind>,
    },
    Matrix {
        target: DiagramSemanticReference,
        selection: DiagramMatrixSelection,
    },
    Unresolved,
    Ambiguous,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct DiagramMatrixSelection {
    pub relationship: DiagramMatrixRelationship,
    pub rows: DiagramMatrixRows,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "kebab-case")]
pub enum DiagramMatrixRelationship {
    Satisfaction,
    Verification,
    Derivation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "kebab-case")]
pub enum DiagramMatrixRows {
    Source,
    Target,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct DiagramSyntaxDiagnostic {
    pub code: String,
    pub message: String,
    pub source: SourceReference,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct SequenceCycleStep {
    pub source: DiagramOccurrenceIdentity,
    pub target: DiagramOccurrenceIdentity,
    pub events: Vec<DiagramOccurrenceIdentity>,
    pub provenance: RelationshipProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct DiagramElement {
    /// Opaque contextual presentation identity, stable while the canonical structural
    /// occurrence identity is unchanged. Consumers compare it; they never decode it.
    pub presentation_key: String,
    pub occurrence: DiagramOccurrenceIdentity,
    pub reference: DiagramSemanticReference,
    pub metaclass: Metaclass,
    pub notation_role: DiagramNotationRole,
    /// Canonical effective name for display; authored names and their provenance remain in
    /// the semantic publication. An unnamed redefinition can therefore have a display name.
    pub name: Option<String>,
    /// The authored result expression of an anonymous required constraint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required_constraint_text: Option<String>,
    /// A use case's objective for its `objective` compartment: the objective's documentation,
    /// else its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub objective_text: Option<String>,
    /// The `doc` text of a requirement in a general view, and of an action in a general or
    /// action flow view. A requirement usage that documents nothing itself has the text of the
    /// definitions that type it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub documentation: Option<String>,
    /// What an accept, send or assignment action does, as written (`accept Press`,
    /// `assign level := 0`). For a state's entry, do or exit action that only holds other
    /// actions: what those do, joined by `; `.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_text: Option<String>,
    /// Authored FeatureTyping for compact labels; not the effective-type closure.
    pub typing: DiagramElementTyping,
    pub owner: Option<DiagramOccurrenceIdentity>,
    pub source: SourceReference,
    pub compartments: Vec<DiagramCompartment>,
    /// The authored multiplicity of this element's declaration (`joints : Motor[6]`), for its
    /// label. `None` when no `[...]` was written, or when a bound is not a literal integer (an
    /// expression bound such as `[1..n]` is not reduced to text here).
    pub multiplicity: Option<Multiplicity>,
    /// The authored direction (`"in"` / `"out"` / `"inout"`) of a port or of a directed feature
    /// such as a parameter of an action. `None` for an element with no authored direction; a
    /// generator or renderer must not derive a side or a direction from this element's name or
    /// its owner's when it is `None`.
    pub direction: Option<String>,
    /// Whether a port's authored typing conjugates the definition it names (`port p : ~PD;`).
    /// `false` for a port with no conjugated typing and for every non-port element.
    pub conjugated: bool,
    /// `"entry"`, `"do"` or `"exit"` for the action a state owns in that role. The three are
    /// action usages that only their membership tells apart. `None` for every other element.
    pub state_subaction: Option<String>,
    /// On a conditional succession, when it is taken: its guard expression as written, or
    /// `"else"`. `None` for every other element.
    pub succession_guard: Option<String>,
    /// Effective occurrence direction (`"in"` / `"out"` / `"inout"`): aggregate directed
    /// features for a port, or the member's direction, with enclosing conjugations applied.
    /// Derived, unlike the authored `direction`.
    pub feature_direction: Option<String>,
}

/// Contextual identity of one projected occurrence. The semantic references remain canonical
/// model identities; the path distinguishes the same inherited declaration below different
/// exposed usages without inventing a model element.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct DiagramOccurrenceIdentity {
    pub semantic_path: Vec<DiagramSemanticReference>,
}

/// How a browser row belongs to its parent: SysML 9.2.20.2.2 presents membership, which for a
/// type includes what it inherits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum DiagramMembership {
    Owned,
    Inherited,
}

/// Whether a browser row's own members are in the projection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum DiagramBrowserMembers {
    None,
    Loaded,
    Unloaded,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct DiagramBrowserRow {
    pub occurrence: DiagramOccurrenceIdentity,
    /// The occurrence's stable key: what a client sends back to open this row's branch.
    pub key: String,
    pub membership: DiagramMembership,
    pub members: DiagramBrowserMembers,
}

/// Authored FeatureTyping of a projected element. Compact node labels consume this family,
/// not the effective-type closure that includes implied library types.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum DiagramElementTyping {
    Absent,
    Resolved(Vec<DiagramElementType>),
    Partial(Vec<DiagramElementType>),
    Ambiguous(Vec<DiagramSemanticReference>),
    Unresolved,
    Unsupported,
    Recovery,
    Incomplete,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct DiagramElementType {
    pub reference: DiagramSemanticReference,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum DiagramCompartmentKind {
    Attributes,
    Parts,
    Ports,
    Items,
    Constraints,
    Requirements,
    Actions,
    States,
    Calculations,
    Connections,
    Interfaces,
    Occurrences,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum DiagramCompartmentProvenance {
    Direct,
    Inherited,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct DiagramCompartment {
    pub kind: DiagramCompartmentKind,
    pub provenance: DiagramCompartmentProvenance,
    pub members: Vec<DiagramOccurrenceIdentity>,
}

/// Structural notation role owned by the diagram projection.
///
/// Renderers consume this value directly instead of rediscovering semantics from a metaclass's
/// display spelling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum DiagramNotationRole {
    Definition,
    Usage,
    ReferenceUsage,
    Namespace,
    Annotation,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum DiagramRelationshipTarget {
    Resolved(DiagramRelationshipEndpoint),
    Ambiguous(Vec<DiagramRelationshipEndpoint>),
    Unresolved,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct DiagramRelationshipEndpoint {
    pub reference: DiagramSemanticReference,
    pub occurrence: DiagramEndpointOccurrence,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum DiagramEndpointOccurrence {
    Resolved(DiagramOccurrenceIdentity),
    Ambiguous(Vec<DiagramOccurrenceIdentity>),
    OutsideProjection,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct DiagramRelationship {
    pub reference: DiagramSemanticReference,
    pub source_element: DiagramSemanticReference,
    pub source_occurrence: DiagramOccurrenceIdentity,
    pub kind: RelationshipKind,
    pub target: DiagramRelationshipTarget,
    pub provenance: RelationshipProvenance,
    pub source: Option<SourceReference>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum DiagramEdgeKind {
    Containment,
    Connector,
    Flow,
    Succession,
    Transition,
    InitialState,
    Relationship(RelationshipKind),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct DiagramEdge {
    pub reference: DiagramSemanticReference,
    pub source_element: DiagramSemanticReference,
    pub target_element: DiagramSemanticReference,
    pub source_occurrence: DiagramOccurrenceIdentity,
    pub target_occurrence: DiagramOccurrenceIdentity,
    /// The element the edge was composed for, when it differs from `source_occurrence`.
    ///
    /// Containment and initial-state edges originate at their own source, so this repeats it.
    /// A composed edge (flow, succession, transition, connector) originates at the usage that
    /// declared the relationship -- the `message` for a flow edge, the `succession` usage for a
    /// succession edge -- while its source/target occurrences are the resolved ends. A renderer
    /// that needs the declaring element (its name, its place in an authored order) reads this.
    pub origin_occurrence: DiagramOccurrenceIdentity,
    pub kind: DiagramEdgeKind,
    pub provenance: RelationshipProvenance,
    pub source: Option<SourceReference>,
}

/// How a Grid View arranges its exposed elements. SysML v2 9.2.20.2.5 names a relationship
/// matrix and a tabular view among the specializations of a Grid View.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum DiagramGridLayout {
    /// Rows are the exposed elements at the source end of a relationship between two exposed
    /// elements, columns those at its target end, and each cell one such relationship.
    RelationshipMatrix,
    /// No relationship joins two exposed elements: one row for each exposed element.
    ElementTable,
}

/// One cell of a relationship matrix: the relationship edge from `row` to `column` declared by
/// `origin`, with the edge's `kind`. Together they identify one entry of the projection's edges.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct DiagramGridCell {
    pub row: DiagramOccurrenceIdentity,
    pub column: DiagramOccurrenceIdentity,
    pub edge: u32,
}

/// Connectors whose ports belong to one family of related port definitions.
///
/// A connector's port type is the most specific non-standard-library port definition every end's
/// typing specializes, conjugation ignored; port types related by specialization within one view
/// form a family, named by its most general members.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct DiagramPortFamily {
    pub general: Vec<DiagramElementType>,
    pub types: Vec<DiagramElementType>,
    pub connectors: Vec<DiagramOccurrenceIdentity>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum DiagramViewMetadata {
    General {
        roots: Vec<DiagramOccurrenceIdentity>,
    },
    Interconnection {
        parts: Vec<DiagramOccurrenceIdentity>,
        ports: Vec<DiagramOccurrenceIdentity>,
        connectors: Vec<DiagramOccurrenceIdentity>,
        /// Connectors grouped by the family of related port definitions their ends share, in
        /// family-name order. A connector in no family has no common port type.
        port_families: Vec<DiagramPortFamily>,
    },
    ActionFlow {
        actions: Vec<DiagramOccurrenceIdentity>,
        control_nodes: Vec<DiagramOccurrenceIdentity>,
    },
    StateTransition {
        states: Vec<DiagramOccurrenceIdentity>,
        initial_nodes: Vec<DiagramOccurrenceIdentity>,
        final_nodes: Vec<DiagramOccurrenceIdentity>,
    },
    Sequence {
        participants: Vec<DiagramOccurrenceIdentity>,
        messages: Vec<DiagramOccurrenceIdentity>,
    },
    Browser {
        roots: Vec<DiagramOccurrenceIdentity>,
        /// One per projected row, in row order: how it belongs to its parent and whether its own
        /// members are loaded, still to load, or absent.
        rows: Vec<DiagramBrowserRow>,
    },
    Grid {
        layout: DiagramGridLayout,
        rows: Vec<DiagramOccurrenceIdentity>,
        columns: Vec<DiagramOccurrenceIdentity>,
        cells: Vec<DiagramGridCell>,
    },
    Geometry {
        elements: Vec<DiagramOccurrenceIdentity>,
        primitives: Vec<DiagramOccurrenceIdentity>,
    },
}

/// Normative graphical scene selected by the semantic diagram projection.
///
/// The discriminator is exhaustive even while individual scene families are migrated. This keeps
/// renderers from treating a specialized view as an undifferentiated node-edge graph. A scene
/// variant gains its typed payload when that notation family becomes supported.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum DiagramScene {
    General,
    Interconnection,
    ActionFlow,
    StateTransition(StateTransitionScene),
    Sequence(SequenceScene),
    Browser,
    Grid,
    Geometry,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct SequenceScene {
    pub lifelines: Vec<DiagramOccurrenceIdentity>,
    pub messages: Vec<SequenceMessage>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct SequenceMessage {
    pub occurrence: DiagramOccurrenceIdentity,
    pub label: Option<String>,
    pub source: SequenceEndpoint,
    pub target: SequenceEndpoint,
    pub order: SequenceOrder,
    pub provenance: RelationshipProvenance,
    pub source_reference: SourceReference,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum SequenceEndpoint {
    Resolved(DiagramOccurrenceIdentity),
    Ambiguous,
    Unresolved,
    Unsupported,
    OutsideLifeline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum SequenceOrder {
    Resolved(u32),
    Cyclic,
    BlockedByCycle,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct StateTransitionScene {
    pub machine: Option<StateMachineSummary>,
    pub vertices: Vec<StateTransitionNode>,
    pub transitions: Vec<StateTransitionEdge>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct DiagramViewProjection {
    pub schema_version: u32,
    pub model_digest: String,
    pub view: DiagramViewSummary,
    pub completeness: ProjectionCompleteness,
    pub incomplete_reasons: Vec<DiagramIncompleteReason>,
    pub exposed_roots: Vec<DiagramOccurrenceIdentity>,
    pub elements: Vec<DiagramElement>,
    pub relationships: Vec<DiagramRelationship>,
    pub edges: Vec<DiagramEdge>,
    pub metadata: DiagramViewMetadata,
    pub scene: DiagramScene,
    pub rendering: Option<DiagramRendering>,
    pub element_table: Option<DiagramElementTable>,
    pub textual_notation: Option<String>,
    pub interconnection_metadata: Option<DiagramViewMetadata>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct DiagramElementTable {
    pub columns: Vec<DiagramTableColumn>,
    pub rows: Vec<DiagramTableRow>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum DiagramTableColumn {
    Identifier,
    Name,
    Documentation,
    View {
        view: DiagramSemanticReference,
        name: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct DiagramTableRow {
    pub element: DiagramSemanticReference,
    pub source: SourceReference,
    pub cells: Vec<Option<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct ElementIdentity {
    pub semantic_id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct StateMachineIdentity {
    pub semantic_id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct StateTransitionViewSummary {
    pub handle: String,
    pub semantic_id: String,
    pub name: String,
    pub exposed_machine: StateMachineIdentity,
    pub source: SourceReference,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct StateMachineSummary {
    pub semantic_id: String,
    pub label: String,
    pub source: SourceReference,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum StateTransitionNodeKind {
    Initial,
    State,
    Final,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct StateTransitionNode {
    pub semantic_id: String,
    pub label: String,
    pub kind: StateTransitionNodeKind,
    pub source: SourceReference,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct UnsupportedReason {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum ProjectionFeature {
    Absent,
    Supported {
        label: String,
        source: SourceReference,
    },
    Unsupported {
        reason: UnsupportedReason,
    },
    Unresolved,
    Ambiguous,
    Recovery,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum TransitionTrigger {
    None,
    Accept {
        label: String,
        target: Option<ElementIdentity>,
        source: SourceReference,
    },
    Unsupported {
        reason: UnsupportedReason,
    },
    Unresolved,
    Ambiguous,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct StateTransitionEdge {
    pub semantic_id: String,
    pub label: Option<String>,
    pub source: String,
    pub target: String,
    pub trigger: TransitionTrigger,
    pub guard: ProjectionFeature,
    pub effect: ProjectionFeature,
    pub provenance: RelationshipProvenance,
    pub source_reference: SourceReference,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub enum ProjectionCompleteness {
    Complete,
    Incomplete { reasons: Vec<UnsupportedReason> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct StateTransitionViewProjection {
    pub schema_version: u32,
    pub model_digest: String,
    pub view: StateTransitionViewSummary,
    pub machine: StateMachineSummary,
    pub nodes: Vec<StateTransitionNode>,
    pub transitions: Vec<StateTransitionEdge>,
    pub completeness: ProjectionCompleteness,
}
#[cfg(test)]
mod tests {
    use super::*;
    use postcard_schema::key::hash::fnv1a64::hash_ty_path;

    fn fingerprint<T: Schema + ?Sized>() -> u64 {
        u64::from_le_bytes(hash_ty_path::<T>(SCHEMA_PATH))
    }

    /// The load-time compatibility check is only worth anything if the fingerprint moves when
    /// the schema moves. These stand in for the three ways the wire format can drift.
    #[test]
    fn the_fingerprint_detects_every_shape_of_schema_drift() {
        #[derive(Schema)]
        #[allow(dead_code)]
        struct Baseline {
            handle: String,
            name: Option<String>,
            library: bool,
        }

        #[derive(Schema)]
        #[allow(dead_code)]
        struct FieldAdded {
            handle: String,
            name: Option<String>,
            library: bool,
            deprecated: bool,
        }

        #[derive(Schema)]
        #[allow(dead_code)]
        struct FieldsReordered {
            handle: String,
            library: bool,
            name: Option<String>,
        }

        #[derive(Schema)]
        #[allow(dead_code)]
        struct TypeChanged {
            handle: String,
            name: String,
            library: bool,
        }

        let baseline = fingerprint::<Baseline>();
        for (label, other) in [
            ("an appended field", fingerprint::<FieldAdded>()),
            ("reordered fields", fingerprint::<FieldsReordered>()),
            ("a changed field type", fingerprint::<TypeChanged>()),
        ] {
            assert_ne!(
                baseline, other,
                "{label} left the fingerprint unchanged, so drift would go undetected"
            );
        }
    }

    /// The checked-in manifest must match the contract this build derives.
    ///
    /// It is what makes a token change reviewable: the diff names exactly which type,
    /// operation, level or version moved, rather than showing an opaque number. Downstream
    /// guests read it to see what they have to adapt to.
    #[test]
    fn the_checked_in_manifest_matches_the_contract() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/generation/generator-abi.json");
        let checked_in = std::fs::read_to_string(&path).unwrap_or_default();
        assert_eq!(
            checked_in,
            contract_manifest(),
            "\n{} is stale; regenerate it with\n    \
             cargo run -p spec42-generator-protocol --example abi-manifest > docs/generation/generator-abi.json\n",
            path.display(),
        );
    }

    /// Deliberate tripwires. Neither guards against drift -- the contract macro makes drift
    /// impossible -- they exist so that changing the contract is an explicit act acknowledged
    /// in review, since every existing guest is about to be refused at load.
    #[test]
    fn the_wire_schema_fingerprint_is_pinned() {
        assert_eq!(
            SCHEMA_FINGERPRINT, 0x9f207fd86b83e75e,
            "the generator wire schema changed; every guest must be rebuilt"
        );
    }

    #[test]
    fn the_compatibility_token_is_pinned() {
        assert_eq!(
            COMPATIBILITY_TOKEN, 0x6e9b7c2a7d04ed53,
            "the generator ABI contract changed; every guest must be rebuilt"
        );
    }
}
