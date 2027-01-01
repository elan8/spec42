use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use spec42_generator_protocol::{
    DiagramBrowserMembers, DiagramBrowserRow, DiagramCompartment, DiagramCompartmentKind,
    DiagramCompartmentProvenance, DiagramEdge, DiagramEdgeKind, DiagramElement, DiagramElementType,
    DiagramEndpointOccurrence, DiagramIncompleteReason, DiagramMembership, DiagramNotationRole,
    DiagramOccurrenceIdentity, DiagramPortFamily, DiagramRelationship, DiagramRelationshipEndpoint,
    DiagramRelationshipTarget, DiagramScene, DiagramSemanticReference, DiagramSourceDomain,
    DiagramViewKind, DiagramViewMetadata, DiagramViewProjection, DiagramViewSummary,
    ElementIdentity, ProjectionCompleteness, ProjectionFeature, SequenceEndpoint, SequenceMessage,
    SequenceOrder, SequenceScene, SourceReference, StateMachineIdentity, StateMachineSummary,
    StateTransitionEdge, StateTransitionNode, StateTransitionNodeKind, StateTransitionScene,
    StateTransitionViewProjection, StateTransitionViewSummary, TransitionTrigger,
};
use spec42_generator_protocol::{Metaclass, RelationshipKind as ApiRelationshipKind};
use sysml_query::resolved_slice::{
    AnnotationForm, DiagramProjectedView, ElementKind, ElementModifier, ElementSource,
    EvaluatedScalar, MultiplicityBound, MultiplicityFacts, QueryAnswer, QueryOutcome,
    RelationshipProvenance, RelationshipTarget, SymbolEntry, SymbolId, SymbolToken,
};
use thiserror::Error;

pub use spec42_generator_protocol::SEMANTIC_API_VERSION as GENERATOR_SEMANTIC_API_VERSION;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueryLimits {
    pub max_results: usize,
}

