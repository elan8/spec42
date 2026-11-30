import { DIAGRAM_PRODUCT_SCHEMA_VERSION } from "../../../src/generated/diagram-product/schemaVersion";
import { resolveNodeChrome } from "../node-notation";
import { normalizeEdgeKind } from "../graph-normalization";
import type { DiagramProduct } from "../../../src/generated/diagram-product/DiagramProduct";
import type { ProjectionFeature } from "../../../src/generated/diagram-product/ProjectionFeature";
import type { SequenceScene } from "../../../src/generated/diagram-product/SequenceScene";
import type { TransitionTrigger } from "../../../src/generated/diagram-product/TransitionTrigger";
import { prepareActivity, prepareSequence, prepareState } from "./behavior";
import { normalizeVisualizationPayload } from "./normalize-payload";
import { prepareGraph } from "./graph";
import { prepareInterconnection } from "./interconnection";
import { prepareInterconnectionFromTypedProjection } from "./interconnection-typed";
import { prepareBrowser, prepareGeometry, prepareGrid } from "./standard-views";
import type { PreparedEdge, PreparedNode, PreparedView, VisualizationPayload } from "./types";
import { asRecord } from "./util";

export type {
  InterconnectionLayoutDto,
  InterconnectionPreparedEdge,
  InterconnectionPreparedNode,
  InterconnectionPreparedView,
  PreparedEdge,
  PreparedNode,
  PreparedView,
} from "./types";
export {
  asInterconnectionPrepared,
  interconnectionPreparedForLayout,
  isInterconnectionPreparedView,
} from "./types";
export { resolveNodeChrome } from "../node-notation";

/** Structure-only CSS classes (definition / usage / reference / container); no per-kind color. */
export function nodeStructureClass(
  kind: string,
  isDefinition?: boolean,
  isReference?: boolean,
): string {
  return resolveNodeChrome(isReference ? "reference-usage" : isDefinition ? "definition" : "usage").structureClass;
}

export function rendererLabel(view: string): string {
  switch (view) {
    case "interconnection-view":
      return "Interconnection";
    case "action-flow-view":
      return "Action Flow";
    case "state-transition-view":
      return "State Transition";
    case "sequence-view":
      return "Sequence";
    case "browser-view":
      return "Browser";
    case "grid-view":
      return "Grid";
    case "geometry-view":
      return "Geometry";
    default:
      return "General";
  }
}

export function prepareViewData(visualizationInput: unknown): PreparedView {
  const input = asRecord(visualizationInput);
  if ("selectedView" in input && "projection" in input && input.schemaVersion !== DIAGRAM_PRODUCT_SCHEMA_VERSION) {
    throw new Error(`Unsupported diagram product schema version ${input.schemaVersion}; expected ${DIAGRAM_PRODUCT_SCHEMA_VERSION}`);
  }
  const typed = prepareTypedDiagramProduct(visualizationInput);
  if (typed) return typed;
  const passthrough = asRecord(visualizationInput).preparedView;
  if (passthrough && typeof passthrough === "object") {
    const candidate = asRecord(passthrough) as unknown as PreparedView;
    if (typeof candidate.view === "string" && Array.isArray(candidate.nodes) && Array.isArray(candidate.edges)) {
      return candidate;
    }
  }
  const normalized = normalizeVisualizationPayload(asRecord(visualizationInput) as Record<string, unknown>);
  const visualization = asRecord(normalized) as VisualizationPayload;
  const view = visualization?.view || "general-view";
  if (view === "interconnection-view") return prepareInterconnection(visualization);
  if (view === "action-flow-view") return prepareActivity(visualization);
  if (view === "state-transition-view") return prepareState(visualization);
  if (view === "sequence-view") return prepareSequence(visualization);
  if (view === "browser-view") return prepareBrowser(visualization);
  if (view === "grid-view") return prepareGrid(visualization);
  if (view === "geometry-view") return prepareGeometry(visualization);
  return prepareGraph(visualization?.generalViewGraph ?? visualization?.graph, visualization);
}

/**
 * Adapt the authority-owned schema-8 sequence scene into the legacy shape the renderer consumes.
 * Endpoint ownership and temporal ordering are semantic facts already settled by the scene.
 */
function sequenceDiagramFromScene(
  name: string,
  nodes: PreparedNode[],
  scene: SequenceScene,
): Record<string, unknown> | undefined {
  const asIndex = (value: unknown): number | undefined =>
    typeof value === "number" && nodes[value] !== undefined ? value : undefined;
  const participantIdx = scene.lifelines
    .map(asIndex)
    .filter((value): value is number => value !== undefined);

  const lifelines = participantIdx.map((index) => ({
    id: nodes[index].id,
    name: nodes[index].label || nodes[index].kind,
  }));
  const messages = scene.messages.map((message) => {
    const index = asIndex(message.node);
    const sourceIndex = message.source.status === "resolved" ? asIndex(message.source.lifeline) : undefined;
    const targetIndex = message.target.status === "resolved" ? asIndex(message.target.lifeline) : undefined;
    return {
      id: index === undefined ? undefined : nodes[index].id,
      name: message.label,
      source: sourceIndex === undefined ? undefined : nodes[sourceIndex].id,
      target: targetIndex === undefined ? undefined : nodes[targetIndex].id,
      kind: index === undefined ? "FlowUsage" : nodes[index].kind,
      order: message.order.status === "resolved" ? message.order.value : undefined,
    };
  }).filter((message) => message.id !== undefined && message.source !== undefined &&
    message.target !== undefined && message.order !== undefined);

  return { name, lifelines, messages, activations: [], fragments: [] };
}

