use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

use sysml_contract::{CASE_ACTOR_EDGE, CASE_SUBJECT_EDGE, INCLUDE_USE_CASE_EDGE};

use crate::{
    ElementDetails, ElementKind, ElementSearch, ElementSource, FeatureDirection,
    PublishedResolution, QueryAnswer, QueryOutcome, RelationshipOutcome, RelationshipProvenance,
    RelationshipTarget, SourceLocation, StateSubactionKind, SymbolEntry, SymbolId,
    ViewExposureObstacle, ViewSelectionObstacle, ViewSelectionOutcome,
};

pub use sysml_contract::{
    DiagramCompartmentKind, DiagramCompartmentProvenance, DiagramRelationshipKind,
    DiagramStateVertexKind, DiagramViewKind,
};

/// The standard library declaration name each view kind is defined by.
///
/// Deliberately not a method on [`DiagramViewKind`]: matching a projected catalog entry against a
/// library declaration is how *this* authority finds a view definition, not part of the vocabulary
/// a consumer is handed.
const fn definition_name(kind: DiagramViewKind) -> &'static str {
    match kind {
        DiagramViewKind::General => "GeneralView",
        DiagramViewKind::Interconnection => "InterconnectionView",
        DiagramViewKind::ActionFlow => "ActionFlowView",
        DiagramViewKind::StateTransition => "StateTransitionView",
        DiagramViewKind::Sequence => "SequenceView",
        DiagramViewKind::Browser => "BrowserView",
        DiagramViewKind::Grid => "GridView",
        DiagramViewKind::Geometry => "GeometryView",
    }
}

/// One authored standard view usage, as the catalog publishes it.
///
/// The display name is not carried. It is the view usage's authored name -- or, where the usage
/// is anonymous, its `::`-joined display path -- both of which the publication already stores.
/// A catalog of every authored view would allocate one copy per entry for text only a picker
/// renders; a consumer reads it with [`PublishedResolution::diagram_view_name`] instead, which
/// borrows and applies the same fallback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramViewCatalogEntry {
    pub kind: DiagramViewKind,
    pub semantic_id: SymbolId,
    pub reference: DiagramSemanticReference,
    pub source: SourceLocation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagramSemanticReference {
    Qualified {
        document: Box<str>,
        qualified_name: Box<str>,
    },
    SourceAnchor {
        document: Box<str>,
        owner_qualified_name: Option<Box<str>>,
        kind: ElementKind,
        range: crate::TextRange,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagramIncompleteReason {
    ParseRecovery,
    UnsupportedSyntax {
        diagnostics: Box<[crate::UnsupportedConstructId]>,
    },
    NonConverged,
    ExposureUnresolved {
        exposure: SymbolId,
    },
    ExposureAmbiguous {
        exposure: SymbolId,
    },
    ExposureUnsupported {
        exposure: SymbolId,
    },
    RelationshipUnresolved {
        relationship: DiagramRelationshipKind,
    },
    RelationshipAmbiguous {
        relationship: DiagramRelationshipKind,
    },
    RelationshipUnsupported {
        relationship: DiagramRelationshipKind,
    },
    ViewFilterUnresolved,
    ViewFilterAmbiguous,
    ViewFilterUnsupported,
    ViewRenderingUnresolved,
    ViewRenderingAmbiguous,
    ViewRenderingUnsupported,
    GeometryFactsUnavailable,
    SequenceMessageEndpointOutsideLifeline,
    SequenceOrderingCycle {
        witness: Box<[DiagramSequenceCycleStep]>,
    },
    SequenceContentOmitted {
        elements: Box<[DiagramOccurrenceIdentity]>,
    },
}

/// One edge of an actual closed precedence path, retained by the projection owner.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct DiagramSequenceCycleStep {
    pub source: DiagramOccurrenceIdentity,
    pub target: DiagramOccurrenceIdentity,
    pub events: Box<[DiagramOccurrenceIdentity]>,
    pub authored: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramElement {
    /// Identity of this element occurrence in the projected containment context.
    ///
    /// This is deliberately distinct from `semantic_id`: one inherited feature declaration may
    /// occur below several typed usages in the same diagram. Consumers use this identity for
    /// layout, expansion and containment, and use `semantic_id` for navigation and model queries.
    pub occurrence_id: DiagramOccurrenceIdentity,
    pub semantic_id: SymbolId,
    pub reference: DiagramSemanticReference,
    pub kind: ElementKind,
    /// KerML effectiveName for display, including an unnamed redefinition's inherited name.
    /// Authored identification and naming provenance remain owned by the publication.
    pub name: Option<Box<str>>,
    /// The authored result expression of an anonymous required constraint in a General View.
    pub required_constraint_text: Option<Box<str>>,
    /// A use case's objective, as its `objective` compartment shows it in a General View
    /// (SysML Table 23): the objective's documentation, else its name.
    pub objective_text: Option<Box<str>>,
    /// The `doc` text of a requirement in a General View, and of an action in a General or
    /// Action Flow View. A requirement usage that documents nothing itself has the text of the
    /// definitions that type it, as its row in a requirement table does.
    pub documentation: Option<Box<str>>,
    /// What an accept, send or assignment action does, as written (`accept Press`,
    /// `assign level := 0`). For a state's entry, do or exit action that only holds other
    /// actions: what those do, joined by `; `.
    pub action_text: Option<Box<str>>,
    /// Authored FeatureTyping for compact labels; not the effective-type closure.
    pub typing: DiagramElementTyping,
    pub owner: Option<DiagramOccurrenceIdentity>,
    pub source: SourceLocation,
    pub compartments: Box<[DiagramCompartment]>,
    /// The authored multiplicity of this element's declaration (`joints : Motor[6]`), which its
    /// label shows. `Absent` when no `[...]` was written.
    pub multiplicity: crate::MultiplicityFacts,
    /// The authored direction (`in` / `out` / `inout`) of a port or of a directed feature such
    /// as a parameter of an action. `None` for an element with no authored direction; a
    /// renderer must not derive a side from this element's name or its owner's when it is
    /// `None`.
    pub direction: Option<FeatureDirection>,
    /// Whether a port's authored typing conjugates the definition it names (`port p : ~PD;`).
    /// `false` for a port with no conjugated typing and for every non-port element.
    pub conjugated: bool,
    /// Whether this is the entry, do or exit action of the state that owns it. The three are
    /// action usages that only their membership tells apart, so it is carried here; `None` for
    /// every other element.
    pub state_subaction: Option<StateSubactionKind>,
    /// On a conditional succession: when it is taken. `None` for every other element.
    pub succession_guard: Option<DiagramSuccessionGuard>,
    /// Effective direction in this occurrence. On a port this aggregates its directed
    /// features and applies its conjugated typing. On a directed member it starts with the
    /// authored direction. Both apply enclosing port conjugations along the occurrence path,
    /// without changing `direction`. `None` when no direction is available.
    pub feature_direction: Option<FeatureDirection>,
    /// In a browser view: how this row is a member of its parent and whether its own members
    /// are in the projection. `None` in every other view kind.
    pub browser_row: Option<DiagramBrowserRow>,
}

/// How a browser row belongs to the row above it (SysML 9.2.20.2.2 presents membership, which
/// for a type includes the members it inherits).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DiagramMembership {
    Owned,
    Inherited,
}

/// Whether a browser row's own members are in the projection. A browser loads its exposed roots
/// and their members; further branches load when the client asks for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DiagramBrowserMembers {
    None,
    Loaded,
    Unloaded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DiagramBrowserRow {
    pub membership: DiagramMembership,
    pub members: DiagramBrowserMembers,
}

/// When a conditional succession is taken (SysML 7.17.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagramSuccessionGuard {
    /// The guard expression as it is written, with its white space collapsed.
    Condition(Box<str>),
    /// `else`: taken when the guards of the conditional successions before it are all false.
    Else,
}

/// A stable, contextual identity for one occurrence in a diagram projection.
///
/// The path starts at an exposed semantic root and ends at the declaration presented at this
/// occurrence. Keeping the canonical semantic identities in the path makes the identity
/// deterministic without deriving semantics from names or rendered labels.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DiagramOccurrenceIdentity {
    pub semantic_path: Box<[SymbolId]>,
    /// The length-prefixed concatenation of the path's boundary tokens.
    ///
    /// Diagram scene ids are published to generators and reports, so the key is the token text,
    /// not the handles. It is settled once when the occurrence is created -- where the
    /// publication is in hand -- rather than re-derived at each of the places that format a scene
    /// id. Ordered after `semantic_path` so the derived `Ord` still compares paths, which is the
    /// same order: a handle sorts as its token does.
    key: Box<str>,
}

impl DiagramOccurrenceIdentity {
    fn root(semantic_id: SymbolId, token: &str) -> Self {
        let mut key = String::new();
        push_key_segment(&mut key, token);
        Self {
            semantic_path: vec![semantic_id].into_boxed_slice(),
            key: key.into(),
        }
    }

    fn child(&self, semantic_id: SymbolId, token: &str) -> Self {
        let mut path = self.semantic_path.to_vec();
        path.push(semantic_id);
        let mut key = self.key.to_string();
        push_key_segment(&mut key, token);
        Self {
            semantic_path: path.into_boxed_slice(),
            key: key.into(),
        }
    }

    fn contains(&self, semantic_id: SymbolId) -> bool {
        self.semantic_path.contains(&semantic_id)
    }

    fn semantic_id(&self) -> SymbolId {
        *self
            .semantic_path
            .last()
            .expect("a diagram occurrence path is never empty")
    }

    /// The settled boundary form of this occurrence.
    pub fn stable_key(&self) -> &str {
        &self.key
    }
}

fn push_key_segment(key: &mut String, token: &str) {
    key.push_str(&token.len().to_string());
    key.push(':');
    key.push_str(token);
}