impl Default for QueryLimits {
    fn default() -> Self {
        Self {
            max_results: 50_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SourceRange {
    pub start_line: u32,
    pub start_character: u32,
    pub end_line: u32,
    pub end_character: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ElementSummary {
    pub handle: String,
    pub semantic_id: String,
    pub metaclass: Metaclass,
    pub name: Option<String>,
    pub qualified_name: String,
    pub library_element: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultiplicitySummary {
    pub lower: Option<String>,
    pub upper: Option<String>,
    pub ordered: bool,
    pub unique: Option<bool>,
    pub implied: bool,
}

/// An authored view that no standard view definition types. The diagram catalog cannot draw it,
/// since no view kind applies, so a host reports it with the definitions that type it instead.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NonstandardViewSummary {
    pub reference: DiagramSemanticReference,
    pub name: String,
    /// The owning namespace's qualified name; `None` in a root namespace.
    pub namespace: Option<String>,
    pub source: SourceReference,
    /// The qualified names of the view definitions that type it.
    pub definitions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
    pub abstract_: bool,
    pub variation: bool,
    pub individual: bool,
    pub conjugated: bool,
    pub composite: Option<bool>,
    pub reference: Option<bool>,
    pub end: bool,
    pub ordered: Option<bool>,
    pub unique: Option<bool>,
    pub multiplicity: Option<MultiplicitySummary>,
    pub evaluated_value: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationshipSummary {
    pub kind: ApiRelationshipKind,
    pub source: ElementSummary,
    pub target: RelationshipTargetSummary,
    pub implied: bool,
    pub authored_at: Option<SourceRange>,
}

/// What resolution settled on for one relationship's target; see
/// `spec42_generator_protocol::RelationshipTarget`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RelationshipTargetSummary {
    Resolved(ElementSummary),
    Ambiguous(Vec<ElementSummary>),
    Unresolved { authored: Option<String> },
    Unsupported { authored: Option<String> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RequirementUsageTypingSummary {
    Resolved {
        definition: ElementSummary,
        provenance: TypingProvenanceSummary,
    },
    RecoveredResolved {
        definition: ElementSummary,
        provenance: TypingProvenanceSummary,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SatisfyEndpointSummary {
    Resolved(ElementSummary),
    /// A feature chain (`satisfy R by a.b.c`), every hop resolved; see
    /// `sysml_query::resolved_slice::SatisfyEndpoint::FeatureChain`.
    FeatureChain {
        path: Vec<ElementSummary>,
        authored: String,
    },
    Ambiguous(Vec<ElementSummary>),
    Unresolved,
    Unsupported,
}

/// The target of one requirement derivation end; see
/// `sysml_query::resolved_slice::DerivationEndpoint`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DerivationEndpointSummary {
    Resolved(ElementSummary),
    FeatureChain {
        path: Vec<ElementSummary>,
        authored: String,
    },
    Ambiguous(Vec<ElementSummary>),
    Unresolved,
    Unsupported,
}

/// One requirement derivation connection with its classified ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DerivationRelationshipSummary {
    pub semantic_id: String,
    pub original: Vec<DerivationEndpointSummary>,
    pub derived: Vec<DerivationEndpointSummary>,
    pub unclassified: Vec<DerivationEndpointSummary>,
    pub provenance: TypingProvenanceSummary,
    pub recovered: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SatisfyPolaritySummary {
    Satisfied,
    NotSatisfied,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SatisfyRelationshipSummary {
    pub semantic_id: String,
    pub requirement: SatisfyEndpointSummary,
    pub satisfying_element: SatisfyEndpointSummary,
    pub polarity: SatisfyPolaritySummary,
    pub provenance: TypingProvenanceSummary,
    pub recovered: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerificationRequirementSummary {
    Resolved(ElementSummary),
    Ambiguous(Vec<ElementSummary>),
    Unresolved,
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerificationOutcomeSummary {
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequirementVerificationSummary {
    pub semantic_id: String,
    pub verification_case: ElementSummary,
    pub requirement: VerificationRequirementSummary,
    pub provenance: TypingProvenanceSummary,
    pub outcome: VerificationOutcomeSummary,
    pub recovered: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypingProvenanceSummary {
    Authored,
    Implied,
}

/// How an edit addresses a diagram node; see [`GeneratorModelView::diagram_nodes`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramNodeAddress {
    /// The node's key in the rendered product.
    pub presentation_key: String,
    /// The occurrence path from a view root to the element the node shows, which it ends at.
    pub path: Box<[SymbolId]>,
}

/// A relationship matrix in semantic terms; see [`GeneratorModelView::diagram_matrix`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramMatrix {
    pub relationship: spec42_generator_protocol::DiagramMatrixRelationship,
    /// Whether rows are the relationships' targets (the requirements) rather than their sources.
    pub rows_are_targets: bool,
    pub rows: Vec<SymbolId>,
    pub columns: Vec<SymbolId>,
    /// `(row, column, relationship)` for every relationship a cell shows.
    pub cells: Vec<(usize, usize, DiagramMatrixCellRelationship)>,
}

impl DiagramMatrix {
    /// The (source, target) ends of a cell.
    pub fn ends(&self, row: usize, column: usize) -> Option<(SymbolId, SymbolId)> {
        let (row, column) = (*self.rows.get(row)?, *self.columns.get(column)?);
        Some(if self.rows_are_targets {
            (column, row)
        } else {
            (row, column)
        })
    }

    /// The relationships cell (`row`, `column`) shows.
    pub fn relationships(
        &self,
        row: usize,
        column: usize,
    ) -> impl Iterator<Item = &DiagramMatrixCellRelationship> {
        self.cells
            .iter()
            .filter(move |(r, c, _)| (*r, *c) == (row, column))
            .map(|(_, _, relationship)| relationship)
    }
}

/// A relationship a matrix cell shows, and the declaration that carries it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramMatrixCellRelationship {
    pub kind: spec42_generator_protocol::RelationshipKind,
    pub provenance: spec42_generator_protocol::RelationshipProvenance,
    pub declaration: SymbolId,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ModelQueryError {
    #[error("unknown or expired element handle `{0}`")]
    UnknownHandle(String),
    #[error("query returned {actual} elements; the configured limit is {limit}")]
    ResultLimit { actual: usize, limit: usize },
    #[error("immutable semantic query is unsupported: {0}")]
    Unsupported(String),
    #[error("immutable semantic query is unresolved: {0}")]
    Unresolved(String),
    #[error("immutable semantic query is ambiguous: {0}")]
    Ambiguous(String),
    #[error("immutable semantic publication is incomplete")]
    Incomplete,
}

#[derive(Debug, Clone)]
struct RegisteredElement {
    entry: SymbolEntry,
    source: ElementSource,
}

/// Generator adapter over one coherent immutable semantic publication.
pub struct GeneratorModelView {
    model: Arc<sysml_query::resolved_slice::PublishedModel>,
    model_digest: String,
    spec42_version: String,
    query_limits: QueryLimits,
    completeness: sysml_query::resolved_slice::PublicationCompleteness,
    by_identity: HashMap<SymbolId, RegisteredElement>,
    handles: Mutex<HashMap<String, SymbolId>>,
    /// The catalogued kind of each diagram catalog handle. A view typed by several standard view
    /// definitions has one catalog entry, and one handle, per kind.
    diagram_handle_kinds: Mutex<HashMap<String, sysml_query::resolved_slice::DiagramViewKind>>,
    /// The document and kind of each default view handle. A default view has no element, so its
    /// handle resolves to the document it is offered for.
    default_view_handles: Mutex<
        HashMap<
            String,
            (
                sysml_query::resolved_slice::DocumentId,
                sysml_query::resolved_slice::DiagramViewKind,
            ),
        >,
    >,
    /// The semantic projections of the views most recently asked about, newest last. One view's
    /// nodes, table rows, matrix and layout keys are each read from its projection, and an edit
    /// asks for several of them, so a view is projected once, not once per question.
    semantic_views: Mutex<
        Vec<(
            String,
            Arc<sysml_query::resolved_slice::DiagramViewProjection>,
        )>,
    >,
}

/// How many views' semantic projections a model view keeps.
const SEMANTIC_VIEW_CACHE: usize = 4;

impl std::fmt::Debug for GeneratorModelView {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("GeneratorModelView")
            .field("model_digest", &self.model_digest)
            .field("query_limits", &self.query_limits)
            .finish_non_exhaustive()
    }
}

impl GeneratorModelView {
    pub fn new(
        model: Arc<sysml_query::resolved_slice::PublishedModel>,
        model_digest: impl Into<String>,
        spec42_version: impl Into<String>,
        query_limits: QueryLimits,
    ) -> Result<Self, ModelQueryError> {
        let completeness = model.publication().completeness();
        let mut by_identity = HashMap::new();
        let QueryAnswer::Resolved(elements) = model.inspection().all_elements().answer else {
            return Err(ModelQueryError::Incomplete);
        };
        for element in elements {
            by_identity.insert(
                element.entry.identity,
                RegisteredElement {
                    entry: element.entry,
                    source: element.source,
                },
            );
        }
        Ok(Self {
            model,
            model_digest: model_digest.into(),
            spec42_version: spec42_version.into(),
            query_limits,
            completeness,
            by_identity,
            handles: Mutex::new(HashMap::new()),
            diagram_handle_kinds: Mutex::new(HashMap::new()),
            default_view_handles: Mutex::new(HashMap::new()),
            semantic_views: Mutex::new(Vec::new()),
        })
    }

    /// The exact completeness of the publication admitted to this view.
    pub fn publication_completeness(&self) -> sysml_query::resolved_slice::PublicationCompleteness {
        self.completeness
    }

    pub fn model_digest(&self) -> String {
        self.model_digest.clone()
    }
    pub fn spec42_version(&self) -> &str {
        &self.spec42_version
    }
    pub fn semantic_api_version(&self) -> &'static str {
        GENERATOR_SEMANTIC_API_VERSION
    }

    pub fn roots(&self) -> Result<Vec<ElementSummary>, ModelQueryError> {
        self.summaries(
            self.by_identity
                .values()
                .filter(|value| {
                    value.source == ElementSource::Workspace && value.entry.owner.is_none()
                })
                .map(|value| value.entry.identity),
        )
    }

    pub fn find(&self, metaclass: Option<&str>) -> Result<Vec<ElementSummary>, ModelQueryError> {
        let requested = metaclass.map(Metaclass::parse);
        if requested.as_ref().is_some_and(Metaclass::is_unrecognized) {
            return Err(ModelQueryError::Unsupported(format!(
                "unknown metaclass `{}`",
                metaclass.unwrap_or_default()
            )));
        }
        self.summaries(
            self.by_identity
                .values()
                .filter(|value| {
                    value.source == ElementSource::Workspace
                        && requested
                            .as_ref()
                            .is_none_or(|kind| api_metaclass(value.entry.kind) == *kind)
                })
                .map(|value| value.entry.identity),
        )
    }

    pub fn children(&self, handle: &str) -> Result<Vec<ElementSummary>, ModelQueryError> {
        let parent = self.resolve_handle(handle)?;
        self.summaries(
            self.by_identity
                .values()
                .filter(|value| value.entry.owner == Some(parent))
                .map(|value| value.entry.identity),
        )
    }

    pub fn element(&self, handle: &str) -> Result<ElementDetail, ModelQueryError> {
        let identity = self.resolve_handle(handle)?;
        let inspection = outcome(
            self.model.inspection().inspect(identity),
            "element inspection",
        )?;
        let summary = self.summary(identity)?;
        let owner = inspection
            .owner
            .as_ref()
            .map(|owner| self.summary(owner))
            .transpose()?;
        let has = |modifier| inspection.modifiers.contains(&modifier);
        let multiplicity = match inspection.multiplicity {
            MultiplicityFacts::Absent => None,
            MultiplicityFacts::Declared {
                lower,
                upper,
                ordered,
                nonunique,
            } => Some(MultiplicitySummary {
                lower: bound(lower)?,
                upper: bound(upper)?,
                ordered,
                unique: Some(!nonunique),
                implied: false,
            }),
        };
        Ok(ElementDetail {
            summary,
            owner,
            declared_name: inspection.name.as_deref().map(str::to_owned),
            // The immutable inspection contract does not yet publish an effective-name fact.
            // Absence is honest; copying the authored name here would turn it into competing
            // semantic truth for aliases and other normalized names.
            effective_name: None,
            source_uri: self
                .model
                .document_identity(inspection.location.document)
                .unwrap_or_default()
                .to_owned(),
            source_range: source_range(inspection.declaration_range),
            definition: inspection.kind.as_str().ends_with("Definition"),
            documentation: inspection
                .documentation
                .iter()
                .find(|doc| doc.form == AnnotationForm::Documentation)
                .map(|doc| self.model.text(doc.text).unwrap_or_default().to_owned()),
            short_name: inspection.short_name.as_deref().map(str::to_owned),
            direction: inspection.direction.map(|direction| {
                match direction {
                    sysml_query::resolved_slice::FeatureDirection::In => "in",
                    sysml_query::resolved_slice::FeatureDirection::Out => "out",
                    sysml_query::resolved_slice::FeatureDirection::InOut => "inout",
                }
                .to_owned()
            }),
            derived: has(ElementModifier::Derived),
            constant: has(ElementModifier::Constant),
            // Effective abstractness: authored, or implied by `variation`.
            abstract_: has(ElementModifier::Abstract)
                || inspection
                    .implied_modifiers
                    .contains(&ElementModifier::Abstract),
            variation: has(ElementModifier::Variation)
                || inspection
                    .implied_modifiers
                    .contains(&ElementModifier::Variation),
            individual: has(ElementModifier::Individual),
            conjugated: false,
            composite: has(ElementModifier::Composite).then_some(true),
            reference: has(ElementModifier::Reference).then_some(true),
            end: has(ElementModifier::End),
            ordered: multiplicity
                .as_ref()
                .map(|value| value.ordered)
                .or_else(|| has(ElementModifier::Ordered).then_some(true)),
            unique: multiplicity.as_ref().and_then(|value| value.unique),
            multiplicity,
            evaluated_value: inspection.evaluation.value().map(scalar),
        })
    }

    pub fn typed_by(&self, handle: &str) -> Result<Option<ElementSummary>, ModelQueryError> {
        let identity = self.resolve_handle(handle)?;
        let types = outcome(self.model.types().direct_types(identity), "direct typing")?;
        match types.as_ref() {
            [] => Ok(None),
            [one] => self.summary(one.symbol).map(Some),
            _ => Err(ModelQueryError::Ambiguous(format!(
                "element `{}` has {} direct types",
                self.token(identity),
                types.len()
            ))),
        }
    }

    pub fn requirement_usage_typing(
        &self,
        handle: &str,
    ) -> Result<RequirementUsageTypingSummary, ModelQueryError> {
        use sysml_query::resolved_slice::{QueryAnswer, RequirementUsageTyping as Owned};
        use RequirementUsageTypingSummary as Wire;
        let identity = self.resolve_handle(handle)?;
        let outcome = self.model.types().requirement_usage_typing(identity);
        let recovered = !outcome.completeness.is_complete();
        Ok(match outcome.answer {
            QueryAnswer::Resolved(Owned::Missing) if recovered => Wire::RecoveredMissing,
            QueryAnswer::Resolved(Owned::Missing) => Wire::Missing,
            QueryAnswer::Resolved(Owned::Resolved(reference)) if recovered => {
                Wire::RecoveredResolved {
                    definition: self.summary(reference.symbol)?,
                    provenance: match reference.provenance {
                        RelationshipProvenance::Authored => TypingProvenanceSummary::Authored,
                        RelationshipProvenance::Implied => TypingProvenanceSummary::Implied,
                    },
                }
            }
            QueryAnswer::Resolved(Owned::Resolved(reference)) => Wire::Resolved {
                definition: self.summary(reference.symbol)?,
                provenance: match reference.provenance {
                    RelationshipProvenance::Authored => TypingProvenanceSummary::Authored,
                    RelationshipProvenance::Implied => TypingProvenanceSummary::Implied,
                },
            },
            QueryAnswer::Resolved(Owned::Ambiguous(values)) if recovered => {
                Wire::RecoveredAmbiguous {
                    candidates: values
                        .iter()
                        .map(|value| self.summary(value))
                        .collect::<Result<Vec<_>, _>>()?,
                }
            }
            QueryAnswer::Resolved(Owned::Ambiguous(values)) => Wire::Ambiguous {
                candidates: values
                    .iter()
                    .map(|value| self.summary(value))
                    .collect::<Result<Vec<_>, _>>()?,
            },
            QueryAnswer::Resolved(Owned::Unresolved) if recovered => Wire::RecoveredUnresolved,
            QueryAnswer::Resolved(Owned::Unresolved) | QueryAnswer::Unresolved => Wire::Unresolved,
            QueryAnswer::Resolved(Owned::Unsupported) if recovered => Wire::RecoveredUnsupported,
            QueryAnswer::Resolved(Owned::Unsupported) | QueryAnswer::Unsupported => {
                Wire::Unsupported
            }
            QueryAnswer::Recovery => Wire::Recovery,
            QueryAnswer::Ambiguous(values) => Wire::Ambiguous {
                candidates: values
                    .iter()
                    .flat_map(|value| match value {
                        Owned::Resolved(reference) => self.summary(reference.symbol).ok(),
                        _ => None,
                    })
                    .collect(),
            },
            QueryAnswer::Incomplete => Wire::Incomplete,
        })
    }

    pub fn relationships(&self, handle: &str) -> Result<Vec<RelationshipSummary>, ModelQueryError> {
        let identity = self.resolve_handle(handle)?;
        let inspection = outcome(
            self.model.inspection().inspect(identity),
            "element relationships",
        )?;
        let source = self.summary(identity)?;
        let mut values = Vec::new();
        for relationship in &inspection.relationships {
            // Each relationship carries its own outcome: one unsettled reference must not hide
            // the element's settled ones.
            let authored = || relationship.authored.as_deref().map(str::to_owned);
            let target = match &relationship.target {
                RelationshipTarget::Resolved(target) => {
                    RelationshipTargetSummary::Resolved(self.summary(target)?)
                }
                RelationshipTarget::Ambiguous(candidates) => {
                    let mut candidates = candidates
                        .iter()
                        .map(|candidate| self.summary(candidate))
                        .collect::<Result<Vec<_>, _>>()?;
                    candidates.sort_by(summary_order);
                    RelationshipTargetSummary::Ambiguous(candidates)
                }
                RelationshipTarget::Unresolved => RelationshipTargetSummary::Unresolved {
                    authored: authored(),
                },
                RelationshipTarget::Unsupported => RelationshipTargetSummary::Unsupported {
                    authored: authored(),
                },
            };
            values.push(RelationshipSummary {
                kind: ApiRelationshipKind::parse(generator_relationship_kind(relationship.kind)),
                source: source.clone(),
                target,
                implied: relationship.provenance == RelationshipProvenance::Implied,
                authored_at: relationship
                    .location
                    .as_ref()
                    .map(|location| source_range(location.range)),
            });
        }
        values.sort_by(|a, b| {
            a.kind
                .as_str()
                .cmp(b.kind.as_str())
                .then_with(|| a.authored_at.cmp(&b.authored_at))
                .then_with(|| target_order(&a.target, &b.target))
        });
        self.enforce_limit(values.len())?;
        Ok(values)
    }

    /// The resolved expression tree of one element.
    ///
    /// A feature with no expression of its own answers with its value expression. A `while`
    /// condition and a braced `if` guard are the control node's expression. A `then` guard is the
    /// boolean expression that member owns.
    pub fn expression(
        &self,
        handle: &str,
    ) -> Result<spec42_generator_protocol::ExpressionTree, ModelQueryError> {
        use spec42_generator_protocol::{
            ExpressionNode, ExpressionNodeKind as WireKind, ExpressionStatus, ExpressionTree,
        };
        use sysml_query::resolved_slice::{ExpressionNodeKind as OwnedKind, ExpressionOutcome};
        let identity = self.resolve_handle(handle)?;
        let expression = outcome(self.model.structure().expression(identity), "expression")?;
        let outcome = match expression.outcome {
            ExpressionOutcome::NotApplicable => ExpressionStatus::NotApplicable,
            ExpressionOutcome::Resolved => ExpressionStatus::Resolved,
            ExpressionOutcome::Unsupported => ExpressionStatus::Unsupported,
        };
        let nodes = expression
            .nodes
            .iter()
            .map(|node| {
                let kind = match &node.kind {
                    // ABI v7 has no invocation, sequence or meta-cast operator. Retain their
                    // structured operands explicitly without claiming that protocol supports them.
                    OwnedKind::Invocation { callee, arguments } => WireKind::Unsupported {
                        children: std::iter::once(*callee)
                            .chain(arguments.iter().copied())
                            .collect(),
                    },
                    OwnedKind::Sequence { elements } => WireKind::Unsupported {
                        children: elements.to_vec(),
                    },
                    OwnedKind::MetaCast { operand, metaclass } => WireKind::Unsupported {
                        children: vec![*operand, *metaclass],
                    },
                    OwnedKind::Literal(value) => WireKind::Literal(expression_literal(value)),
                    OwnedKind::FeatureReference { symbol, authored } => {
                        WireKind::FeatureReference {
                            target: symbol
                                .map(|symbol| self.summary(symbol).map(wire_summary))
                                .transpose()?,
                            authored: authored.to_string(),
                        }
                    }
                    OwnedKind::Operator { operator, operands } => WireKind::Operator {
                        operator: operator.as_str().to_owned(),
                        operands: operands.to_vec(),
                    },
                    OwnedKind::Unsupported { children } => WireKind::Unsupported {
                        children: children.to_vec(),
                    },
                };
                Ok(ExpressionNode {
                    kind,
                    range: wire_range(source_range(node.location.range)),
                })
            })
            .collect::<Result<Vec<_>, ModelQueryError>>()?;
        self.enforce_limit(nodes.len())?;
        Ok(ExpressionTree {
            outcome,
            root: expression.root,
            nodes,
        })
    }

    /// Authored ends of one connector. Empty when `handle` is not a workspace connector.
    ///
    /// A dotted end's `path` is every hop in authored order, so the usage the end traverses is
    /// part of the chain and not only the feature it ends on.
    pub fn connector_ends(
        &self,
        handle: &str,
    ) -> Result<Vec<spec42_generator_protocol::ConnectorEnd>, ModelQueryError> {
        use spec42_generator_protocol::{ConnectorEnd, ConnectorEndEndpoint, EndpointTarget};
        use sysml_query::resolved_slice::{ConnectorEndpoint, RelationshipTarget};
        let identity = self.resolve_handle(handle)?;
        let Some(connector) = outcome(self.model.structure().connector(identity), "connector")?
        else {
            return Ok(Vec::new());
        };
        let target = |value: &RelationshipTarget| -> Result<EndpointTarget, ModelQueryError> {
            Ok(match value {
                RelationshipTarget::Resolved(symbol) => {
                    EndpointTarget::Resolved(wire_summary(self.summary(*symbol)?))
                }
                RelationshipTarget::Ambiguous(values) => EndpointTarget::Ambiguous(
                    values
                        .iter()
                        .map(|symbol| self.summary(*symbol).map(wire_summary))
                        .collect::<Result<Vec<_>, _>>()?,
                ),
                RelationshipTarget::Unresolved => EndpointTarget::Unresolved,
                RelationshipTarget::Unsupported => EndpointTarget::Unsupported,
            })
        };
        let ends = connector
            .ends
            .iter()
            .enumerate()
            .map(|(index, end)| {
                let endpoint = match &end.endpoint {
                    ConnectorEndpoint::Feature(value) => {
                        ConnectorEndEndpoint::Feature(target(value)?)
                    }
                    ConnectorEndpoint::FeatureChain { path, authored, .. } => {
                        ConnectorEndEndpoint::FeatureChain {
                            path: path.iter().map(target).collect::<Result<Vec<_>, _>>()?,
                            authored: authored.to_string(),
                        }
                    }
                    ConnectorEndpoint::Unconnected => ConnectorEndEndpoint::Unconnected,
                };
                Ok(ConnectorEnd {
                    index: u32::try_from(index).map_err(|_| {
                        ModelQueryError::Unsupported("connector end index exceeds u32".into())
                    })?,
                    declaration: end
                        .declaration
                        .map(|symbol| self.summary(symbol).map(wire_summary))
                        .transpose()?,
                    endpoint,
                })
            })
            .collect::<Result<Vec<_>, ModelQueryError>>()?;
        self.enforce_limit(ends.len())?;
        Ok(ends)
    }

    /// Workspace requirement derivations (`RequirementDerivation` library) with their ends
    /// classified as original, derived or unclassified.
    pub fn derivation_relationships(
        &self,
    ) -> Result<Vec<DerivationRelationshipSummary>, ModelQueryError> {
        use sysml_query::resolved_slice::{DerivationEndpoint as OwnedEndpoint, QueryAnswer};
        let query = self.model.inspection().derivation_relationships();
        let recovered = !query.completeness.is_complete();
        let relationships = match query.answer {
            QueryAnswer::Resolved(values) => values,
            QueryAnswer::Unsupported => {
                return Err(ModelQueryError::Unsupported(
                    "derivation relationships".into(),
                ))
            }
            QueryAnswer::Unresolved => {
                return Err(ModelQueryError::Unresolved(
                    "derivation relationships".into(),
                ))
            }
            QueryAnswer::Ambiguous(_) => {
                return Err(ModelQueryError::Ambiguous(
                    "derivation relationships".into(),
                ))
            }
            QueryAnswer::Recovery => {
                return Err(ModelQueryError::Unresolved(
                    "derivation relationships are in parser recovery".into(),
                ))
            }
            QueryAnswer::Incomplete => return Err(ModelQueryError::Incomplete),
        };
        let endpoint =
            |value: &OwnedEndpoint| -> Result<DerivationEndpointSummary, ModelQueryError> {
                Ok(match value {
                    OwnedEndpoint::Resolved(identity) => {
                        DerivationEndpointSummary::Resolved(self.summary(identity)?)
                    }
                    OwnedEndpoint::FeatureChain { path, authored } => {
                        DerivationEndpointSummary::FeatureChain {
                            path: path
                                .iter()
                                .map(|hop| self.summary(hop))
                                .collect::<Result<Vec<_>, _>>()?,
                            authored: authored.to_string(),
                        }
                    }
                    OwnedEndpoint::Ambiguous(values) => DerivationEndpointSummary::Ambiguous(
                        values
                            .iter()
                            .map(|value| self.summary(value))
                            .collect::<Result<Vec<_>, _>>()?,
                    ),
                    OwnedEndpoint::Unresolved => DerivationEndpointSummary::Unresolved,
                    OwnedEndpoint::Unsupported => DerivationEndpointSummary::Unsupported,
                })
            };
        let ends = |values: &[OwnedEndpoint]| -> Result<Vec<_>, ModelQueryError> {
            values.iter().map(endpoint).collect()
        };
        let values = relationships
            .iter()
            .map(|relationship| {
                Ok(DerivationRelationshipSummary {
                    semantic_id: self.token(relationship.identity),
                    original: ends(&relationship.original)?,
                    derived: ends(&relationship.derived)?,
                    unclassified: ends(&relationship.unclassified)?,
                    provenance: match relationship.provenance {
                        RelationshipProvenance::Authored => TypingProvenanceSummary::Authored,
                        RelationshipProvenance::Implied => TypingProvenanceSummary::Implied,
                    },
                    recovered,
                })
            })
            .collect::<Result<Vec<_>, ModelQueryError>>()?;
        self.enforce_limit(values.len())?;
        Ok(values)
    }

    pub fn satisfy_relationships(
        &self,
    ) -> Result<Vec<SatisfyRelationshipSummary>, ModelQueryError> {
        use sysml_query::resolved_slice::{
            QueryAnswer, SatisfyEndpoint as OwnedEndpoint, SatisfyPolarity as OwnedPolarity,
        };
        // `Recovered` and `UnsupportedWith` both carry every settled relationship of a
        // publication that is not complete; `recovered` reports that incompleteness to the
        // guest, exactly as the generic `outcome` helper below admits both for every other
        // query. Only a query with no values at all is an error.
        let query = self.model.inspection().satisfy_relationships();
        let recovered = !query.completeness.is_complete();
        let relationships = match query.answer {
            QueryAnswer::Resolved(values) => values,
            QueryAnswer::Unsupported => {
                return Err(ModelQueryError::Unsupported("satisfy relationships".into()))
            }
            QueryAnswer::Unresolved => {
                return Err(ModelQueryError::Unresolved("satisfy relationships".into()))
            }
            QueryAnswer::Ambiguous(_) => {
                return Err(ModelQueryError::Ambiguous("satisfy relationships".into()))
            }
            QueryAnswer::Recovery => {
                return Err(ModelQueryError::Unresolved(
                    "satisfy relationships are in parser recovery".into(),
                ))
            }
            QueryAnswer::Incomplete => return Err(ModelQueryError::Incomplete),
        };
        let endpoint = |value: &OwnedEndpoint| -> Result<SatisfyEndpointSummary, ModelQueryError> {
            Ok(match value {
                OwnedEndpoint::Resolved(identity) => {
                    SatisfyEndpointSummary::Resolved(self.summary(identity)?)
                }
                OwnedEndpoint::FeatureChain { path, authored } => {
                    SatisfyEndpointSummary::FeatureChain {
                        path: path
                            .iter()
                            .map(|hop| self.summary(hop))
                            .collect::<Result<Vec<_>, _>>()?,
                        authored: authored.to_string(),
                    }
                }
                OwnedEndpoint::Ambiguous(values) => SatisfyEndpointSummary::Ambiguous(
                    values
                        .iter()
                        .map(|value| self.summary(value))
                        .collect::<Result<Vec<_>, _>>()?,
                ),
                OwnedEndpoint::Unresolved => SatisfyEndpointSummary::Unresolved,
                OwnedEndpoint::Unsupported => SatisfyEndpointSummary::Unsupported,
            })
        };
        let values = relationships
            .iter()
            .map(|relationship| {
                Ok(SatisfyRelationshipSummary {
                    semantic_id: self.token(relationship.identity),
                    requirement: endpoint(&relationship.requirement)?,
                    satisfying_element: endpoint(&relationship.satisfying_element)?,
                    polarity: match relationship.polarity {
                        OwnedPolarity::Satisfied => SatisfyPolaritySummary::Satisfied,
                        OwnedPolarity::NotSatisfied => SatisfyPolaritySummary::NotSatisfied,
                    },
                    provenance: match relationship.provenance {
                        RelationshipProvenance::Authored => TypingProvenanceSummary::Authored,
                        RelationshipProvenance::Implied => TypingProvenanceSummary::Implied,
                    },
                    recovered,
                })
            })
            .collect::<Result<Vec<_>, ModelQueryError>>()?;
        self.enforce_limit(values.len())?;
        Ok(values)
    }

    pub fn requirement_verifications(
        &self,
    ) -> Result<Vec<RequirementVerificationSummary>, ModelQueryError> {
        use sysml_query::resolved_slice::{
            QueryAnswer, VerificationOutcome as OwnedOutcome,
            VerificationRequirement as OwnedRequirement,
        };
        let query = self.model.inspection().requirement_verifications();
        let recovered = !query.completeness.is_complete();
        let relationships = match query.answer {
            QueryAnswer::Resolved(values) => values,
            QueryAnswer::Unsupported => {
                return Err(ModelQueryError::Unsupported(
                    "requirement verifications".into(),
                ))
            }
            QueryAnswer::Unresolved | QueryAnswer::Recovery => {
                return Err(ModelQueryError::Unresolved(
                    "requirement verifications".into(),
                ))
            }
            QueryAnswer::Ambiguous(_) => {
                return Err(ModelQueryError::Ambiguous(
                    "requirement verifications".into(),
                ))
            }
            QueryAnswer::Incomplete => return Err(ModelQueryError::Incomplete),
        };
        let endpoint =
            |value: &OwnedRequirement| -> Result<VerificationRequirementSummary, ModelQueryError> {
                Ok(match value {
                    OwnedRequirement::Resolved(identity) => {
                        VerificationRequirementSummary::Resolved(self.summary(identity)?)
                    }
                    OwnedRequirement::Ambiguous(values) => {
                        VerificationRequirementSummary::Ambiguous(
                            values
                                .iter()
                                .map(|v| self.summary(v))
                                .collect::<Result<Vec<_>, _>>()?,
                        )
                    }
                    OwnedRequirement::Unresolved => VerificationRequirementSummary::Unresolved,
                    OwnedRequirement::Unsupported => VerificationRequirementSummary::Unsupported,
                })
            };
        let values = relationships
            .iter()
            .map(|value| {
                Ok(RequirementVerificationSummary {
                    semantic_id: self.token(value.identity),
                    verification_case: self.summary(value.verification_case)?,
                    requirement: endpoint(&value.requirement)?,
                    provenance: match value.provenance {
                        RelationshipProvenance::Authored => TypingProvenanceSummary::Authored,
                        RelationshipProvenance::Implied => TypingProvenanceSummary::Implied,
                    },
                    outcome: match value.outcome {
                        OwnedOutcome::Unsupported => VerificationOutcomeSummary::Unsupported,
                    },
                    recovered,
                })
            })
            .collect::<Result<Vec<_>, ModelQueryError>>()?;
        self.enforce_limit(values.len())?;
        Ok(values)
    }

    pub fn effective_features(&self, handle: &str) -> Result<Vec<ElementSummary>, ModelQueryError> {
        let identity = self.resolve_handle(handle)?;
        let features = outcome(
            self.model.inspection().effective_features(identity),
            "effective features",
        )?;
        let values = features
            .iter()
            .map(|feature| self.summary(feature.identity))
            .collect::<Result<Vec<_>, _>>()?;
        self.enforce_limit(values.len())?;
        Ok(values)
    }

    /// Catalogs authored standard view usages from the immutable typing facts. Presentation
    /// clients use this to offer only diagram kinds actually authored in a document.
    pub fn diagram_views(&self) -> Result<Vec<DiagramViewSummary>, ModelQueryError> {
        let catalog = outcome(self.model.diagrams().catalog(), "diagram view catalog")?;
        let mut values = catalog
            .iter()
            .map(|entry| {
                // One handle per (view, kind). It also resolves to the view element, as an element
                // handle does.
                let handle = diagram_handle(&self.token(entry.semantic_id), entry.kind);
                self.handles
                    .lock()
                    .expect("generator handle index poisoned")
                    .insert(handle.clone(), entry.semantic_id);
                self.diagram_handle_kinds
                    .lock()
                    .expect("generator handle index poisoned")
                    .insert(handle.clone(), entry.kind);
                Ok(DiagramViewSummary {
                    handle,
                    kind: diagram_kind(entry.kind),
                    reference: self.diagram_reference(entry.semantic_id)?,
                    name: self
                        .model
                        .diagrams()
                        .view_name(entry.semantic_id)
                        .unwrap_or_default()
                        .to_owned(),
                    source: source_reference(
                        &entry.source,
                        self.model
                            .document_identity(entry.source.document)
                            .unwrap_or_default(),
                    ),
                })
            })
            .collect::<Result<Vec<_>, ModelQueryError>>()?;
        values.sort_by(|a, b| {
            a.name
                .cmp(&b.name)
                .then_with(|| a.source.uri.cmp(&b.source.uri))
        });
        self.enforce_limit(values.len())?;
        Ok(values)
    }

    /// The default views a host offers beside the authored catalog: one General View of each
    /// workspace document, which no element declares. They are not part of `diagram_views`, the
    /// catalog generators see, because their handles name no element: `element` and the other
    /// element queries do not accept them. `diagram_view` projects them. In document order.
    pub fn default_diagram_views(&self) -> Result<Vec<DiagramViewSummary>, ModelQueryError> {
        let defaults = outcome(
            self.model.diagrams().default_views(),
            "default diagram views",
        )?;
        let mut values = Vec::new();
        for view in defaults.iter() {
            // The handle is derived from the document's identity; without one there is nothing
            // to tell two such views apart, so neither is offered.
            let Some(document) = self.model.document_identity(view.source.document) else {
                continue;
            };
            let handle = default_view_handle(document, view.kind);
            self.default_view_handles
                .lock()
                .expect("generator handle index poisoned")
                .insert(handle.clone(), (view.source.document, view.kind));
            values.push(self.default_view_summary(handle, view));
        }
        values.sort_by(|a, b| a.source.uri.cmp(&b.source.uri));
        self.enforce_limit(values.len())?;
        Ok(values)
    }

    /// The authored views the catalog leaves out because no standard view definition types them,
    /// by name.
    pub fn nonstandard_diagram_views(
        &self,
    ) -> Result<Vec<NonstandardViewSummary>, ModelQueryError> {
        let views = outcome(
            self.model.diagrams().nonstandard_views(),
            "nonstandard diagram views",
        )?;
        let mut values = views
            .iter()
            .map(|view| {
                let owner = self
                    .by_identity
                    .get(&view.semantic_id)
                    .and_then(|registered| registered.entry.owner)
                    .and_then(|owner| self.model.qualified_name(owner))
                    .map(str::to_owned);
                Ok(NonstandardViewSummary {
                    reference: self.diagram_reference(view.semantic_id)?,
                    name: self
                        .model
                        .diagrams()
                        .view_name(view.semantic_id)
                        .unwrap_or_default()
                        .to_owned(),
                    namespace: owner,
                    source: source_reference(
                        &view.source,
                        self.model
                            .document_identity(view.source.document)
                            .unwrap_or_default(),
                    ),
                    definitions: view
                        .definitions
                        .iter()
                        .filter_map(|definition| self.model.qualified_name(*definition))
                        .map(str::to_owned)
                        .collect(),
                })
            })
            .collect::<Result<Vec<_>, ModelQueryError>>()?;
        values.sort_by(|a, b| {
            a.name
                .cmp(&b.name)
                .then_with(|| a.source.uri.cmp(&b.source.uri))
        });
        self.enforce_limit(values.len())?;
        Ok(values)
    }

    pub fn diagram_view(&self, handle: &str) -> Result<DiagramViewProjection, ModelQueryError> {
        self.diagram_view_expanding(handle, &[])
    }

    /// The nodes of catalog view `handle`, as the rendered product carries them.
    pub fn diagram_nodes(&self, handle: &str) -> Result<Vec<DiagramNodeAddress>, ModelQueryError> {
        Ok(self
            .semantic_view(handle)?
            .elements
            .iter()
            .map(|element| DiagramNodeAddress {
                presentation_key: diagram_presentation_key(&element.occurrence_id),
                path: element.occurrence_id.semantic_path.clone(),
            })
            .collect())
    }

    /// The readable keys a saved layout of catalog view `handle` uses for its nodes, by
    /// presentation key: the qualified name of the node's view root, then the name of each
    /// element along its occurrence path, `/`-separated (`Plant::drive/engine/output`). Unlike a
    /// presentation key, which hashes document identities, it is the same on every machine. A
    /// node with an unnamed element on its path, or whose key another node shares, has none.
    pub fn diagram_layout_keys(
        &self,
        handle: &str,
    ) -> Result<BTreeMap<String, String>, ModelQueryError> {
        let mut keys = BTreeMap::<String, Vec<String>>::new();
        for element in self.semantic_view(handle)?.elements.iter() {
            let path = &element.occurrence_id.semantic_path;
            let key = path.split_first().and_then(|(root, rest)| {
                let mut key = self.model.qualified_name(*root)?.to_owned();
                for segment in rest {
                    key.push('/');
                    key.push_str(self.model.symbol_name(*segment)?);
                }
                Some(key)
            });
            if let Some(key) = key {
                keys.entry(key)
                    .or_default()
                    .push(diagram_presentation_key(&element.occurrence_id));
            }
        }
        Ok(keys
            .into_iter()
            .filter_map(|(key, nodes)| match nodes.as_slice() {
                [node] => Some((node.clone(), key)),
                _ => None,
            })
            .collect())
    }

    /// The document that declares catalog view `handle` and the key its saved layout is filed
    /// under in that document's layout: the view's qualified name, or `default:` and the view
    /// kind for a default view.
    pub fn diagram_view_layout_source(
        &self,
        handle: &str,
    ) -> Result<(String, String), ModelQueryError> {
        if let Some((document, kind)) = self.default_view(handle) {
            let document = self
                .model
                .document_identity(document)
                .ok_or_else(|| ModelQueryError::Unresolved("the view's document".into()))?;
            return Ok((
                document.to_owned(),
                format!("default:{}", default_view_layout_name(diagram_kind(kind))),
            ));
        }
        let view = self.resolve_handle(handle)?;
        let entry = self
            .by_identity
            .get(&view)
            .ok_or_else(|| ModelQueryError::Unresolved("the view is absent".into()))?;
        let document = self
            .model
            .document_identity(entry.entry.location.document)
            .ok_or_else(|| ModelQueryError::Unresolved("the view's document".into()))?;
        let name = self
            .model
            .qualified_name(view)
            .ok_or_else(|| ModelQueryError::Unresolved("the view has no qualified name".into()))?;
        Ok((document.to_owned(), name.to_owned()))
    }

    /// The semantic projection of catalog view `handle`, projected once while it stays among the
    /// views most recently asked about.
    fn semantic_view(
        &self,
        handle: &str,
    ) -> Result<Arc<sysml_query::resolved_slice::DiagramViewProjection>, ModelQueryError> {
        let cached = |views: &Vec<(String, Arc<_>)>| {
            views
                .iter()
                .find(|(candidate, _)| candidate == handle)
                .map(|(_, view)| Arc::clone(view))
        };
        if let Some(view) = cached(&self.semantic_views.lock().expect("view cache poisoned")) {
            return Ok(view);
        }
        // Projected outside the lock, so other views stay available meanwhile.
        let view = Arc::new(self.project_semantic_view(handle)?);
        let mut views = self.semantic_views.lock().expect("view cache poisoned");
        if let Some(view) = cached(&views) {
            return Ok(view);
        }
        if views.len() >= SEMANTIC_VIEW_CACHE {
            views.remove(0);
        }
        views.push((handle.to_owned(), Arc::clone(&view)));
        Ok(view)
    }

    /// The semantic projection of catalog view `handle`, as its diagram kind projects it.
    fn project_semantic_view(
        &self,
        handle: &str,
    ) -> Result<sysml_query::resolved_slice::DiagramViewProjection, ModelQueryError> {
        if let Some((document, kind)) = self.default_view(handle) {
            return outcome(
                self.model.diagrams().default_view(document, kind),
                "default diagram view",
            );
        }
        let kind = self
            .diagram_handle_kinds
            .lock()
            .expect("generator handle index poisoned")
            .get(handle)
            .copied()
            .ok_or_else(|| ModelQueryError::UnknownHandle(handle.to_owned()))?;
        outcome(
            self.model
                .diagrams()
                .view_of_kind(self.resolve_handle(handle)?, kind),
            "diagram view",
        )
    }

    /// The view catalog view `handle` names in this generator's publication; `None` for a
    /// default view, which the model does not declare.
    pub fn diagram_view_identity(&self, handle: &str) -> Result<Option<SymbolId>, ModelQueryError> {
        if self.default_view(handle).is_some() {
            return Ok(None);
        }
        self.resolve_handle(handle).map(Some)
    }

    /// The document and kind of the default view `handle`, when it names one.
    fn default_view(
        &self,
        handle: &str,
    ) -> Option<(
        sysml_query::resolved_slice::DocumentId,
        sysml_query::resolved_slice::DiagramViewKind,
    )> {
        self.default_view_handles
            .lock()
            .expect("generator handle index poisoned")
            .get(handle)
            .copied()
    }

    /// The relationship matrix of catalog view `handle` in semantic terms: its rows and columns in
    /// the order the rendered grid lists them, and the relationships its cells show.
    pub fn diagram_matrix(&self, handle: &str) -> Result<DiagramMatrix, ModelQueryError> {
        use spec42_generator_protocol::{DiagramGridLayout, DiagramMatrixRows, DiagramRendering};
        let unsupported = || {
            ModelQueryError::Unsupported("the selected view is not a relationship matrix".into())
        };
        // Told from the semantic projection, so a view that is not a matrix is not projected
        // again for the product.
        let semantic = self.semantic_view(handle)?;
        if !matches!(
            semantic.rendering,
            Some(sysml_query::resolved_slice::DiagramRendering::Matrix { .. })
        ) {
            return Err(unsupported());
        }
        let projection = self.diagram_view(handle)?;
        let Some(DiagramRendering::Matrix { selection, .. }) = projection.rendering else {
            return Err(unsupported());
        };
        let DiagramViewMetadata::Grid {
            layout: DiagramGridLayout::RelationshipMatrix,
            rows,
            columns,
            cells,
        } = &projection.metadata
        else {
            return Err(unsupported());
        };
        let occurrences = semantic
            .elements
            .iter()
            .map(|element| {
                Ok((
                    self.diagram_occurrence(&element.occurrence_id)?,
                    element.semantic_id,
                ))
            })
            .collect::<Result<Vec<_>, ModelQueryError>>()?;
        let missing =
            || ModelQueryError::Unresolved("a matrix row or column is absent from the view".into());
        let identity = |occurrence: &DiagramOccurrenceIdentity| {
            occurrences
                .iter()
                .find(|(candidate, _)| candidate == occurrence)
                .map(|(_, identity)| *identity)
                .ok_or_else(missing)
        };
        let index = |axis: &[DiagramOccurrenceIdentity], occurrence| {
            axis.iter()
                .position(|candidate| candidate == occurrence)
                .ok_or_else(missing)
        };
        Ok(DiagramMatrix {
            relationship: selection.relationship,
            rows_are_targets: selection.rows == DiagramMatrixRows::Target,
            rows: rows.iter().map(identity).collect::<Result<_, _>>()?,
            columns: columns.iter().map(identity).collect::<Result<_, _>>()?,
            cells: cells
                .iter()
                .map(|cell| {
                    let edge = projection
                        .edges
                        .get(cell.edge as usize)
                        .ok_or_else(missing)?;
                    let DiagramEdgeKind::Relationship(kind) = edge.kind.clone() else {
                        return Err(missing());
                    };
                    Ok((
                        index(rows, &cell.row)?,
                        index(columns, &cell.column)?,
                        DiagramMatrixCellRelationship {
                            kind,
                            provenance: edge.provenance.clone(),
                            declaration: identity(&edge.origin_occurrence)?,
                        },
                    ))
                })
                .collect::<Result<_, _>>()?,
        })
    }

    /// The element table rows of catalog view `handle`, as this generator's publication projected
    /// them: what a row index or a row and column of the rendered table addresses.
    pub fn diagram_table_rows(
        &self,
        handle: &str,
    ) -> Result<Box<[sysml_query::resolved_slice::DiagramTableRow]>, ModelQueryError> {
        self.semantic_view(handle)?
            .element_table
            .as_ref()
            .map(|table| table.rows.clone())
            .ok_or_else(|| {
                ModelQueryError::Unsupported("the selected view has no element table".to_owned())
            })
    }

    /// The projection of the catalog view `handle`, with the browser branches whose row keys are
    /// in `expanded` loaded (keys as an earlier projection of the view published them). A browser
    /// otherwise loads its exposed roots and their members only. Other view kinds ignore it.
    pub fn diagram_view_expanding(
        &self,
        handle: &str,
        expanded: &[String],
    ) -> Result<DiagramViewProjection, ModelQueryError> {
        // A catalog or default view with nothing expanded is the semantic projection that edits
        // read, so the two share it.
        if expanded.is_empty()
            && (self.default_view(handle).is_some()
                || self
                    .diagram_handle_kinds
                    .lock()
                    .expect("generator handle index poisoned")
                    .contains_key(handle))
        {
            let projection = self.semantic_view(handle)?;
            return self.diagram_projection(handle, &projection);
        }
        if let Some((document, kind)) = self.default_view(handle) {
            let projection = outcome(
                self.model.diagrams().default_view(document, kind),
                "default diagram view",
            )?;
            return self.diagram_projection(handle, &projection);
        }
        let identity = self.resolve_handle(handle)?;
        let kind = self
            .diagram_handle_kinds
            .lock()
            .expect("generator handle index poisoned")
            .get(handle)
            .copied();
        let is_expanded = |key: &str| expanded.iter().any(|expanded| expanded == key);
        // A catalog handle projects its catalogued kind; any other view handle (a state-transition
        // view's, an element's) projects the view's first kind.
        let projection = outcome(
            self.model
                .diagrams()
                .view_expanding(identity, kind, &is_expanded),
            "diagram view",
        )?;
        self.diagram_projection(handle, &projection)
    }

    /// The summary of a default view, which no element authors: its reference names the document
    /// it is offered for, and its source spans the members it exposes.
    fn default_view_summary(
        &self,
        handle: String,
        view: &sysml_query::resolved_slice::DiagramDefaultView,
    ) -> DiagramViewSummary {
        let document = self
            .model
            .document_identity(view.source.document)
            .unwrap_or_default();
        DiagramViewSummary {
            handle,
            reference: DiagramSemanticReference::DefaultView {
                document: document.to_owned(),
            },
            kind: diagram_kind(view.kind),
            name: default_view_name(view.kind).to_owned(),
            source: source_reference(&view.source, document),
        }
    }

    fn diagram_projection(
        &self,
        handle: &str,
        projection: &sysml_query::resolved_slice::DiagramViewProjection,
    ) -> Result<DiagramViewProjection, ModelQueryError> {
        let view = match &projection.view {
            DiagramProjectedView::Authored(entry) => DiagramViewSummary {
                handle: handle.to_owned(),
                reference: self.diagram_reference(entry.semantic_id)?,
                kind: diagram_kind(entry.kind),
                name: self
                    .model
                    .diagrams()
                    .view_name(entry.semantic_id)
                    .unwrap_or_default()
                    .to_owned(),
                source: source_reference(
                    &entry.source,
                    self.model
                        .document_identity(entry.source.document)
                        .unwrap_or_default(),
                ),
            },
            DiagramProjectedView::Default(view) => {
                self.default_view_summary(handle.to_owned(), view)
            }
        };
        let elements = projection
            .elements
            .iter()
            .map(|element| Ok(DiagramElement {
                presentation_key: diagram_presentation_key(&element.occurrence_id),
                occurrence: self.diagram_occurrence(&element.occurrence_id)?,
                reference: self
                    .diagram_reference(element.semantic_id)
                    .expect("published diagram element"),
                metaclass: api_metaclass(element.kind),
                notation_role: diagram_notation_role(element.kind),
                name: element.name.as_deref().map(str::to_owned),
                typing: match &element.typing {
                    sysml_query::resolved_slice::DiagramElementTyping::Absent => spec42_generator_protocol::DiagramElementTyping::Absent,
                    sysml_query::resolved_slice::DiagramElementTyping::Resolved(targets) => spec42_generator_protocol::DiagramElementTyping::Resolved(targets.iter().map(|target| {
                        let target_entry = self.by_identity.get(target).ok_or_else(|| ModelQueryError::Unresolved("diagram typing target is absent from the publication".into()))?;
                        Ok(spec42_generator_protocol::DiagramElementType { reference: self.diagram_reference(*target)?, label: display_label(&self.model, &target_entry.entry) })
                    }).collect::<Result<Vec<_>, ModelQueryError>>()?),
                    sysml_query::resolved_slice::DiagramElementTyping::Partial(targets) => spec42_generator_protocol::DiagramElementTyping::Partial(targets.iter().map(|target| {
                        let target_entry = self.by_identity.get(target).ok_or_else(|| ModelQueryError::Unresolved("diagram typing target is absent from the publication".into()))?;
                        Ok(spec42_generator_protocol::DiagramElementType { reference: self.diagram_reference(*target)?, label: display_label(&self.model, &target_entry.entry) })
                    }).collect::<Result<Vec<_>, ModelQueryError>>()?),
                    sysml_query::resolved_slice::DiagramElementTyping::Ambiguous(targets) => spec42_generator_protocol::DiagramElementTyping::Ambiguous(targets.iter().map(|target| self.diagram_reference(*target)).collect::<Result<Vec<_>, _>>()?),
                    sysml_query::resolved_slice::DiagramElementTyping::Unresolved => spec42_generator_protocol::DiagramElementTyping::Unresolved,
                    sysml_query::resolved_slice::DiagramElementTyping::Unsupported => spec42_generator_protocol::DiagramElementTyping::Unsupported,
                    sysml_query::resolved_slice::DiagramElementTyping::Recovery => spec42_generator_protocol::DiagramElementTyping::Recovery,
                    sysml_query::resolved_slice::DiagramElementTyping::Incomplete => spec42_generator_protocol::DiagramElementTyping::Incomplete,
                },
                owner: element
                    .owner
                    .as_ref()
                    .map(|owner| self.diagram_occurrence(owner))
                    .transpose()?,
                source: source_reference(&element.source, self.model.document_identity(element.source.document).unwrap_or_default()),
                multiplicity: diagram_multiplicity(element.multiplicity),
                compartments: element.compartments.iter().map(|compartment| {
                    Ok(DiagramCompartment {
                        kind: match compartment.kind {
                            sysml_query::resolved_slice::DiagramCompartmentKind::Attributes => DiagramCompartmentKind::Attributes,
                            sysml_query::resolved_slice::DiagramCompartmentKind::Parts => DiagramCompartmentKind::Parts,
                            sysml_query::resolved_slice::DiagramCompartmentKind::Ports => DiagramCompartmentKind::Ports,
                            sysml_query::resolved_slice::DiagramCompartmentKind::Items => DiagramCompartmentKind::Items,
                            sysml_query::resolved_slice::DiagramCompartmentKind::Constraints => DiagramCompartmentKind::Constraints,
                            sysml_query::resolved_slice::DiagramCompartmentKind::Requirements => DiagramCompartmentKind::Requirements,
                            sysml_query::resolved_slice::DiagramCompartmentKind::Actions => DiagramCompartmentKind::Actions,
                            sysml_query::resolved_slice::DiagramCompartmentKind::States => DiagramCompartmentKind::States,
                            sysml_query::resolved_slice::DiagramCompartmentKind::Calculations => DiagramCompartmentKind::Calculations,
                            sysml_query::resolved_slice::DiagramCompartmentKind::Connections => DiagramCompartmentKind::Connections,
                            sysml_query::resolved_slice::DiagramCompartmentKind::Interfaces => DiagramCompartmentKind::Interfaces,
                            sysml_query::resolved_slice::DiagramCompartmentKind::Occurrences => DiagramCompartmentKind::Occurrences,
                        },
                        provenance: match compartment.provenance {
                            sysml_query::resolved_slice::DiagramCompartmentProvenance::Direct => DiagramCompartmentProvenance::Direct,
                            sysml_query::resolved_slice::DiagramCompartmentProvenance::Inherited => DiagramCompartmentProvenance::Inherited,
                        },
                        members: compartment.members.iter().map(|member| self.diagram_occurrence(member)).collect::<Result<Vec<_>, _>>()?,
                    })
                }).collect::<Result<Vec<_>, ModelQueryError>>()?,
                direction: element.direction.map(|direction| match direction {
                    sysml_query::resolved_slice::FeatureDirection::In => "in",
                    sysml_query::resolved_slice::FeatureDirection::Out => "out",
                    sysml_query::resolved_slice::FeatureDirection::InOut => "inout",
                }.to_owned()),
                conjugated: element.conjugated,
                required_constraint_text: element.required_constraint_text.as_deref().map(str::to_owned),
                objective_text: element.objective_text.as_deref().map(str::to_owned),
                documentation: element.documentation.as_deref().map(str::to_owned),
                action_text: element.action_text.as_deref().map(str::to_owned),
                state_subaction: element.state_subaction.map(|kind| match kind {
                    sysml_query::resolved_slice::StateSubactionKind::Entry => "entry",
                    sysml_query::resolved_slice::StateSubactionKind::Do => "do",
                    sysml_query::resolved_slice::StateSubactionKind::Exit => "exit",
                }.to_owned()),
                succession_guard: element.succession_guard.as_ref().map(|guard| match guard {
                    sysml_query::resolved_slice::DiagramSuccessionGuard::Condition(text) => text.to_string(),
                    sysml_query::resolved_slice::DiagramSuccessionGuard::Else => "else".to_owned(),
                }),
                feature_direction: element.feature_direction.map(|direction| match direction {
                    sysml_query::resolved_slice::FeatureDirection::In => "in",
                    sysml_query::resolved_slice::FeatureDirection::Out => "out",
                    sysml_query::resolved_slice::FeatureDirection::InOut => "inout",
                }.to_owned()),
            }))
            .collect::<Result<Vec<_>, ModelQueryError>>()?;
        let relationships = projection
            .relationships
            .iter()
            .enumerate()
            .map(|(ordinal, relationship)| {
                let kind = spec42_generator_protocol::RelationshipKind::parse(
                    generator_relationship_kind(relationship.kind.name()),
                );
                Ok(DiagramRelationship {
                    reference: self.diagram_relationship_reference(
                        relationship.source_semantic_id,
                        kind.clone(),
                        ordinal,
                    )?,
                    source_element: self.diagram_reference(relationship.source_semantic_id)?,
                    source_occurrence: self.diagram_occurrence(&relationship.source)?,
                    kind,
                    target: match &relationship.target {
                        sysml_query::resolved_slice::DiagramRelationshipTarget::Resolved(
                            target,
                        ) => DiagramRelationshipTarget::Resolved(
                            self.diagram_relationship_endpoint(target)?,
                        ),
                        sysml_query::resolved_slice::DiagramRelationshipTarget::Ambiguous(
                            values,
                        ) => DiagramRelationshipTarget::Ambiguous(
                            values
                                .iter()
                                .map(|value| self.diagram_relationship_endpoint(value))
                                .collect::<Result<Vec<_>, _>>()?,
                        ),
                        sysml_query::resolved_slice::DiagramRelationshipTarget::Unresolved => {
                            DiagramRelationshipTarget::Unresolved
                        }
                        sysml_query::resolved_slice::DiagramRelationshipTarget::Unsupported => {
                            DiagramRelationshipTarget::Unsupported
                        }
                    },
                    provenance: relationship_provenance(relationship.provenance),
                    source: relationship.source_location.as_ref().map(|location| {
                        source_reference(
                            location,
                            self.model
                                .document_identity(location.document)
                                .unwrap_or_default(),
                        )
                    }),
                })
            })
            .collect::<Result<Vec<_>, ModelQueryError>>()?;
        let edges = projection
            .edges
            .iter()
            .enumerate()
            .map(|(ordinal, edge)| {
                let kind = match &edge.kind {
                    sysml_query::resolved_slice::DiagramEdgeKind::Containment => {
                        DiagramEdgeKind::Containment
                    }
                    sysml_query::resolved_slice::DiagramEdgeKind::Connector => {
                        DiagramEdgeKind::Connector
                    }
                    sysml_query::resolved_slice::DiagramEdgeKind::Flow => DiagramEdgeKind::Flow,
                    sysml_query::resolved_slice::DiagramEdgeKind::Succession => {
                        DiagramEdgeKind::Succession
                    }
                    sysml_query::resolved_slice::DiagramEdgeKind::Transition => {
                        DiagramEdgeKind::Transition
                    }
                    sysml_query::resolved_slice::DiagramEdgeKind::InitialState => {
                        DiagramEdgeKind::InitialState
                    }
                    sysml_query::resolved_slice::DiagramEdgeKind::Traceability(kind) => {
                        use spec42_generator_protocol::RelationshipKind as Wire;
                        use sysml_query::resolved_slice::DiagramTraceabilityKind as Owned;
                        DiagramEdgeKind::Relationship(match kind {
                            Owned::Satisfy => Wire::Satisfy,
                            Owned::NotSatisfy => Wire::NotSatisfy,
                            Owned::Verify => Wire::Verify,
                            Owned::Derivation => Wire::Derivation,
                        })
                    }
                    sysml_query::resolved_slice::DiagramEdgeKind::Relationship(kind) => {
                        DiagramEdgeKind::Relationship(
                            spec42_generator_protocol::RelationshipKind::parse(kind),
                        )
                    }
                };
                let reference_kind = match &kind {
                    DiagramEdgeKind::Containment => {
                        spec42_generator_protocol::RelationshipKind::Containment
                    }
                    DiagramEdgeKind::Connector => {
                        spec42_generator_protocol::RelationshipKind::Connection
                    }
                    DiagramEdgeKind::Flow => spec42_generator_protocol::RelationshipKind::Flow,
                    DiagramEdgeKind::Succession => {
                        spec42_generator_protocol::RelationshipKind::Succession
                    }
                    DiagramEdgeKind::Transition => {
                        spec42_generator_protocol::RelationshipKind::Transition
                    }
                    DiagramEdgeKind::InitialState => {
                        spec42_generator_protocol::RelationshipKind::InitialState
                    }
                    DiagramEdgeKind::Relationship(kind) => kind.clone(),
                };
                let origin_occurrence = projection
                    .elements
                    .get(edge.origin as usize)
                    .map(|element| &element.occurrence_id)
                    .ok_or(ModelQueryError::Incomplete)?;
                Ok(DiagramEdge {
                    reference: self.diagram_relationship_reference(
                        edge.source_semantic_id,
                        reference_kind,
                        ordinal,
                    )?,
                    source_element: self.diagram_reference(edge.source_semantic_id)?,
                    target_element: self.diagram_reference(edge.target_semantic_id)?,
                    source_occurrence: self.diagram_occurrence(&edge.source)?,
                    target_occurrence: self.diagram_occurrence(&edge.target)?,
                    origin_occurrence: self.diagram_occurrence(origin_occurrence)?,
                    kind,
                    provenance: relationship_provenance(edge.provenance),
                    source: edge.source_location.as_ref().map(|location| {
                        source_reference(
                            location,
                            self.model
                                .document_identity(location.document)
                                .unwrap_or_default(),
                        )
                    }),
                })
            })
            .collect::<Result<Vec<_>, ModelQueryError>>()?;
        let roots = projection
            .exposed_roots
            .iter()
            .cloned()
            .map(|root| {
                let occurrence = self.model.diagrams().root_occurrence(root).ok_or_else(|| {
                    ModelQueryError::Unresolved(
                        "exposed diagram root is absent from the publication".into(),
                    )
                })?;
                self.diagram_occurrence(&occurrence)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let reasons = projection
            .incomplete_reasons
            .iter()
            .cloned()
            .map(|reason| self.diagram_incomplete_reason(reason))
            .collect::<Result<Vec<_>, _>>()?;
        let scene_feature =
            |feature: &sysml_query::resolved_slice::DiagramTransitionFeature| match feature {
                sysml_query::resolved_slice::DiagramTransitionFeature::Absent => {
                    ProjectionFeature::Absent
                }
                sysml_query::resolved_slice::DiagramTransitionFeature::Resolved {
                    label,
                    source,
                    ..
                } => ProjectionFeature::Supported {
                    label: label.to_string(),
                    source: source_reference(
                        source,
                        self.model
                            .document_identity(source.document)
                            .unwrap_or_default(),
                    ),
                },
                sysml_query::resolved_slice::DiagramTransitionFeature::Unresolved => {
                    ProjectionFeature::Unresolved
                }
                sysml_query::resolved_slice::DiagramTransitionFeature::Ambiguous => {
                    ProjectionFeature::Ambiguous
                }
                sysml_query::resolved_slice::DiagramTransitionFeature::Unsupported => {
                    ProjectionFeature::Unsupported {
                        reason: unsupported("scene-feature", "the semantic feature is unsupported"),
                    }
                }
            };
        let scene = match &projection.scene {
            sysml_query::resolved_slice::DiagramScene::General => DiagramScene::General,
            sysml_query::resolved_slice::DiagramScene::Interconnection => {
                DiagramScene::Interconnection
            }
            sysml_query::resolved_slice::DiagramScene::ActionFlow => DiagramScene::ActionFlow,
            sysml_query::resolved_slice::DiagramScene::Sequence(sequence) => {
                let endpoint = |value: &sysml_query::resolved_slice::DiagramSequenceEndpoint| {
                    Ok(match value {
                        sysml_query::resolved_slice::DiagramSequenceEndpoint::Resolved(value) => {
                            SequenceEndpoint::Resolved(self.diagram_occurrence(value)?)
                        }
                        sysml_query::resolved_slice::DiagramSequenceEndpoint::Ambiguous => {
                            SequenceEndpoint::Ambiguous
                        }
                        sysml_query::resolved_slice::DiagramSequenceEndpoint::Unresolved => {
                            SequenceEndpoint::Unresolved
                        }
                        sysml_query::resolved_slice::DiagramSequenceEndpoint::Unsupported => {
                            SequenceEndpoint::Unsupported
                        }
                        sysml_query::resolved_slice::DiagramSequenceEndpoint::OutsideLifeline => {
                            SequenceEndpoint::OutsideLifeline
                        }
                    })
                };
                DiagramScene::Sequence(SequenceScene {
                    lifelines: sequence
                        .lifelines
                        .iter()
                        .map(|value| self.diagram_occurrence(value))
                        .collect::<Result<Vec<_>, _>>()?,
                    messages: sequence
                        .messages
                        .iter()
                        .map(|message| {
                            let occurrence = projection
                                .elements
                                .get(message.origin as usize)
                                .ok_or(ModelQueryError::Incomplete)?
                                .occurrence_id
                                .clone();
                            Ok(SequenceMessage {
                                occurrence: self.diagram_occurrence(&occurrence)?,
                                label: message.label.as_deref().map(str::to_owned),
                                source: endpoint(&message.source)?,
                                target: endpoint(&message.target)?,
                                order: match message.order {
                                    sysml_query::resolved_slice::DiagramSequenceOrder::Resolved(
                                        order,
                                    ) => SequenceOrder::Resolved(order),
                                    sysml_query::resolved_slice::DiagramSequenceOrder::Cyclic => {
                                        SequenceOrder::Cyclic
                                    }
                                    sysml_query::resolved_slice::DiagramSequenceOrder::BlockedByCycle => SequenceOrder::BlockedByCycle,
                                },
                                provenance: relationship_provenance(message.provenance),
                                source_reference: source_reference(
                                    &message.source_location,
                                    self.model
                                        .document_identity(message.source_location.document)
                                        .unwrap_or_default(),
                                ),
                            })
                        })
                        .collect::<Result<Vec<_>, ModelQueryError>>()?,
                })
            }
            sysml_query::resolved_slice::DiagramScene::Browser => DiagramScene::Browser,
            sysml_query::resolved_slice::DiagramScene::Grid => DiagramScene::Grid,
            sysml_query::resolved_slice::DiagramScene::Geometry => DiagramScene::Geometry,
            sysml_query::resolved_slice::DiagramScene::StateTransition(state) => {
                let machine = state
                    .machine
                    .as_ref()
                    .map(|identity| {
                        let entry = self.by_identity.get(identity).ok_or_else(|| {
                            ModelQueryError::Unresolved(
                                "state-machine scene frame is absent from publication".into(),
                            )
                        })?;
                        Ok(StateMachineSummary {
                            semantic_id: self.token(identity),
                            label: display_label(&self.model, &entry.entry),
                            source: source_reference(
                                &entry.entry.location,
                                self.model
                                    .document_identity(entry.entry.location.document)
                                    .unwrap_or_default(),
                            ),
                        })
                    })
                    .transpose()?;
                let vertices = state
                    .vertices
                    .iter()
                    .map(|vertex| StateTransitionNode {
                        semantic_id: self.token(vertex.semantic_id),
                        label: self
                            .model
                            .symbol_name(vertex.semantic_id)
                            .unwrap_or_default()
                            .to_owned(),
                        kind: match vertex.kind {
                            sysml_query::resolved_slice::DiagramStateVertexKind::Initial => {
                                StateTransitionNodeKind::Initial
                            }
                            sysml_query::resolved_slice::DiagramStateVertexKind::State => {
                                StateTransitionNodeKind::State
                            }
                            sysml_query::resolved_slice::DiagramStateVertexKind::Final => {
                                StateTransitionNodeKind::Final
                            }
                        },
                        source: source_reference(
                            &vertex.source,
                            self.model
                                .document_identity(vertex.source.document)
                                .unwrap_or_default(),
                        ),
                    })
                    .collect();
                let transitions = state
                    .transitions
                    .iter()
                    .map(|transition| StateTransitionEdge {
                        semantic_id: projection
                            .transition_scene_id(transition)
                            .unwrap_or_default(),
                        label: transition.label.as_deref().map(str::to_owned),
                        source: self.token(transition.source),
                        target: self.token(transition.target),
                        trigger: match &transition.trigger {
                            sysml_query::resolved_slice::DiagramTransitionFeature::Absent => {
                                TransitionTrigger::None
                            }
                            sysml_query::resolved_slice::DiagramTransitionFeature::Resolved {
                                label,
                                target,
                                source,
                            } => TransitionTrigger::Accept {
                                label: label.to_string(),
                                target: Some(ElementIdentity {
                                    semantic_id: self.token(target),
                                    label: label.to_string(),
                                }),
                                source: source_reference(
                                    source,
                                    self.model
                                        .document_identity(source.document)
                                        .unwrap_or_default(),
                                ),
                            },
                            sysml_query::resolved_slice::DiagramTransitionFeature::Unresolved => {
                                TransitionTrigger::Unresolved
                            }
                            sysml_query::resolved_slice::DiagramTransitionFeature::Ambiguous => {
                                TransitionTrigger::Ambiguous
                            }
                            sysml_query::resolved_slice::DiagramTransitionFeature::Unsupported => {
                                TransitionTrigger::Unsupported {
                                    reason: unsupported(
                                        "trigger",
                                        "the transition trigger is unsupported",
                                    ),
                                }
                            }
                        },
                        guard: scene_feature(&transition.guard),
                        effect: scene_feature(&transition.effect),
                        provenance: relationship_provenance(transition.provenance),
                        source_reference: source_reference(
                            &transition.source_location,
                            self.model
                                .document_identity(transition.source_location.document)
                                .unwrap_or_default(),
                        ),
                    })
                    .collect();
                DiagramScene::StateTransition(StateTransitionScene {
                    machine,
                    vertices,
                    transitions,
                })
            }
        };
        let browser_rows = projection
            .elements
            .iter()
            .filter_map(|element| element.browser_row.map(|row| (element, row)))
            .map(|(element, row)| {
                Ok(DiagramBrowserRow {
                    occurrence: self.diagram_occurrence(&element.occurrence_id)?,
                    key: element.occurrence_id.stable_key().to_owned(),
                    membership: match row.membership {
                        sysml_query::resolved_slice::DiagramMembership::Owned => {
                            DiagramMembership::Owned
                        }
                        sysml_query::resolved_slice::DiagramMembership::Inherited => {
                            DiagramMembership::Inherited
                        }
                    },
                    members: match row.members {
                        sysml_query::resolved_slice::DiagramBrowserMembers::None => {
                            DiagramBrowserMembers::None
                        }
                        sysml_query::resolved_slice::DiagramBrowserMembers::Loaded => {
                            DiagramBrowserMembers::Loaded
                        }
                        sysml_query::resolved_slice::DiagramBrowserMembers::Unloaded => {
                            DiagramBrowserMembers::Unloaded
                        }
                    },
                })
            })
            .collect::<Result<Vec<_>, ModelQueryError>>()?;
        let element_type = |target: &SymbolId| -> Result<DiagramElementType, ModelQueryError> {
            let target_entry = self.by_identity.get(target).ok_or_else(|| {
                ModelQueryError::Unresolved(
                    "diagram port family type is absent from the publication".into(),
                )
            })?;
            Ok(DiagramElementType {
                reference: self.diagram_reference(*target)?,
                label: display_label(&self.model, &target_entry.entry),
            })
        };
        let port_families = projection
            .port_families
            .iter()
            .map(|family| {
                Ok(DiagramPortFamily {
                    general: family
                        .general
                        .iter()
                        .map(element_type)
                        .collect::<Result<_, _>>()?,
                    types: family
                        .types
                        .iter()
                        .map(element_type)
                        .collect::<Result<_, _>>()?,
                    connectors: family
                        .connectors
                        .iter()
                        .map(|occurrence| self.diagram_occurrence(occurrence))
                        .collect::<Result<_, _>>()?,
                })
            })
            .collect::<Result<Vec<_>, ModelQueryError>>()?;
        let rendering = projection
            .rendering
            .clone()
            .map(|rendering| self.diagram_rendering(rendering))
            .transpose()?;
        let interconnection_metadata = (view.kind == DiagramViewKind::GeneralView
            && matches!(
                rendering,
                Some(spec42_generator_protocol::DiagramRendering::Supported {
                    kind: spec42_generator_protocol::DiagramRenderingKind::InterconnectionDiagram,
                    ..
                })
            ))
        .then(|| {
            diagram_metadata(
                DiagramViewKind::InterconnectionView,
                &roots,
                &elements,
                &relationships,
                &edges,
                &scene,
                Vec::new(),
                port_families.clone(),
            )
        });
        let metadata =
            if let Some(spec42_generator_protocol::DiagramRendering::Matrix { selection, .. }) =
                &rendering
            {
                grid_metadata(&roots, &elements, &edges, Some(*selection))
            } else {
                diagram_metadata(
                    view.kind,
                    &roots,
                    &elements,
                    &relationships,
                    &edges,
                    &scene,
                    browser_rows,
                    port_families,
                )
            };
        Ok(DiagramViewProjection {
            schema_version: 3,
            model_digest: self.model_digest.clone(),
            view,
            completeness: if reasons.is_empty() {
                ProjectionCompleteness::Complete
            } else {
                ProjectionCompleteness::Incomplete {
                    reasons: reasons
                        .iter()
                        .map(|reason| unsupported("diagram", &format!("{reason:?}")))
                        .collect(),
                }
            },
            incomplete_reasons: reasons,
            exposed_roots: roots,
            elements,
            relationships,
            edges,
            metadata,
            scene,
            rendering,
            element_table: projection
                .element_table
                .clone()
                .map(|table| self.diagram_element_table(table))
                .transpose()?,
            textual_notation: projection
                .textual_fragments
                .as_deref()
                .map(|fragments| self.diagram_textual_notation(fragments))
                .transpose()?,
            interconnection_metadata,
        })
    }

    /// Catalog authored state-transition views whose type and single exposed machine are resolved.
    pub fn state_transition_views(
        &self,
    ) -> Result<Vec<StateTransitionViewSummary>, ModelQueryError> {
        let standard_view = self.standard_state_transition_view()?;
        let mut values = Vec::new();
        for registered in self.by_identity.values().filter(|value| {
            value.source == ElementSource::Workspace && value.entry.kind == ElementKind::ViewUsage
        }) {
            let types = outcome(
                self.model.types().direct_types(registered.entry.identity),
                "state-transition view typing",
            )?;
            if !types.iter().any(|ty| ty.symbol == standard_view) {
                continue;
            }
            let machine = self.exposed_machine(registered.entry.identity)?;
            values.push(self.view_summary(registered.entry.identity, machine)?);
        }
        values.sort_by(|a, b| a.semantic_id.cmp(&b.semantic_id));
        self.enforce_limit(values.len())?;
        Ok(values)
    }

    fn standard_state_transition_view(&self) -> Result<SymbolId, ModelQueryError> {
        let matches = self
            .by_identity
            .values()
            .filter(|entry| {
                entry.source == ElementSource::StandardLibrary
                    && entry.entry.kind == ElementKind::ViewDefinition
                    && entry.entry.name.as_deref() == Some("StateTransitionView")
            })
            .map(|entry| entry.entry.identity)
            .collect::<Vec<_>>();
        match matches.as_slice() {
            [identity] => Ok(*identity),
            [] => Err(ModelQueryError::Incomplete),
            _ => Err(ModelQueryError::Ambiguous(
                "standard library contains multiple StateTransitionView definitions".into(),
            )),
        }
    }

    pub fn state_transition_view(
        &self,
        handle: &str,
    ) -> Result<StateTransitionViewProjection, ModelQueryError> {
        let view_id = self.resolve_handle(handle)?;
        let view_entry = self
            .by_identity
            .get(&view_id)
            .ok_or_else(|| ModelQueryError::UnknownHandle(handle.to_owned()))?;
        if view_entry.entry.kind != ElementKind::ViewUsage {
            return Err(ModelQueryError::Unsupported(
                "selected element is not a view usage".into(),
            ));
        }
        let machine_id = self.exposed_machine(view_id)?;
        let machine_entry = self.by_identity.get(&machine_id).ok_or_else(|| {
            ModelQueryError::Unresolved("exposed state machine is absent from publication".into())
        })?;
        if machine_entry.entry.kind != ElementKind::StateDefinition {
            return Err(ModelQueryError::Unsupported(
                "state-transition view must expose one state definition".into(),
            ));
        }
        let view = self.view_summary(view_id, machine_id)?;
        let machine_inspection = self.inspection(machine_id, "state machine")?;
        let machine = StateMachineSummary {
            semantic_id: self.token(machine_id),
            label: display_label(&self.model, &machine_entry.entry),
            source: inspection_source(
                &machine_inspection,
                self.model
                    .document_identity(machine_inspection.location.document)
                    .unwrap_or_default(),
            ),
        };
        let children = self
            .by_identity
            .values()
            .filter(|entry| entry.entry.owner.as_ref() == Some(&machine_id))
            .collect::<Vec<_>>();
        let mut nodes = Vec::new();
        let mut transitions = Vec::new();
        for child in &children {
            let inspection = self.inspection(child.entry.identity, "state-machine member")?;
            match child.entry.kind {
                ElementKind::StateUsage | ElementKind::ExhibitStateUsage => {
                    nodes.push(StateTransitionNode {
                        semantic_id: self.token(child.entry.identity),
                        label: display_label(&self.model, &child.entry),
                        kind: StateTransitionNodeKind::State,
                        source: inspection_source(
                            &inspection,
                            self.model
                                .document_identity(inspection.location.document)
                                .unwrap_or_default(),
                        ),
                    })
                }
                ElementKind::SuccessionAsUsage => {
                    if let Some(target) = resolved_relationship(&inspection, "initialState")? {
                        let initial_id = format!("{}#initial", self.token(child.entry.identity));
                        nodes.push(StateTransitionNode {
                            semantic_id: initial_id.clone(),
                            label: String::new(),
                            kind: StateTransitionNodeKind::Initial,
                            source: inspection_source(
                                &inspection,
                                self.model
                                    .document_identity(inspection.location.document)
                                    .unwrap_or_default(),
                            ),
                        });
                        transitions.push(StateTransitionEdge {
                            semantic_id: format!("{}#edge", self.token(child.entry.identity)),
                            label: None,
                            source: initial_id,
                            target: self.token(target),
                            trigger: TransitionTrigger::None,
                            guard: ProjectionFeature::Absent,
                            effect: ProjectionFeature::Absent,
                            provenance: spec42_generator_protocol::RelationshipProvenance::Authored,
                            source_reference: inspection_source(
                                &inspection,
                                self.model
                                    .document_identity(inspection.location.document)
                                    .unwrap_or_default(),
                            ),
                        });
                    }
                }
                ElementKind::TransitionUsage => {
                    let source = resolved_relationship(&inspection, "transitionSource")?
                        .ok_or_else(|| ModelQueryError::Unresolved("transition source".into()))?;
                    let target = resolved_relationship(&inspection, "transitionTarget")?
                        .ok_or_else(|| ModelQueryError::Unresolved("transition target".into()))?;
                    let trigger = match resolved_relationship(&inspection, "transitionTrigger")? {
                        None => TransitionTrigger::None,
                        Some(trigger) => {
                            let target_entry = self.by_identity.get(&trigger).ok_or_else(|| {
                                ModelQueryError::Unresolved("transition trigger target".into())
                            })?;
                            TransitionTrigger::Accept {
                                label: display_label(&self.model, &target_entry.entry),
                                target: Some(ElementIdentity {
                                    semantic_id: self.token(trigger),
                                    label: display_label(&self.model, &target_entry.entry),
                                }),
                                source: inspection_source(
                                    &inspection,
                                    self.model
                                        .document_identity(inspection.location.document)
                                        .unwrap_or_default(),
                                ),
                            }
                        }
                    };
                    let has_guard = inspection
                        .relationships
                        .iter()
                        .any(|r| r.kind == "transitionGuard");
                    let has_effect = inspection
                        .relationships
                        .iter()
                        .any(|r| r.kind == "transitionEffect");
                    // SysML 7.18: a transition to the inherited `done` marks a final state.
                    let target_token = self.token(target);
                    if matches!(
                        self.model.qualified_name(target),
                        Some("States::StateAction::done" | "Actions::Action::done")
                    ) && !nodes.iter().any(|node| node.semantic_id == target_token)
                    {
                        nodes.push(StateTransitionNode {
                            semantic_id: target_token,
                            label: "done".to_owned(),
                            kind: StateTransitionNodeKind::Final,
                            source: inspection_source(
                                &inspection,
                                self.model
                                    .document_identity(inspection.location.document)
                                    .unwrap_or_default(),
                            ),
                        });
                    }
                    transitions.push(StateTransitionEdge {
                        semantic_id: self.token(child.entry.identity),
                        label: child.entry.name.as_deref().map(str::to_owned),
                        source: self.token(source),
                        target: self.token(target),
                        trigger,
                        guard: if has_guard {
                            ProjectionFeature::Unsupported {
                                reason: unsupported(
                                    "guard",
                                    "transition guards are outside projection schema v1",
                                ),
                            }
                        } else {
                            ProjectionFeature::Absent
                        },
                        effect: if has_effect {
                            ProjectionFeature::Unsupported {
                                reason: unsupported(
                                    "effect",
                                    "transition effects are outside projection schema v1",
                                ),
                            }
                        } else {
                            ProjectionFeature::Absent
                        },
                        provenance: spec42_generator_protocol::RelationshipProvenance::Authored,
                        source_reference: inspection_source(
                            &inspection,
                            self.model
                                .document_identity(inspection.location.document)
                                .unwrap_or_default(),
                        ),
                    });
                }
                _ => {}
            }
        }
        nodes.sort_by(|a, b| a.semantic_id.cmp(&b.semantic_id));
        transitions.sort_by(|a, b| a.semantic_id.cmp(&b.semantic_id));
        self.enforce_limit(nodes.len().saturating_add(transitions.len()))?;
        let mut reasons = Vec::new();
        for edge in &transitions {
            if matches!(edge.guard, ProjectionFeature::Unsupported { .. }) {
                reasons.push(unsupported(
                    "guard",
                    "transition guards are outside projection schema v1",
                ));
            }
            if matches!(edge.effect, ProjectionFeature::Unsupported { .. }) {
                reasons.push(unsupported(
                    "effect",
                    "transition effects are outside projection schema v1",
                ));
            }
        }
        Ok(StateTransitionViewProjection {
            schema_version: 1,
            model_digest: self.model_digest.clone(),
            view,
            machine,
            nodes,
            transitions,
            completeness: if reasons.is_empty() {
                ProjectionCompleteness::Complete
            } else {
                ProjectionCompleteness::Incomplete { reasons }
            },
        })
    }

    fn inspection(
        &self,
        identity: SymbolId,
        subject: &str,
    ) -> Result<sysml_query::resolved_slice::ElementInspection, ModelQueryError> {
        outcome(self.model.inspection().inspect(identity), subject)
    }

    fn exposed_machine(&self, view: SymbolId) -> Result<SymbolId, ModelQueryError> {
        let mut targets = Vec::new();
        for child in self
            .by_identity
            .values()
            .filter(|entry| entry.entry.owner == Some(view))
        {
            if child.entry.kind != ElementKind::Expose {
                continue;
            }
            let inspection = self.inspection(child.entry.identity, "view exposure")?;
            if let Some(target) = resolved_relationship(&inspection, "viewExpose")? {
                targets.push(target);
            }
        }
        match targets.as_slice() {
            [one] => Ok(*one),
            [] => Err(ModelQueryError::Unsupported(
                "state-transition view exposes no state machine".into(),
            )),
            _ => Err(ModelQueryError::Ambiguous(
                "state-transition view exposes multiple roots".into(),
            )),
        }
    }

    fn view_summary(
        &self,
        view: SymbolId,
        machine: SymbolId,
    ) -> Result<StateTransitionViewSummary, ModelQueryError> {
        let view_entry = &self.by_identity[&view].entry;
        let machine_entry = self
            .by_identity
            .get(&machine)
            .ok_or_else(|| ModelQueryError::Unresolved("exposed machine".into()))?;
        let inspection = self.inspection(view, "state-transition view")?;
        let handle = handle_from_semantic_id(&self.token(view));
        self.handles
            .lock()
            .expect("generator handle index poisoned")
            .insert(handle.clone(), view);
        Ok(StateTransitionViewSummary {
            handle,
            semantic_id: self.token(view),
            name: display_label(&self.model, view_entry),
            exposed_machine: StateMachineIdentity {
                semantic_id: self.token(machine),
                label: display_label(&self.model, &machine_entry.entry),
            },
            source: inspection_source(
                &inspection,
                self.model
                    .document_identity(inspection.location.document)
                    .unwrap_or_default(),
            ),
        })
    }

    fn diagram_reference(
        &self,
        identity: SymbolId,
    ) -> Result<DiagramSemanticReference, ModelQueryError> {
        let registered = self.by_identity.get(&identity).ok_or_else(|| {
            ModelQueryError::Unresolved(format!(
                "diagram reference target `{}` is absent from the publication",
                self.token(identity)
            ))
        })?;
        let source_domain = diagram_source_domain(registered.source);
        if registered.entry.name.is_some() {
            Ok(DiagramSemanticReference::Qualified {
                document: self
                    .model
                    .document_identity(registered.entry.location.document)
                    .unwrap_or_default()
                    .to_owned(),
                qualified_name: self
                    .model
                    .qualified_name(registered.entry.identity)
                    .unwrap_or_default()
                    .to_string(),
                source_domain,
            })
        } else {
            Ok(DiagramSemanticReference::SourceAnchor {
                document: self
                    .model
                    .document_identity(registered.entry.location.document)
                    .unwrap_or_default()
                    .to_owned(),
                owner_qualified_name: registered
                    .entry
                    .owner
                    .as_ref()
                    .and_then(|owner| self.by_identity.get(owner))
                    .map(|owner| {
                        self.model
                            .qualified_name(owner.entry.identity)
                            .unwrap_or_default()
                            .to_string()
                    }),
                metaclass: api_metaclass(registered.entry.kind),
                source_domain,
                range: protocol_source_range(registered.entry.declaration_range),
            })
        }
    }

    fn diagram_occurrence(
        &self,
        occurrence: &sysml_query::resolved_slice::DiagramOccurrenceIdentity,
    ) -> Result<DiagramOccurrenceIdentity, ModelQueryError> {
        Ok(DiagramOccurrenceIdentity {
            semantic_path: occurrence
                .semantic_path
                .iter()
                .map(|identity| self.diagram_reference(*identity))
                .collect::<Result<Vec<_>, _>>()?,
        })
    }

    fn diagram_relationship_endpoint(
        &self,
        endpoint: &sysml_query::resolved_slice::DiagramRelationshipEndpoint,
    ) -> Result<DiagramRelationshipEndpoint, ModelQueryError> {
        Ok(DiagramRelationshipEndpoint {
            reference: self.diagram_reference(endpoint.semantic_id)?,
            occurrence: match &endpoint.occurrence {
                sysml_query::resolved_slice::DiagramEndpointOccurrence::Resolved(value) => {
                    DiagramEndpointOccurrence::Resolved(self.diagram_occurrence(value)?)
                }
                sysml_query::resolved_slice::DiagramEndpointOccurrence::Ambiguous(values) => {
                    DiagramEndpointOccurrence::Ambiguous(
                        values
                            .iter()
                            .map(|value| self.diagram_occurrence(value))
                            .collect::<Result<Vec<_>, _>>()?,
                    )
                }
                sysml_query::resolved_slice::DiagramEndpointOccurrence::OutsideProjection => {
                    DiagramEndpointOccurrence::OutsideProjection
                }
            },
        })
    }

    fn diagram_relationship_reference(
        &self,
        source: SymbolId,
        relationship_kind: spec42_generator_protocol::RelationshipKind,
        ordinal: usize,
    ) -> Result<DiagramSemanticReference, ModelQueryError> {
        let registered = self.by_identity.get(&source).ok_or_else(|| {
            ModelQueryError::Unresolved("diagram relationship source is absent".into())
        })?;
        Ok(DiagramSemanticReference::Relationship {
            document: self
                .model
                .document_identity(registered.entry.location.document)
                .unwrap_or_default()
                .to_owned(),
            source_qualified_name: self
                .model
                .qualified_name(registered.entry.identity)
                .unwrap_or_default()
                .to_string(),
            relationship_kind,
            ordinal: u32::try_from(ordinal).map_err(|_| ModelQueryError::ResultLimit {
                actual: ordinal,
                limit: u32::MAX as usize,
            })?,
            source_domain: diagram_source_domain(registered.source),
        })
    }

    fn diagram_textual_notation(
        &self,
        fragments: &[sysml_query::resolved_slice::DiagramTextualFragment],
    ) -> Result<String, ModelQueryError> {
        use language_service::formatting::{format_document_text, FormatOptions};
        let mut excerpts = Vec::new();
        for fragment in fragments {
            // A fragment whose text this publication cannot slice is named, not dropped, and
            // never fails the view the rest of the notation can still show.
            let excerpt = self.textual_excerpt(fragment).unwrap_or_else(|| {
                format!(
                    "// The source text of an exposed element in {} is unavailable.",
                    self.model
                        .document_identity(fragment.source.document)
                        .unwrap_or("an unknown document")
                )
            });
            excerpts.push(excerpt);
        }
        Ok(format_document_text(
            &excerpts.join("\n\n"),
            FormatOptions {
                tab_size: 4,
                insert_spaces: true,
            },
        )
        .trim_end()
        .to_owned())
    }

    /// The authored text of one fragment, without its excluded members. An excluded member goes
    /// with the indentation before it and the line break after it, so it leaves no blank line.
    fn textual_excerpt(
        &self,
        fragment: &sysml_query::resolved_slice::DiagramTextualFragment,
    ) -> Option<String> {
        use language_service::text::position_to_byte_offset;
        let source = self.model.source_text(fragment.source.document)?;
        let offset = |position: sysml_query::resolved_slice::TextPosition| {
            position_to_byte_offset(source, position.line, position.character)
        };
        let bytes = source.as_bytes();
        let mut cursor = offset(fragment.source.range.start)?;
        let end = offset(fragment.source.range.end)?;
        let mut excerpt = String::new();
        for range in &fragment.excluded {
            let mut excluded_start = offset(range.start)?;
            let mut excluded_end = offset(range.end)?;
            let line_start = source[..excluded_start]
                .rfind('\n')
                .map_or(0, |newline| newline + 1);
            let rest_of_line = source[excluded_end..]
                .find('\n')
                .map_or(source.len(), |newline| excluded_end + newline);
            // A member on lines of its own takes those lines with it.
            if source[line_start..excluded_start].trim().is_empty()
                && source[excluded_end..rest_of_line].trim().is_empty()
            {
                excluded_start = line_start.max(cursor);
                excluded_end = (rest_of_line + 1).min(bytes.len()).min(end);
            }
            if cursor < excluded_start {
                excerpt.push_str(source.get(cursor..excluded_start)?);
            }
            cursor = cursor.max(excluded_end);
        }
        excerpt.push_str(source.get(cursor..end)?);
        Some(excerpt.trim().to_owned())
    }

    fn diagram_element_table(
        &self,
        table: sysml_query::resolved_slice::DiagramElementTable,
    ) -> Result<spec42_generator_protocol::DiagramElementTable, ModelQueryError> {
        use spec42_generator_protocol::{
            DiagramElementTable, DiagramTableColumn as Wire, DiagramTableRow,
        };
        use sysml_query::resolved_slice::DiagramTableColumn as Owned;
        let columns = table
            .columns
            .into_vec()
            .into_iter()
            .map(|column| {
                Ok(match column {
                    Owned::Identifier => Wire::Identifier,
                    Owned::Name => Wire::Name,
                    Owned::Documentation => Wire::Documentation,
                    Owned::View { view, name } => Wire::View {
                        view: self.diagram_reference(view)?,
                        name: name.into(),
                    },
                })
            })
            .collect::<Result<_, ModelQueryError>>()?;
        let rows = table
            .rows
            .into_vec()
            .into_iter()
            .map(|row| {
                Ok(DiagramTableRow {
                    element: self.diagram_reference(row.element)?,
                    source: source_reference(
                        &row.source,
                        self.model
                            .document_identity(row.source.document)
                            .unwrap_or_default(),
                    ),
                    cells: row
                        .cells
                        .into_vec()
                        .into_iter()
                        .map(|cell| cell.map(String::from))
                        .collect(),
                })
            })
            .collect::<Result<_, ModelQueryError>>()?;
        Ok(DiagramElementTable { columns, rows })
    }

    fn diagram_rendering(
        &self,
        rendering: sysml_query::resolved_slice::DiagramRendering,
    ) -> Result<spec42_generator_protocol::DiagramRendering, ModelQueryError> {
        use spec42_generator_protocol::{
            DiagramRendering as Wire, DiagramRenderingKind as WireKind,
        };
        use sysml_query::resolved_slice::{
            DiagramRendering as Owned, DiagramRenderingKind as OwnedKind,
        };
        let kind_id = |kind| match kind {
            OwnedKind::ElementTable => WireKind::ElementTable,
            OwnedKind::InterconnectionDiagram => WireKind::InterconnectionDiagram,
            OwnedKind::TreeDiagram => WireKind::TreeDiagram,
            OwnedKind::TextualNotation => WireKind::TextualNotation,
            OwnedKind::RelationshipMatrix => WireKind::RelationshipMatrix,
        };
        Ok(match rendering {
            Owned::Supported { target, kind } => Wire::Supported {
                target: self.diagram_reference(target)?,
                kind: kind_id(kind),
            },
            Owned::Unsupported { target, kind } => Wire::Unsupported {
                target: self.diagram_reference(target)?,
                kind: kind.map(kind_id),
            },
            Owned::Matrix { target, selection } => {
                use spec42_generator_protocol::{
                    DiagramMatrixRelationship as WireRelationship, DiagramMatrixRows as WireRows,
                };
                use sysml_query::resolved_slice::{
                    DiagramMatrixRelationship as OwnedRelationship, DiagramMatrixRows as OwnedRows,
                };
                Wire::Matrix {
                    target: self.diagram_reference(target)?,
                    selection: spec42_generator_protocol::DiagramMatrixSelection {
                        relationship: match selection.relationship {
                            OwnedRelationship::Satisfaction => WireRelationship::Satisfaction,
                            OwnedRelationship::Verification => WireRelationship::Verification,
                            OwnedRelationship::Derivation => WireRelationship::Derivation,
                        },
                        rows: match selection.rows {
                            OwnedRows::Source => WireRows::Source,
                            OwnedRows::Target => WireRows::Target,
                        },
                    },
                }
            }
            Owned::Unresolved => Wire::Unresolved,
            Owned::Ambiguous => Wire::Ambiguous,
        })
    }

    fn diagram_incomplete_reason(
        &self,
        reason: sysml_query::resolved_slice::DiagramIncompleteReason,
    ) -> Result<DiagramIncompleteReason, ModelQueryError> {
        use sysml_query::resolved_slice::DiagramIncompleteReason as Owned;
        Ok(match reason {
            Owned::ParseRecovery => DiagramIncompleteReason::ParseRecovery,
            Owned::UnsupportedSyntax { diagnostics } => {
                DiagramIncompleteReason::UnsupportedSyntax {
                    diagnostics: diagnostics
                        .iter()
                        .map(|id| {
                            let diagnostic = self
                                .model
                                .diagnostics()
                                .unsupported_construct(*id)
                                .ok_or_else(|| {
                                    ModelQueryError::Unresolved("diagram diagnostic handle".into())
                                })?;
                            Ok(spec42_generator_protocol::DiagramSyntaxDiagnostic {
                                code: diagnostic.code.as_str().to_owned(),
                                message: diagnostic.message().to_owned(),
                                source: SourceReference {
                                    uri: self
                                        .model
                                        .document_identity(diagnostic.document)
                                        .ok_or_else(|| {
                                            ModelQueryError::Unresolved(
                                                "diagram diagnostic document".into(),
                                            )
                                        })?
                                        .to_owned(),
                                    range: protocol_source_range(diagnostic.range),
                                },
                            })
                        })
                        .collect::<Result<Vec<_>, ModelQueryError>>()?,
                }
            }
            Owned::NonConverged => DiagramIncompleteReason::NonConverged,
            Owned::ExposureUnresolved { exposure } => DiagramIncompleteReason::ExposureUnresolved {
                exposure: self.diagram_reference(exposure)?,
            },
            Owned::ExposureAmbiguous { exposure } => DiagramIncompleteReason::ExposureAmbiguous {
                exposure: self.diagram_reference(exposure)?,
            },
            Owned::ExposureUnsupported { exposure } => {
                DiagramIncompleteReason::ExposureUnsupported {
                    exposure: self.diagram_reference(exposure)?,
                }
            }
            Owned::RelationshipUnresolved { relationship } => {
                DiagramIncompleteReason::RelationshipUnresolved {
                    relationship_kind: relationship.name().to_owned(),
                }
            }
            Owned::RelationshipAmbiguous { relationship } => {
                DiagramIncompleteReason::RelationshipAmbiguous {
                    relationship_kind: relationship.name().to_owned(),
                }
            }
            Owned::RelationshipUnsupported { relationship } => {
                DiagramIncompleteReason::RelationshipUnsupported {
                    relationship_kind: relationship.name().to_owned(),
                }
            }
            Owned::ViewFilterUnresolved => DiagramIncompleteReason::ViewFilterUnresolved,
            Owned::ViewFilterAmbiguous => DiagramIncompleteReason::ViewFilterAmbiguous,
            Owned::ViewFilterUnsupported => DiagramIncompleteReason::ViewFilterUnsupported,
            Owned::ViewRenderingUnresolved => DiagramIncompleteReason::ViewRenderingUnresolved,
            Owned::ViewRenderingAmbiguous => DiagramIncompleteReason::ViewRenderingAmbiguous,
            Owned::ViewRenderingUnsupported => DiagramIncompleteReason::ViewRenderingUnsupported,
            Owned::GeometryFactsUnavailable => DiagramIncompleteReason::GeometryFactsUnavailable,
            Owned::SequenceMessageEndpointOutsideLifeline => {
                DiagramIncompleteReason::SequenceMessageEndpointOutsideLifeline
            }
            Owned::SequenceOrderingCycle { witness } => {
                DiagramIncompleteReason::SequenceOrderingCycle {
                    witness: witness
                        .iter()
                        .map(|step| {
                            Ok(spec42_generator_protocol::SequenceCycleStep {
                                source: self.diagram_occurrence(&step.source)?,
                                target: self.diagram_occurrence(&step.target)?,
                                events: step
                                    .events
                                    .iter()
                                    .map(|event| self.diagram_occurrence(event))
                                    .collect::<Result<Vec<_>, _>>()?,
                                provenance: if step.authored {
                                    spec42_generator_protocol::RelationshipProvenance::Authored
                                } else {
                                    spec42_generator_protocol::RelationshipProvenance::Implied
                                },
                            })
                        })
                        .collect::<Result<Vec<_>, ModelQueryError>>()?,
                }
            }
            Owned::SequenceContentOmitted { elements } => {
                DiagramIncompleteReason::SequenceContentOmitted {
                    elements: elements
                        .iter()
                        .map(|element| self.diagram_occurrence(element))
                        .collect::<Result<Vec<_>, _>>()?,
                }
            }
        })
    }

    pub fn is_valid_handle(&self, handle: &str) -> bool {
        self.handles
            .lock()
            .expect("generator handle index poisoned")
            .contains_key(handle)
    }

    /// The boundary token for one handle, as the generator protocol spells it.
    ///
    /// A `SymbolId` addresses an element of the publication this view wraps and means nothing
    /// outside it; every `semanticId` the protocol carries is the token instead.
    fn token(&self, symbol: impl std::borrow::Borrow<SymbolId>) -> String {
        self.model
            .symbol_token(*symbol.borrow())
            .map(SymbolToken::into_string)
            .unwrap_or_default()
    }

    fn resolve_handle(&self, handle: &str) -> Result<SymbolId, ModelQueryError> {
        self.handles
            .lock()
            .expect("generator handle index poisoned")
            .get(handle)
            .cloned()
            .ok_or_else(|| ModelQueryError::UnknownHandle(handle.to_owned()))
    }

    fn summary(
        &self,
        identity: impl std::borrow::Borrow<SymbolId>,
    ) -> Result<ElementSummary, ModelQueryError> {
        let identity = *identity.borrow();
        let registered = self.by_identity.get(&identity).ok_or_else(|| {
            ModelQueryError::Unresolved(format!(
                "element identity `{}` is not in the publication",
                self.token(identity)
            ))
        })?;
        let semantic_id = self.token(identity);
        let handle = handle_from_semantic_id(&semantic_id);
        self.handles
            .lock()
            .expect("generator handle index poisoned")
            .insert(handle.clone(), identity);
        Ok(ElementSummary {
            handle,
            semantic_id,
            metaclass: api_metaclass(registered.entry.kind),
            name: registered.entry.name.as_deref().map(str::to_owned),
            qualified_name: self
                .model
                .qualified_name(registered.entry.identity)
                .unwrap_or_default()
                .to_string(),
            library_element: registered.source != ElementSource::Workspace,
        })
    }

    fn summaries(
        &self,
        identities: impl Iterator<Item = SymbolId>,
    ) -> Result<Vec<ElementSummary>, ModelQueryError> {
        let mut values = identities
            .map(|identity| self.summary(identity))
            .collect::<Result<Vec<_>, _>>()?;
        values.sort_by(summary_order);
        self.enforce_limit(values.len())?;
        Ok(values)
    }
    fn enforce_limit(&self, actual: usize) -> Result<(), ModelQueryError> {
        if actual > self.query_limits.max_results {
            Err(ModelQueryError::ResultLimit {
                actual,
                limit: self.query_limits.max_results,
            })
        } else {
            Ok(())
        }
    }
}

fn display_label(
    model: &sysml_query::resolved_slice::PublishedModel,
    entry: &SymbolEntry,
) -> String {
    entry
        .display_label(model.qualified_name(entry.identity).unwrap_or_default())
        .to_owned()
}

/// The boundary form of an inspection's source position.
///
/// `document` is the identity the caller materialised from the location's [`DocumentId`]: the
/// generator protocol leaves this process, so the URI is spelled out rather than carried as a
/// publication-scoped handle.
fn inspection_source(
    inspection: &sysml_query::resolved_slice::ElementInspection,
    document: &str,
) -> SourceReference {
    let range = source_range(inspection.declaration_range);
    SourceReference {
        uri: document.to_owned(),
        range: spec42_generator_protocol::SourceRange {
            start_line: range.start_line,
            start_character: range.start_character,
            end_line: range.end_line,
            end_character: range.end_character,
        },
    }
}

/// The boundary form of one source location; see [`inspection_source`] for `document`.
fn source_reference(
    location: &sysml_query::resolved_slice::SourceLocation,
    document: &str,
) -> SourceReference {
    let range = source_range(location.range);
    SourceReference {
        uri: document.to_owned(),
        range: spec42_generator_protocol::SourceRange {
            start_line: range.start_line,
            start_character: range.start_character,
            end_line: range.end_line,
            end_character: range.end_character,
        },
    }
}

fn diagram_source_domain(source: ElementSource) -> DiagramSourceDomain {
    match source {
        ElementSource::Workspace => DiagramSourceDomain::Workspace,
        ElementSource::StandardLibrary => DiagramSourceDomain::StandardLibrary,
        ElementSource::Library => DiagramSourceDomain::Library,
        ElementSource::External => DiagramSourceDomain::External,
    }
}

fn protocol_source_range(
    range: sysml_query::resolved_slice::TextRange,
) -> spec42_generator_protocol::SourceRange {
    spec42_generator_protocol::SourceRange {
        start_line: range.start.line,
        start_character: range.start.character,
        end_line: range.end.line,
        end_character: range.end.character,
    }
}

fn diagram_kind(kind: sysml_query::resolved_slice::DiagramViewKind) -> DiagramViewKind {
    use sysml_query::resolved_slice::DiagramViewKind as Owned;
    match kind {
        Owned::General => DiagramViewKind::GeneralView,
        Owned::Interconnection => DiagramViewKind::InterconnectionView,
        Owned::ActionFlow => DiagramViewKind::ActionFlowView,
        Owned::StateTransition => DiagramViewKind::StateTransitionView,
        Owned::Sequence => DiagramViewKind::SequenceView,
        Owned::Browser => DiagramViewKind::BrowserView,
        Owned::Grid => DiagramViewKind::GridView,
        Owned::Geometry => DiagramViewKind::GeometryView,
    }
}

fn relationship_provenance(
    provenance: RelationshipProvenance,
) -> spec42_generator_protocol::RelationshipProvenance {
    match provenance {
        RelationshipProvenance::Authored => {
            spec42_generator_protocol::RelationshipProvenance::Authored
        }
        RelationshipProvenance::Implied => {
            spec42_generator_protocol::RelationshipProvenance::Implied
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn diagram_metadata(
    kind: DiagramViewKind,
    roots: &[DiagramOccurrenceIdentity],
    elements: &[DiagramElement],
    relationships: &[DiagramRelationship],
    edges: &[DiagramEdge],
    scene: &DiagramScene,
    browser_rows: Vec<DiagramBrowserRow>,
    port_families: Vec<DiagramPortFamily>,
) -> DiagramViewMetadata {
    let ids = |classes: &[Metaclass]| {
        elements
            .iter()
            .filter(|element| classes.contains(&element.metaclass))
            .map(|element| element.occurrence.clone())
            .collect::<Vec<_>>()
    };
    // `done` is the only final node: the grammar has no final state of its own.
    let final_nodes = elements
        .iter()
        .filter(|element| {
            matches!(
                &element.reference,
                DiagramSemanticReference::Qualified { qualified_name, .. }
                    if qualified_name == "States::StateAction::done"
            )
        })
        .map(|element| element.occurrence.clone())
        .collect::<Vec<_>>();
    match kind {
        DiagramViewKind::GeneralView => DiagramViewMetadata::General {
            roots: roots.to_vec(),
        },
        DiagramViewKind::InterconnectionView => {
            // A `ConnectionDefinition` is a `PartDefinition` (SysML 8.3.13.2), so an exposed
            // connection or interface definition is the frame its end ports sit on, as an exposed
            // part definition is. Nested connection definitions stay connectors.
            let definition_root = |element: &DiagramElement| {
                matches!(
                    element.metaclass,
                    Metaclass::ConnectionDefinition | Metaclass::InterfaceDefinition
                ) && roots.contains(&element.occurrence)
            };
            let parts = elements
                .iter()
                .filter(|element| {
                    matches!(
                        element.metaclass,
                        Metaclass::PartDefinition | Metaclass::PartUsage
                    ) || definition_root(element)
                })
                .map(|element| element.occurrence.clone())
                .collect();
            let connectors = elements
                .iter()
                .filter(|element| {
                    matches!(
                        element.metaclass,
                        Metaclass::ConnectionDefinition
                            | Metaclass::ConnectionUsage
                            | Metaclass::BindingConnectorUsage
                    ) && !definition_root(element)
                })
                .map(|element| element.occurrence.clone())
                .collect();
            DiagramViewMetadata::Interconnection {
                parts,
                ports: ids(&[
                    Metaclass::PortDefinition,
                    Metaclass::PortUsage,
                    Metaclass::ConjugatedPortDefinition,
                ]),
                connectors,
                port_families,
            }
        }
        DiagramViewKind::ActionFlowView => {
            // The semantic vocabulary names these kinds as SysML does (`ForkNode`,
            // `AcceptActionUsage`); the generator vocabulary has no variant for some of them
            // and carries their names as they are. Both spellings are members here.
            let named = |names: &[&str]| {
                elements
                    .iter()
                    .filter(|element| names.contains(&element.metaclass.as_str()))
                    .map(|element| element.occurrence.clone())
                    .collect::<Vec<_>>()
            };
            // A state usage is an action (SysML 8.3.17), so one among the steps of an action is a
            // node of its flow. The states of a state machine are not steps of a flow.
            let in_state_machine = |element: &DiagramElement| {
                element.owner.as_ref().is_some_and(|owner| {
                    elements.iter().any(|candidate| {
                        candidate.occurrence == *owner
                            && matches!(
                                candidate.metaclass.as_str(),
                                "StateDefinition" | "StateUsage" | "ExhibitStateUsage"
                            )
                    })
                })
            };
            let states = elements
                .iter()
                .filter(|element| {
                    matches!(
                        element.metaclass.as_str(),
                        "StateUsage" | "ExhibitStateUsage"
                    ) && !in_state_machine(element)
                })
                .map(|element| element.occurrence.clone());
            DiagramViewMetadata::ActionFlow {
                actions: named(&[
                    "ActionDefinition",
                    "ActionUsage",
                    "PerformActionUsage",
                    "PerformUsage",
                    "AcceptActionUsage",
                    "SendActionUsage",
                    "AssignmentActionUsage",
                    "IfActionUsage",
                    "WhileLoopActionUsage",
                    "ForLoopActionUsage",
                    "TerminateActionUsage",
                ])
                .into_iter()
                .chain(states)
                .collect(),
                control_nodes: named(&["DecisionNode", "MergeNode", "ForkNode", "JoinNode"]),
            }
        }
        DiagramViewKind::StateTransitionView => DiagramViewMetadata::StateTransition {
            states: ids(&[Metaclass::StateDefinition, Metaclass::StateUsage])
                .into_iter()
                .filter(|occurrence| !final_nodes.contains(occurrence))
                .collect(),
            initial_nodes: relationships
                .iter()
                .filter(|relationship| {
                    relationship.kind == spec42_generator_protocol::RelationshipKind::InitialState
                })
                .map(|relationship| relationship.source_occurrence.clone())
                .collect(),
            final_nodes,
        },
        DiagramViewKind::SequenceView => DiagramViewMetadata::Sequence {
            participants: match scene {
                DiagramScene::Sequence(scene) => scene.lifelines.clone(),
                _ => Vec::new(),
            },
            messages: match scene {
                DiagramScene::Sequence(scene) => scene
                    .messages
                    .iter()
                    .map(|message| message.occurrence.clone())
                    .collect(),
                _ => Vec::new(),
            },
        },
        // The roots in element order, which a browser projection gives in declaration order.
        DiagramViewKind::BrowserView => DiagramViewMetadata::Browser {
            roots: elements
                .iter()
                .map(|element| &element.occurrence)
                .filter(|occurrence| roots.contains(occurrence))
                .cloned()
                .collect(),
            rows: browser_rows,
        },
        DiagramViewKind::GridView => grid_metadata(roots, elements, edges, None),
        DiagramViewKind::GeometryView => DiagramViewMetadata::Geometry {
            elements: elements
                .iter()
                .map(|element| element.occurrence.clone())
                .collect(),
            primitives: Vec::new(),
        },
    }
}

/// A Grid View as a relationship matrix (SysML v2 9.2.20.2.5): the exposed elements at the
/// source ends of the relationships between exposed elements are its rows, those at the target
/// ends its columns, and each relationship a cell. Without a selected relationship, an exposed
/// element without such a relationship is in neither; with one, every exposed element that can
/// take an end is on that axis, so an empty cell is a relationship that could be added. Where no relationship joins two exposed elements, the grid is a
/// table with one row for each exposed element. Rows and columns are in declaration order.
fn grid_metadata(
    roots: &[DiagramOccurrenceIdentity],
    elements: &[DiagramElement],
    edges: &[DiagramEdge],
    selection: Option<spec42_generator_protocol::DiagramMatrixSelection>,
) -> DiagramViewMetadata {
    use spec42_generator_protocol::{
        DiagramGridCell, DiagramGridLayout, DiagramMatrixRelationship, DiagramMatrixRows,
        RelationshipKind,
    };
    let declared = |occurrence: &DiagramOccurrenceIdentity| {
        elements
            .iter()
            .find(|element| &element.occurrence == occurrence)
            .map(|element| {
                let range = &element.source.range;
                (
                    element.source.uri.clone(),
                    range.start_line,
                    range.start_character,
                )
            })
    };
    let mut roots = roots.to_vec();
    roots.sort_by_cached_key(|root| declared(root));
    let roots = roots.as_slice();
    let relationships = edges
        .iter()
        .enumerate()
        .filter(|(_, edge)| {
            matches!(
                (&edge.kind, selection.map(|value| value.relationship)),
                (DiagramEdgeKind::Relationship(_), None)
                    | (
                        DiagramEdgeKind::Relationship(
                            RelationshipKind::Satisfy | RelationshipKind::NotSatisfy,
                        ),
                        Some(DiagramMatrixRelationship::Satisfaction),
                    )
                    | (
                        DiagramEdgeKind::Relationship(RelationshipKind::Verify),
                        Some(DiagramMatrixRelationship::Verification),
                    )
                    | (
                        DiagramEdgeKind::Relationship(RelationshipKind::Derivation),
                        Some(DiagramMatrixRelationship::Derivation),
                    )
            )
        })
        .filter(|(_, edge)| roots.contains(&edge.source_occurrence))
        .filter(|(_, edge)| roots.contains(&edge.target_occurrence))
        .collect::<Vec<_>>();
    if relationships.is_empty() && selection.is_none() {
        // The elements that declare a relationship are drawn as cells, never as rows.
        let origins = edges
            .iter()
            .filter(|edge| matches!(edge.kind, DiagramEdgeKind::Relationship(_)))
            .map(|edge| &edge.origin_occurrence)
            .collect::<Vec<_>>();
        return DiagramViewMetadata::Grid {
            layout: DiagramGridLayout::ElementTable,
            rows: roots
                .iter()
                .filter(|root| !origins.contains(root))
                .cloned()
                .collect(),
            columns: Vec::new(),
            cells: Vec::new(),
        };
    }
    type EdgeEnd = fn(&DiagramEdge) -> &DiagramOccurrenceIdentity;
    let metaclass = |root: &DiagramOccurrenceIdentity| {
        elements
            .iter()
            .find(|element| &element.occurrence == root)
            .map(|element| &element.metaclass)
    };
    // A selected relationship can be added to an empty cell, so its axes list every exposed
    // element that can take that end, not only the ones that already do.
    let can_be = |root: &DiagramOccurrenceIdentity, source: bool| {
        use spec42_generator_protocol::Metaclass as M;
        let requirement = matches!(
            metaclass(root),
            Some(&M::RequirementUsage | &M::RequirementDefinition)
        );
        match (selection.map(|value| value.relationship), source) {
            (None, _) => false,
            (Some(DiagramMatrixRelationship::Derivation), _) => requirement,
            (Some(_), false) => requirement,
            (Some(DiagramMatrixRelationship::Verification), true) => matches!(
                metaclass(root),
                Some(&M::VerificationCaseUsage | &M::VerificationCaseDefinition)
            ),
            // A requirement is satisfied by a feature: a usage that is not itself a requirement
            // or the declaration of a drawn relationship.
            (Some(DiagramMatrixRelationship::Satisfaction), true) => {
                !requirement
                    && metaclass(root)
                        .is_some_and(|metaclass| metaclass.as_str().ends_with("Usage"))
                    && !edges.iter().any(|edge| {
                        matches!(edge.kind, DiagramEdgeKind::Relationship(_))
                            && &edge.origin_occurrence == root
                    })
            }
        }
    };
    let along = |end: EdgeEnd, source: bool| {
        roots
            .iter()
            .filter(|root| {
                can_be(root, source) || relationships.iter().any(|(_, edge)| end(edge) == *root)
            })
            .cloned()
            .collect::<Vec<_>>()
    };
    let rows_are_targets = selection.is_some_and(|value| value.rows == DiagramMatrixRows::Target);
    let (row, column): (EdgeEnd, EdgeEnd) = if rows_are_targets {
        (
            |edge| &edge.target_occurrence,
            |edge| &edge.source_occurrence,
        )
    } else {
        (
            |edge| &edge.source_occurrence,
            |edge| &edge.target_occurrence,
        )
    };
    DiagramViewMetadata::Grid {
        layout: DiagramGridLayout::RelationshipMatrix,
        rows: along(row, !rows_are_targets),
        columns: along(column, rows_are_targets),
        cells: relationships
            .iter()
            .map(|(edge_index, edge)| DiagramGridCell {
                row: row(edge).clone(),
                column: column(edge).clone(),
                edge: *edge_index as u32,
            })
            .collect(),
    }
}

fn resolved_relationship(
    inspection: &sysml_query::resolved_slice::ElementInspection,
    kind: &str,
) -> Result<Option<SymbolId>, ModelQueryError> {
    let values = inspection
        .relationships
        .iter()
        .filter(|relationship| relationship.kind == kind)
        .collect::<Vec<_>>();
    if values.len() > 1 {
        return Err(ModelQueryError::Ambiguous(format!(
            "multiple `{kind}` relationships"
        )));
    }
    match values.first().map(|value| &value.target) {
        None => Ok(None),
        Some(RelationshipTarget::Resolved(target)) => Ok(Some(*target)),
        Some(RelationshipTarget::Ambiguous(_)) => Err(ModelQueryError::Ambiguous(kind.into())),
        Some(RelationshipTarget::Unresolved) => Err(ModelQueryError::Unresolved(kind.into())),
        Some(RelationshipTarget::Unsupported) => Err(ModelQueryError::Unsupported(kind.into())),
    }
}

fn unsupported(code: &str, message: &str) -> spec42_generator_protocol::UnsupportedReason {
    spec42_generator_protocol::UnsupportedReason {
        code: code.to_owned(),
        message: message.to_owned(),
    }
}

fn outcome<T>(value: QueryOutcome<T>, operation: &str) -> Result<T, ModelQueryError> {
    match value.answer {
        QueryAnswer::Resolved(value) => Ok(value),
        QueryAnswer::Unresolved => Err(ModelQueryError::Unresolved(operation.into())),
        QueryAnswer::Ambiguous(values) => Err(ModelQueryError::Ambiguous(format!(
            "{operation} returned {} candidates",
            values.len()
        ))),
        QueryAnswer::Unsupported => Err(ModelQueryError::Unsupported(operation.into())),
        QueryAnswer::Recovery => Err(ModelQueryError::Unresolved(format!(
            "{operation} is in parser recovery"
        ))),
        QueryAnswer::Incomplete => Err(ModelQueryError::Incomplete),
    }
}

/// A presentation-only boundary encoding of the authority's complete contextual identity.
fn diagram_presentation_key(
    occurrence: &sysml_query::resolved_slice::DiagramOccurrenceIdentity,
) -> String {
    let mut hash = Sha256::new();
    hash.update(b"spec42-diagram-presentation-v1\0");
    hash.update(occurrence.stable_key().as_bytes());
    format!("p:{}", lower_hex(&hash.finalize()))
}

/// The catalog handle of `view` (a boundary token) as one of its diagram kinds.
fn diagram_handle(view: &str, kind: sysml_query::resolved_slice::DiagramViewKind) -> String {
    let mut hash = Sha256::new();
    hash.update(b"spec42-generator-diagram-handle-v1\0");
    hash.update(view.as_bytes());
    hash.update(b"\0");
    hash.update(format!("{:?}", diagram_kind(kind)).as_bytes());
    format!("h:{}", lower_hex(&hash.finalize()))
}

/// The handle of the default view of `document` as `kind`, in its own hash domain so that it
/// never equals an element's or an authored view's handle.
fn default_view_handle(
    document: &str,
    kind: sysml_query::resolved_slice::DiagramViewKind,
) -> String {
    let mut hash = Sha256::new();
    hash.update(b"spec42-generator-default-view-handle-v1\0");
    hash.update(document.as_bytes());
    hash.update(b"\0");
    hash.update(format!("{:?}", diagram_kind(kind)).as_bytes());
    format!("h:{}", lower_hex(&hash.finalize()))
}

/// The name a default view is listed under: the standard view definition it draws as.
fn default_view_name(kind: sysml_query::resolved_slice::DiagramViewKind) -> &'static str {
    use sysml_query::resolved_slice::DiagramViewKind as Kind;
    match kind {
        Kind::General => "General View",
        Kind::Interconnection => "Interconnection View",
        Kind::ActionFlow => "Action Flow View",
        Kind::StateTransition => "State Transition View",
        Kind::Sequence => "Sequence View",
        Kind::Browser => "Browser View",
        Kind::Grid => "Grid View",
        Kind::Geometry => "Geometry View",
    }
}

fn handle_from_semantic_id(id: &str) -> String {
    let mut hash = Sha256::new();
    hash.update(b"spec42-generator-handle-v2\0");
    hash.update(id.as_bytes());
    format!("h:{}", lower_hex(&hash.finalize()))
}
fn summary_order(a: &ElementSummary, b: &ElementSummary) -> std::cmp::Ordering {
    a.qualified_name
        .cmp(&b.qualified_name)
        .then_with(|| a.metaclass.as_str().cmp(b.metaclass.as_str()))
        .then_with(|| a.semantic_id.cmp(&b.semantic_id))
}

/// Resolved targets first in summary order, then ambiguous, unresolved and unsupported, each
/// ordered by what was written, so the order never depends on the inspection's iteration.
fn target_order(
    a: &RelationshipTargetSummary,
    b: &RelationshipTargetSummary,
) -> std::cmp::Ordering {
    use RelationshipTargetSummary as T;
    fn rank(target: &RelationshipTargetSummary) -> u8 {
        match target {
            T::Resolved(_) => 0,
            T::Ambiguous(_) => 1,
            T::Unresolved { .. } => 2,
            T::Unsupported { .. } => 3,
        }
    }
    match (a, b) {
        (T::Resolved(a), T::Resolved(b)) => summary_order(a, b),
        // Each candidate list was sorted by `summary_order` when it was built, so comparing the
        // lists element by element, then by length, is a total and deterministic order.
        (T::Ambiguous(a), T::Ambiguous(b)) => a
            .iter()
            .zip(b)
            .map(|(a, b)| summary_order(a, b))
            .find(|order| order.is_ne())
            .unwrap_or_else(|| a.len().cmp(&b.len())),
        (T::Unresolved { authored: a }, T::Unresolved { authored: b })
        | (T::Unsupported { authored: a }, T::Unsupported { authored: b }) => a.cmp(b),
        _ => rank(a).cmp(&rank(b)),
    }
}
fn api_metaclass(kind: ElementKind) -> Metaclass {
    // The semantic vocabulary uses the concrete `FlowConnection*` spelling while the generator
    // wire contract uses SysML's `Flow*` metaclass spelling. Keep the typed bridge at this boundary;
    // `Metaclass::parse` is for its own vocabulary, not a second semantic classification table.
    // Control nodes need no bridge: both name the SysML metaclass (`DecisionNode`, a `ControlNode`).
    match kind {
        ElementKind::FlowConnectionDefinition => return Metaclass::FlowDefinition,
        ElementKind::FlowConnectionUsage => return Metaclass::FlowUsage,
        _ => {}
    }
    let parsed = Metaclass::parse(kind.as_str());
    if parsed.is_unrecognized() {
        Metaclass::Unrecognized(kind.as_str().to_owned())
    } else {
        parsed
    }
}

/// The role a kind takes from the metamodel: `AcceptActionUsage` and `PerformActionUsage` are
/// usages like any other. A succession or a binding written as a usage is a relationship between
/// nodes, not a node.
fn metamodel_notation_role(kind: ElementKind) -> DiagramNotationRole {
    match kind {
        ElementKind::SuccessionAsUsage | ElementKind::BindingConnectorAsUsage => {
            DiagramNotationRole::Unsupported
        }
        kind if kind.conforms_to(ElementKind::Usage) => DiagramNotationRole::Usage,
        kind if kind.conforms_to(ElementKind::Definition) => DiagramNotationRole::Definition,
        _ => DiagramNotationRole::Unsupported,
    }
}

fn diagram_notation_role(kind: ElementKind) -> DiagramNotationRole {
    let metaclass = api_metaclass(kind);
    if metaclass.is_unrecognized() {
        return metamodel_notation_role(kind);
    }
    match metaclass {
        // Named for the generator vocabulary without a notation of their own: they keep the role
        // the metamodel gives them.
        Metaclass::Namespace
        | Metaclass::AcceptActionUsage
        | Metaclass::SendActionUsage
        | Metaclass::ExhibitStateUsage
        | Metaclass::Definition
        | Metaclass::Usage
        | Metaclass::PerformActionUsage
        | Metaclass::ForLoopVariable
        | Metaclass::ControlNode
        | Metaclass::SuccessionAsUsage
        | Metaclass::SatisfyRequirementUsage
        | Metaclass::BindingConnectorAsUsage
        | Metaclass::Expose
        | Metaclass::AnnotatingElement
        | Metaclass::Type
        | Metaclass::Classifier
        | Metaclass::Class
        | Metaclass::Structure
        | Metaclass::Association
        | Metaclass::AssociationStructure
        | Metaclass::DataType
        | Metaclass::Metaclass
        | Metaclass::Behavior
        | Metaclass::Function
        | Metaclass::Predicate
        | Metaclass::Interaction
        | Metaclass::Multiplicity
        | Metaclass::Step
        | Metaclass::BooleanExpression
        | Metaclass::LiteralExpression
        | Metaclass::Connector
        | Metaclass::BindingConnector
        | Metaclass::Succession
        | Metaclass::Invariant
        | Metaclass::MetadataFeature => metamodel_notation_role(kind),
        Metaclass::ActionDefinition
        | Metaclass::AllocationDefinition
        | Metaclass::AnalysisCaseDefinition
        | Metaclass::AttributeDefinition
        | Metaclass::CalculationDefinition
        | Metaclass::CaseDefinition
        | Metaclass::ConcernDefinition
        | Metaclass::ConnectionDefinition
        | Metaclass::ConstraintDefinition
        | Metaclass::EnumerationDefinition
        | Metaclass::FlowDefinition
        | Metaclass::IndividualDefinition
        | Metaclass::InterfaceDefinition
        | Metaclass::ItemDefinition
        | Metaclass::MetadataDefinition
        | Metaclass::OccurrenceDefinition
        | Metaclass::PartDefinition
        | Metaclass::PortDefinition
        | Metaclass::RenderingDefinition
        | Metaclass::RequirementDefinition
        | Metaclass::StateDefinition
        | Metaclass::UseCaseDefinition
        | Metaclass::VerificationCaseDefinition
        | Metaclass::ViewDefinition
        | Metaclass::ViewpointDefinition
        | Metaclass::ConjugatedPortDefinition => DiagramNotationRole::Definition,
        Metaclass::ReferenceUsage => DiagramNotationRole::ReferenceUsage,
        // A library package is a package (SysML 8.3.2.4) and shares its notation.
        Metaclass::Package | Metaclass::LibraryPackage | Metaclass::Alias | Metaclass::Import => {
            DiagramNotationRole::Namespace
        }
        Metaclass::Comment
        | Metaclass::Documentation
        | Metaclass::MetadataUsage
        | Metaclass::TextualRepresentation
        | Metaclass::Diagnostic => DiagramNotationRole::Annotation,
        Metaclass::ActionUsage
        | Metaclass::AllocationUsage
        | Metaclass::AnalysisCaseUsage
        | Metaclass::AttributeUsage
        | Metaclass::CalculationUsage
        | Metaclass::CaseUsage
        | Metaclass::ConcernUsage
        | Metaclass::ConnectionUsage
        | Metaclass::ConstraintUsage
        | Metaclass::EnumerationUsage
        | Metaclass::FlowUsage
        | Metaclass::IndividualUsage
        | Metaclass::InterfaceUsage
        | Metaclass::ItemUsage
        | Metaclass::OccurrenceUsage
        | Metaclass::PartUsage
        | Metaclass::PortUsage
        | Metaclass::RenderingUsage
        | Metaclass::RequirementUsage
        | Metaclass::StateUsage
        | Metaclass::UseCaseUsage
        | Metaclass::VerificationCaseUsage
        | Metaclass::ViewUsage
        | Metaclass::ViewpointUsage
        | Metaclass::TransitionUsage
        | Metaclass::TransitionTrigger
        | Metaclass::TransitionGuard
        | Metaclass::TransitionEffect
        | Metaclass::FinalState
        | Metaclass::ActorUsage
        | Metaclass::StakeholderUsage
        | Metaclass::SubjectUsage
        | Metaclass::PerformUsage
        | Metaclass::IncludeUseCaseUsage
        | Metaclass::ViewRendering
        | Metaclass::ViewColumn
        | Metaclass::KermlDeclaration
        | Metaclass::AnalysisResultUsage
        | Metaclass::AssertConstraintUsage
        | Metaclass::AssertUsage
        | Metaclass::AssignmentActionUsage
        | Metaclass::BindingConnectorUsage
        | Metaclass::DecisionNode
        | Metaclass::Dependency
        | Metaclass::DerivationConnectorUsage
        | Metaclass::ElseActionUsage
        | Metaclass::FilterUsage
        | Metaclass::FlowPayload
        | Metaclass::ForLoopActionUsage
        | Metaclass::ForkNode
        | Metaclass::IfActionUsage
        | Metaclass::InterfaceEndUsage
        | Metaclass::JoinNode
        | Metaclass::MergeNode
        | Metaclass::NeedUsage
        | Metaclass::ObjectiveUsage
        | Metaclass::ParameterUsage
        | Metaclass::PurposeUsage
        | Metaclass::RequireConstraintUsage
        | Metaclass::SuccessionFlowUsage
        | Metaclass::TerminateActionUsage
        | Metaclass::VerdictUsage
        | Metaclass::VerifyUsage
        | Metaclass::WhileLoopActionUsage => DiagramNotationRole::Usage,
        // KerML multiplicity ranges, their bound expressions and the literal, null and
        // metadata-access expressions written inside an expression have no SysML diagram notation.
        Metaclass::Expression
        | Metaclass::Feature
        | Metaclass::FlowEnd
        | Metaclass::MultiplicityRange
        | Metaclass::LiteralBoolean
        | Metaclass::LiteralInteger
        | Metaclass::LiteralRational
        | Metaclass::LiteralString
        | Metaclass::MetadataAccessExpression
        | Metaclass::LiteralInfinity
        | Metaclass::NullExpression => DiagramNotationRole::Unsupported,
        Metaclass::Unrecognized(_) => DiagramNotationRole::Unsupported,
    }
}
fn wire_summary(value: ElementSummary) -> spec42_generator_protocol::ElementSummary {
    spec42_generator_protocol::ElementSummary {
        handle: value.handle,
        semantic_id: value.semantic_id,
        metaclass: value.metaclass,
        name: value.name,
        qualified_name: value.qualified_name,
        library_element: value.library_element,
    }
}

fn wire_range(range: SourceRange) -> spec42_generator_protocol::SourceRange {
    spec42_generator_protocol::SourceRange {
        start_line: range.start_line,
        start_character: range.start_character,
        end_line: range.end_line,
        end_character: range.end_character,
    }
}

fn source_range(range: sysml_query::resolved_slice::TextRange) -> SourceRange {
    SourceRange {
        start_line: range.start.line,
        start_character: range.start.character,
        end_line: range.end.line,
        end_character: range.end.character,
    }
}
/// The multiplicity a diagram label shows, when both bounds are literal or unbounded. A diagram is
/// never refused for an expression bound; it is drawn without the multiplicity instead.
fn diagram_multiplicity(
    value: MultiplicityFacts,
) -> Option<spec42_generator_protocol::Multiplicity> {
    match value {
        MultiplicityFacts::Absent => None,
        MultiplicityFacts::Declared {
            lower,
            upper,
            ordered,
            nonunique,
        } => Some(spec42_generator_protocol::Multiplicity {
            lower: bound(lower).ok()?,
            upper: bound(upper).ok()?,
            ordered,
            unique: Some(!nonunique),
            implied: false,
        }),
    }
}
fn bound(value: MultiplicityBound) -> Result<Option<String>, ModelQueryError> {
    match value {
        MultiplicityBound::Unbounded => Ok(None),
        MultiplicityBound::Literal(value) => Ok(Some(value.to_string())),
        MultiplicityBound::NonIntegerLiteral | MultiplicityBound::Expression => {
            Err(ModelQueryError::Unsupported(
                "generator element detail cannot serialize a non-literal multiplicity bound".into(),
            ))
        }
    }
}
fn expression_literal(value: &EvaluatedScalar) -> spec42_generator_protocol::ExpressionLiteral {
    use spec42_generator_protocol::{ExpressionLiteral, LiteralValue};
    let mut value = value;
    let mut units = Vec::new();
    while let EvaluatedScalar::Quantity { magnitude, unit } = value {
        units.push(unit.to_string());
        value = magnitude;
    }
    units.reverse();
    let value = match value {
        EvaluatedScalar::Boolean(value) => LiteralValue::Boolean(*value),
        EvaluatedScalar::Integer(value) => LiteralValue::Integer(*value),
        EvaluatedScalar::Real(value) => LiteralValue::Real(*value),
        EvaluatedScalar::String(value) => LiteralValue::String(value.to_string()),
        EvaluatedScalar::Quantity { .. } => unreachable!("quantity wrappers were consumed"),
    };
    ExpressionLiteral { value, units }
}

fn scalar(value: &EvaluatedScalar) -> String {
    match value {
        EvaluatedScalar::Boolean(v) => v.to_string(),
        EvaluatedScalar::Integer(v) => v.to_string(),
        EvaluatedScalar::Real(v) => v.to_string(),
        EvaluatedScalar::String(v) => v.to_string(),
        EvaluatedScalar::Quantity { magnitude, unit } => {
            format!("{} [{}]", scalar(magnitude), unit)
        }
    }
}

fn generator_relationship_kind(kind: &str) -> &str {
    match kind {
        "featureTyping" => "typing",
        "subclassification" | "specialization" => "specializes",
        other => other,
    }
}

/// Lowercase hexadecimal of a digest; sha2 0.11 digests no longer implement `LowerHex`.
fn lower_hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(text, "{byte:02x}");
    }
    text
}

/// The name a default view's layout is filed under: the standard view definition it shows, spelled
/// here so that the saved files do not depend on how the kind is printed.
fn default_view_layout_name(kind: DiagramViewKind) -> &'static str {
    match kind {
        DiagramViewKind::GeneralView => "GeneralView",
        DiagramViewKind::InterconnectionView => "InterconnectionView",
        DiagramViewKind::ActionFlowView => "ActionFlowView",
        DiagramViewKind::StateTransitionView => "StateTransitionView",
        DiagramViewKind::SequenceView => "SequenceView",
        DiagramViewKind::BrowserView => "BrowserView",
        DiagramViewKind::GridView => "GridView",
        DiagramViewKind::GeometryView => "GeometryView",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sysml_query::{source::SourceKind, Services};

    /// The ABI documents that `Unrecognized` is never produced. These two make that hold for
    /// every value the host can publish, rather than for the values a fixture happens to use.
    #[test]
    fn every_element_kind_publishes_a_named_metaclass() {
        let unnamed = ElementKind::ALL
            .iter()
            .filter(|kind| api_metaclass(**kind).is_unrecognized())
            .map(|kind| kind.as_str())
            .collect::<Vec<_>>();
        assert!(
            unnamed.is_empty(),
            "element kinds published as Unrecognized: {unnamed:?}"
        );
    }

    /// One unresolved reference is reported on its own relationship and does not take the
    /// element's settled relationships with it; the ends of a succession keep their authored
    /// order. Both sides: the misspelled typing is explicit, the correct one resolves.
    #[test]
    fn an_unresolved_reference_is_explicit_and_keeps_its_siblings() {
        let services = Services::new();
        let source = services
            .source
            .admit_memory(
                "generator-test",
                "shop.sysml",
                "package Shop {\n\
                 \x20   item def OrderId;\n\
                 \x20   action def Validate;\n\
                 \x20   action def Ship;\n\
                 \x20   action def ProcessOrder {\n\
                 \x20       in item orderId : OrderIdd;\n\
                 \x20       in item knownId : OrderId;\n\
                 \x20       action validate : Validate;\n\
                 \x20       action ship : Ship;\n\
                 \x20       first validate then ship;\n\
                 \x20   }\n\
                 }\n",
                SourceKind::Workspace,
            )
            .unwrap();
        let model = services.publication.publish(&[source], []).unwrap();
        let view = GeneratorModelView::new(model, "digest", "version", QueryLimits::default())
            .expect("generator model");
        let elements = view.find(None).unwrap();
        let handle = |qualified_name: &str| {
            elements
                .iter()
                .find(|e| e.qualified_name == qualified_name)
                .unwrap_or_else(|| panic!("no element {qualified_name}"))
                .handle
                .clone()
        };
        let typing = |qualified_name: &str| {
            view.relationships(&handle(qualified_name))
                .expect("relationships answer even with an unresolved reference")
                .into_iter()
                .filter(|r| r.kind == ApiRelationshipKind::Typing)
                .map(|r| r.target)
                .collect::<Vec<_>>()
        };

        assert_eq!(
            typing("Shop::ProcessOrder::orderId"),
            vec![RelationshipTargetSummary::Unresolved {
                authored: Some("OrderIdd".into())
            }]
        );
        assert!(matches!(
            typing("Shop::ProcessOrder::knownId").as_slice(),
            [RelationshipTargetSummary::Resolved(target)] if target.qualified_name == "Shop::OrderId"
        ));
        let siblings = view
            .relationships(&handle("Shop::ProcessOrder::orderId"))
            .unwrap();
        assert!(
            siblings
                .iter()
                .any(|r| r.kind == ApiRelationshipKind::TypeFeaturing
                    && matches!(&r.target, RelationshipTargetSummary::Resolved(t)
                    if t.qualified_name == "Shop::ProcessOrder")),
            "the settled typeFeaturing survives beside the unresolved typing: {siblings:?}"
        );

        let succession = elements
            .iter()
            .find(|e| e.metaclass == Metaclass::SuccessionAsUsage)
            .expect("the succession is published under a named metaclass");
        let mut ends = view
            .relationships(&succession.handle)
            .unwrap()
            .into_iter()
            .filter(|r| r.kind == ApiRelationshipKind::Succession)
            .collect::<Vec<_>>();
        assert!(
            ends.iter().all(|r| r.authored_at.is_some()),
            "authored ends carry a position"
        );
        ends.sort_by(|a, b| a.authored_at.cmp(&b.authored_at));
        let order = ends
            .iter()
            .filter_map(|r| match &r.target {
                RelationshipTargetSummary::Resolved(t) => Some(t.qualified_name.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(
            order,
            ["Shop::ProcessOrder::validate", "Shop::ProcessOrder::ship"]
        );
    }

    #[test]
    fn every_relationship_kind_publishes_a_named_kind() {
        let unnamed = sysml_query::resolved_slice::published_relationship_kinds()
            .into_iter()
            .filter(|kind| {
                ApiRelationshipKind::parse(generator_relationship_kind(kind)).is_unrecognized()
            })
            .collect::<Vec<_>>();
        assert!(
            unnamed.is_empty(),
            "relationship kinds published as Unrecognized: {unnamed:?}"
        );
    }

    #[test]
    fn model_view_registers_one_canonical_traversal_with_provenance() {
        let services = Services::new();
        let sources = vec![
            services
                .source
                .admit_memory(
                    "generator-test",
                    "workspace.sysml",
                    "package Workspace { part def Vehicle; }",
                    SourceKind::Workspace,
                )
                .unwrap(),
            services
                .source
                .admit_memory(
                    "generator-test",
                    "library.sysml",
                    "package Library { attribute def Mass; }",
                    SourceKind::StandardLibrary,
                )
                .unwrap(),
        ];
        let model = services.publication.publish(&sources, []).unwrap();
        let expected = match model.inspection().all_elements().answer {
            QueryAnswer::Resolved(elements) => elements,
            other => panic!("expected complete traversal, got {other:?}"),
        };
        let view = GeneratorModelView::new(model, "digest", "version", QueryLimits::default())
            .expect("complete generator model");

        assert_eq!(view.by_identity.len(), expected.len());
        for element in expected {
            let registered = view
                .by_identity
                .get(&element.entry.identity)
                .expect("canonical traversal entry registered once");
            assert_eq!(registered.entry, element.entry);
            assert_eq!(registered.source, element.source);
        }
        assert_eq!(
            view.roots()
                .unwrap()
                .iter()
                .filter_map(|root| root.name.as_deref())
                .collect::<Vec<_>>(),
            vec!["Workspace"],
            "library provenance remains available to the adapter's workspace-root policy"
        );
    }

    #[test]
    fn incomplete_publication_retains_status_beside_usable_partial_enumeration() {
        let services = Services::new();
        let source = services
            .source
            .admit_memory(
                "generator-test",
                "recovery.sysml",
                "package P { part def Wheel; part broken : ; }",
                SourceKind::Workspace,
            )
            .unwrap();
        let model = services.publication.publish(&[source], []).unwrap();
        let completeness = model.publication().completeness();
        assert!(!completeness.is_complete());

        let view = GeneratorModelView::new(model, "digest", "version", QueryLimits::default())
            .expect("incomplete publications are normal generator inputs");
        assert_eq!(view.publication_completeness(), completeness);
        assert!(!view
            .roots()
            .expect("settled partial roots remain usable")
            .is_empty());
    }

    fn view_for(source: &str) -> GeneratorModelView {
        let services = Services::new();
        let admitted = services
            .source
            .admit_memory(
                "generator-test",
                "model.sysml",
                source,
                SourceKind::Workspace,
            )
            .unwrap();
        let model = services.publication.publish(&[admitted], []).unwrap();
        GeneratorModelView::new(model, "digest", "version", QueryLimits::default()).unwrap()
    }

    fn named(view: &GeneratorModelView, name: &str) -> ElementSummary {
        view.find(None)
            .unwrap()
            .into_iter()
            .find(|element| element.qualified_name == name)
            .unwrap_or_else(|| panic!("missing {name}"))
    }

    #[test]
    fn expression_literal_mapping_preserves_scalar_types() {
        use spec42_generator_protocol::{ExpressionLiteral, LiteralValue as Wire};
        let cases = [
            (EvaluatedScalar::Boolean(true), Wire::Boolean(true)),
            (
                EvaluatedScalar::String("true".into()),
                Wire::String("true".into()),
            ),
            (EvaluatedScalar::Integer(1), Wire::Integer(1)),
            (
                EvaluatedScalar::String("1".into()),
                Wire::String("1".into()),
            ),
            (EvaluatedScalar::Real(1.0), Wire::Real(1.0)),
        ];
        for (owned, expected) in cases {
            assert_eq!(
                expression_literal(&owned),
                ExpressionLiteral {
                    value: expected,
                    units: vec![]
                }
            );
        }
        let quantity = EvaluatedScalar::Quantity {
            magnitude: Box::new(EvaluatedScalar::Quantity {
                magnitude: Box::new(EvaluatedScalar::Real(1.25)),
                unit: "SI::m".into(),
            }),
            unit: "SI::s".into(),
        };
        assert_eq!(
            expression_literal(&quantity),
            ExpressionLiteral {
                value: Wire::Real(1.25),
                units: vec!["SI::m".into(), "SI::s".into()],
            }
        );
    }

    #[test]
    fn expression_query_returns_value_loop_and_guard_trees() {
        use spec42_generator_protocol::{ExpressionNodeKind, ExpressionStatus};
        let view = view_for(
            "package Flow {
                action def Check {
                    attribute score;
                    attribute doubled = score;
                    action pass;
                    if score then pass;
                    while score { action step; }
                }
            }",
        );
        let doubled = named(&view, "Flow::Check::doubled");
        let doubled_expression = view.expression(&doubled.handle).unwrap();
        assert_eq!(doubled_expression.outcome, ExpressionStatus::Resolved);
        let root = doubled_expression.root.expect("value root");
        match &doubled_expression.nodes[root as usize].kind {
            ExpressionNodeKind::FeatureReference { authored, target } => {
                assert_eq!(authored, "score");
                assert!(target.is_some());
            }
            other => panic!("expected a feature reference, got {other:?}"),
        }

        let while_loop = view
            .find(None)
            .unwrap()
            .into_iter()
            .find(|element| element.metaclass.as_str() == "WhileLoopActionUsage")
            .expect("while loop");
        let condition = view.expression(&while_loop.handle).unwrap();
        assert_eq!(condition.outcome, ExpressionStatus::Resolved);

        let guard = view
            .find(None)
            .unwrap()
            .into_iter()
            .find(|element| {
                element.metaclass.as_str() == "BooleanExpression"
                    && view.expression(&element.handle).unwrap().outcome
                        == ExpressionStatus::Resolved
            })
            .expect("succession guard expression");
        let guard_tree = view.expression(&guard.handle).unwrap();
        let root = guard_tree.root.expect("guard root");
        match &guard_tree.nodes[root as usize].kind {
            ExpressionNodeKind::FeatureReference { authored, .. } => assert_eq!(authored, "score"),
            other => panic!("expected the guard reference, got {other:?}"),
        }
    }

    #[test]
    fn connector_ends_keep_the_usage_hop_of_a_dotted_end() {
        use spec42_generator_protocol::{ConnectorEndEndpoint, EndpointTarget};
        let view = view_for(
            "package Sense {
                part def Sensor { attribute reading; }
                part def Calibrator { attribute raw; }
                part def SensingSystem {
                    part sensor : Sensor;
                    part calibrator : Calibrator;
                    connect sensor.reading to calibrator.raw;
                }
            }",
        );
        let connector = view
            .find(None)
            .unwrap()
            .into_iter()
            .find(|element| element.metaclass.as_str() == "ConnectionUsage")
            .expect("connection");
        let ends = view.connector_ends(&connector.handle).unwrap();
        assert_eq!(ends.len(), 2);
        assert_eq!(ends[0].index, 0);
        assert_eq!(ends[1].index, 1);
        let path = |end: &spec42_generator_protocol::ConnectorEnd| match &end.endpoint {
            ConnectorEndEndpoint::FeatureChain { path, authored } => {
                let names = path
                    .iter()
                    .map(|hop| match hop {
                        EndpointTarget::Resolved(element) => element.qualified_name.clone(),
                        other => panic!("unresolved hop {other:?}"),
                    })
                    .collect::<Vec<_>>();
                (authored.clone(), names)
            }
            other => panic!("expected a feature chain, got {other:?}"),
        };
        let (authored, hops) = path(&ends[0]);
        assert_eq!(authored, "sensor::reading");
        assert_eq!(
            hops,
            vec!["Sense::SensingSystem::sensor", "Sense::Sensor::reading",]
        );
        let (authored, hops) = path(&ends[1]);
        assert_eq!(authored, "calibrator::raw");
        assert_eq!(
            hops,
            vec!["Sense::SensingSystem::calibrator", "Sense::Calibrator::raw",]
        );
    }
}