function isDiagramProduct(input: unknown): input is DiagramProduct {
  const product = asRecord(input);
  const selected = asRecord(product.selectedView);
  const projection = asRecord(product.projection);
  return product.schemaVersion === DIAGRAM_PRODUCT_SCHEMA_VERSION && typeof product.modelDigest === "string" &&
    Array.isArray(product.documents) && Array.isArray(product.sources) && Array.isArray(product.references) &&
    typeof selected.kind === "string" && typeof selected.name === "string" &&
    projection.kind === selected.kind && Array.isArray(projection.exposedRoots) &&
    Array.isArray(projection.nodes) && Array.isArray(projection.relationships) &&
    Array.isArray(projection.edges) && typeof projection.metadata === "object" &&
    typeof projection.scene === "object";
}

function prepareTypedDiagramProduct(input: unknown): PreparedView | null {
  if (!isDiagramProduct(input)) return null;
  const { selectedView: selected, projection, documents, sources, references } = input;
  switch (input.rendering?.status) {
    case "unsupported":
      throw new Error(`Rendering ${input.rendering.kind ?? "selected by the view"} is unsupported for ${selected.kind}.`);
    case "unresolved":
      throw new Error("The view rendering could not be resolved.");
    case "ambiguous":
      throw new Error("The view rendering is ambiguous.");
  }
  if (input.rendering?.status === "supported" && input.rendering.kind === "textual-notation") {
    if (input.textualNotation === undefined) throw new Error("The projected textual notation is missing.");
    return {
      title: selected.name, view: "textual-notation", nodes: [], edges: [],
      meta: { text: input.textualNotation },
    };
  }
  const navigation = (index: unknown) => {
    const source = typeof index === "number" ? sources[index] : undefined;
    const document = source ? documents[source.document] : undefined;
    const range = source?.range;
    return {
      uri: document?.uri ?? null,
      range: range ? {
        start: { line: range[0], character: range[1] },
        end: { line: range[2], character: range[3] },
      } : {},
    };
  };
  if (input.rendering?.status === "supported" && input.rendering.kind === "element-table") {
    const table = input.elementTable;
    if (!table) throw new Error("The projected element table is missing.");
    const columns = table.columns.map((column, index) => {
      const labels = { identifier: "Identifier", name: "Name", documentation: "Documentation" };
      return { key: `c:${index}`, label: column.kind === "view" ? column.name : labels[column.kind] };
    });
    const nodes = table.rows.map((row, index) => ({
      id: `table:${index}`, label: row.cells[1] ?? "", kind: "Element", ...navigation(row.source),
      attributes: { semanticReference: references[row.reference] },
    }));
    const cells = table.rows.map((row, index) => ({
      id: nodes[index].id,
      ...Object.fromEntries(row.cells.map((cell, column) => [columns[column].key, cell])),
    }));
    return {
      title: selected.name, view: "grid-view", nodes, edges: [],
      meta: { elementTable: true, columns, cells, provisional: false },
    };
  }
  if (projection.kind === "state-transition-view") {
    const { scene } = projection;
    const frame = scene.frame;
    const nodes = scene.vertices.map((vertex, index): PreparedNode => {
      const source = navigation(vertex.navigation);
      const semanticId = vertex.id || String(index);
      return {
        id: `state:${semanticId}`,
        label: vertex.label,
        kind: vertex.kind,
        uri: source.uri,
        range: source.range as PreparedNode["range"],
        attributes: { semanticSceneId: vertex.id },
      };
    });
    const featureLabel = (feature: ProjectionFeature): string =>
      feature.status === "supported" ? feature.label : "";
    const triggerLabel = (trigger: TransitionTrigger): string =>
      trigger.status === "accept" ? trigger.label : "";
    const edges = scene.transitions.map((transition, index): PreparedEdge => {
      const sourceIndex = transition.source;
      const targetIndex = transition.target;
      const trigger = triggerLabel(transition.trigger);
      const guard = featureLabel(transition.guard);
      const effect = featureLabel(transition.effect);
      const sourceNavigation = navigation(transition.navigation);
      return {
        id: `transition:${index}`,
        source: nodes[sourceIndex].id,
        target: nodes[targetIndex].id,
        label: [trigger, guard ? `[${guard}]` : "", effect].filter(Boolean).join(" / ") || transition.label || "",
        edgeKind: "transition",
        attributes: {
          semanticSceneId: transition.id,
          relationType: "transition",
          selfLoop: transition.source === transition.target,
          trigger,
          guard,
          effect,
          provenance: transition.provenance,
          sourceNavigation,
        },
      };
    });
    return {
      title: selected.name,
      view: selected.kind,
      nodes,
      edges,
      meta: {
        sceneKind: scene.kind,
        frame,
        layoutDirection: "horizontal",
      },
    };
  }
  const interconnection = projection.kind === "interconnection-view" ? projection.metadata : input.interconnectionMetadata;
  if (interconnection) {
    return prepareInterconnectionFromTypedProjection({
      name: selected.name,
      nodes: projection.nodes,
      edges: projection.edges,
      exposedRoots: projection.exposedRoots,
      metadata: interconnection,
      references,
      navigation,
    });
  }
  const nodes = projection.nodes.map((element, index): PreparedNode => {
    const source = navigation(element.source);
    const typing = element.typing;
    const typeLabels = typing.status === "resolved" || typing.status === "partial"
      ? typing.types.map((type) => type.label)
      : [];
    return {
      id: `n:${index}`,
      label: element.name ?? element.requiredConstraintText ?? element.metaclass,
      kind: element.metaclass,
      uri: source.uri,
      range: source.range as PreparedNode["range"],
      attributes: {
        notationRole: element.notationRole,
        requiredConstraint: element.requiredConstraintText !== undefined ? true : undefined,
        semanticReference: references[element.reference],
        owner: element.owner,
        typingStatus: typing.status,
        typedByName: (typing.status === "resolved" || typing.status === "partial") && typeLabels.length > 0
          ? typeLabels.join(" & ")
          : undefined,
      },
    };
  });
  for (const [ownerIndex, element] of projection.nodes.entries()) {
    const compartments = element.compartments;
    nodes[ownerIndex].attributes = {
      ...nodes[ownerIndex].attributes,
      typedCompartments: compartments.map((compartment) => ({
        kind: compartment.kind,
        provenance: compartment.provenance,
        members: compartment.members
          .filter((member) => nodes[member] !== undefined)
          .map((member) => ({
            id: nodes[member].id,
            name: nodes[member].label,
            kind: nodes[member].kind,
            typeName: typeof nodes[member].attributes?.typedByName === "string"
              ? nodes[member].attributes?.typedByName
              : undefined,
          })),
      })),
    };
  }
  const edges = projection.edges.map((edge, index): PreparedEdge => {
    const origin = `n:${edge.origin}`;
    return {
      id: `e:${index}`,
      source: `n:${edge.source}`,
      target: `n:${edge.target}`,
      label: "",
      edgeKind: normalizeEdgeKind(String(edge.kind ?? "relationship")),
      attributes: {
        originNodeId: origin,
        semanticReference: references[edge.reference],
        provenance: edge.provenance,
        sourceNavigation: edge.navigation === null ? null : navigation(edge.navigation),
      },
    };
  });
  const tree = input.rendering?.status === "supported" && input.rendering.kind === "tree-diagram";
  const sequenceDiagram = projection.kind === "sequence-view"
    ? sequenceDiagramFromScene(selected.name, nodes, projection.scene)
    : undefined;
  // SysML v2 9.2.20.2.5: a grid view is a relationship matrix, or a table of the exposed
  // elements when no relationship joins two of them. A matrix cell is a projected edge.
  const gridMeta = projection.kind === "grid-view" ? projection.metadata : undefined;
  const gridHeader = (index: number) => ({ id: nodes[index].id, label: nodes[index].label });
  const gridFields = gridMeta === undefined ? {} : gridMeta.layout === "relationship-matrix" ? {
    relationshipMatrix: true,
    matrixRows: gridMeta.rows.filter((index) => nodes[index] !== undefined).map(gridHeader),
    matrixColumns: gridMeta.columns.filter((index) => nodes[index] !== undefined).map(gridHeader),
    matrixCells: gridMeta.cells.flatMap((cell) => {
      const edge = edges[cell.edge];
      const row = nodes[cell.row];
      const column = nodes[cell.column];
      return edge && row && column
        ? [{ source: row.id, target: column.id, edgeId: edge.id, kind: edge.edgeKind }]
        : [];
    }),
    provisional: false,
  } : {
    cells: gridMeta.rows.filter((index) => nodes[index] !== undefined).map((index) => {
      const node = nodes[index];
      return { id: node.id, name: node.label, kind: node.kind, type: node.attributes?.typedByName ?? null };
    }),
    columns: [
      { key: "name", label: "Element", notationStatus: "normative" },
      { key: "kind", label: "Kind", notationStatus: "normative" },
      { key: "type", label: "Type", notationStatus: "normative" },
    ],
    provisional: false,
  };
  return {
    title: selected.name,
    view: selected.kind,
    nodes,
    edges: tree ? edges.filter((_, index) =>
      ["containment", "noncomposite-membership"].includes(projection.edges[index].kind),
    ).map(edge => ({ ...edge, edgeKind: "decomposition" })) : edges,
    meta: {
      selectedDiagramReference: references[selected.reference],
      exposedRoots: projection.exposedRoots.map((index) => `n:${index}`),
      viewMetadata: projection.metadata,
      ...(tree ? { treeDiagram: true } : {}),
      ...(sequenceDiagram ? { sequenceDiagram } : {}),
      ...gridFields,
    },
  };
}