/// Authored FeatureTyping of a projected element, for compact node labels.
///
/// This is the declaration's [`crate::details::ElementDetails::typing`] family, not its
/// effective-type closure. Implied library types inherited through subsetting `Parts::parts`,
/// `Items::items`, and the rest of the kernel chain belong in inspectors and queries, not on
/// every diagram node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagramElementTyping {
    Absent,
    Resolved(Box<[SymbolId]>),
    Partial(Box<[SymbolId]>),
    Ambiguous(Box<[SymbolId]>),
    Unresolved,
    Unsupported,
    Recovery,
    Incomplete,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramCompartment {
    pub kind: DiagramCompartmentKind,
    pub provenance: DiagramCompartmentProvenance,
    pub members: Box<[DiagramOccurrenceIdentity]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagramRelationshipTarget {
    Resolved(DiagramRelationshipEndpoint),
    Ambiguous(Box<[DiagramRelationshipEndpoint]>),
    Unresolved,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramRelationshipEndpoint {
    pub semantic_id: SymbolId,
    pub occurrence: DiagramEndpointOccurrence,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagramEndpointOccurrence {
    Resolved(DiagramOccurrenceIdentity),
    Ambiguous(Box<[DiagramOccurrenceIdentity]>),
    OutsideProjection,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramRelationship {
    /// Position of this relationship among the source element's published relationships.
    pub ordinal: u32,
    pub source: DiagramOccurrenceIdentity,
    pub source_semantic_id: SymbolId,
    pub kind: DiagramRelationshipKind,
    pub target: DiagramRelationshipTarget,
    pub provenance: RelationshipProvenance,
    pub source_location: Option<SourceLocation>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagramEdgeKind {
    Containment,
    Connector,
    Flow,
    Succession,
    Transition,
    InitialState,
    Traceability(DiagramTraceabilityKind),
    Relationship(Box<str>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagramTraceabilityKind {
    Satisfy,
    NotSatisfy,
    Verify,
    Derivation,
}

struct TraceabilityEdge {
    origin: DiagramOccurrenceIdentity,
    source: DiagramOccurrenceIdentity,
    target: DiagramOccurrenceIdentity,
    kind: DiagramTraceabilityKind,
    provenance: RelationshipProvenance,
    location: SourceLocation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramEdge {
    /// Index into the projection's `elements` of the element this edge was composed for: the
    /// contained element for containment, the state for an initial-state edge, the transition or
    /// connector usage for a composed edge.
    pub origin: u32,
    pub source: DiagramOccurrenceIdentity,
    pub source_semantic_id: SymbolId,
    pub target: DiagramOccurrenceIdentity,
    pub target_semantic_id: SymbolId,
    pub kind: DiagramEdgeKind,
    pub provenance: RelationshipProvenance,
    pub source_location: Option<SourceLocation>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagramScene {
    General,
    Interconnection,
    ActionFlow,
    StateTransition(DiagramStateTransitionScene),
    Sequence(DiagramSequenceScene),
    Browser,
    Grid,
    Geometry,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramSequenceScene {
    pub lifelines: Box<[DiagramOccurrenceIdentity]>,
    pub messages: Box<[DiagramSequenceMessage]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramSequenceMessage {
    /// Index into the projection's `elements` of the message usage.
    pub origin: u32,
    pub label: Option<Box<str>>,
    pub source: DiagramSequenceEndpoint,
    pub target: DiagramSequenceEndpoint,
    pub order: DiagramSequenceOrder,
    pub provenance: RelationshipProvenance,
    pub source_location: SourceLocation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagramSequenceEndpoint {
    Resolved(DiagramOccurrenceIdentity),
    Ambiguous,
    Unresolved,
    Unsupported,
    OutsideLifeline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagramSequenceOrder {
    Resolved(u32),
    Cyclic,
    BlockedByCycle,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramStateTransitionScene {
    pub machine: Option<SymbolId>,
    pub vertices: Box<[DiagramStateVertex]>,
    pub transitions: Box<[DiagramStateTransition]>,
}

/// One vertex of a state-transition scene.
///
/// The label is not carried: it is the element's authored name, which the publication already
/// stores. A consumer that renders one reads it with [`PublishedResolution::symbol_name`], which
/// borrows from the settled symbol blob, rather than being handed a copy per vertex.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiagramStateVertex {
    pub semantic_id: SymbolId,
    pub kind: DiagramStateVertexKind,
    pub source: SourceLocation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagramTransitionFeature {
    Absent,
    Resolved {
        label: Box<str>,
        target: SymbolId,
        source: SourceLocation,
    },
    Unresolved,
    Ambiguous,
    Unsupported,
}

/// Whether a state-transition edge is the machine's initial-state edge or an authored transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DiagramTransitionRole {
    Initial,
    Transition,
}

impl DiagramTransitionRole {
    /// The suffix a scene id carries for this role.
    pub const fn scene_suffix(self) -> &'static str {
        match self {
            Self::Initial => "initial",
            Self::Transition => "edge",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramStateTransition {
    /// Index into the projection's `elements` of the element the transition was composed for.
    pub origin: u32,
    pub role: DiagramTransitionRole,
    pub label: Option<Box<str>>,
    pub source: SymbolId,
    pub target: SymbolId,
    pub trigger: DiagramTransitionFeature,
    pub guard: DiagramTransitionFeature,
    pub effect: DiagramTransitionFeature,
    pub provenance: RelationshipProvenance,
    pub source_location: SourceLocation,
}

/// A view the model does not author: the General View the semantic authority offers for a
/// document, so that a model without `view` usages can still be drawn.
///
/// It exposes each named top-level member of the document, without recursion, exactly as an
/// authored `view` with one `expose <name>;` per member and no filter would. A recursive expose
/// would open every nested element at once; exposing the members alone draws them closed, to be
/// opened through disclosure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramDefaultView {
    pub kind: DiagramViewKind,
    /// The document the view is offered for, spanning its exposed members from the first to the
    /// last: the source the view is derived from.
    pub source: SourceLocation,
    /// The exposed top-level members, in source order.
    pub exposed: Box<[SymbolId]>,
}

/// The authored `view` usage equivalent to a default view, in parts for an edit to spell out:
/// `view <name> : <definition> { expose <member>; ... }`, declared in the document's root
/// namespace. There each `expose` names the document's own top-level member, which the root
/// namespace finds before any member of another document. The definition and members are
/// handles; an edit spells them with `import_path` and `import_reference_spelling`, which this
/// query has checked can spell each one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramViewDeclaration {
    /// A name no root namespace member of the workspace or its libraries has.
    pub name: DiagramViewName,
    /// The standard view definition that types the view.
    pub definition: SymbolId,
    /// The exposed members, in the default view's order.
    pub exposes: Box<[SymbolId]>,
}

/// The name of an added view: `overview`, or `overview2`, `overview3`, ... when that is taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiagramViewName {
    ordinal: u32,
}

impl DiagramViewName {
    pub fn spelling(self) -> String {
        match self.ordinal {
            1 => "overview".to_owned(),
            ordinal => format!("overview{ordinal}"),
        }
    }
}

/// An authored view usage that no standard view definition types, so no view kind draws it:
/// typed by a view definition such as `view def TreeView;` that specializes none of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramNonstandardView {
    pub semantic_id: SymbolId,
    /// The view definitions that type it, none of which is or specializes a standard one.
    pub definitions: Box<[SymbolId]>,
    pub source: SourceLocation,
}

/// The view a projection draws: an authored view usage or a default view of a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagramProjectedView {
    Authored(DiagramViewCatalogEntry),
    Default(DiagramDefaultView),
}

impl DiagramProjectedView {
    pub fn kind(&self) -> DiagramViewKind {
        match self {
            Self::Authored(entry) => entry.kind,
            Self::Default(view) => view.kind,
        }
    }

    /// The document the view belongs to: the authored view's, or the document a default view is
    /// offered for.
    pub fn document(&self) -> crate::DocumentId {
        match self {
            Self::Authored(entry) => entry.source.document,
            Self::Default(view) => view.source.document,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramViewProjection {
    pub view: DiagramProjectedView,
    pub rendering: Option<DiagramRendering>,
    pub element_table: Option<DiagramElementTable>,
    pub textual_fragments: Option<Box<[DiagramTextualFragment]>>,
    pub exposed_roots: Box<[SymbolId]>,
    pub elements: Box<[DiagramElement]>,
    pub relationships: Box<[DiagramRelationship]>,
    pub edges: Box<[DiagramEdge]>,
    pub scene: DiagramScene,
    pub incomplete_reasons: Box<[DiagramIncompleteReason]>,
    /// Port families of an interconnection view's connectors; empty for other view kinds.
    pub port_families: Box<[DiagramPortFamily]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagramRenderingKind {
    ElementTable,
    InterconnectionDiagram,
    TreeDiagram,
    TextualNotation,
    RelationshipMatrix,
}

/// The effective rendering selected by the semantic model. An absent rendering uses the view's
/// default notation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagramRendering {
    Supported {
        target: SymbolId,
        kind: DiagramRenderingKind,
    },
    Matrix {
        target: SymbolId,
        selection: DiagramMatrixSelection,
    },
    Unsupported {
        target: SymbolId,
        kind: Option<DiagramRenderingKind>,
    },
    Unresolved,
    Ambiguous,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiagramMatrixSelection {
    pub relationship: DiagramMatrixRelationship,
    pub rows: DiagramMatrixRows,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagramMatrixRelationship {
    Satisfaction,
    Verification,
    Derivation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagramMatrixRows {
    Source,
    Target,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramElementTable {
    pub columns: Box<[DiagramTableColumn]>,
    pub rows: Box<[DiagramTableRow]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagramTableColumn {
    Identifier,
    Name,
    Documentation,
    View { view: SymbolId, name: Box<str> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramTableRow {
    pub element: SymbolId,
    pub source: SourceLocation,
    /// One cell per column, in column order. An empty cell has no value.
    pub cells: Box<[Option<Box<str>>]>,
    /// The one feature each custom cell shows, keyed by the cell's column index. A cell that
    /// shows several features, or none, has no entry.
    pub cell_features: BTreeMap<usize, SymbolId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramTextualFragment {
    pub source: SourceLocation,
    /// Owned declarations excluded by the view's active filters.
    pub excluded: Box<[crate::TextRange]>,
}

/// Connectors whose ports belong to one family of related port definitions.
///
/// A connector's port type is the most specific port definition every end's typing specializes
/// (reflexively, conjugation ignored, standard-library definitions excluded). Port types related
/// by specialization within one view form a family. A connector without such a type (unrelated
/// or untyped ends, ends that are not ports) belongs to no family.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramPortFamily {
    /// The family's most general port types, which name it.
    pub general: Box<[SymbolId]>,
    /// Every connector port type in the family, in qualified-name order.
    pub types: Box<[SymbolId]>,
    /// The connector elements in the family, in occurrence order.
    pub connectors: Box<[DiagramOccurrenceIdentity]>,
}

impl PublishedResolution {
    /// The occurrence identity of an exposed root, as the projection spells it.
    ///
    /// An occurrence carries its published scene key, which is derived from boundary tokens, so
    /// only the publication can mint one. A consumer that has a root handle and wants the
    /// occurrence the projection uses for it asks here instead of assembling the path itself.
    pub fn diagram_root_occurrence(&self, root: SymbolId) -> Option<DiagramOccurrenceIdentity> {
        let token = self.symbol_token(root)?;
        Some(DiagramOccurrenceIdentity::root(root, token.as_str()))
    }

    /// The display name of one catalogued diagram view, borrowed from this publication.
    ///
    /// The authored name where the view usage has one, and its `::`-joined display path where it
    /// is anonymous. The fallback is the authority's rule, not a consumer's, so it lives here
    /// rather than being re-decided at each edge that renders a view picker.
    pub fn diagram_view_name(&self, view: SymbolId) -> Option<&str> {
        self.symbol_name(view).or_else(|| self.qualified_name(view))
    }

    /// Every authored view usage with the standard view kinds it is catalogued as: for each of
    /// its types, the most specific standard view definitions that type conforms to. `None` if
    /// the standard library defines a standard view definition more than once.
    fn classified_view_usages(&self) -> Option<Vec<(SymbolEntry, BTreeSet<DiagramViewKind>)>> {
        let mut definitions = BTreeMap::new();
        for kind in DiagramViewKind::ALL {
            let entries = resolved_values(self.search_elements(ElementSearch {
                kind: ElementKind::ViewDefinition,
                source: ElementSource::StandardLibrary,
            }));
            let matches = entries
                .iter()
                .filter(|entry| entry.name.as_deref() == Some(definition_name(kind)))
                .collect::<Vec<_>>();
            if matches.len() > 1 {
                return None;
            }
            if let Some(entry) = matches.first() {
                definitions.insert(entry.identity, kind);
            }
        }

        let mut usages = Vec::new();
        for entry in resolved_values(self.search_elements(ElementSearch {
            kind: ElementKind::ViewUsage,
            source: ElementSource::Workspace,
        })) {
            let types = resolved_values(self.direct_types(entry.identity));
            let supertypes = |symbol| {
                resolved_values(
                    self.all_supertypes(symbol, crate::SpecializationScope::Subclassification),
                )
            };
            // Each authored type contributes the most specific standard view definitions it
            // conforms to. `StateTransitionView` and `ActionFlowView` specialize
            // `InterconnectionView`; a view typed by one of them is that view, not also an
            // interconnection view.
            let kinds = types
                .iter()
                .flat_map(|ty| {
                    let standard = std::iter::once(ty.symbol)
                        .chain(supertypes(ty.symbol).iter().copied())
                        .filter(|symbol| definitions.contains_key(symbol))
                        .collect::<BTreeSet<_>>();
                    standard
                        .iter()
                        .filter(|general| {
                            !standard.iter().any(|specific| {
                                specific != *general && supertypes(*specific).contains(general)
                            })
                        })
                        .map(|definition| definitions[definition])
                        .collect::<Vec<_>>()
                })
                .collect::<BTreeSet<_>>();
            usages.push((entry, kinds));
        }
        Some(usages)
    }

    /// The authored view usages no standard view definition types, with the view definitions
    /// that do. The catalog cannot draw them -- it does not know their view kind -- so they are
    /// reported, never silently dropped.
    pub fn diagram_nonstandard_views(&self) -> QueryOutcome<Box<[DiagramNonstandardView]>> {
        let Some(usages) = self.classified_view_usages() else {
            return self
                .model
                .query_outcome(QueryAnswer::Ambiguous(Box::new([])));
        };
        let mut views = usages
            .into_iter()
            .filter(|(_, kinds)| kinds.is_empty())
            .map(|(entry, _)| DiagramNonstandardView {
                semantic_id: entry.identity,
                definitions: resolved_values(self.direct_types(entry.identity))
                    .iter()
                    .map(|ty| ty.symbol)
                    .collect(),
                source: entry.location,
            })
            .collect::<Vec<_>>();
        views.sort_by_key(|view| view.semantic_id);
        self.model
            .query_outcome(QueryAnswer::Resolved(views.into_boxed_slice()))
    }

    pub fn diagram_view_catalog(&self) -> QueryOutcome<Box<[DiagramViewCatalogEntry]>> {
        let Some(usages) = self.classified_view_usages() else {
            return self
                .model
                .query_outcome(QueryAnswer::Ambiguous(Box::new([])));
        };
        let mut catalog = Vec::new();
        for (entry, kinds) in usages {
            for kind in kinds {
                catalog.push(DiagramViewCatalogEntry {
                    kind,
                    semantic_id: entry.identity,
                    reference: semantic_reference(
                        &entry,
                        self.qualified_name(entry.identity).unwrap_or_default(),
                        entry.owner.and_then(|owner| self.qualified_name(owner)),
                        self.document_identity(entry.location.document)
                            .unwrap_or_default(),
                    ),
                    source: entry.location,
                });
            }
        }
        // A handle sorts as its canonical identity does, so this is the identity order the
        // catalog has always published, without materialising either string.
        catalog.sort_by_key(|a| a.semantic_id);
        self.model
            .query_outcome(QueryAnswer::Resolved(catalog.into_boxed_slice()))
    }

    /// The default views of the workspace documents: one General View for each document that has
    /// a named top-level member, in document order. They are offered alongside the authored
    /// catalog, never in place of it; see [`DiagramDefaultView`].
    pub fn diagram_default_views(&self) -> QueryOutcome<Box<[DiagramDefaultView]>> {
        self.model.query_outcome(QueryAnswer::Resolved(
            self.default_views().into_boxed_slice(),
        ))
    }

    /// The default views, which every publication can list; see `diagram_default_views`.
    fn default_views(&self) -> Vec<DiagramDefaultView> {
        let mut by_document = BTreeMap::<crate::DocumentId, Vec<SymbolEntry>>::new();
        for entry in self
            .diagram_entries_for(ElementSource::Workspace)
            .into_values()
        {
            // An `expose` of an alias's name exposes the aliased element, and a comment or
            // documentation is not a model element a view draws, so neither is exposed itself.
            if entry.owner.is_none()
                && entry.name.is_some()
                && entry.kind != ElementKind::Alias
                && !entry.kind.conforms_to(ElementKind::AnnotatingElement)
            {
                by_document
                    .entry(entry.location.document)
                    .or_default()
                    .push(entry);
            }
        }
        by_document
            .into_values()
            .map(|mut members| {
                members.sort_by_key(|member| member.declaration_range.start);
                let first = members.first().expect("a document group has a member");
                let last = members.last().expect("a document group has a member");
                DiagramDefaultView {
                    kind: DiagramViewKind::General,
                    source: SourceLocation {
                        range: crate::TextRange {
                            start: first.declaration_range.start,
                            end: last.declaration_range.end,
                        },
                        ..first.location
                    },
                    exposed: members.iter().map(|member| member.identity).collect(),
                }
            })
            .collect()
    }

    /// The `view` usage that declares the default view of `document` as `kind` in the model.
    /// `Unresolved` if the document has no such default view; `Unsupported` if the standard
    /// library lacks the view definition or an exposed member cannot be spelled.
    pub fn diagram_default_view_declaration(
        &self,
        document: crate::DocumentId,
        kind: DiagramViewKind,
    ) -> QueryOutcome<DiagramViewDeclaration> {
        let views = match self.diagram_default_views().answer {
            QueryAnswer::Resolved(views) => views,
            QueryAnswer::Ambiguous(_) => {
                return self
                    .model
                    .query_outcome(QueryAnswer::Ambiguous(Box::new([])));
            }
            QueryAnswer::Unsupported => return self.model.query_outcome(QueryAnswer::Unsupported),
            QueryAnswer::Unresolved => return self.model.query_outcome(QueryAnswer::Unresolved),
            QueryAnswer::Recovery => return self.model.query_outcome(QueryAnswer::Recovery),
            QueryAnswer::Incomplete => return self.model.query_outcome(QueryAnswer::Incomplete),
        };
        let Some(view) = views
            .iter()
            .find(|view| view.source.document == document && view.kind == kind)
        else {
            return self.model.query_outcome(QueryAnswer::Unresolved);
        };
        let library_definitions = self.search_elements(ElementSearch {
            kind: ElementKind::ViewDefinition,
            source: ElementSource::StandardLibrary,
        });
        let definitions = resolved_values(library_definitions)
            .iter()
            .filter(|entry| entry.name.as_deref() == Some(definition_name(kind)))
            .map(|entry| entry.identity)
            .collect::<Vec<_>>();
        let definition = match definitions.as_slice() {
            [definition] => *definition,
            [] => return self.model.query_outcome(QueryAnswer::Unsupported),
            _ => {
                return self
                    .model
                    .query_outcome(QueryAnswer::Ambiguous(Box::new([])));
            }
        };
        // The edit spells each handle; refuse here what it could not spell.
        if self.import_path(definition).is_none()
            || view
                .exposed
                .iter()
                .any(|member| self.import_reference_spelling(*member).is_none())
        {
            return self.model.query_outcome(QueryAnswer::Unsupported);
        }
        // An unused root name, so the view neither collides with nor shadows another member.
        let taken = self
            .diagram_entries()
            .into_values()
            .filter(|entry| entry.owner.is_none())
            .filter_map(|entry| entry.name)
            .collect::<BTreeSet<_>>();
        let name = (1..)
            .map(|ordinal| DiagramViewName { ordinal })
            .find(|name| !taken.contains(name.spelling().as_str()))
            .expect("an unbounded sequence of names has an unused one");
        self.model
            .query_outcome(QueryAnswer::Resolved(DiagramViewDeclaration {
                name,
                definition,
                exposes: view.exposed.clone(),
            }))
    }

    /// The projection of the default view of `document` as `kind`: `Unresolved` if the document
    /// has no such default view.
    pub fn diagram_default_view(
        &self,
        document: crate::DocumentId,
        kind: DiagramViewKind,
    ) -> QueryOutcome<DiagramViewProjection> {
        let views = self.default_views();
        let Some(view) = views
            .into_iter()
            .find(|view| view.source.document == document && view.kind == kind)
        else {
            return self.model.query_outcome(QueryAnswer::Unresolved);
        };
        let exposed = view.exposed.clone();
        self.project_view(
            DiagramProjectedView::Default(view),
            &exposed,
            BTreeSet::new(),
            &|_| false,
        )
    }

    /// The projection of `view` as its first catalogued kind. A view typed by more than one
    /// standard view definition has one catalog entry per kind; `diagram_view_of_kind` projects a
    /// chosen one.
    pub fn diagram_view(&self, view: SymbolId) -> QueryOutcome<DiagramViewProjection> {
        self.project_diagram_view(view, None, &|_| false)
    }

    /// The projection of `view`, as the catalogued `kind` when one is given, with the browser
    /// branches `expanded` names loaded. `expanded` is asked about the stable key of each
    /// occurrence (see [`DiagramOccurrenceIdentity::stable_key`]); other view kinds ignore it.
    pub fn diagram_view_expanding(
        &self,
        view: SymbolId,
        kind: Option<DiagramViewKind>,
        expanded: &dyn Fn(&str) -> bool,
    ) -> QueryOutcome<DiagramViewProjection> {
        self.project_diagram_view(view, kind, expanded)
    }

    /// The projection of `view` as the catalogued `kind`: `Unresolved` if `view` is not
    /// catalogued with that kind.
    pub fn diagram_view_of_kind(
        &self,
        view: SymbolId,
        kind: DiagramViewKind,
    ) -> QueryOutcome<DiagramViewProjection> {
        self.project_diagram_view(view, Some(kind), &|_| false)
    }

    fn project_diagram_view(
        &self,
        view: SymbolId,
        kind: Option<DiagramViewKind>,
        expanded: &dyn Fn(&str) -> bool,
    ) -> QueryOutcome<DiagramViewProjection> {
        let catalog = match self.diagram_view_catalog().answer {
            QueryAnswer::Resolved(value) => value,
            QueryAnswer::Ambiguous(_) => {
                return self
                    .model
                    .query_outcome(QueryAnswer::Ambiguous(Box::new([])));
            }
            QueryAnswer::Unsupported => {
                return self.model.query_outcome(QueryAnswer::Unsupported);
            }
            QueryAnswer::Unresolved => return self.model.query_outcome(QueryAnswer::Unresolved),
            QueryAnswer::Recovery => return self.model.query_outcome(QueryAnswer::Recovery),
            QueryAnswer::Incomplete => return self.model.query_outcome(QueryAnswer::Incomplete),
        };
        let Some(view_entry) = catalog
            .iter()
            .find(|entry| entry.semantic_id == view && kind.is_none_or(|kind| entry.kind == kind))
            .cloned()
        else {
            return self.model.query_outcome(QueryAnswer::Unresolved);
        };
        let exposed = match self.view_exposed_elements(view).answer {
            QueryAnswer::Resolved(exposed) => exposed,
            QueryAnswer::Ambiguous(_) => {
                return self
                    .model
                    .query_outcome(QueryAnswer::Ambiguous(Box::new([])));
            }
            QueryAnswer::Unsupported => return self.model.query_outcome(QueryAnswer::Unsupported),
            QueryAnswer::Unresolved => return self.model.query_outcome(QueryAnswer::Unresolved),
            QueryAnswer::Recovery => return self.model.query_outcome(QueryAnswer::Recovery),
            QueryAnswer::Incomplete => return self.model.query_outcome(QueryAnswer::Incomplete),
        };
        let reasons = exposed
            .obstacles
            .iter()
            .map(|obstacle| match obstacle {
                ViewExposureObstacle::ExposureUnresolved { exposure } => {
                    DiagramIncompleteReason::ExposureUnresolved {
                        exposure: *exposure,
                    }
                }
                ViewExposureObstacle::ExposureAmbiguous { exposure, .. } => {
                    DiagramIncompleteReason::ExposureAmbiguous {
                        exposure: *exposure,
                    }
                }
                ViewExposureObstacle::ExposureUnsupported { exposure } => {
                    DiagramIncompleteReason::ExposureUnsupported {
                        exposure: *exposure,
                    }
                }
                ViewExposureObstacle::FilterUnresolved { .. } => {
                    DiagramIncompleteReason::ViewFilterUnresolved
                }
                ViewExposureObstacle::FilterAmbiguous { .. } => {
                    DiagramIncompleteReason::ViewFilterAmbiguous
                }
                ViewExposureObstacle::FilterUnsupported { .. } => {
                    DiagramIncompleteReason::ViewFilterUnsupported
                }
            })
            .collect();
        self.project_view(
            DiagramProjectedView::Authored(view_entry),
            &exposed.elements,
            reasons,
            expanded,
        )
    }

    /// The projection of `view` with `exposed` as its exposed elements. Authored and default views
    /// share it, so a default view draws exactly what an authored view with the same exposure
    /// draws. `reasons` carries the incompleteness the exposure already found.
    fn project_view(
        &self,
        view_entry: DiagramProjectedView,
        exposed: &[SymbolId],
        mut reasons: BTreeSet<DiagramIncompleteReason>,
        expanded: &dyn Fn(&str) -> bool,
    ) -> QueryOutcome<DiagramViewProjection> {
        let all = self.diagram_entries();
        let workspace = self
            .diagram_entries_for(ElementSource::Workspace)
            .into_keys()
            .collect::<BTreeSet<_>>();
        // Non-convergence is a property of the whole solve, so every view inherits it. Parser
        // recovery and unsupported syntax are attributed to their documents and reach a view only
        // through the documents it draws from (below), so an unrelated broken file does not mark
        // every view incomplete.
        if self
            .model
            .completeness()
            .obstacles()
            .any(|obstacle| matches!(obstacle, crate::PublicationObstacle::NonConverged))
        {
            reasons.insert(DiagramIncompleteReason::NonConverged);
        }
        // An authored view draws as its `render` selection says; a default view has none.
        let authored_view = match &view_entry {
            DiagramProjectedView::Authored(entry) => Some(entry.semantic_id),
            DiagramProjectedView::Default(_) => None,
        };
        let mut rendering = match &view_entry {
            DiagramProjectedView::Authored(entry) => {
                self.diagram_rendering(entry.semantic_id, entry.kind)
            }
            DiagramProjectedView::Default(_) => None,
        };
        let textual = matches!(
            rendering,
            Some(DiagramRendering::Supported {
                kind: DiagramRenderingKind::TextualNotation,
                ..
            })
        );
        match rendering.as_ref() {
            Some(DiagramRendering::Unsupported { .. }) => {
                reasons.insert(DiagramIncompleteReason::ViewRenderingUnsupported);
            }
            Some(DiagramRendering::Unresolved) => {
                reasons.insert(DiagramIncompleteReason::ViewRenderingUnresolved);
            }
            Some(DiagramRendering::Ambiguous) => {
                reasons.insert(DiagramIncompleteReason::ViewRenderingAmbiguous);
            }
            None | Some(DiagramRendering::Supported { .. } | DiagramRendering::Matrix { .. }) => {}
        }
        let exposed_set = exposed.iter().copied().collect::<BTreeSet<_>>();
        // A recursive expose also exposes everything nested in its target. Those elements are
        // drawn inside their exposed owner, so only an element with no exposed ancestor is a root.
        // A Grid View draws no owner around its members (SysML 9.2.20.2.5: it arranges the exposed
        // elements themselves), so there every exposed element is a root: `expose P::**` puts
        // the requirements in `P` on the grid, not `P` alone.
        let grid = view_entry.kind() == DiagramViewKind::Grid;
        let roots = exposed_set
            .iter()
            .copied()
            .filter(|element| {
                if grid {
                    return true;
                }
                let mut owner = all.get(element).and_then(|entry| entry.owner);
                while let Some(current) = owner {
                    if exposed_set.contains(&current) {
                        return false;
                    }
                    owner = all.get(&current).and_then(|entry| entry.owner);
                }
                true
            })
            .collect::<BTreeSet<_>>();
        let mut interconnection_presentation =
            view_entry.kind() == DiagramViewKind::Interconnection;
        if view_entry.kind() == DiagramViewKind::General {
            if let Some(DiagramRendering::Supported {
                kind: DiagramRenderingKind::InterconnectionDiagram,
                target,
            }) = rendering
            {
                interconnection_presentation = roots.iter().all(|root| {
                    all.get(root).is_some_and(|entry| {
                        matches!(
                            entry.kind,
                            ElementKind::PartDefinition | ElementKind::PartUsage
                        )
                    })
                });
                if !interconnection_presentation {
                    rendering = Some(DiagramRendering::Unsupported {
                        target,
                        kind: Some(DiagramRenderingKind::InterconnectionDiagram),
                    });
                    reasons.insert(DiagramIncompleteReason::ViewRenderingUnsupported);
                }
            }
        }

        let mut direct_children = BTreeMap::<SymbolId, Vec<SymbolId>>::new();
        for entry in all.values() {
            if let Some(owner) = &entry.owner {
                direct_children
                    .entry(*owner)
                    .or_default()
                    .push(entry.identity);
            }
        }
        for children in direct_children.values_mut() {
            children.sort();
            children.dedup();
        }
        let element_table = match rendering {
            Some(DiagramRendering::Supported {
                kind: DiagramRenderingKind::ElementTable,
                target,
            }) => authored_view.map(|view| {
                self.diagram_element_table(
                    view,
                    target,
                    &exposed_set,
                    &all,
                    &direct_children,
                    &mut reasons,
                )
            }),
            _ => None,
        };
        let mut occurrences = BTreeMap::<
            DiagramOccurrenceIdentity,
            (SymbolId, Option<DiagramOccurrenceIdentity>),
        >::new();
        // Each connector with the resolved feature path of each of its ends.
        let mut connected_ports: Vec<(SymbolId, Vec<SymbolId>)> = Vec::new();
        if view_entry.kind() == DiagramViewKind::Interconnection {
            // Reuse the canonical connector paths, including intermediate port hops.
            // Do not expand generic library collections such as Port::subports as if
            // they were contextual physical ports.
            for connector in self.model.all_connectors().iter() {
                for end in connector.ends.iter() {
                    use crate::connection_query::ConnectorEndpoint;
                    match &end.endpoint {
                        ConnectorEndpoint::Feature(RelationshipTarget::Resolved(target)) => {
                            connected_ports.push((connector.identity, vec![*target]));
                        }
                        ConnectorEndpoint::FeatureChain { path, .. } => {
                            let resolved = path
                                .iter()
                                .map_while(|target| match target {
                                    RelationshipTarget::Resolved(target) => Some(*target),
                                    _ => None,
                                })
                                .collect::<Vec<_>>();
                            if !resolved.is_empty() {
                                connected_ports.push((connector.identity, resolved));
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        // A sequence view draws its lifelines, their events and its messages. What a lifeline's
        // type contains (ports, attributes, nested parts, and their types in turn) is drawn
        // nowhere, and grows with the nesting of the types, so below a lifeline only the features
        // a message end resolves to, or contains, are projected.
        let sequence_end_targets = (view_entry.kind() == DiagramViewKind::Sequence)
            .then(|| self.sequence_message_end_targets(&roots, &all))
            .flatten();
        let mut sequence_reach = BTreeMap::<SymbolId, bool>::new();
        let mut queue = VecDeque::new();
        for root in &roots {
            // The scene id of an occurrence is published text, so the boundary token is taken
            // here, once, where the publication is in hand.
            let Some(token) = self.symbol_token(*root) else {
                continue;
            };
            let occurrence = DiagramOccurrenceIdentity::root(*root, token.as_str());
            occurrences.insert(occurrence.clone(), (*root, None));
            queue.push_back(occurrence);
        }
        let mut browser_members =
            BTreeMap::<DiagramOccurrenceIdentity, DiagramBrowserMembers>::new();
        let mut browser_membership =
            BTreeMap::<DiagramOccurrenceIdentity, DiagramMembership>::new();
        while let Some(owner_occurrence) = queue.pop_front() {
            // SysML 9.2.20.2.5: a Grid View arranges the exposed elements and their
            // relationships; their members are not rows or columns of their own.
            if view_entry.kind() == DiagramViewKind::Grid {
                continue;
            }
            let owner = occurrences
                .get(&owner_occurrence)
                .expect("queued diagram occurrence must exist")
                .0;
            // A case's subject and actors are drawn as the parameters they are (SysML 8.2.3.22:
            // `«subject» drone : Drone`, an actor's stick figure), not as the structure of their
            // types: a use case's subject would otherwise draw the whole system beside it.
            if view_entry.kind() == DiagramViewKind::General
                && self.case_parameter_edge(owner).is_some()
            {
                continue;
            }
            // A state usage in an action flow is one node with its parameters. What its machine
            // contains -- states, transitions and their trigger and effect actions -- is the
            // content of a State Transition View, not steps of the flow around it.
            let closed_state = view_entry.kind() == DiagramViewKind::ActionFlow
                && owner_occurrence.semantic_path.len() > 1
                && all
                    .get(&owner)
                    .is_some_and(|entry| entry.kind.conforms_to(ElementKind::StateUsage));
            // Owned and inherited members: a usage also has the features of its types. A browser
            // presents that membership hierarchy, but only as far as it has been opened -- every
            // branch at once repeated each type's members under every usage, thousands of rows
            // for a modest package.
            let mut children = resolved_values(self.effective_features(owner)).to_vec();
            children.extend(
                direct_children
                    .get(&owner)
                    .into_iter()
                    .flatten()
                    .filter_map(|identity| all.get(identity).cloned()),
            );
            children.sort_by_key(|left| left.identity);
            children.dedup_by(|left, right| left.identity == right.identity);
            // An action flow names nodes its action inherits from the library, the `start`
            // and `done` of `Actions::Action`, as the ends of its successions, and a state
            // machine names the `done` of `States::StateAction` as a transition target. Such a
            // feature is a node of the view where a succession or transition of this owner
            // begins or ends at it.
            let library_ends = if matches!(
                view_entry.kind(),
                DiagramViewKind::ActionFlow | DiagramViewKind::StateTransition
            ) {
                self.library_succession_ends(&children, &workspace)
            } else {
                BTreeSet::new()
            };
            let owned_connectors = children
                .iter()
                .map(|child| child.identity)
                .collect::<BTreeSet<_>>();
            // A browser loads the members of its exposed roots and of the branches the client
            // has opened; of any other row it only records that members are there to load.
            let load_members = view_entry.kind() != DiagramViewKind::Browser
                || owner_occurrence.semantic_path.len() == 1
                || expanded(owner_occurrence.stable_key());
            // The namespaces that declare the elements below this occurrence's root. A feature
            // they declare is already laid out on this path; repeating it one level down is the
            // recursion of a type through its own features (an enumeration value typed by its
            // enumeration has the enumeration's values as features). Expanding those repeats
            // every ordering of the features, factorial in their number. A browser shows that
            // membership, one opened branch at a time, so it keeps it.
            let path_declarers = if view_entry.kind() == DiagramViewKind::Browser {
                BTreeSet::new()
            } else {
                owner_occurrence.semantic_path[1..]
                    .iter()
                    .filter_map(|element| all.get(element).and_then(|entry| entry.owner))
                    .collect::<BTreeSet<_>>()
            };
            let mut has_members = false;
            for child in &children {
                // A use case's objective is drawn in its `objective` compartment, not as a node.
                if view_entry.kind() == DiagramViewKind::General
                    && is_use_case(
                        all.get(&owner)
                            .map_or(ElementKind::Package, |entry| entry.kind),
                    )
                    && self.is_objective(child.identity)
                {
                    continue;
                }
                // An inherited library port is still a port of this contextual part. Omitting
                // it removes resolved connector endpoints (e.g. a purchased sensor's data). It
                // is connected in this occurrence only: an end path that ends at this occurrence
                // (`sensor.data`), or a bare end of a connector this occurrence owns. The same
                // port inherited by another part stays hidden there.
                let inherited_port = view_entry.kind() == DiagramViewKind::Interconnection
                    && child.kind == ElementKind::PortUsage
                    && {
                        let mut path = owner_occurrence.semantic_path.to_vec();
                        path.push(child.identity);
                        connected_ports.iter().any(|(connector, end)| {
                            (1..=end.len()).any(|length| {
                                let hops = &end[..length];
                                hops.last() == Some(&child.identity)
                                    && if length == 1 {
                                        owned_connectors.contains(connector)
                                    } else {
                                        path.ends_with(hops)
                                    }
                            })
                        })
                    };
                if closed_state
                    && self
                        .model
                        .port_direction_and_conjugation(child.identity)
                        .is_none_or(|(direction, _)| direction.is_none())
                {
                    continue;
                }
                if !workspace.contains(&child.identity)
                    && !library_ends.contains(&child.identity)
                    && !inherited_port
                {
                    continue;
                }
                // The element itself repeating keeps its cycle-closing occurrence (below); a
                // different feature of a declaration already on the path is not presented again.
                if !owner_occurrence.contains(child.identity)
                    && child
                        .owner
                        .is_some_and(|declarer| path_declarers.contains(&declarer))
                {
                    continue;
                }
                // Lowering structure is not part of the browsed model: the ends a `flow` declares
                // for its endpoints, the anonymous features under them, and value expressions,
                // which the attribute that owns them already presents.
                if view_entry.kind() == DiagramViewKind::Browser
                    && (child.kind == ElementKind::FlowEnd
                        || child.kind.conforms_to(ElementKind::Expression))
                {
                    continue;
                }
                // Nor is it a node of any other view: a usage's multiplicity (`joints : Motor[6]`)
                // and a KerML expression, with the result features beneath them, are parts of a
                // declaration that its own notation shows (SysML 8.2.3.6 `UsageDeclaration`). A
                // SysML usage that is an expression -- a calculation or a constraint -- is a node.
                if is_declaration_structure(child.kind) {
                    continue;
                }
                if let Some(targets) = &sequence_end_targets {
                    let below_root = owner_occurrence.semantic_path.len() >= 2;
                    let in_structure = below_root
                        && all.get(&owner).is_some_and(|entry| {
                            [
                                ElementKind::PartUsage,
                                ElementKind::PortUsage,
                                ElementKind::ItemUsage,
                            ]
                            .into_iter()
                            .any(|kind| entry.kind.conforms_to(kind))
                        });
                    // The ends a flow declares for its endpoints are lowering structure, as in
                    // the browser; the message's own endpoints are its relationships.
                    if (below_root && child.kind == ElementKind::FlowEnd)
                        || (in_structure
                            && !matches!(
                                child.kind,
                                ElementKind::OccurrenceUsage | ElementKind::SuccessionAsUsage
                            )
                            && !self.reaches_sequence_end(
                                child.identity,
                                targets,
                                &direct_children,
                                &mut sequence_reach,
                            ))
                    {
                        continue;
                    }
                }
                if !self.diagram_view_selects(&view_entry, child.identity, &mut reasons) {
                    continue;
                }
                has_members = true;
                if !load_members {
                    continue;
                }
                let Some(token) = self.symbol_token(child.identity) else {
                    continue;
                };
                let occurrence = owner_occurrence.child(child.identity, token.as_str());
                if view_entry.kind() == DiagramViewKind::Browser {
                    browser_membership.insert(
                        occurrence.clone(),
                        if child.owner == Some(owner) {
                            DiagramMembership::Owned
                        } else {
                            DiagramMembership::Inherited
                        },
                    );
                }
                let inserted = occurrences
                    .insert(
                        occurrence.clone(),
                        (child.identity, Some(owner_occurrence.clone())),
                    )
                    .is_none();
                // Recursive types have an unbounded semantic instance tree. Present the cycle-closing
                // occurrence, but do not invent an arbitrary depth beyond the first repeated declaration.
                if inserted && !owner_occurrence.contains(child.identity) {
                    queue.push_back(occurrence);
                }
            }
            if view_entry.kind() == DiagramViewKind::Browser {
                browser_members.insert(
                    owner_occurrence.clone(),
                    match (has_members, load_members) {
                        (false, _) => DiagramBrowserMembers::None,
                        (true, true) => DiagramBrowserMembers::Loaded,
                        (true, false) => DiagramBrowserMembers::Unloaded,
                    },
                );
            }
        }
        let projected_roots = occurrences
            .iter()
            .filter_map(|(_, (identity, owner))| owner.is_none().then_some(*identity))
            .collect::<BTreeSet<_>>();
        // Relationship usages may be owned outside the exposed subtrees (a deployment
        // allocation normally belongs to the enclosing assembly). Include the authored
        // relationship when its metaclass passes the filter and both of its settled ends
        // are already represented. Do not expose unrelated endpoints or expand its owner. A
        // Grid View's relationship matrix shows the same relationships as cells.
        if matches!(
            view_entry.kind(),
            DiagramViewKind::General | DiagramViewKind::Grid
        ) {
            let represented = occurrences
                .values()
                .map(|(id, _)| *id)
                .collect::<BTreeSet<_>>();
            let already_present = represented.clone();
            for entry in all
                .values()
                .filter(|entry| workspace.contains(&entry.identity))
            {
                let Some((source_kind, target_kind, _)) = general_binary_relationship(entry.kind)
                else {
                    continue;
                };
                if already_present.contains(&entry.identity)
                    || !self.diagram_view_selects(&view_entry, entry.identity, &mut reasons)
                {
                    continue;
                }
                let Some(inspection) = usable_value(self.inspect(entry.identity)) else {
                    continue;
                };
                let end_present = |kind| {
                    inspection.relationships.iter().any(|relationship| {
                    relationship_kind_from_name(relationship.kind) == Some(kind)
                        && matches!(&relationship.target, RelationshipTarget::Resolved(target) if represented.contains(target))
                })
                };
                if !end_present(source_kind) || !end_present(target_kind) {
                    continue;
                }
                let Some(token) = self.symbol_token(entry.identity) else {
                    continue;
                };
                occurrences.insert(
                    DiagramOccurrenceIdentity::root(entry.identity, token.as_str()),
                    (entry.identity, None),
                );
            }
        }
        if view_entry.kind() == DiagramViewKind::Interconnection {
            // Connections between separately exposed modules are commonly owned by
            // their enclosing assembly. Select their canonical endpoint paths, not
            // merely their terminal port declarations: two sensors may inherit the
            // same port while only one sensor is exposed.
            use crate::connection_query::ConnectorEndpoint;
            let represented_paths = occurrences
                .keys()
                .map(|occurrence| occurrence.semantic_path.as_ref())
                .collect::<Vec<_>>();
            let incident = self
                .model
                .all_connectors()
                .iter()
                .filter(|connector| {
                    workspace.contains(&connector.identity)
                        && !occurrences
                            .values()
                            .any(|(id, _)| *id == connector.identity)
                        && connector.ends.len() >= 2
                        && connector.ends.iter().all(|end| match &end.endpoint {
                            ConnectorEndpoint::Feature(RelationshipTarget::Resolved(target)) => {
                                represented_paths
                                    .iter()
                                    .any(|path| path.last() == Some(target))
                            }
                            ConnectorEndpoint::FeatureChain { path, .. } => {
                                let resolved = path
                                    .iter()
                                    .map(|segment| match segment {
                                        RelationshipTarget::Resolved(id) => Some(*id),
                                        _ => None,
                                    })
                                    .collect::<Option<Vec<_>>>();
                                resolved.is_some_and(|resolved| {
                                    represented_paths.iter().any(|shown| {
                                        shown.len() >= 2
                                            && (shown.ends_with(&resolved)
                                                || resolved.ends_with(shown))
                                    })
                                })
                            }
                            _ => false,
                        })
                })
                .map(|connector| connector.identity)
                .collect::<Vec<_>>();
            for identity in incident {
                if !self.diagram_view_selects(&view_entry, identity, &mut reasons) {
                    continue;
                }
                if let Some(token) = self.symbol_token(identity) {
                    occurrences.insert(
                        DiagramOccurrenceIdentity::root(identity, token.as_str()),
                        (identity, None),
                    );
                }
            }
        }
        let traceability = if matches!(
            view_entry.kind(),
            DiagramViewKind::General | DiagramViewKind::Grid
        ) {
            self.diagram_traceability(&view_entry, &mut occurrences, &mut reasons)
        } else {
            Vec::new()
        };
        // The conjugated port definition is minted for every port definition and has no
        // notation of its own (SysML 8.3.12.3); a conjugated port shows it as its typing.
        occurrences.retain(|_, (identity, _)| {
            all.get(identity)
                .is_none_or(|entry| entry.kind != ElementKind::ConjugatedPortDefinition)
        });
        let mut elements = occurrences
            .iter()
            .filter_map(|(occurrence_id, (identity, owner))| {
                all.get(identity).map(|entry| (occurrence_id, owner, entry))
            })
            .map(|(occurrence_id, owner, entry)| {
                // Direction and conjugation are settled facts about an element's own
                // declaration, not derived from its name or its owner's: `None` / `false` for a
                // declaration that carries no such fact, rather than a guess. A port and a
                // parameter of an action both have an authored direction; only a port's typing
                // can conjugate.
                let (direction, conjugated) = self
                    .model
                    .port_direction_and_conjugation(entry.identity)
                    .map(|(direction, conjugated)| {
                        (direction, conjugated && is_port_kind(entry.kind))
                    })
                    .unwrap_or_default();
                let mut feature_direction = if is_port_kind(entry.kind) {
                    self.model.port_feature_direction_of(entry.identity)
                } else {
                    direction
                };
                // One declaration can occur below both P and ~P. Apply conjugation to
                // the occurrence, preserving the declaration's authored direction.
                for pair in occurrence_id.semantic_path.windows(2) {
                    // A conjugated typing reverses inherited members, not features
                    // authored directly in the port usage's own body.
                    if all
                        .get(&pair[1])
                        .is_some_and(|child| child.owner == Some(pair[0]))
                    {
                        continue;
                    }
                    if self
                        .model
                        .port_direction_and_conjugation(pair[0])
                        .is_some_and(|(_, conjugated)| conjugated)
                    {
                        feature_direction = feature_direction.map(|value| match value {
                            FeatureDirection::In => FeatureDirection::Out,
                            FeatureDirection::Out => FeatureDirection::In,
                            FeatureDirection::InOut => FeatureDirection::InOut,
                        });
                    }
                }
                DiagramElement {
                    occurrence_id: occurrence_id.clone(),
                    semantic_id: entry.identity,
                    reference: semantic_reference(
                        entry,
                        self.qualified_name(entry.identity).unwrap_or_default(),
                        entry.owner.and_then(|owner| self.qualified_name(owner)),
                        self.document_identity(entry.location.document)
                            .unwrap_or_default(),
                    ),
                    kind: entry.kind,
                    // A declared name is its own effective name, so it survives an effective
                    // identification the publication cannot answer.
                    name: usable_value(self.effective_identification(entry.identity))
                        .and_then(|identification| match identification.name {
                            crate::EffectiveName::Resolved(name) => Some(name.into()),
                            crate::EffectiveName::Absent
                            | crate::EffectiveName::Unresolved
                            | crate::EffectiveName::NonConverged => None,
                        })
                        .or_else(|| entry.name.clone()),
                    objective_text: if view_entry.kind() == DiagramViewKind::General
                        && is_use_case(entry.kind)
                    {
                        self.use_case_objective_text(entry.identity)
                    } else {
                        None
                    },
                    documentation: self.diagram_documentation(
                        view_entry.kind(),
                        entry,
                        workspace.contains(&entry.identity),
                    ),
                    action_text: self.model.action_text(entry.identity),
                    required_constraint_text: if view_entry.kind() == DiagramViewKind::General {
                        self.model
                            .declaration_of(entry.identity)
                            .and_then(|id| self.model.storage.declaration_facts(id))
                            .and_then(|facts| facts.rare().required_constraint_text.clone())
                    } else {
                        None
                    },
                    typing: diagram_element_typing(self.element_details(entry.identity)),
                    owner: owner.clone(),
                    source: entry.location,
                    compartments: Box::default(),
                    multiplicity: self.model.symbol_multiplicity(entry.identity),
                    direction,
                    conjugated,
                    state_subaction: self.model.state_subaction_kind(entry.identity),
                    succession_guard: self.model.succession_guard(entry.identity),
                    feature_direction,
                    browser_row: (view_entry.kind() == DiagramViewKind::Browser).then(|| {
                        DiagramBrowserRow {
                            membership: browser_membership
                                .get(occurrence_id)
                                .copied()
                                .unwrap_or(DiagramMembership::Owned),
                            members: browser_members
                                .get(occurrence_id)
                                .copied()
                                .unwrap_or(DiagramBrowserMembers::None),
                        }
                    }),
                }
            })
            .collect::<Vec<_>>();
        // A browser presents the model as it is written: siblings in declaration order, not
        // semantic-ID order. Owners are referenced by occurrence identity, so the order is free.
        if view_entry.kind() == DiagramViewKind::Browser {
            elements.sort_by_key(|element| (element.source.document, element.source.range));
        }
        // SysML 8.2.3.11: an Interconnection View shows parts and ports as nodes and connection
        // usages as edges. Attributes, expressions, actions, states, and the rest are not peer
        // boxes here. Keep the connector usages (they are edge origins, filtered out of the node
        // metadata downstream) and every container on a kept element's occurrence path.
        if view_entry.kind() == DiagramViewKind::Interconnection {
            let kept: BTreeSet<SymbolId> = elements
                .iter()
                .filter(|element| {
                    is_interconnection_node(element.kind) || is_connector_edge_element(element.kind)
                })
                .flat_map(|element| element.occurrence_id.semantic_path.iter().copied())
                .collect();
            elements.retain(|element| kept.contains(&element.semantic_id));
        }
        let element_kinds = elements
            .iter()
            .map(|element| (element.semantic_id, element.kind))
            .collect::<BTreeMap<_, _>>();
        // Each occurrence's projected members, in occurrence order, gathered once rather than by
        // scanning every occurrence for each owner.
        let mut members_of = HashMap::<&DiagramOccurrenceIdentity, Vec<_>>::new();
        for (child_occurrence, (child, projected_owner)) in &occurrences {
            if let Some(projected_owner) = projected_owner {
                members_of
                    .entry(projected_owner)
                    .or_default()
                    .push((child_occurrence, child));
            }
        }
        for owner in &mut elements {
            let mut grouped = BTreeMap::<
                (DiagramCompartmentKind, DiagramCompartmentProvenance),
                Vec<DiagramOccurrenceIdentity>,
            >::new();
            for &(child_occurrence, child) in members_of
                .get(&owner.occurrence_id)
                .map_or(&[][..], Vec::as_slice)
            {
                if view_entry.kind() == DiagramViewKind::General
                    && is_use_case(owner.kind)
                    && self.case_parameter_edge(*child).is_some()
                {
                    continue;
                }
                let Some(kind) = element_kinds
                    .get(child)
                    .and_then(|kind| compartment_kind(*kind))
                else {
                    continue;
                };
                let provenance = if all.get(child).and_then(|entry| entry.owner.as_ref())
                    == Some(&owner.semantic_id)
                {
                    DiagramCompartmentProvenance::Direct
                } else {
                    DiagramCompartmentProvenance::Inherited
                };
                grouped
                    .entry((kind, provenance))
                    .or_default()
                    .push(child_occurrence.clone());
            }
            owner.compartments = grouped
                .into_iter()
                .map(|((kind, provenance), members)| DiagramCompartment {
                    kind,
                    provenance,
                    members: members.into_boxed_slice(),
                })
                .collect::<Vec<_>>()
                .into_boxed_slice();
        }
        let mut relationships = Vec::new();
        // For a flow end that names a feature the view does not draw: the drawn element on the
        // authored path to it (`chain_carrier`).
        let mut flow_carriers: Vec<(
            DiagramOccurrenceIdentity,
            DiagramRelationshipKind,
            DiagramOccurrenceIdentity,
        )> = Vec::new();
        // The occurrences of each element the view draws, in element order: the candidates a
        // relationship end chooses among.
        let mut drawn_occurrences = HashMap::<SymbolId, Vec<&DiagramOccurrenceIdentity>>::new();
        for element in &elements {
            drawn_occurrences
                .entry(element.semantic_id)
                .or_default()
                .push(&element.occurrence_id);
        }
        let drawn_occurrences = |semantic_id: SymbolId| {
            drawn_occurrences
                .get(&semantic_id)
                .map_or(&[][..], Vec::as_slice)
        };
        for element in &elements {
            if let Some(inspection) = usable_value(self.inspect(element.semantic_id)) {
                for (index, relationship) in inspection.relationships.iter().enumerate() {
                    // A reference kind no diagram has a notation for, such as the unit of a
                    // quantity in a transition's effect, is not a diagram relationship.
                    let Some(kind) = relationship_kind_from_name(relationship.kind) else {
                        debug_assert!(
                            UNDRAWN_REFERENCE_KINDS.contains(&relationship.kind),
                            "reference kind `{}` is neither a diagram relationship nor undrawn",
                            relationship.kind
                        );
                        continue;
                    };
                    let required = relationship_is_required(view_entry.kind(), kind)
                        || (interconnection_presentation
                            && kind == DiagramRelationshipKind::ConnectorEnd);
                    let target = match &relationship.target {
                        RelationshipTarget::Resolved(target) => {
                            let endpoint = contextual_endpoint(
                                &element.occurrence_id,
                                *target,
                                drawn_occurrences(*target),
                                relationship.authored.as_deref(),
                                |identity| self.symbol_name(identity),
                            );
                            // SysML 8.2.3.13: a flow between features of two ports is shown
                            // on the line between those ports. Its end is a feature the view
                            // does not draw, so remember the element of its path that it does.
                            if interconnection_presentation
                                && matches!(
                                    kind,
                                    DiagramRelationshipKind::FlowSource
                                        | DiagramRelationshipKind::FlowTarget
                                )
                                && endpoint.occurrence
                                    == DiagramEndpointOccurrence::OutsideProjection
                            {
                                if let Some(carrier) = chain_carrier(
                                    &element.occurrence_id,
                                    relationship.authored.as_deref(),
                                    &elements,
                                    |identity| self.symbol_name(identity),
                                ) {
                                    flow_carriers.push((
                                        element.occurrence_id.clone(),
                                        kind,
                                        carrier,
                                    ));
                                }
                            }
                            DiagramRelationshipTarget::Resolved(endpoint)
                        }
                        RelationshipTarget::Ambiguous(candidates) => {
                            if required {
                                reasons.insert(DiagramIncompleteReason::RelationshipAmbiguous {
                                    relationship: kind,
                                });
                            }
                            DiagramRelationshipTarget::Ambiguous(
                                candidates
                                    .iter()
                                    .map(|candidate| {
                                        contextual_endpoint(
                                            &element.occurrence_id,
                                            *candidate,
                                            drawn_occurrences(*candidate),
                                            relationship.authored.as_deref(),
                                            |identity| self.symbol_name(identity),
                                        )
                                    })
                                    .collect::<Vec<_>>()
                                    .into_boxed_slice(),
                            )
                        }
                        RelationshipTarget::Unresolved => {
                            if required {
                                reasons.insert(DiagramIncompleteReason::RelationshipUnresolved {
                                    relationship: kind,
                                });
                            }
                            DiagramRelationshipTarget::Unresolved
                        }
                        RelationshipTarget::Unsupported => {
                            if required {
                                reasons.insert(DiagramIncompleteReason::RelationshipUnsupported {
                                    relationship: kind,
                                });
                            }
                            DiagramRelationshipTarget::Unsupported
                        }
                    };
                    relationships.push(DiagramRelationship {
                        ordinal: index as u32,
                        source: element.occurrence_id.clone(),
                        source_semantic_id: element.semantic_id,
                        kind,
                        target,
                        provenance: relationship.provenance,
                        source_location: relationship.location,
                    });
                }
            }
        }
        relationships.sort_by_cached_key(|relationship| {
            format!(
                "{}#{}:{}",
                relationship.source.stable_key(),
                relationship.kind.name(),
                relationship.ordinal
            )
        });
        let mut edges =
            elements
                .iter()
                .enumerate()
                .filter_map(|(origin, element)| {
                    let owner = element.owner.as_ref()?;
                    let in_use_case = view_entry.kind() == DiagramViewKind::General
                        && all
                            .get(&owner.semantic_id())
                            .is_some_and(|entry| is_use_case(entry.kind));
                    let parameter = in_use_case
                        .then(|| self.case_parameter_edge(element.semantic_id))
                        .flatten();
                    let (source, target) = if parameter.is_some() {
                        (&element.occurrence_id, owner)
                    } else {
                        (owner, &element.occurrence_id)
                    };
                    Some(DiagramEdge {
                        origin: origin as u32,
                        source: source.clone(),
                        source_semantic_id: source.semantic_id(),
                        target: target.clone(),
                        target_semantic_id: target.semantic_id(),
                        kind: if let Some(parameter) = parameter {
                            DiagramEdgeKind::Relationship(parameter.into())
                        } else if in_use_case
                            && self
                                .model
                                .declaration_of(element.semantic_id)
                                .and_then(|id| self.model.storage.declaration_facts(id))
                                .is_some_and(|facts| facts.is_included_use_case)
                        {
                            DiagramEdgeKind::Relationship(INCLUDE_USE_CASE_EDGE.into())
                        } else if matches!(
                            view_entry.kind(),
                            DiagramViewKind::General | DiagramViewKind::Interconnection
                        ) && self.model.declaration_of(element.semantic_id).and_then(
                            |id| self.model.types.usage_is_reference(&self.model.storage, id),
                        ) == Some(true)
                        {
                            DiagramEdgeKind::Relationship("noncomposite-membership".into())
                        } else {
                            DiagramEdgeKind::Containment
                        },
                        provenance: if all.get(&element.semantic_id).and_then(|entry| entry.owner)
                            == Some(owner.semantic_id())
                        {
                            RelationshipProvenance::Authored
                        } else {
                            RelationshipProvenance::Implied
                        },
                        source_location: Some(element.source),
                    })
                })
                .collect::<Vec<_>>();
        let derivation_origins = traceability
            .iter()
            .filter(|edge| edge.kind == DiagramTraceabilityKind::Derivation)
            .map(|edge| edge.origin.clone())
            .collect::<BTreeSet<_>>();
        // The first element drawing each occurrence: a traceability edge's origin.
        let mut origin_of = HashMap::<&DiagramOccurrenceIdentity, usize>::new();
        for (index, element) in elements.iter().enumerate() {
            origin_of.entry(&element.occurrence_id).or_insert(index);
        }
        for edge in traceability {
            let Some(&origin) = origin_of.get(&edge.origin) else {
                continue;
            };
            edges.push(DiagramEdge {
                origin: origin as u32,
                source_semantic_id: edge.source.semantic_id(),
                source: edge.source,
                target_semantic_id: edge.target.semantic_id(),
                target: edge.target,
                kind: DiagramEdgeKind::Traceability(edge.kind),
                provenance: edge.provenance,
                source_location: Some(edge.location),
            });
        }
        // An action flow draws the bindings its parameters' values make.
        let value_bindings = if view_entry.kind() == DiagramViewKind::ActionFlow {
            self.model.feature_value_bindings()
        } else {
            HashMap::new()
        };
        // Each occurrence's outgoing relationships, in relationship order.
        let mut outgoing_of = HashMap::<&DiagramOccurrenceIdentity, Vec<_>>::new();
        for relationship in &relationships {
            outgoing_of
                .entry(&relationship.source)
                .or_default()
                .push(relationship);
        }
        for (origin, element) in elements.iter().enumerate() {
            if derivation_origins.contains(&element.occurrence_id) {
                continue;
            }
            let outgoing = outgoing_of
                .get(&element.occurrence_id)
                .map_or(&[][..], Vec::as_slice);
            if view_entry.kind() == DiagramViewKind::General && is_use_case(element.kind) {
                for relationship in outgoing {
                    if relationship.kind != DiagramRelationshipKind::IncludeUseCase {
                        continue;
                    }
                    if let Some(target) = resolved_target(&relationship.target) {
                        edges.push(edge_from_relationships(
                            origin as u32,
                            &element.occurrence_id,
                            target,
                            DiagramEdgeKind::Relationship(INCLUDE_USE_CASE_EDGE.into()),
                            std::slice::from_ref(relationship),
                        ));
                    }
                }
            }
            if matches!(
                view_entry.kind(),
                DiagramViewKind::General | DiagramViewKind::Grid
            ) && !(interconnection_presentation && is_binding_connector(element.kind))
            {
                if let Some((source_kind, target_kind, kind)) =
                    general_binary_relationship(element.kind)
                {
                    // A dependency may have several clients and suppliers
                    // (`dependency from a, b to c`): one line for each pair whose ends are
                    // drawn.
                    let ends = |wanted: DiagramRelationshipKind| {
                        outgoing
                            .iter()
                            .filter(move |relationship| relationship.kind == wanted)
                            .filter_map(|relationship| resolved_target(&relationship.target))
                    };
                    let before = edges.len();
                    for source in ends(source_kind) {
                        for target in ends(target_kind) {
                            edges.push(edge_from_relationships(
                                origin as u32,
                                source,
                                target,
                                DiagramEdgeKind::Relationship(kind.into()),
                                outgoing,
                            ));
                        }
                    }
                    if edges.len() > before {
                        continue;
                    }
                }
            }
            if let Some(edge) = composed_edge(
                origin as u32,
                outgoing,
                DiagramRelationshipKind::TransitionSource,
                DiagramRelationshipKind::TransitionTarget,
                DiagramEdgeKind::Transition,
            ) {
                edges.push(edge);
                continue;
            }
            if let Some(edge) = composed_edge(
                origin as u32,
                outgoing,
                DiagramRelationshipKind::FlowSource,
                DiagramRelationshipKind::FlowTarget,
                DiagramEdgeKind::Flow,
            ) {
                edges.push(edge);
                continue;
            }
            // A flow whose ends are features of ports runs between those ports.
            if interconnection_presentation {
                let end = |wanted: DiagramRelationshipKind| {
                    outgoing
                        .iter()
                        .find(|relationship| relationship.kind == wanted)
                        .and_then(|relationship| resolved_target(&relationship.target))
                        .or_else(|| {
                            flow_carriers
                                .iter()
                                .find(|(source, kind, _)| {
                                    *source == element.occurrence_id && *kind == wanted
                                })
                                .map(|(_, _, carrier)| carrier)
                        })
                };
                if let (Some(source), Some(target)) = (
                    end(DiagramRelationshipKind::FlowSource),
                    end(DiagramRelationshipKind::FlowTarget),
                ) {
                    if source != target {
                        edges.push(edge_from_relationships(
                            origin as u32,
                            source,
                            target,
                            DiagramEdgeKind::Flow,
                            outgoing,
                        ));
                        continue;
                    }
                }
            }
            // A `bind a = b.c` usage publishes `bindSource` plus one `memberAccessOperand` for the
            // dotted side. Those are the binding's two ends. Counting only the member-access
            // operand makes a delegation look like an unresolved `connectorEnd`.
            let action_flow = view_entry.kind() == DiagramViewKind::ActionFlow;
            if (interconnection_presentation || action_flow) && is_binding_connector(element.kind) {
                let kind = if action_flow {
                    DiagramEdgeKind::Relationship(BINDING_EDGE.into())
                } else {
                    DiagramEdgeKind::Connector
                };
                let mut ends = outgoing
                    .iter()
                    .filter(|relationship| {
                        matches!(
                            relationship.kind,
                            DiagramRelationshipKind::BindSource
                                | DiagramRelationshipKind::BindTarget
                                | DiagramRelationshipKind::MemberAccessOperand
                        )
                    })
                    .copied()
                    .collect::<Vec<_>>();
                // `relationships` above is sorted by "{source}#{kind_name}:{ordinal}" for
                // deterministic overall output, which reorders these two ends by kind name
                // ("bindTarget" < "memberAccessOperand") whenever the dotted side and the plain
                // side have different kinds -- e.g. `bind inner.nested = boundary;` would then
                // report `boundary` as the source. `ordinal` does not help: it is each
                // relationship's position among the *resolved* facts the authority publishes,
                // which for a dotted chain reflects when member-access resolution finished, not
                // when `left` was lowered relative to `right` -- empirically the plain `right`
                // operand's simple reference can resolve (and so get a lower ordinal) before the
                // dotted `left` operand's chain does. `left` is always textually to the left of
                // `right` in `bind left = right`, though, so sorting by each end's own authored
                // source position -- which does not depend on resolution timing -- recovers the
                // source/target roles reliably regardless of which kind each end ended up as.
                ends.sort_by_key(|relationship| {
                    relationship
                        .source_location
                        .map(|location| (location.document, location.range.start))
                });
                match ends.as_slice() {
                    [first, second] => {
                        match (
                            resolved_target(&first.target),
                            resolved_target(&second.target),
                        ) {
                            (Some(source), Some(target)) => {
                                edges.push(edge_from_relationships(
                                    origin as u32,
                                    source,
                                    target,
                                    kind,
                                    &ends,
                                ));
                            }
                            _ => {
                                for end in &ends {
                                    // An action flow draws the bindings between its parameters;
                                    // one that ends at a feature it does not show is no gap.
                                    if action_flow
                                        && matches!(
                                            end.target,
                                            DiagramRelationshipTarget::Resolved(_)
                                        )
                                    {
                                        continue;
                                    }
                                    if resolved_target(&end.target).is_none() {
                                        reasons
                                            .insert(connector_end_incomplete_reason(&end.target));
                                    }
                                }
                            }
                        }
                    }
                    [] => {}
                    _ => {
                        reasons.insert(DiagramIncompleteReason::RelationshipUnresolved {
                            relationship: DiagramRelationshipKind::ConnectorEnd,
                        });
                    }
                }
            }
            // A `connect a to b` usage publishes its two ends as `connectorEnd` relationships; the
            // dotted `connect a.b to c.d` form publishes them as `memberAccessOperand` on the same
            // connection usage. Compose one Connector edge from whichever pair the usage carries so
            // a connection is an edge, not a peer box. An end that is unresolved, ambiguous, or
            // resolved outside the projection is a typed incomplete reason, never a guessed line.
            {
                // Interconnection notation draws dotted ends and reports their limitations.
                // Binding connectors are composed above from their own ends.
                let dotted_ends = interconnection_presentation
                    && is_connector_edge_element(element.kind)
                    && !is_binding_connector(element.kind);
                let ends = outgoing
                    .iter()
                    .filter(|relationship| {
                        relationship.kind == DiagramRelationshipKind::ConnectorEnd
                            || (dotted_ends
                                && relationship.kind
                                    == DiagramRelationshipKind::MemberAccessOperand)
                    })
                    .copied()
                    .collect::<Vec<_>>();
                match ends.as_slice() {
                    [first, second] => {
                        match (
                            resolved_target(&first.target),
                            resolved_target(&second.target),
                        ) {
                            (Some(source), Some(target)) => {
                                edges.push(edge_from_relationships(
                                    origin as u32,
                                    source,
                                    target,
                                    DiagramEdgeKind::Connector,
                                    &ends,
                                ));
                            }
                            _ if dotted_ends => {
                                for end in &ends {
                                    if resolved_target(&end.target).is_none() {
                                        reasons
                                            .insert(connector_end_incomplete_reason(&end.target));
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    [] => {}
                    _ if dotted_ends => {
                        reasons.insert(DiagramIncompleteReason::RelationshipUnresolved {
                            relationship: DiagramRelationshipKind::ConnectorEnd,
                        });
                    }
                    _ => {}
                }
            }
            {
                let endpoints = outgoing
                    .iter()
                    .filter(|relationship| relationship.kind == DiagramRelationshipKind::Succession)
                    .filter_map(|relationship| resolved_target(&relationship.target))
                    .collect::<Vec<_>>();
                if let [source, target] = endpoints.as_slice() {
                    edges.push(edge_from_relationships(
                        origin as u32,
                        source,
                        target,
                        DiagramEdgeKind::Succession,
                        outgoing,
                    ));
                }
            }
            // A parameter's value binds it to the parameter it names (KerML 8.3.4.10.2
            // `checkFeatureValueBindingConnector`): the same connector `bind` declares, but
            // implied by the value rather than authored.
            if let Some((source, authored)) = value_bindings.get(&element.semantic_id) {
                let endpoint = contextual_endpoint(
                    &element.occurrence_id,
                    *source,
                    drawn_occurrences(*source),
                    Some(authored),
                    |id| self.symbol_name(id),
                );
                if let (DiagramEndpointOccurrence::Resolved(source), Some(_)) =
                    (endpoint.occurrence, element.direction)
                {
                    edges.push(DiagramEdge {
                        origin: origin as u32,
                        source_semantic_id: source.semantic_id(),
                        source,
                        target_semantic_id: element.semantic_id,
                        target: element.occurrence_id.clone(),
                        kind: DiagramEdgeKind::Relationship(BINDING_EDGE.into()),
                        provenance: RelationshipProvenance::Implied,
                        source_location: Some(element.source),
                    });
                }
            }
            // A `then` shorthand declares a succession from the source the lowering settled
            // for it (SysML 7.17.4) to the feature it names, or to the node written after it.
            if matches!(
                view_entry.kind(),
                DiagramViewKind::ActionFlow | DiagramViewKind::Sequence | DiagramViewKind::General
            ) {
                let source = self
                    .model
                    .then_source(element.semantic_id)
                    .map(|source| {
                        contextual_endpoint(
                            &element.occurrence_id,
                            source,
                            drawn_occurrences(source),
                            None,
                            |id| self.symbol_name(id),
                        )
                    })
                    .and_then(|endpoint| match endpoint.occurrence {
                        DiagramEndpointOccurrence::Resolved(source) => Some(source),
                        _ => None,
                    });
                let target = if element.kind == ElementKind::SuccessionAsUsage {
                    outgoing
                        .iter()
                        .find(|relationship| {
                            relationship.kind == DiagramRelationshipKind::ThenTarget
                        })
                        .and_then(|relationship| resolved_target(&relationship.target))
                        .cloned()
                } else {
                    Some(element.occurrence_id.clone())
                };
                if let (Some(source), Some(target)) = (source, target) {
                    edges.push(DiagramEdge {
                        origin: origin as u32,
                        source_semantic_id: source.semantic_id(),
                        source,
                        target_semantic_id: target.semantic_id(),
                        target,
                        kind: DiagramEdgeKind::Succession,
                        provenance: RelationshipProvenance::Authored,
                        source_location: Some(element.source),
                    });
                }
            }
            // SysML 8.2.3.6: the General View draws authored subclassification, subsetting,
            // redefinition, and feature typing between two elements it projects. Implied library
            // subsetting (`Parts::parts`, `Items::items`, the kernel chain) stays off the canvas --
            // the typed facts remain on `relationships` for inspectors -- and an end that is
            // unresolved, ambiguous, or outside the view yields no edge rather than a guessed line.
            if matches!(
                view_entry.kind(),
                DiagramViewKind::General | DiagramViewKind::Grid
            ) {
                for relationship in outgoing {
                    if relationship.provenance != RelationshipProvenance::Authored {
                        continue;
                    }
                    let Some(edge_kind) = general_specialization_edge_kind(relationship.kind)
                    else {
                        continue;
                    };
                    let Some(target) = resolved_target(&relationship.target) else {
                        continue;
                    };
                    edges.push(edge_from_relationships(
                        origin as u32,
                        &element.occurrence_id,
                        target,
                        DiagramEdgeKind::Relationship(edge_kind.into()),
                        std::slice::from_ref(relationship),
                    ));
                }
            }
            if let Some(initial) = outgoing
                .iter()
                .find(|relationship| relationship.kind == DiagramRelationshipKind::InitialState)
            {
                if let Some(target) = resolved_target(&initial.target) {
                    edges.push(DiagramEdge {
                        origin: origin as u32,
                        source: element.occurrence_id.clone(),
                        source_semantic_id: element.semantic_id,
                        target: target.clone(),
                        target_semantic_id: target.semantic_id(),
                        kind: DiagramEdgeKind::InitialState,
                        provenance: initial.provenance,
                        source_location: initial.source_location,
                    });
                }
            }
        }
        edges.sort_by_cached_key(|edge| {
            format!(
                "{}#{}",
                elements[edge.origin as usize].occurrence_id.stable_key(),
                edge_scene_suffix(&edge.kind)
            )
        });
        // The view's own declaration and every projected element name the documents this view
        // draws from; their recovery or unsupported constructs may have dropped content from it.
        let documents = std::iter::once(view_entry.document())
            .chain(elements.iter().map(|element| element.source.document))
            .collect::<BTreeSet<_>>();
        for document in documents {
            for obstacle in self.model.document_obstacles(document) {
                reasons.insert(match obstacle {
                    crate::PublicationObstacle::ParseRecovery => {
                        DiagramIncompleteReason::ParseRecovery
                    }
                    crate::PublicationObstacle::UnsupportedSyntax => {
                        DiagramIncompleteReason::UnsupportedSyntax {
                            diagnostics: self
                                .model
                                .document_unsupported_constructs(document)
                                .collect(),
                        }
                    }
                    crate::PublicationObstacle::NonConverged => {
                        DiagramIncompleteReason::NonConverged
                    }
                });
            }
        }
        let scene = diagram_scene(
            self,
            view_entry.kind(),
            &projected_roots,
            &elements,
            &relationships,
            &edges,
            &all,
            &mut reasons,
        );
        if view_entry.kind() == DiagramViewKind::Geometry
            && !elements.is_empty()
            && element_table.is_none()
            && !textual
        {
            reasons.insert(DiagramIncompleteReason::GeometryFactsUnavailable);
        }
        let port_families = if interconnection_presentation {
            self.interconnection_port_families(&elements, &edges)
        } else {
            Box::default()
        };
        let textual_fragments = textual.then(|| {
            projected_roots
                .iter()
                .filter_map(|root| {
                    let entry = usable_value(self.inspect(*root))?;
                    let source = SourceLocation {
                        range: entry.declaration_range,
                        ..entry.location
                    };
                    let mut queue = VecDeque::from([*root]);
                    let mut excluded = BTreeSet::new();
                    while let Some(owner) = queue.pop_front() {
                        for child in direct_children
                            .get(&owner)
                            .into_iter()
                            .flatten()
                            .filter_map(|id| all.get(id))
                        {
                            if child.location.document != source.document
                                || is_declaration_structure(child.kind)
                            {
                                continue;
                            }
                            let Some(inspection) = usable_value(self.inspect(child.identity))
                            else {
                                continue;
                            };
                            let range = inspection.declaration_range;
                            if range == source.range
                                || range.start < source.range.start
                                || range.end > source.range.end
                            {
                                continue;
                            }
                            if self.diagram_view_selects(&view_entry, child.identity, &mut reasons)
                            {
                                queue.push_back(child.identity);
                            } else {
                                excluded.insert(range);
                            }
                        }
                    }
                    Some(DiagramTextualFragment {
                        source,
                        excluded: excluded.into_iter().collect(),
                    })
                })
                .collect::<Vec<_>>()
                .into_boxed_slice()
        });
        self.model
            .query_outcome(QueryAnswer::Resolved(DiagramViewProjection {
                view: view_entry,
                rendering,
                element_table,
                textual_fragments,
                exposed_roots: projected_roots
                    .into_iter()
                    .collect::<Vec<_>>()
                    .into_boxed_slice(),
                elements: elements.into_boxed_slice(),
                relationships: relationships.into_boxed_slice(),
                edges: edges.into_boxed_slice(),
                scene,
                incomplete_reasons: reasons.into_iter().collect::<Vec<_>>().into_boxed_slice(),
                port_families,
            }))
    }

    fn diagram_traceability(
        &self,
        view: &DiagramProjectedView,
        occurrences: &mut BTreeMap<
            DiagramOccurrenceIdentity,
            (SymbolId, Option<DiagramOccurrenceIdentity>),
        >,
        reasons: &mut BTreeSet<DiagramIncompleteReason>,
    ) -> Vec<TraceabilityEdge> {
        use crate::{
            DerivationEndpoint, SatisfyEndpoint, SatisfyPolarity, VerificationRequirement,
        };
        let mut edges = Vec::new();
        let mut add_edge =
            |identity, source: &[SymbolId], target: &[SymbolId], kind, provenance, location| {
                let mut origins = occurrences
                    .keys()
                    .filter(|occurrence| occurrence.semantic_id() == identity)
                    .cloned()
                    .collect::<Vec<_>>();
                if origins.is_empty() {
                    origins.extend(self.diagram_root_occurrence(identity));
                }
                for origin in origins {
                    let [source, target] = [source, target].map(|path| {
                        contextual_occurrence(
                            &origin,
                            occurrences
                                .keys()
                                .filter(|occurrence| occurrence.semantic_path.ends_with(path)),
                            |_| 0,
                        )
                    });
                    use DiagramEndpointOccurrence as Endpoint;
                    if matches!(source, Endpoint::OutsideProjection)
                        || matches!(target, Endpoint::OutsideProjection)
                        || !self.diagram_view_selects(view, identity, reasons)
                    {
                        continue;
                    }
                    match (source, target) {
                        (Endpoint::Resolved(source), Endpoint::Resolved(target)) => {
                            edges.push(TraceabilityEdge {
                                origin,
                                source,
                                target,
                                kind,
                                provenance,
                                location,
                            });
                        }
                        (source, target) => {
                            use DiagramRelationshipKind as R;
                            let roles = match kind {
                                DiagramTraceabilityKind::Satisfy
                                | DiagramTraceabilityKind::NotSatisfy => {
                                    [R::SatisfyTarget, R::SatisfySource]
                                }
                                DiagramTraceabilityKind::Verify => [R::VerifyRequirementTarget; 2],
                                DiagramTraceabilityKind::Derivation => [R::ConnectorEnd; 2],
                            };
                            for (endpoint, relationship) in [source, target].iter().zip(roles) {
                                if matches!(endpoint, Endpoint::Ambiguous(_)) {
                                    reasons.insert(
                                        DiagramIncompleteReason::RelationshipAmbiguous {
                                            relationship,
                                        },
                                    );
                                }
                            }
                        }
                    }
                }
            };

        fn satisfy_path(endpoint: &SatisfyEndpoint) -> Option<&[SymbolId]> {
            match endpoint {
                SatisfyEndpoint::Resolved(symbol) => Some(std::slice::from_ref(symbol)),
                SatisfyEndpoint::FeatureChain { path, .. } => Some(path),
                _ => None,
            }
        }
        for fact in resolved_values(self.satisfy_relationships()).iter() {
            if let (Some(source), Some(target)) = (
                satisfy_path(&fact.satisfying_element),
                satisfy_path(&fact.requirement),
            ) {
                let kind = match fact.polarity {
                    SatisfyPolarity::Satisfied => DiagramTraceabilityKind::Satisfy,
                    SatisfyPolarity::NotSatisfied => DiagramTraceabilityKind::NotSatisfy,
                };
                add_edge(
                    fact.identity,
                    source,
                    target,
                    kind,
                    fact.provenance,
                    fact.location,
                );
            }
        }
        for fact in resolved_values(self.requirement_verifications()).iter() {
            if let VerificationRequirement::Resolved(requirement) = &fact.requirement {
                add_edge(
                    fact.identity,
                    std::slice::from_ref(&fact.verification_case),
                    std::slice::from_ref(requirement),
                    DiagramTraceabilityKind::Verify,
                    fact.provenance,
                    fact.location,
                );
            }
        }
        fn derivation_path(endpoint: &DerivationEndpoint) -> Option<&[SymbolId]> {
            match endpoint {
                DerivationEndpoint::Resolved(symbol) => Some(std::slice::from_ref(symbol)),
                DerivationEndpoint::FeatureChain { path, .. } => Some(path),
                _ => None,
            }
        }
        for fact in resolved_values(self.derivation_relationships()).iter() {
            let [original] = fact.original.as_ref() else {
                continue;
            };
            let Some(source) = derivation_path(original) else {
                continue;
            };
            for target in fact.derived.iter().filter_map(derivation_path) {
                add_edge(
                    fact.identity,
                    source,
                    target,
                    DiagramTraceabilityKind::Derivation,
                    fact.provenance,
                    fact.location,
                );
            }
        }

        for edge in &edges {
            occurrences
                .entry(edge.origin.clone())
                .or_insert_with(|| (edge.origin.semantic_id(), None));
        }
        edges
    }

    fn diagram_rendering(
        &self,
        view: SymbolId,
        view_kind: DiagramViewKind,
    ) -> Option<DiagramRendering> {
        let target = match self.view_rendering(view).answer {
            QueryAnswer::Resolved(rendering) => rendering?.referenced_rendering,
            QueryAnswer::Ambiguous(_) => return Some(DiagramRendering::Ambiguous),
            _ => return Some(DiagramRendering::Unresolved),
        };
        let ancestors = resolved_values(
            self.all_supertypes(target, crate::SpecializationScope::FeatureSpecialization),
        );
        let kinds = resolved_values(self.search_elements(ElementSearch {
            kind: ElementKind::RenderingUsage,
            source: ElementSource::StandardLibrary,
        }))
        .iter()
        .filter(|entry| ancestors.contains(&entry.identity))
        .filter_map(|entry| match self.qualified_name(entry.identity)? {
            "Views::asElementTable" => Some(DiagramRenderingKind::ElementTable),
            "Views::asInterconnectionDiagram" => Some(DiagramRenderingKind::InterconnectionDiagram),
            "Views::asTreeDiagram" => Some(DiagramRenderingKind::TreeDiagram),
            "Views::asTextualNotation" => Some(DiagramRenderingKind::TextualNotation),
            _ => None,
        })
        .collect::<BTreeSet<_>>();
        let library_renderings = resolved_values(self.search_elements(ElementSearch {
            kind: ElementKind::RenderingUsage,
            source: ElementSource::Library,
        }));
        let matrix_choices = library_renderings
            .iter()
            .filter(|entry| ancestors.contains(&entry.identity))
            .filter_map(|entry| {
                self.qualified_name(entry.identity)?
                    .strip_prefix("Spec42ViewRenderings::")
            })
            .collect::<BTreeSet<_>>();
        if matrix_choices.contains("asRelationshipMatrix") {
            if !kinds.is_empty() {
                return Some(DiagramRendering::Ambiguous);
            }
            return Some(matrix_rendering(target, view_kind, &matrix_choices));
        }
        let kind = kinds.first().copied();
        Some(match (view_kind, kind) {
            _ if kinds.len() > 1 => DiagramRendering::Ambiguous,
            (_, Some(DiagramRenderingKind::ElementTable)) => DiagramRendering::Supported {
                target,
                kind: DiagramRenderingKind::ElementTable,
            },
            (_, Some(DiagramRenderingKind::TextualNotation)) => DiagramRendering::Supported {
                target,
                kind: DiagramRenderingKind::TextualNotation,
            },
            (DiagramViewKind::General, Some(DiagramRenderingKind::TreeDiagram)) => {
                DiagramRendering::Supported {
                    target,
                    kind: DiagramRenderingKind::TreeDiagram,
                }
            }
            (
                DiagramViewKind::Interconnection | DiagramViewKind::General,
                Some(DiagramRenderingKind::InterconnectionDiagram),
            ) => DiagramRendering::Supported {
                target,
                kind: DiagramRenderingKind::InterconnectionDiagram,
            },
            _ => DiagramRendering::Unsupported { target, kind },
        })
    }

    fn diagram_element_table(
        &self,
        view: SymbolId,
        target: SymbolId,
        exposed: &BTreeSet<SymbolId>,
        entries: &BTreeMap<SymbolId, SymbolEntry>,
        children: &BTreeMap<SymbolId, Vec<SymbolId>>,
        reasons: &mut BTreeSet<DiagramIncompleteReason>,
    ) -> DiagramElementTable {
        use crate::AnnotationForm;
        let documentation = exposed.iter().any(|id| {
            entries
                .get(id)
                .is_some_and(|entry| is_table_requirement(entry.kind))
        });
        let mut columns = vec![DiagramTableColumn::Identifier, DiagramTableColumn::Name];
        if documentation {
            columns.push(DiagramTableColumn::Documentation);
        }
        let column_anchor = resolved_values(self.search_elements(ElementSearch {
            kind: ElementKind::ViewUsage,
            source: ElementSource::StandardLibrary,
        }))
        .iter()
        .find(|entry| {
            self.qualified_name(entry.identity) == Some("Views::asElementTable::columnView")
        })
        .map(|entry| entry.identity);
        let owned_rendering = match self.view_rendering(view).answer {
            QueryAnswer::Resolved(Some(rendering)) => rendering.owned_rendering,
            _ => target,
        };
        let mut seen = BTreeSet::new();
        let mut column_exposures = Vec::new();
        for owner in [owned_rendering, target] {
            for entry in resolved_values(self.effective_features(owner)) {
                if entry.kind != ElementKind::ViewUsage || !seen.insert(entry.identity) {
                    continue;
                }
                if !column_anchor.is_some_and(|anchor| {
                    entry.identity != anchor
                        && resolved_values(self.all_supertypes(
                            entry.identity,
                            crate::SpecializationScope::FeatureSpecialization,
                        ))
                        .contains(&anchor)
                }) {
                    continue;
                }
                let exposes = children
                    .get(&entry.identity)
                    .into_iter()
                    .flatten()
                    .any(|child| {
                        entries
                            .get(child)
                            .is_some_and(|child| child.kind == ElementKind::Expose)
                    });
                let exposure =
                    exposes.then(|| match self.view_exposed_elements(entry.identity).answer {
                        QueryAnswer::Resolved(exposed) => {
                            reasons.extend(exposed.obstacles.iter().map(diagram_exposure_reason));
                            exposed.elements.iter().copied().collect::<BTreeSet<_>>()
                        }
                        _ => {
                            reasons.insert(DiagramIncompleteReason::ViewFilterUnsupported);
                            BTreeSet::new()
                        }
                    });
                let ordinal = column_exposures.len() + 1;
                columns.push(DiagramTableColumn::View {
                    view: entry.identity,
                    name: entry
                        .name
                        .unwrap_or_else(|| format!("Column {ordinal}").into_boxed_str()),
                });
                column_exposures.push((entry.identity, exposure));
            }
        }

        let rows = exposed
            .iter()
            .filter_map(|element| {
                let entry = entries.get(element)?;
                let QueryAnswer::Resolved(inspection) = self.inspect(*element).answer else {
                    return None;
                };
                let mut cells = vec![inspection.short_name.clone(), inspection.name.clone()];
                if documentation {
                    let documented = |inspection: &crate::ElementInspection| {
                        inspection
                            .documentation
                            .iter()
                            .filter(|doc| doc.form == AnnotationForm::Documentation)
                            .filter_map(|doc| self.text(doc.text))
                            .map(str::trim)
                            .collect::<Vec<_>>()
                            .join("\n")
                    };
                    let text = if is_table_requirement(entry.kind) {
                        // A requirement usage that documents nothing itself reads as its
                        // definition does: `requirement endurance : EnduranceReq;`.
                        let own = documented(&inspection);
                        if own.is_empty() {
                            self.requirement_definition_documentation(*element, &documented)
                        } else {
                            own
                        }
                    } else {
                        String::new()
                    };
                    cells.push((!text.is_empty()).then(|| text.into_boxed_str()));
                }
                let mut cell_features = BTreeMap::new();
                if !column_exposures.is_empty() {
                    let members = resolved_values(self.effective_features(*element));
                    let candidates = members
                        .iter()
                        .map(|member| member.identity)
                        .chain(children.get(element).into_iter().flatten().copied())
                        .collect::<BTreeSet<_>>();
                    for (column, exposure) in &column_exposures {
                        let selected = candidates
                            .iter()
                            .filter(|candidate| {
                                exposure
                                    .as_ref()
                                    .is_none_or(|exposed| exposed.contains(candidate))
                            })
                            .filter(|candidate| {
                                self.diagram_candidate_selected(*column, **candidate, reasons)
                            })
                            .copied()
                            .collect::<Vec<_>>();
                        if let [feature] = selected.as_slice() {
                            cell_features.insert(cells.len(), *feature);
                        }
                        // The value shown is the feature's value for this row, whether or not
                        // the cell can edit it: an inherited value or a computed one shows too.
                        let text = selected
                            .iter()
                            .filter_map(|candidate| {
                                let value = self
                                    .table_cell_value(*element, *candidate)
                                    .map(|value| value.display_text());
                                match (self.symbol_name(*candidate), value) {
                                    (Some(name), Some(value)) => Some(format!("{name} = {value}")),
                                    (Some(name), None) => Some(name.to_owned()),
                                    (None, value) => value,
                                }
                            })
                            .collect::<Vec<_>>()
                            .join(", ");
                        cells.push((!text.is_empty()).then(|| text.into_boxed_str()));
                    }
                }
                Some(DiagramTableRow {
                    element: *element,
                    source: entry.location,
                    cells: cells.into_boxed_slice(),
                    cell_features,
                })
            })
            .collect::<Vec<_>>();
        // In the order the model declares them, as a reader lists requirements.
        let mut rows = rows;
        rows.sort_by(|left, right| self.model.location_order(&left.source, &right.source));
        DiagramElementTable {
            columns: columns.into_boxed_slice(),
            rows: rows.into_boxed_slice(),
        }
    }

    /// The documentation of the definitions `usage` is typed by, joined, for a table row whose
    /// usage documents nothing itself.
    fn requirement_definition_documentation(
        &self,
        usage: SymbolId,
        documented: &dyn Fn(&crate::ElementInspection) -> String,
    ) -> String {
        let QueryAnswer::Resolved(types) = self.direct_types(usage).answer else {
            return String::new();
        };
        types
            .iter()
            .filter_map(|typing| match self.inspect(typing.symbol).answer {
                QueryAnswer::Resolved(definition) => Some(documented(&definition)),
                _ => None,
            })
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The value of `feature` for the row element `row`: its evaluation in that
    /// element's context where the element inherits the feature's expression, else the feature's
    /// own evaluation. `None` where neither settles on a value.
    fn table_cell_value(&self, row: SymbolId, feature: SymbolId) -> Option<crate::EvaluatedScalar> {
        let contextual = self
            .model
            .contextual_evaluations_for_projection(row)
            .iter()
            .filter(|evaluation| {
                [
                    evaluation.element,
                    evaluation.authored_element,
                    evaluation.effective_element,
                ]
                .contains(&feature)
            })
            .find_map(|evaluation| match &evaluation.outcome {
                crate::ContextualEvaluationOutcome::Resolved(
                    crate::EvaluationState::Evaluated(value),
                ) => Some(value.clone()),
                _ => None,
            });
        contextual.or_else(|| match self.evaluate(feature).answer {
            QueryAnswer::Resolved(evaluation) => match evaluation.state {
                // Written or computed alike: the cell shows the value either way.
                crate::EvaluationState::Literal(value)
                | crate::EvaluationState::Evaluated(value) => Some(value),
                _ => None,
            },
            _ => None,
        })
    }

    /// The port families of an interconnection view's connector edges; see [`DiagramPortFamily`].
    fn interconnection_port_families(
        &self,
        elements: &[DiagramElement],
        edges: &[DiagramEdge],
    ) -> Box<[DiagramPortFamily]> {
        // Port definitions a family may be named by: everything but the standard library, whose
        // `Ports::Port` every port definition specializes.
        let port_definitions: BTreeSet<SymbolId> = [
            ElementSource::Workspace,
            ElementSource::Library,
            ElementSource::External,
        ]
        .into_iter()
        .flat_map(|source| {
            resolved_values(self.search_elements(ElementSearch {
                kind: ElementKind::PortDefinition,
                source,
            }))
            .into_vec()
        })
        .map(|entry| entry.identity)
        .collect();
        let mut generals_cache: BTreeMap<SymbolId, BTreeSet<SymbolId>> = BTreeMap::new();
        let mut generals = |symbol: SymbolId| -> BTreeSet<SymbolId> {
            generals_cache
                .entry(symbol)
                .or_insert_with(|| {
                    std::iter::once(symbol)
                        .chain(
                            resolved_values(self.all_supertypes(
                                symbol,
                                crate::SpecializationScope::Subclassification,
                            ))
                            .iter()
                            .copied(),
                        )
                        .filter(|candidate| port_definitions.contains(candidate))
                        .collect()
                })
                .clone()
        };
        let by_occurrence: BTreeMap<&DiagramOccurrenceIdentity, &DiagramElement> = elements
            .iter()
            .map(|element| (&element.occurrence_id, element))
            .collect();
        // The port definitions each end of a connector element specializes, or `None` when an end
        // is not a port with resolved typing.
        let mut ends: BTreeMap<u32, Option<Vec<BTreeSet<SymbolId>>>> = BTreeMap::new();
        for edge in edges {
            if edge.kind != DiagramEdgeKind::Connector {
                continue;
            }
            let entry = ends.entry(edge.origin).or_insert_with(|| Some(Vec::new()));
            for occurrence in [&edge.source, &edge.target] {
                let end = by_occurrence.get(occurrence).and_then(|element| {
                    match (&element.kind, &element.typing) {
                        (ElementKind::PortUsage, DiagramElementTyping::Resolved(types))
                            if !types.is_empty() =>
                        {
                            Some(types.iter().flat_map(|ty| generals(*ty)).collect())
                        }
                        _ => None,
                    }
                });
                match (entry.as_mut(), end) {
                    (Some(collected), Some(end)) => collected.push(end),
                    _ => *entry = None,
                }
            }
        }
        // Each connector's most specific common port types.
        let mut connector_types: BTreeMap<u32, BTreeSet<SymbolId>> = BTreeMap::new();
        for (origin, collected) in ends {
            let Some(collected) = collected else { continue };
            let Some((first, rest)) = collected.split_first() else {
                continue;
            };
            let common: BTreeSet<SymbolId> = first
                .iter()
                .copied()
                .filter(|ty| rest.iter().all(|end| end.contains(ty)))
                .collect();
            let specific: BTreeSet<SymbolId> = common
                .iter()
                .copied()
                .filter(|general| {
                    !common
                        .iter()
                        .any(|other| other != general && generals(*other).contains(general))
                })
                .collect();
            if !specific.is_empty() {
                connector_types.insert(origin, specific);
            }
        }
        // Families: connector port types joined by a shared connector or by specialization.
        let types: Vec<SymbolId> = connector_types
            .values()
            .flatten()
            .copied()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let index: BTreeMap<SymbolId, usize> =
            types.iter().enumerate().map(|(i, ty)| (*ty, i)).collect();
        let mut parent: Vec<usize> = (0..types.len()).collect();
        fn find(parent: &mut [usize], mut node: usize) -> usize {
            while parent[node] != node {
                parent[node] = parent[parent[node]];
                node = parent[node];
            }
            node
        }
        let union = |parent: &mut Vec<usize>, a: usize, b: usize| {
            let (a, b) = (find(parent, a), find(parent, b));
            if a != b {
                parent[a.max(b)] = a.min(b);
            }
        };
        for set in connector_types.values() {
            let mut members = set.iter().map(|ty| index[ty]);
            if let Some(first) = members.next() {
                for other in members {
                    union(&mut parent, first, other);
                }
            }
        }
        for (i, specific) in types.iter().enumerate() {
            for (j, general) in types.iter().enumerate() {
                if i != j && generals(*specific).contains(general) {
                    union(&mut parent, i, j);
                }
            }
        }
        let name = |symbol: SymbolId| self.qualified_name(symbol).unwrap_or_default().to_owned();
        let mut families: BTreeMap<usize, (BTreeSet<SymbolId>, Vec<&DiagramOccurrenceIdentity>)> =
            BTreeMap::new();
        for (origin, set) in &connector_types {
            let root = find(&mut parent, index[set.iter().next().expect("non-empty")]);
            let family = families.entry(root).or_default();
            family.0.extend(set.iter().copied());
            family.1.push(&elements[*origin as usize].occurrence_id);
        }
        let mut families: Vec<DiagramPortFamily> = families
            .into_values()
            .map(|(members, mut connectors)| {
                let mut types: Vec<SymbolId> = members.iter().copied().collect();
                types.sort_by_cached_key(|ty| (name(*ty), *ty));
                let general: Vec<SymbolId> = types
                    .iter()
                    .copied()
                    .filter(|candidate| {
                        !types
                            .iter()
                            .any(|other| other != candidate && generals(*candidate).contains(other))
                    })
                    .collect();
                connectors.sort();
                connectors.dedup();
                DiagramPortFamily {
                    general: general.into_boxed_slice(),
                    types: types.into_boxed_slice(),
                    connectors: connectors.into_iter().cloned().collect(),
                }
            })
            .collect();
        families.sort_by_cached_key(|family| {
            family
                .general
                .iter()
                .map(|ty| name(*ty))
                .collect::<Vec<_>>()
        });
        families.into_boxed_slice()
    }

    /// Whether `view` selects `candidate`. A default view has no filter, so it selects every
    /// candidate, as an authored view without filter conditions does.
    /// The features that the message ends of a sequence view's roots resolve to, or `None` when
    /// they cannot be read, in which case nothing below a lifeline is left out.
    fn sequence_message_end_targets(
        &self,
        roots: &BTreeSet<SymbolId>,
        all: &BTreeMap<SymbolId, SymbolEntry>,
    ) -> Option<BTreeSet<SymbolId>> {
        let mut targets = BTreeSet::new();
        for entry in all.values() {
            if !entry.kind.conforms_to(ElementKind::FlowConnectionUsage) {
                continue;
            }
            let mut owner = entry.owner;
            let mut under_root = false;
            for _ in 0..64 {
                let Some(current) = owner else { break };
                if roots.contains(&current) {
                    under_root = true;
                    break;
                }
                owner = all.get(&current).and_then(|parent| parent.owner);
            }
            if !under_root {
                continue;
            }
            let inspection = usable_value(self.inspect(entry.identity))?;
            for relationship in inspection.relationships.iter() {
                if !matches!(
                    relationship_kind_from_name(relationship.kind),
                    Some(DiagramRelationshipKind::FlowSource | DiagramRelationshipKind::FlowTarget)
                ) {
                    continue;
                }
                match &relationship.target {
                    RelationshipTarget::Resolved(target) => {
                        targets.insert(*target);
                    }
                    RelationshipTarget::Ambiguous(candidates) => targets.extend(candidates.iter()),
                    RelationshipTarget::Unresolved | RelationshipTarget::Unsupported => {}
                }
            }
        }
        Some(targets)
    }

    /// Whether `feature` is one of `targets`, or has one among the features it declares or
    /// inherits, at any depth. One search with its own visited set, so a recursive type ends the
    /// search instead of repeating it; the answer for `feature` is kept, so a type that many
    /// lifelines share is searched once.
    fn reaches_sequence_end(
        &self,
        feature: SymbolId,
        targets: &BTreeSet<SymbolId>,
        direct_children: &BTreeMap<SymbolId, Vec<SymbolId>>,
        settled: &mut BTreeMap<SymbolId, bool>,
    ) -> bool {
        if let Some(answer) = settled.get(&feature) {
            return *answer;
        }
        let mut visited = BTreeSet::from([feature]);
        let mut pending = vec![feature];
        let mut found = false;
        while let Some(current) = pending.pop() {
            if targets.contains(&current) {
                found = true;
                break;
            }
            let members = resolved_values(self.effective_features(current))
                .iter()
                .map(|member| member.identity)
                .chain(direct_children.get(&current).into_iter().flatten().copied())
                .collect::<Vec<_>>();
            for member in members {
                if visited.insert(member) {
                    pending.push(member);
                }
            }
        }
        settled.insert(feature, found);
        found
    }

    fn diagram_view_selects(
        &self,
        view: &DiagramProjectedView,
        candidate: SymbolId,
        reasons: &mut BTreeSet<DiagramIncompleteReason>,
    ) -> bool {
        match view {
            DiagramProjectedView::Authored(entry) => {
                self.diagram_candidate_selected(entry.semantic_id, candidate, reasons)
            }
            DiagramProjectedView::Default(_) => true,
        }
    }

    fn diagram_candidate_selected(
        &self,
        view: SymbolId,
        candidate: SymbolId,
        reasons: &mut BTreeSet<DiagramIncompleteReason>,
    ) -> bool {
        match self.view_selection(view, candidate).answer {
            QueryAnswer::Resolved(selection) => match selection.outcome {
                ViewSelectionOutcome::Included => true,
                ViewSelectionOutcome::Excluded => false,
                ViewSelectionOutcome::Indeterminate(obstacles) => {
                    for obstacle in obstacles.iter() {
                        reasons.insert(match obstacle {
                            ViewSelectionObstacle::UnresolvedPredicate => {
                                DiagramIncompleteReason::ViewFilterUnresolved
                            }
                            ViewSelectionObstacle::AmbiguousPredicate(_) => {
                                DiagramIncompleteReason::ViewFilterAmbiguous
                            }
                            ViewSelectionObstacle::UnsupportedPredicate => {
                                DiagramIncompleteReason::ViewFilterUnsupported
                            }
                        });
                    }
                    false
                }
            },
            QueryAnswer::Ambiguous(_) => {
                reasons.insert(DiagramIncompleteReason::ViewFilterAmbiguous);
                false
            }
            QueryAnswer::Unresolved => {
                reasons.insert(DiagramIncompleteReason::ViewFilterUnresolved);
                false
            }
            QueryAnswer::Unsupported | QueryAnswer::Recovery | QueryAnswer::Incomplete => {
                reasons.insert(DiagramIncompleteReason::ViewFilterUnsupported);
                false
            }
        }
    }

    fn diagram_entries(&self) -> BTreeMap<SymbolId, SymbolEntry> {
        let mut entries = BTreeMap::new();
        for source in [
            ElementSource::Workspace,
            ElementSource::StandardLibrary,
            ElementSource::Library,
            ElementSource::External,
        ] {
            entries.extend(self.diagram_entries_for(source));
        }
        entries
    }

    /// The features outside the workspace that successions and transitions among `members`
    /// begin or end at: the resolved ends of each, the feature a `then` names, and the source the
    /// lowering settled for a `then`.
    fn library_succession_ends(
        &self,
        members: &[SymbolEntry],
        workspace: &BTreeSet<SymbolId>,
    ) -> BTreeSet<SymbolId> {
        let mut ends = BTreeSet::new();
        for member in members
            .iter()
            .filter(|member| workspace.contains(&member.identity))
        {
            ends.extend(self.model.then_source(member.identity));
            if !matches!(
                member.kind,
                ElementKind::SuccessionAsUsage | ElementKind::TransitionUsage
            ) {
                continue;
            }
            let Some(inspection) = usable_value(self.inspect(member.identity)) else {
                continue;
            };
            for relationship in inspection.relationships.iter() {
                let is_end = matches!(
                    relationship_kind_from_name(relationship.kind),
                    Some(
                        DiagramRelationshipKind::Succession
                            | DiagramRelationshipKind::ThenTarget
                            | DiagramRelationshipKind::TransitionSource
                            | DiagramRelationshipKind::TransitionTarget
                    )
                );
                if let (true, RelationshipTarget::Resolved(target)) = (is_end, &relationship.target)
                {
                    ends.insert(*target);
                }
            }
        }
        ends.retain(|end| !workspace.contains(end));
        ends
    }

    fn is_objective(&self, symbol: SymbolId) -> bool {
        self.model
            .declaration_of(symbol)
            .and_then(|declaration| self.model.effective_membership_role(declaration))
            == Some(crate::MembershipRole::Objective)
    }

    /// The documentation of `case`'s objective, else the objective's name.
    fn use_case_objective_text(&self, case: SymbolId) -> Option<Box<str>> {
        let declaration = self.model.declaration_of(case)?;
        let objective = self
            .model
            .child_declarations(declaration)
            .iter()
            .filter_map(|child| self.model.symbol_id(*child))
            .find(|child| self.is_objective(*child))?;
        let QueryAnswer::Resolved(inspection) = self.inspect(objective).answer else {
            return None;
        };
        let text = inspection
            .documentation
            .iter()
            .filter(|doc| doc.form == crate::AnnotationForm::Documentation)
            .filter_map(|doc| self.text(doc.text))
            .map(str::trim)
            .collect::<Vec<_>>()
            .join("\n");
        if text.is_empty() {
            inspection.name.or_else(|| Some("objective".into()))
        } else {
            Some(text.into_boxed_str())
        }
    }

    /// See [`DiagramElement::documentation`].
    fn diagram_documentation(
        &self,
        view: DiagramViewKind,
        entry: &SymbolEntry,
        in_workspace: bool,
    ) -> Option<Box<str>> {
        let requirement = [
            ElementKind::RequirementDefinition,
            ElementKind::RequirementUsage,
        ]
        .into_iter()
        .any(|kind| entry.kind.conforms_to(kind));
        // The `start` and `done` every action inherits say nothing about the model.
        let action = in_workspace
            && [ElementKind::ActionDefinition, ElementKind::ActionUsage]
                .into_iter()
                .any(|kind| entry.kind.conforms_to(kind));
        let shown = match view {
            DiagramViewKind::General => requirement || action,
            DiagramViewKind::ActionFlow => action,
            _ => false,
        };
        if !shown {
            return None;
        }
        let documented = |inspection: &crate::ElementInspection| {
            inspection
                .documentation
                .iter()
                .filter(|doc| doc.form == crate::AnnotationForm::Documentation)
                .filter_map(|doc| self.text(doc.text))
                .map(str::trim)
                .filter(|text| !text.is_empty())
                .collect::<Vec<_>>()
                .join("\n")
        };
        let own = usable_value(self.inspect(entry.identity))
            .map(|inspection| documented(&inspection))
            .unwrap_or_default();
        let text = if own.is_empty() && requirement {
            self.requirement_definition_documentation(entry.identity, &documented)
        } else {
            own
        };
        (!text.is_empty()).then(|| text.into_boxed_str())
    }

    fn case_parameter_edge(&self, symbol: SymbolId) -> Option<&'static str> {
        let declaration = self.model.declaration_of(symbol)?;
        match self.model.effective_membership_role(declaration)? {
            crate::MembershipRole::Actor => Some(CASE_ACTOR_EDGE),
            crate::MembershipRole::Subject => Some(CASE_SUBJECT_EDGE),
            _ => None,
        }
    }

    fn diagram_entries_for(&self, source: ElementSource) -> BTreeMap<SymbolId, SymbolEntry> {
        let mut entries = BTreeMap::new();
        for &kind in ElementKind::ALL {
            for entry in resolved_values(self.search_elements(ElementSearch { kind, source })) {
                entries.insert(entry.identity, entry);
            }
        }
        entries
    }
}

fn matrix_rendering(
    target: SymbolId,
    view_kind: DiagramViewKind,
    choices: &BTreeSet<&str>,
) -> DiagramRendering {
    use DiagramMatrixRelationship as Links;
    use DiagramMatrixRows as Rows;
    let relationships = [
        ("satisfactionLinks", Links::Satisfaction),
        ("verificationLinks", Links::Verification),
        ("derivationLinks", Links::Derivation),
    ]
    .into_iter()
    .filter_map(|(name, kind)| choices.contains(name).then_some(kind))
    .collect::<Vec<_>>();
    let orientations = [("sourceRows", Rows::Source), ("targetRows", Rows::Target)]
        .into_iter()
        .filter_map(|(name, rows)| choices.contains(name).then_some(rows))
        .collect::<Vec<_>>();
    match (view_kind, relationships.as_slice(), orientations.as_slice()) {
        (_, [_, _, ..], _) | (_, _, [_, _, ..]) => DiagramRendering::Ambiguous,
        (DiagramViewKind::Grid, [relationship], [rows]) => DiagramRendering::Matrix {
            target,
            selection: DiagramMatrixSelection {
                relationship: *relationship,
                rows: *rows,
            },
        },
        _ => DiagramRendering::Unsupported {
            target,
            kind: Some(DiagramRenderingKind::RelationshipMatrix),
        },
    }
}

fn is_table_requirement(kind: ElementKind) -> bool {
    matches!(
        kind,
        ElementKind::RequirementDefinition | ElementKind::RequirementUsage
    )
}

fn diagram_exposure_reason(obstacle: &ViewExposureObstacle) -> DiagramIncompleteReason {
    match obstacle {
        ViewExposureObstacle::ExposureUnresolved { exposure } => {
            DiagramIncompleteReason::ExposureUnresolved {
                exposure: *exposure,
            }
        }
        ViewExposureObstacle::ExposureAmbiguous { exposure, .. } => {
            DiagramIncompleteReason::ExposureAmbiguous {
                exposure: *exposure,
            }
        }
        ViewExposureObstacle::ExposureUnsupported { exposure } => {
            DiagramIncompleteReason::ExposureUnsupported {
                exposure: *exposure,
            }
        }
        ViewExposureObstacle::FilterUnresolved { .. } => {
            DiagramIncompleteReason::ViewFilterUnresolved
        }
        ViewExposureObstacle::FilterAmbiguous { .. } => {
            DiagramIncompleteReason::ViewFilterAmbiguous
        }
        ViewExposureObstacle::FilterUnsupported { .. } => {
            DiagramIncompleteReason::ViewFilterUnsupported
        }
    }
}

/// KerML structure that lowering adds to a declaration and that no view draws as a node: a
/// multiplicity and its bounds, and an expression that is not a SysML usage.
fn is_declaration_structure(kind: ElementKind) -> bool {
    !kind.conforms_to(ElementKind::Usage)
        && (kind.conforms_to(ElementKind::Multiplicity)
            || kind.conforms_to(ElementKind::Expression))
}

fn is_use_case(kind: ElementKind) -> bool {
    matches!(
        kind,
        ElementKind::UseCaseDefinition | ElementKind::UseCaseUsage
    )
}

fn relationship_is_required(view: DiagramViewKind, kind: DiagramRelationshipKind) -> bool {
    match view {
        DiagramViewKind::Interconnection => kind == DiagramRelationshipKind::ConnectorEnd,
        DiagramViewKind::ActionFlow => matches!(
            kind,
            DiagramRelationshipKind::FlowSource
                | DiagramRelationshipKind::FlowTarget
                | DiagramRelationshipKind::Succession
        ),
        DiagramViewKind::StateTransition => matches!(
            kind,
            DiagramRelationshipKind::InitialState
                | DiagramRelationshipKind::TransitionSource
                | DiagramRelationshipKind::TransitionTarget
                | DiagramRelationshipKind::TransitionTrigger
                | DiagramRelationshipKind::TransitionEffect
        ),
        // A message (`FlowConnectionUsage`) on an occurrence lifeline publishes its ends as
        // `flowSource` / `flowTarget`; `succession` between messages carries their order.
        DiagramViewKind::Sequence => matches!(
            kind,
            DiagramRelationshipKind::FlowSource
                | DiagramRelationshipKind::FlowTarget
                | DiagramRelationshipKind::Succession
        ),
        DiagramViewKind::General | DiagramViewKind::Grid => matches!(
            kind,
            DiagramRelationshipKind::AllocateSource
                | DiagramRelationshipKind::AllocateTarget
                | DiagramRelationshipKind::DependencyClient
                | DiagramRelationshipKind::DependencySupplier
                | DiagramRelationshipKind::BindSource
                | DiagramRelationshipKind::BindTarget
                | DiagramRelationshipKind::SatisfySource
                | DiagramRelationshipKind::SatisfyTarget
                | DiagramRelationshipKind::VerifyRequirementTarget
        ),
        DiagramViewKind::Browser | DiagramViewKind::Geometry => false,
    }
}

/// `document` is the identity the caller materialised from `entry.location.document`: the
/// generator protocol is a process boundary, so the URI is spelled out here rather than carried
/// as a publication-scoped handle no other process could resolve.
fn semantic_reference(
    entry: &SymbolEntry,
    qualified_name: &str,
    owner_qualified_name: Option<&str>,
    document: &str,
) -> DiagramSemanticReference {
    if entry.name.is_some() {
        DiagramSemanticReference::Qualified {
            document: document.into(),
            qualified_name: qualified_name.into(),
        }
    } else {
        DiagramSemanticReference::SourceAnchor {
            document: document.into(),
            owner_qualified_name: owner_qualified_name.map(Into::into),
            kind: entry.kind,
            range: entry.declaration_range,
        }
    }
}

/// The projected element that carries the feature an authored feature chain ends at, when that
/// feature is not projected itself: for `tank::outlet::fuel` the occurrence of `outlet` below
/// `tank`. It is the element whose path of names ends with the longest proper prefix of the
/// chain; among several, the one that shares most of its path with `source`. `None` when no
/// prefix names a projected element, or when the choice is not unique.
fn chain_carrier<'a>(
    source: &DiagramOccurrenceIdentity,
    authored: Option<&str>,
    elements: &[DiagramElement],
    symbol_name: impl Fn(SymbolId) -> Option<&'a str>,
) -> Option<DiagramOccurrenceIdentity> {
    let segments: Vec<&str> = authored?
        .split("::")
        .filter(|segment| !segment.is_empty() && *segment != "$")
        .collect();
    for length in (1..segments.len()).rev() {
        let prefix = &segments[..length];
        let mut candidates = elements
            .iter()
            .filter_map(|element| {
                let names = element
                    .occurrence_id
                    .semantic_path
                    .iter()
                    .filter_map(|identity| symbol_name(*identity))
                    .collect::<Vec<_>>();
                if !names.ends_with(prefix) {
                    return None;
                }
                let shared = source
                    .semantic_path
                    .iter()
                    .zip(element.occurrence_id.semantic_path.iter())
                    .take_while(|(left, right)| left == right)
                    .count();
                Some((shared, &element.occurrence_id))
            })
            .collect::<Vec<_>>();
        candidates.sort();
        match candidates.as_slice() {
            [] => continue,
            [.., (runner_up, _), (best, _)] if runner_up == best => return None,
            [.., (_, carrier)] => return Some((*carrier).clone()),
        }
    }
    None
}

/// How much of an authored feature-chain (`propulsion::propulsionUnit1::cmd`) appears, in
/// order, along one occurrence's name path. Shared-prefix scoring alone ties when several
/// usages of the same definition contribute the same terminal `semantic_id` (four
/// `PropulsionUnit::cmd` ports) and the connector itself does not sit under a distinguishing
/// ancestor; the authored intermediates break that tie.
fn authored_chain_score(authored: Option<&str>, names: &[&str]) -> usize {
    let Some(authored) = authored.filter(|text| !text.is_empty()) else {
        return 0;
    };
    let segments = authored
        .split("::")
        .filter(|segment| !segment.is_empty() && *segment != "$");
    let mut matched = 0;
    let mut names = names.iter();
    for segment in segments {
        loop {
            match names.next() {
                Some(name) if *name == segment => {
                    matched += 1;
                    break;
                }
                Some(_) => continue,
                None => return matched,
            }
        }
    }
    matched
}

fn contextual_endpoint<'a>(
    source: &DiagramOccurrenceIdentity,
    semantic_id: SymbolId,
    occurrences: &[&DiagramOccurrenceIdentity],
    authored: Option<&str>,
    symbol_name: impl Fn(SymbolId) -> Option<&'a str>,
) -> DiagramRelationshipEndpoint {
    let candidates = occurrences.iter().copied();
    let occurrence = contextual_occurrence(source, candidates, |occurrence| {
        let names = occurrence
            .semantic_path
            .iter()
            .filter_map(|identity| symbol_name(*identity))
            .collect::<Vec<_>>();
        authored_chain_score(authored, &names)
    });
    DiagramRelationshipEndpoint {
        semantic_id,
        occurrence,
    }
}

fn contextual_occurrence<'a>(
    source: &DiagramOccurrenceIdentity,
    occurrences: impl Iterator<Item = &'a DiagramOccurrenceIdentity>,
    authored_score: impl Fn(&DiagramOccurrenceIdentity) -> usize,
) -> DiagramEndpointOccurrence {
    let mut candidates = occurrences
        .map(|occurrence| {
            let authored_match = authored_score(occurrence);
            let shared = source
                .semantic_path
                .iter()
                .zip(occurrence.semantic_path.iter())
                .take_while(|(left, right)| left == right)
                .count();
            // Of two occurrences equally close to the source, one that is a member of their
            // common owner is the one the source's scope names: `first start then propel;` in
            // `Drive` means `Drive`'s own `start`, not the `start` of its nested `propel`. Two
            // occurrences that are both deeper stay ambiguous.
            let in_scope = occurrence.semantic_path.len() == shared + 1;
            (authored_match, shared, in_scope, occurrence.clone())
        })
        .collect::<Vec<_>>();
    candidates.sort();
    match candidates
        .last()
        .map(|candidate| (candidate.0, candidate.1, candidate.2))
    {
        None => DiagramEndpointOccurrence::OutsideProjection,
        Some(best) => {
            let best = candidates
                .into_iter()
                .filter_map(|(authored_match, shared, in_scope, occurrence)| {
                    (authored_match == best.0 && shared == best.1 && in_scope == best.2)
                        .then_some(occurrence)
                })
                .collect::<Vec<_>>();
            if let [occurrence] = best.as_slice() {
                DiagramEndpointOccurrence::Resolved(occurrence.clone())
            } else {
                DiagramEndpointOccurrence::Ambiguous(best.into_boxed_slice())
            }
        }
    }
}

fn resolved_target(target: &DiagramRelationshipTarget) -> Option<&DiagramOccurrenceIdentity> {
    match target {
        DiagramRelationshipTarget::Resolved(DiagramRelationshipEndpoint {
            occurrence: DiagramEndpointOccurrence::Resolved(target),
            ..
        }) => Some(target),
        _ => None,
    }
}

fn compartment_kind(kind: ElementKind) -> Option<DiagramCompartmentKind> {
    use DiagramCompartmentKind as Compartment;
    Some(match kind {
        ElementKind::AttributeUsage
        | ElementKind::EnumerationUsage
        | ElementKind::ReferenceUsage => Compartment::Attributes,
        ElementKind::PartUsage => Compartment::Parts,
        ElementKind::PortUsage => Compartment::Ports,
        ElementKind::ItemUsage => Compartment::Items,
        ElementKind::ConstraintUsage
        | ElementKind::AssertConstraintUsage
        | ElementKind::Invariant => Compartment::Constraints,
        ElementKind::RequirementUsage
        | ElementKind::ConcernUsage
        | ElementKind::SatisfyRequirementUsage => Compartment::Requirements,
        ElementKind::ActionUsage
        | ElementKind::AcceptActionUsage
        | ElementKind::SendActionUsage
        | ElementKind::TerminateActionUsage
        | ElementKind::PerformActionUsage
        | ElementKind::AssignmentActionUsage
        | ElementKind::IfActionUsage
        | ElementKind::WhileLoopActionUsage
        | ElementKind::ForLoopActionUsage => Compartment::Actions,
        ElementKind::StateUsage | ElementKind::ExhibitStateUsage => Compartment::States,
        ElementKind::CalculationUsage => Compartment::Calculations,
        ElementKind::ConnectionUsage
        | ElementKind::FlowConnectionUsage
        | ElementKind::SuccessionFlowUsage
        | ElementKind::BindingConnectorAsUsage
        | ElementKind::Connector
        | ElementKind::BindingConnector => Compartment::Connections,
        ElementKind::InterfaceUsage => Compartment::Interfaces,
        ElementKind::OccurrenceUsage => Compartment::Occurrences,
        _ => return None,
    })
}

#[allow(clippy::too_many_arguments)]
fn diagram_scene(
    resolution: &PublishedResolution,
    kind: DiagramViewKind,
    roots: &BTreeSet<SymbolId>,
    elements: &[DiagramElement],
    relationships: &[DiagramRelationship],
    edges: &[DiagramEdge],
    entries: &BTreeMap<SymbolId, SymbolEntry>,
    reasons: &mut BTreeSet<DiagramIncompleteReason>,
) -> DiagramScene {
    match kind {
        DiagramViewKind::General => DiagramScene::General,
        DiagramViewKind::Interconnection => DiagramScene::Interconnection,
        DiagramViewKind::ActionFlow => DiagramScene::ActionFlow,
        DiagramViewKind::Sequence => DiagramScene::Sequence(sequence_scene(
            roots,
            elements,
            relationships,
            edges,
            &elements
                .iter()
                .filter(|element| {
                    resolution
                        .case_parameter_edge(element.semantic_id)
                        .is_some()
                })
                .map(|element| element.semantic_id)
                .collect(),
            reasons,
        )),
        DiagramViewKind::Browser => DiagramScene::Browser,
        DiagramViewKind::Grid => DiagramScene::Grid,
        DiagramViewKind::Geometry => DiagramScene::Geometry,
        DiagramViewKind::StateTransition => {
            let machine = roots.iter().next().cloned();
            let initial_sources = edges
                .iter()
                .filter(|edge| edge.kind == DiagramEdgeKind::InitialState)
                .map(|edge| edge.source_semantic_id)
                .collect::<BTreeSet<_>>();
            let vertices = elements
                .iter()
                .filter_map(|element| {
                    let kind = if initial_sources.contains(&element.semantic_id) {
                        DiagramStateVertexKind::Initial
                    } else {
                        match element.kind {
                            // SysML 7.18: a transition to `done` makes its source the final state.
                            ElementKind::StateUsage | ElementKind::ExhibitStateUsage
                                if is_library_done(element.semantic_id, entries) =>
                            {
                                DiagramStateVertexKind::Final
                            }
                            ElementKind::StateUsage | ElementKind::ExhibitStateUsage => {
                                DiagramStateVertexKind::State
                            }
                            _ => return None,
                        }
                    };
                    Some(DiagramStateVertex {
                        semantic_id: element.semantic_id,
                        kind,
                        source: element.source,
                    })
                })
                .collect::<Vec<_>>();
            let transitions = edges
                .iter()
                .filter(|edge| {
                    matches!(
                        edge.kind,
                        DiagramEdgeKind::Transition | DiagramEdgeKind::InitialState
                    )
                })
                .filter_map(|edge| {
                    let origin = elements.get(edge.origin as usize)?;
                    let feature = |relationship_kind| {
                        transition_feature(origin, relationship_kind, relationships, entries)
                    };
                    Some(DiagramStateTransition {
                        origin: edge.origin,
                        role: if edge.kind == DiagramEdgeKind::InitialState {
                            DiagramTransitionRole::Initial
                        } else {
                            DiagramTransitionRole::Transition
                        },
                        label: origin.name.clone(),
                        source: edge.source_semantic_id,
                        target: edge.target_semantic_id,
                        trigger: if edge.kind == DiagramEdgeKind::InitialState {
                            DiagramTransitionFeature::Absent
                        } else {
                            match feature(DiagramRelationshipKind::TransitionTrigger) {
                                DiagramTransitionFeature::Absent => resolution
                                    .model
                                    .owned_transition_trigger(origin.semantic_id),
                                trigger => trigger,
                            }
                        },
                        // A guard is an expression, not a reference: its text as written, with
                        // the transition as its navigation target (SysML 8.2.3.18).
                        guard: match &origin.succession_guard {
                            Some(DiagramSuccessionGuard::Condition(text)) => {
                                DiagramTransitionFeature::Resolved {
                                    label: text.clone(),
                                    target: origin.semantic_id,
                                    source: origin.source,
                                }
                            }
                            _ => DiagramTransitionFeature::Absent,
                        },
                        effect: match feature(DiagramRelationshipKind::TransitionEffect) {
                            // `do action a : A` binds the type through the effect action the
                            // transition owns, so the reference starts one level down.
                            DiagramTransitionFeature::Absent => {
                                transition_effect_of_owned_action(origin, relationships, entries)
                            }
                            effect => effect,
                        },
                        provenance: edge.provenance,
                        source_location: edge.source_location.unwrap_or(origin.source),
                    })
                })
                .collect::<Vec<_>>();
            DiagramScene::StateTransition(DiagramStateTransitionScene {
                machine,
                vertices: vertices.into_boxed_slice(),
                transitions: transitions.into_boxed_slice(),
            })
        }
    }
}

/// Whether `symbol` is the `done` that every state and action inherits from the library.
fn is_library_done(symbol: SymbolId, entries: &BTreeMap<SymbolId, SymbolEntry>) -> bool {
    let owner_of = |entry: &SymbolEntry| entry.owner.and_then(|owner| entries.get(&owner));
    let Some(done) = entries.get(&symbol) else {
        return false;
    };
    let Some(owner) = owner_of(done) else {
        return false;
    };
    let Some(package) = owner_of(owner) else {
        return false;
    };
    done.name.as_deref() == Some("done")
        && matches!(
            (owner.name.as_deref(), package.name.as_deref()),
            (Some("StateAction"), Some("States")) | (Some("Action"), Some("Actions"))
        )
}

fn sequence_scene(
    roots: &BTreeSet<SymbolId>,
    elements: &[DiagramElement],
    relationships: &[DiagramRelationship],
    edges: &[DiagramEdge],
    case_parameters: &BTreeSet<SymbolId>,
    reasons: &mut BTreeSet<DiagramIncompleteReason>,
) -> DiagramSequenceScene {
    let is_direct_member = |element: &&DiagramElement| {
        element
            .owner
            .as_ref()
            .is_some_and(|owner| roots.contains(&owner.semantic_id()))
    };
    // A sequence view owns a stronger order than semantic-ID order: lifelines stand in the
    // order the scenario declares its participants, so messages read the way they were written
    // rather than across an alphabetical column order.
    let mut lifeline_elements = elements
        .iter()
        .filter(is_direct_member)
        .filter(|element| {
            matches!(
                element.kind,
                ElementKind::PartUsage | ElementKind::PortUsage
            ) || case_parameters.contains(&element.semantic_id)
        })
        .collect::<Vec<_>>();
    lifeline_elements.sort_by_key(|element| (element.source.document, element.source.range));
    let lifelines = lifeline_elements
        .into_iter()
        .map(|element| element.occurrence_id.clone())
        .collect::<Vec<_>>();
    let lifeline_set = lifelines.iter().cloned().collect::<BTreeSet<_>>();
    let messages = elements
        .iter()
        .enumerate()
        .filter(|(_, element)| element.kind.conforms_to(ElementKind::FlowConnectionUsage))
        .filter(|(_, element)| is_direct_member(element))
        .map(|(index, element)| (index as u32, element))
        .collect::<Vec<_>>();

    // A flow the scene cannot place is omitted scenario content only when it sits in nested
    // behaviour (a sub-scenario or structured action). A flow inside a lifeline's own structure,
    // or inside any definition, is that participant's internals, not a message of this
    // interaction, so it is not reported.
    let by_occurrence = elements
        .iter()
        .map(|element| (&element.occurrence_id, element))
        .collect::<BTreeMap<_, _>>();
    let in_structure = |element: &DiagramElement| {
        let mut owner = element.owner.as_ref();
        while let Some(current) = owner {
            if roots.contains(&current.semantic_id()) {
                return false;
            }
            let Some(entry) = by_occurrence.get(current) else {
                return false;
            };
            if lifeline_set.contains(current)
                || [
                    ElementKind::Definition,
                    ElementKind::PartUsage,
                    ElementKind::PortUsage,
                    ElementKind::ItemUsage,
                ]
                .into_iter()
                .any(|kind| entry.kind.conforms_to(kind))
            {
                return true;
            }
            owner = entry.owner.as_ref();
        }
        false
    };
    // The steps of a use case say what happens in which order, but not which participant does
    // them, so there is no lifeline to draw them on.
    let omitted_steps = elements.iter().filter(|element| {
        element.kind.conforms_to(ElementKind::ActionUsage)
            && !element.kind.conforms_to(ElementKind::FlowConnectionUsage)
            && element
                .owner
                .as_ref()
                .and_then(|owner| by_occurrence.get(owner))
                .is_some_and(|owner| is_use_case(owner.kind))
            && is_direct_member(element)
    });
    let omitted = elements
        .iter()
        .filter(|element| element.kind.conforms_to(ElementKind::FlowConnectionUsage))
        .filter(|element| !is_direct_member(element))
        .filter(|element| !in_structure(element))
        .chain(omitted_steps)
        .map(|element| element.occurrence_id.clone())
        .collect::<BTreeSet<_>>();
    if !omitted.is_empty() {
        reasons.insert(DiagramIncompleteReason::SequenceContentOmitted {
            elements: omitted.into_iter().collect::<Vec<_>>().into_boxed_slice(),
        });
    }

    let owner_by_occurrence = elements
        .iter()
        .filter_map(|element| {
            element
                .owner
                .as_ref()
                .map(|owner| (element.occurrence_id.clone(), owner.clone()))
        })
        .collect::<BTreeMap<_, _>>();
    let endpoint = |message: &DiagramElement, kind: DiagramRelationshipKind| {
        let Some(relationship) = relationships.iter().find(|relationship| {
            relationship.source == message.occurrence_id && relationship.kind == kind
        }) else {
            return DiagramSequenceEndpoint::Unresolved;
        };
        let occurrence = match &relationship.target {
            DiagramRelationshipTarget::Resolved(target) => match &target.occurrence {
                DiagramEndpointOccurrence::Resolved(occurrence) => occurrence,
                DiagramEndpointOccurrence::Ambiguous(_) => {
                    return DiagramSequenceEndpoint::Ambiguous;
                }
                DiagramEndpointOccurrence::OutsideProjection => {
                    return DiagramSequenceEndpoint::OutsideLifeline;
                }
            },
            DiagramRelationshipTarget::Ambiguous(_) => {
                return DiagramSequenceEndpoint::Ambiguous;
            }
            DiagramRelationshipTarget::Unresolved => {
                return DiagramSequenceEndpoint::Unresolved;
            }
            DiagramRelationshipTarget::Unsupported => {
                return DiagramSequenceEndpoint::Unsupported;
            }
        };
        let mut current = occurrence.clone();
        let mut seen = BTreeSet::new();
        loop {
            if lifeline_set.contains(&current) {
                return DiagramSequenceEndpoint::Resolved(current);
            }
            if !seen.insert(current.clone()) {
                return DiagramSequenceEndpoint::OutsideLifeline;
            }
            let Some(owner) = owner_by_occurrence.get(&current) else {
                return DiagramSequenceEndpoint::OutsideLifeline;
            };
            current = owner.clone();
        }
    };

    // Kahn's algorithm gives a true topological order. The element index is the deterministic
    // tie-break for unrelated messages and therefore preserves the projection's canonical order.
    let message_indexes = messages
        .iter()
        .map(|(index, _)| *index)
        .collect::<BTreeSet<_>>();
    let occurrence_to_index = messages
        .iter()
        .map(|(index, element)| (element.occurrence_id.clone(), *index))
        .collect::<BTreeMap<_, _>>();
    let mut precedence = edges
        .iter()
        .filter(|edge| edge.kind == DiagramEdgeKind::Succession)
        .filter_map(|edge| {
            Some((
                *occurrence_to_index.get(&edge.source)?,
                *occurrence_to_index.get(&edge.target)?,
            ))
        })
        .collect::<BTreeSet<_>>();
    // A message is ordered by its event occurrences, not by its name or declaration order.
    // Preserve the event graph through each transfer so causal paths may cross lifelines.
    let event_end = |message: &DiagramElement, kind| {
        relationships
            .iter()
            .find(|relationship| {
                relationship.source == message.occurrence_id && relationship.kind == kind
            })
            .and_then(|relationship| resolved_target(&relationship.target))
            .cloned()
    };
    // Only event occurrences order messages. A lifeline, or a port or part of one, is structure
    // that every message to it shares; treating it as an event would order repeated or reply
    // messages through it into a false cycle.
    let kind_by_occurrence = elements
        .iter()
        .map(|element| (&element.occurrence_id, element.kind))
        .collect::<BTreeMap<_, _>>();
    let is_event = |occurrence: &DiagramOccurrenceIdentity| {
        !lifeline_set.contains(occurrence)
            && !matches!(
                kind_by_occurrence.get(occurrence),
                Some(ElementKind::PartUsage | ElementKind::PortUsage | ElementKind::ItemUsage)
            )
    };
    let message_events = messages
        .iter()
        .map(|(index, message)| {
            (
                *index,
                event_end(message, DiagramRelationshipKind::FlowSource).filter(is_event),
                event_end(message, DiagramRelationshipKind::FlowTarget).filter(is_event),
            )
        })
        .collect::<Vec<_>>();
    let mut event_successors =
        BTreeMap::<DiagramOccurrenceIdentity, BTreeSet<DiagramOccurrenceIdentity>>::new();
    for edge in edges
        .iter()
        .filter(|edge| edge.kind == DiagramEdgeKind::Succession)
    {
        event_successors
            .entry(edge.source.clone())
            .or_default()
            .insert(edge.target.clone());
    }
    for (_, source, target) in &message_events {
        let (Some(source), Some(target)) = (source, target) else {
            continue;
        };
        event_successors
            .entry(source.clone())
            .or_default()
            .insert(target.clone());
    }
    // A row is a deterministic display position respecting known precedence, not a claim
    // that unrelated messages have an authored temporal order. A message precedes another when
    // one of its events (send or receive) reaches one of the other's events. An event the two
    // share carries no order between them, so a path may neither start nor end at one.
    let mut evidence = precedence
        .iter()
        .map(|pair| (*pair, None))
        .collect::<BTreeMap<_, Option<(DiagramOccurrenceIdentity, DiagramOccurrenceIdentity)>>>();
    let events_of = |source: &Option<DiagramOccurrenceIdentity>,
                     target: &Option<DiagramOccurrenceIdentity>| {
        [source.as_ref(), target.as_ref()]
            .into_iter()
            .flatten()
            .cloned()
            .collect::<BTreeSet<_>>()
    };
    let message_event_sets = message_events
        .iter()
        .map(|(index, source, target)| (*index, events_of(source, target)))
        .collect::<BTreeMap<_, _>>();
    let mut messages_by_event = BTreeMap::<&DiagramOccurrenceIdentity, Vec<u32>>::new();
    for (index, events) in &message_event_sets {
        for event in events {
            messages_by_event.entry(event).or_default().push(*index);
        }
    }
    let mut cyclic_events = BTreeSet::new();
    // Visit each distinct endpoint once and discard its search tree after use, rather than
    // retaining a potentially graph-sized predecessor map for every event.
    for (event, indexes) in &messages_by_event {
        let reachable = directed_sequence_parents(&event_successors, *event);
        if reachable.contains_key(*event) {
            cyclic_events.insert(*event);
        }
        for (next, next_events) in &message_event_sets {
            if next_events.contains(*event) {
                continue;
            }
            for next_event in next_events {
                if !reachable.contains_key(next_event) {
                    continue;
                }
                for index in indexes {
                    if index == next || message_event_sets[index].contains(next_event) {
                        continue;
                    }
                    let pair = (*index, *next);
                    precedence.insert(pair);
                    evidence
                        .entry(pair)
                        .or_insert_with(|| Some(((*event).clone(), next_event.clone())));
                }
            }
        }
    }
    for (index, source, target) in &message_events {
        // A receive-only event cycle is contradictory even if it cannot return to the send.
        for event in [source.as_ref(), target.as_ref()].into_iter().flatten() {
            if cyclic_events.contains(event) {
                let pair = (*index, *index);
                precedence.insert(pair);
                evidence
                    .entry(pair)
                    .or_insert_with(|| Some((event.clone(), event.clone())));
            }
        }
    }
    let order = canonical_sequence_order(&message_indexes, precedence.iter().copied());
    let graph = precedence.iter().fold(
        BTreeMap::<u32, BTreeSet<u32>>::new(),
        |mut graph, (a, b)| {
            graph.entry(*a).or_default().insert(*b);
            graph
        },
    );
    let cyclic = message_indexes
        .iter()
        .copied()
        .filter(|index| !order.contains_key(index))
        .filter(|index| directed_sequence_path(&graph, index, index).is_some())
        .collect::<BTreeSet<_>>();
    // Publish a real closed path for each cycle not already witnessed. Downstream messages
    // blocked by a cycle are distinct from messages that belong to it.
    let mut witnessed = BTreeSet::new();
    for index in &cyclic {
        if witnessed.contains(index) {
            continue;
        }
        let path = directed_sequence_path(&graph, index, index).expect("cyclic member has a path");
        witnessed.extend(path.iter().copied());
        let witness = path
            .windows(2)
            .map(|pair| {
                let event_ends = &evidence[&(pair[0], pair[1])];
                let events = event_ends
                    .as_ref()
                    .map(|(source, target)| {
                        directed_sequence_path(&event_successors, source, target)
                            .expect("precedence has an event path")
                    })
                    .unwrap_or_default();
                DiagramSequenceCycleStep {
                    source: elements[pair[0] as usize].occurrence_id.clone(),
                    target: elements[pair[1] as usize].occurrence_id.clone(),
                    authored: event_ends.is_none(),
                    events: events.into_boxed_slice(),
                }
            })
            .collect::<Vec<_>>()
            .into_boxed_slice();
        reasons.insert(DiagramIncompleteReason::SequenceOrderingCycle { witness });
    }

    let messages = messages
        .into_iter()
        .map(|(index, element)| {
            let source = endpoint(element, DiagramRelationshipKind::FlowSource);
            let target = endpoint(element, DiagramRelationshipKind::FlowTarget);
            if matches!(source, DiagramSequenceEndpoint::OutsideLifeline)
                || matches!(target, DiagramSequenceEndpoint::OutsideLifeline)
            {
                reasons.insert(DiagramIncompleteReason::SequenceMessageEndpointOutsideLifeline);
            }
            DiagramSequenceMessage {
                origin: index,
                label: element.name.clone(),
                source,
                target,
                order: order
                    .get(&index)
                    .copied()
                    .map(DiagramSequenceOrder::Resolved)
                    .unwrap_or_else(|| {
                        if cyclic.contains(&index) {
                            DiagramSequenceOrder::Cyclic
                        } else {
                            DiagramSequenceOrder::BlockedByCycle
                        }
                    }),
                provenance: if relationships
                    .iter()
                    .filter(|relationship| {
                        relationship.source == element.occurrence_id
                            && matches!(
                                relationship.kind,
                                DiagramRelationshipKind::FlowSource
                                    | DiagramRelationshipKind::FlowTarget
                            )
                    })
                    .all(|relationship| relationship.provenance == RelationshipProvenance::Authored)
                {
                    RelationshipProvenance::Authored
                } else {
                    RelationshipProvenance::Implied
                },
                source_location: element.source,
            }
        })
        .collect::<Vec<_>>();
    DiagramSequenceScene {
        lifelines: lifelines.into_boxed_slice(),
        messages: messages.into_boxed_slice(),
    }
}

/// Breadth-first predecessor tree. The source has a predecessor only for a real nonempty cycle.
fn directed_sequence_parents<N: Ord + Clone>(
    graph: &BTreeMap<N, BTreeSet<N>>,
    source: &N,
) -> BTreeMap<N, N> {
    let mut pending = VecDeque::from([source.clone()]);
    let mut parents = BTreeMap::new();
    let mut seen = BTreeSet::from([source.clone()]);
    while let Some(current) = pending.pop_front() {
        for next in graph.get(&current).into_iter().flatten() {
            if next == source {
                parents
                    .entry(next.clone())
                    .or_insert_with(|| current.clone());
            }
            if seen.insert(next.clone()) {
                parents.insert(next.clone(), current.clone());
                pending.push_back(next.clone());
            }
        }
    }
    parents
}

/// A shortest nonempty directed path, with stable neighbor order. Identity alone is not a path.
fn directed_sequence_path<N: Ord + Clone>(
    graph: &BTreeMap<N, BTreeSet<N>>,
    source: &N,
    target: &N,
) -> Option<Vec<N>> {
    let parents = directed_sequence_parents(graph, source);
    let mut current = parents.get(target)?.clone();
    let mut path = vec![target.clone(), current.clone()];
    while &current != source {
        current = parents.get(&current)?.clone();
        path.push(current.clone());
    }
    path.reverse();
    Some(path)
}

fn canonical_sequence_order(
    message_indexes: &BTreeSet<u32>,
    precedence: impl IntoIterator<Item = (u32, u32)>,
) -> BTreeMap<u32, u32> {
    let mut successors = BTreeMap::<u32, BTreeSet<u32>>::new();
    let mut incoming = message_indexes
        .iter()
        .map(|index| (*index, 0_u32))
        .collect::<BTreeMap<_, _>>();
    for (source, target) in precedence {
        if !message_indexes.contains(&source) || !message_indexes.contains(&target) {
            continue;
        }
        if successors.entry(source).or_default().insert(target) {
            *incoming
                .get_mut(&target)
                .expect("every message has an indegree") += 1;
        }
    }
    let mut ready = incoming
        .iter()
        .filter_map(|(index, degree)| (*degree == 0).then_some(*index))
        .collect::<BTreeSet<_>>();
    let mut order = BTreeMap::new();
    while let Some(index) = ready.pop_first() {
        order.insert(index, order.len() as u32 + 1);
        for successor in successors.get(&index).into_iter().flatten() {
            let degree = incoming
                .get_mut(successor)
                .expect("a successor is a projected message");
            *degree -= 1;
            if *degree == 0 {
                ready.insert(*successor);
            }
        }
    }
    order
}

/// The effect of a transition whose `do action a : A` binds `A` from the owned effect action.
fn transition_effect_of_owned_action(
    origin: &DiagramElement,
    relationships: &[DiagramRelationship],
    entries: &BTreeMap<SymbolId, SymbolEntry>,
) -> DiagramTransitionFeature {
    relationships
        .iter()
        .find(|relationship| {
            relationship.kind == DiagramRelationshipKind::TransitionEffect
                && relationship.source.semantic_path.len()
                    == origin.occurrence_id.semantic_path.len() + 1
                && relationship
                    .source
                    .semantic_path
                    .starts_with(&origin.occurrence_id.semantic_path)
        })
        .map_or(DiagramTransitionFeature::Absent, |relationship| {
            match &relationship.target {
                DiagramRelationshipTarget::Resolved(target) => DiagramTransitionFeature::Resolved {
                    // SysML 8.2.3.18 names the effect action; its type when it has no name.
                    label: entries
                        .get(&relationship.source.semantic_id())
                        .and_then(|entry| entry.name.clone())
                        .or_else(|| {
                            entries
                                .get(&target.semantic_id)
                                .and_then(|entry| entry.name.clone())
                        })
                        .unwrap_or_default(),
                    target: target.semantic_id,
                    source: relationship.source_location.unwrap_or(origin.source),
                },
                DiagramRelationshipTarget::Unresolved => DiagramTransitionFeature::Unresolved,
                DiagramRelationshipTarget::Ambiguous(_) => DiagramTransitionFeature::Ambiguous,
                DiagramRelationshipTarget::Unsupported => DiagramTransitionFeature::Unsupported,
            }
        })
}

fn transition_feature(
    origin: &DiagramElement,
    kind: DiagramRelationshipKind,
    relationships: &[DiagramRelationship],
    entries: &BTreeMap<SymbolId, SymbolEntry>,
) -> DiagramTransitionFeature {
    let Some(relationship) = relationships.iter().find(|relationship| {
        relationship.source == origin.occurrence_id && relationship.kind == kind
    }) else {
        return DiagramTransitionFeature::Absent;
    };
    match &relationship.target {
        DiagramRelationshipTarget::Resolved(target) => DiagramTransitionFeature::Resolved {
            label: entries
                .get(&target.semantic_id)
                .and_then(|entry| entry.name.clone())
                .unwrap_or_default(),
            target: target.semantic_id,
            source: relationship.source_location.unwrap_or(origin.source),
        },
        DiagramRelationshipTarget::Unresolved => DiagramTransitionFeature::Unresolved,
        DiagramRelationshipTarget::Ambiguous(_) => DiagramTransitionFeature::Ambiguous,
        DiagramRelationshipTarget::Unsupported => DiagramTransitionFeature::Unsupported,
    }
}

fn composed_edge(
    origin: u32,
    relationships: &[&DiagramRelationship],
    source_kind: DiagramRelationshipKind,
    target_kind: DiagramRelationshipKind,
    kind: DiagramEdgeKind,
) -> Option<DiagramEdge> {
    let source_relationship = relationships
        .iter()
        .find(|relationship| relationship.kind == source_kind)?;
    let target_relationship = relationships
        .iter()
        .find(|relationship| relationship.kind == target_kind)?;
    let source = resolved_target(&source_relationship.target)?;
    let target = resolved_target(&target_relationship.target)?;
    Some(edge_from_relationships(
        origin,
        source,
        target,
        kind,
        relationships,
    ))
}

fn edge_from_relationships(
    origin: u32,
    source: &DiagramOccurrenceIdentity,
    target: &DiagramOccurrenceIdentity,
    kind: DiagramEdgeKind,
    relationships: &[&DiagramRelationship],
) -> DiagramEdge {
    DiagramEdge {
        origin,
        source: source.clone(),
        source_semantic_id: source.semantic_id(),
        target: target.clone(),
        target_semantic_id: target.semantic_id(),
        kind,
        provenance: if relationships
            .iter()
            .all(|relationship| relationship.provenance == RelationshipProvenance::Authored)
        {
            RelationshipProvenance::Authored
        } else {
            RelationshipProvenance::Implied
        },
        source_location: relationships
            .iter()
            .find_map(|relationship| relationship.source_location),
    }
}

fn resolved_values<T>(outcome: QueryOutcome<Box<[T]>>) -> Box<[T]> {
    match outcome.answer {
        QueryAnswer::Resolved(values) => values,
        _ => Box::new([]),
    }
}

fn diagram_element_typing(outcome: QueryOutcome<ElementDetails>) -> DiagramElementTyping {
    match outcome.answer {
        QueryAnswer::Resolved(details) => {
            let types = details
                .typing
                .targets
                .iter()
                .map(|entry| entry.identity)
                .collect::<Vec<_>>()
                .into_boxed_slice();
            match details.typing.outcome {
                RelationshipOutcome::NotApplicable => DiagramElementTyping::Absent,
                RelationshipOutcome::Resolved => DiagramElementTyping::Resolved(types),
                RelationshipOutcome::Partial => DiagramElementTyping::Partial(types),
                RelationshipOutcome::Unresolved => DiagramElementTyping::Unresolved,
                RelationshipOutcome::Ambiguous => DiagramElementTyping::Ambiguous(
                    details
                        .typing
                        .candidates
                        .iter()
                        .map(|entry| entry.identity)
                        .collect::<Vec<_>>()
                        .into_boxed_slice(),
                ),
                RelationshipOutcome::Unsupported => DiagramElementTyping::Unsupported,
            }
        }
        QueryAnswer::Unresolved => DiagramElementTyping::Unresolved,
        QueryAnswer::Ambiguous(_) => DiagramElementTyping::Ambiguous(Box::default()),
        QueryAnswer::Unsupported => DiagramElementTyping::Unsupported,
        QueryAnswer::Recovery => DiagramElementTyping::Recovery,
        QueryAnswer::Incomplete => DiagramElementTyping::Incomplete,
    }
}

fn usable_value<T>(outcome: QueryOutcome<T>) -> Option<T> {
    match outcome.answer {
        QueryAnswer::Resolved(value) => Some(value),
        QueryAnswer::Unresolved
        | QueryAnswer::Ambiguous(_)
        | QueryAnswer::Unsupported
        | QueryAnswer::Recovery
        | QueryAnswer::Incomplete => None,
    }
}

/// The canonical reference-kind name the inspection publishes, as the diagram vocabulary variant.
/// The kind one canonical name states, or `None` where the name is not one of them.
/// The reference kinds element inspection publishes that no diagram draws: they have no
/// [`DiagramRelationshipKind`]. Together with `DiagramRelationshipKind::ALL` they cover every
/// reference kind (`every_reference_kind_is_drawn_or_undrawn`), so a new kind is classified when
/// it is added.
const UNDRAWN_REFERENCE_KINDS: [&str; 5] = [
    "annotation",
    "explicitRelationshipEndpoint",
    "featureInverting",
    "metadataAnnotationAbout",
    "quantityUnit",
];

fn relationship_kind_from_name(name: &str) -> Option<DiagramRelationshipKind> {
    DiagramRelationshipKind::ALL
        .iter()
        .copied()
        .find(|kind| kind.name() == name)
}

/// Whether an element is a port -- the only kind [`DiagramElement::direction`] and
/// [`DiagramElement::conjugated`] carry a fact for.
fn is_port_kind(kind: ElementKind) -> bool {
    matches!(kind, ElementKind::PortDefinition | ElementKind::PortUsage)
}

/// Whether an element is a node the Interconnection View draws: a part, a port, or a namespace
/// that contains one. `part-ref` is an ordinary `PartUsage` here.
fn is_interconnection_node(kind: ElementKind) -> bool {
    matches!(
        kind,
        ElementKind::PartDefinition
            | ElementKind::PartUsage
            | ElementKind::PortDefinition
            | ElementKind::PortUsage
            | ElementKind::Namespace
            | ElementKind::Package
            | ElementKind::LibraryPackage
    )
}

/// Whether an element is one of the connector usages the Interconnection View draws as an edge
/// rather than a node. Its `memberAccessOperand` references are its connector ends (the dotted
/// `connect a.b to c.d` spelling), not expression operands.
fn is_binding_connector(kind: ElementKind) -> bool {
    matches!(
        kind,
        ElementKind::BindingConnectorAsUsage | ElementKind::BindingConnector
    )
}

fn is_connector_edge_element(kind: ElementKind) -> bool {
    matches!(
        kind,
        ElementKind::ConnectionUsage
            | ElementKind::InterfaceUsage
            | ElementKind::AllocationUsage
            | ElementKind::FlowConnectionUsage
            | ElementKind::SuccessionFlowUsage
            | ElementKind::BindingConnectorAsUsage
    )
}

/// The typed reason one unresolved connector end contributes to a projection's completeness.
fn connector_end_incomplete_reason(target: &DiagramRelationshipTarget) -> DiagramIncompleteReason {
    match target {
        DiagramRelationshipTarget::Ambiguous(_) => DiagramIncompleteReason::RelationshipAmbiguous {
            relationship: DiagramRelationshipKind::ConnectorEnd,
        },
        DiagramRelationshipTarget::Unsupported => {
            DiagramIncompleteReason::RelationshipUnsupported {
                relationship: DiagramRelationshipKind::ConnectorEnd,
            }
        }
        // Unresolved, or resolved to an element outside this projection: either way the diagram
        // has no node to attach the end to.
        DiagramRelationshipTarget::Unresolved | DiagramRelationshipTarget::Resolved(_) => {
            DiagramIncompleteReason::RelationshipUnresolved {
                relationship: DiagramRelationshipKind::ConnectorEnd,
            }
        }
    }
}

/// The General View edge kind for one specialization-family relationship, or `None` for a
/// relationship kind the view does not draw as a line (`typeFeaturing`,
/// unions, and the rest). The names match `spec42_generator_protocol::RelationshipKind` so the
/// renderer applies the SysML 8.2.3.6 glyph for each.
fn general_specialization_edge_kind(kind: DiagramRelationshipKind) -> Option<&'static str> {
    match kind {
        DiagramRelationshipKind::Specialization => Some("specializes"),
        DiagramRelationshipKind::Subsetting => Some("subsetting"),
        DiagramRelationshipKind::Redefinition => Some("redefinition"),
        DiagramRelationshipKind::FeatureTyping => Some("typing"),
        DiagramRelationshipKind::ReferenceSubsetting => Some("reference-subsetting"),
        _ => None,
    }
}

/// The edge kind of a binding between two features.
const BINDING_EDGE: &str = "bind";

/// Directional end roles are semantic facts; the drawing never infers them from labels.
fn general_binary_relationship(
    kind: ElementKind,
) -> Option<(
    DiagramRelationshipKind,
    DiagramRelationshipKind,
    &'static str,
)> {
    use DiagramRelationshipKind as R;
    match kind {
        ElementKind::AllocationUsage => Some((R::AllocateSource, R::AllocateTarget, "allocate")),
        ElementKind::Dependency => Some((R::DependencyClient, R::DependencySupplier, "dependency")),
        ElementKind::BindingConnectorAsUsage | ElementKind::BindingConnector => {
            Some((R::BindSource, R::BindTarget, BINDING_EDGE))
        }
        _ => None,
    }
}

/// The suffix a scene id carries for an edge of this kind.
fn edge_scene_suffix(kind: &DiagramEdgeKind) -> &'static str {
    match kind {
        DiagramEdgeKind::Containment => "containment",
        DiagramEdgeKind::InitialState => "initial",
        _ => "edge",
    }
}

impl DiagramViewProjection {
    /// The boundary form of a transition's scene id: the origin occurrence's settled key and the
    /// role suffix. Rendered where a protocol needs text; the projection itself carries handles.
    pub fn transition_scene_id(&self, transition: &DiagramStateTransition) -> Option<String> {
        let origin = self.elements.get(transition.origin as usize)?;
        Some(format!(
            "{}#{}",
            origin.occurrence_id.stable_key(),
            transition.role.scene_suffix()
        ))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{
        authored_chain_score, canonical_sequence_order, compartment_kind, directed_sequence_path,
        usable_value, DiagramCompartmentKind,
    };
    use crate::{
        ElementKind, PublicationCompleteness, PublicationObstacle, QueryAnswer, QueryOutcome,
    };

    #[test]
    fn every_reference_kind_is_drawn_or_undrawn() {
        for kind in crate::model::ReferenceKind::ALL {
            let name = crate::model::render::reference_kind(*kind);
            let drawn = super::relationship_kind_from_name(name).is_some();
            let undrawn = super::UNDRAWN_REFERENCE_KINDS.contains(&name);
            assert!(
                drawn != undrawn,
                "`{name}` must be exactly one of a diagram relationship and an undrawn kind"
            );
        }
    }

    #[test]
    fn unsupported_outcomes_retain_their_usable_payload() {
        let completeness = PublicationCompleteness::Complete
            .with(PublicationObstacle::ParseRecovery)
            .with(PublicationObstacle::UnsupportedSyntax);
        assert_eq!(
            usable_value(QueryOutcome::new(completeness, QueryAnswer::Resolved(42))),
            Some(42)
        );
        assert_eq!(
            usable_value::<u8>(QueryOutcome::new(completeness, QueryAnswer::Unsupported)),
            None
        );
    }

    #[test]
    fn compartment_families_are_owned_by_the_semantic_projection() {
        assert_eq!(
            compartment_kind(ElementKind::AttributeUsage),
            Some(DiagramCompartmentKind::Attributes)
        );
        assert_eq!(
            compartment_kind(ElementKind::PartUsage),
            Some(DiagramCompartmentKind::Parts)
        );
        assert_eq!(
            compartment_kind(ElementKind::PortUsage),
            Some(DiagramCompartmentKind::Ports)
        );
        assert_eq!(
            compartment_kind(ElementKind::ConstraintUsage),
            Some(DiagramCompartmentKind::Constraints)
        );
        assert_eq!(
            compartment_kind(ElementKind::RequirementUsage),
            Some(DiagramCompartmentKind::Requirements)
        );
        assert_eq!(
            compartment_kind(ElementKind::ActionUsage),
            Some(DiagramCompartmentKind::Actions)
        );
        assert_eq!(
            compartment_kind(ElementKind::StateUsage),
            Some(DiagramCompartmentKind::States)
        );
        assert_eq!(
            compartment_kind(ElementKind::CalculationUsage),
            Some(DiagramCompartmentKind::Calculations)
        );
        assert_eq!(
            compartment_kind(ElementKind::ConnectionUsage),
            Some(DiagramCompartmentKind::Connections)
        );
        assert_eq!(
            compartment_kind(ElementKind::InterfaceUsage),
            Some(DiagramCompartmentKind::Interfaces)
        );
        assert_eq!(
            compartment_kind(ElementKind::OccurrenceUsage),
            Some(DiagramCompartmentKind::Occurrences)
        );
        assert_eq!(compartment_kind(ElementKind::PartDefinition), None);
    }

    #[test]
    fn sequence_order_respects_every_predecessor_in_a_diamond() {
        let messages = BTreeSet::from([0, 1, 2, 3]);
        let order = canonical_sequence_order(&messages, [(0, 1), (0, 2), (1, 3), (2, 3)]);
        assert_eq!(order.len(), 4);
        for (before, after) in [(0, 1), (0, 2), (1, 3), (2, 3)] {
            assert!(order[&before] < order[&after]);
        }
    }

    #[test]
    fn sequence_order_leaves_cycles_explicit() {
        let messages = BTreeSet::from([0, 1, 2]);
        let order = canonical_sequence_order(&messages, [(0, 1), (1, 0)]);
        assert_eq!(order, [(2, 1)].into_iter().collect());
    }

    #[test]
    fn a_shared_endpoint_is_not_a_nonempty_ordering_path() {
        let graph = [(0, BTreeSet::from([1, 2])), (3, BTreeSet::from([1]))]
            .into_iter()
            .collect();
        assert_eq!(directed_sequence_path(&graph, &0, &0), None);
        assert_eq!(directed_sequence_path(&graph, &0, &3), None);
        assert_eq!(directed_sequence_path(&graph, &3, &0), None);
        assert_eq!(directed_sequence_path(&graph, &0, &1), Some(vec![0, 1]));
    }

    #[test]
    fn cycle_witness_is_closed_and_does_not_include_a_blocked_successor() {
        let graph = [(0, BTreeSet::from([1])), (1, BTreeSet::from([0, 2]))]
            .into_iter()
            .collect();
        assert_eq!(directed_sequence_path(&graph, &0, &0), Some(vec![0, 1, 0]));
        assert_eq!(directed_sequence_path(&graph, &2, &2), None);
        let graph = [(0, BTreeSet::from([0]))].into_iter().collect();
        assert_eq!(directed_sequence_path(&graph, &0, &0), Some(vec![0, 0]));
    }

    #[test]
    fn authored_chain_score_uses_intermediate_segments() {
        let unit1 = ["vehicle", "propulsion", "propulsionUnit1", "cmd"];
        let unit2 = ["vehicle", "propulsion", "propulsionUnit2", "cmd"];
        assert_eq!(
            authored_chain_score(Some("propulsion::propulsionUnit1::cmd"), &unit1),
            3
        );
        assert_eq!(
            authored_chain_score(Some("propulsion::propulsionUnit1::cmd"), &unit2),
            1
        );
        assert_eq!(authored_chain_score(Some("pcb"), &["left", "pcb"]), 1);
        assert_eq!(authored_chain_score(None, &unit1), 0);
    }
}
