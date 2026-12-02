import { DIAGRAM_PRODUCT_SCHEMA_VERSION } from "../generated/diagram-product/schemaVersion";
import * as path from "path";
import type { DiagramProduct } from "../generated/diagram-product/DiagramProduct";

export type { DiagramProduct } from "../generated/diagram-product/DiagramProduct";

export type SourceNavigation = {
  uri: string;
  startLine: number;
  startCharacter: number;
  endLine: number;
  endCharacter: number;
};

/** A webview may navigate an admitted library only at a source range supplied by its product. */
export function productContainsSourceTarget(product: DiagramProduct, target: SourceNavigation): boolean {
  return product.sources.some((source) => product.documents[source.document]?.uri === target.uri &&
    source.range[0] === target.startLine && source.range[1] === target.startCharacter &&
    source.range[2] === target.endLine && source.range[3] === target.endCharacter);
}

export function visibleSourceColumn(
  uri: string,
  editors: readonly { uri: string; viewColumn?: number }[],
): number | undefined {
  return editors.find((editor) => editor.uri === uri)?.viewColumn;
}

export const DIAGRAM_VIEWS = [
  { id: "general-view", label: "General View", queryStatus: "implemented" },
  { id: "interconnection-view", label: "Interconnection View", queryStatus: "implemented" },
  { id: "action-flow-view", label: "Action Flow View", queryStatus: "implemented" },
  { id: "state-transition-view", label: "State Transition View", queryStatus: "implemented" },
  { id: "sequence-view", label: "Sequence View", queryStatus: "implemented" },
  { id: "browser-view", label: "Browser View", queryStatus: "implemented" },
  { id: "grid-view", label: "Grid View", queryStatus: "implemented" },
  { id: "geometry-view", label: "Geometry View", queryStatus: "implemented" },
] as const;

export type DiagramViewId = typeof DIAGRAM_VIEWS[number]["id"];

export type DiagramSemanticReference = import("../generated/diagram-presentation").DiagramReferenceChoice;

const NOTATION_ROLES = new Set([
  "definition", "usage", "reference-usage", "namespace", "annotation", "unsupported",
]);

/** `spec42/diagram`: the natively built diagram product of one catalog view. */
export type LspDiagramResult = {
  modelDigest: string;
  productJson: string;
  durationUs: number;
};

export type StateTransitionViewChoice = {
  handle: string;
  semanticId: string;
  name: string;
  exposedMachine: { semanticId: string; label: string };
  source: { uri: string };
};

export type StateTransitionViewCatalog = {
  modelDigest: string;
  views: StateTransitionViewChoice[];
};

export type DiagramViewCatalog = {
  modelDigest: string;
  views: Array<{
    handle: string;
    kind: DiagramViewId;
    reference: DiagramSemanticReference;
    name: string;
    namespace?: string | null;
    source: { uri: string; range?: { startLine: number; startCharacter: number; endLine: number; endCharacter: number } };
  }>;
  /** Authored views no standard view definition types; listed with why, never drawn. */
  nonstandardViews: NonstandardView[];
};

export type NonstandardView = {
  name: string;
  namespace: string | null;
  documentUri: string;
  /** Qualified names of the view definitions that type the view. */
  definitions: string[];
};

export function parseDiagramViewCatalog(value: unknown): DiagramViewCatalog {
  if (!value || typeof value !== "object") throw new Error("Spec42 returned an invalid diagram catalog.");
  const candidate = value as Record<string, unknown>;
  if (typeof candidate.modelDigest !== "string" || !Array.isArray(candidate.views)) {
    throw new Error("Spec42 diagram catalog is missing its model identity or views.");
  }
  const views = candidate.views.map((entry) => {
    if (!entry || typeof entry !== "object") throw new Error("Spec42 returned an invalid diagram view.");
    const view = entry as Record<string, unknown>;
    const source = view.source as Record<string, unknown> | undefined;
    if (typeof view.handle !== "string" || !DIAGRAM_VIEWS.some((known) => known.id === view.kind) || !isDiagramSemanticReference(view.reference) ||
        typeof view.name !== "string" || !source || typeof source.uri !== "string") {
      throw new Error("Spec42 returned malformed diagram view identity.");
    }
    if (view.namespace !== undefined && view.namespace !== null && typeof view.namespace !== "string") {
      throw new Error("Spec42 returned an invalid view namespace.");
    }
    const range = source.range as DiagramViewCatalog["views"][number]["source"]["range"];
    if (range !== undefined && !parseSourceNavigation({ ...range, uri: source.uri })) {
      throw new Error("Spec42 returned an invalid view definition range.");
    }
    return { handle: view.handle, kind: view.kind as DiagramViewId, reference: view.reference, name: view.name,
      ...(view.namespace !== undefined ? { namespace: view.namespace as string | null } : {}),
      source: { uri: source.uri, ...(range ? {range} : {}) } };

  });
  // Older servers do not report them.
  const nonstandard = candidate.nonstandardViews === undefined ? [] : candidate.nonstandardViews;
  if (!Array.isArray(nonstandard)) throw new Error("Spec42 returned invalid nonstandard views.");
  const nonstandardViews = nonstandard.map((entry): NonstandardView => {
    const view = (entry ?? {}) as Record<string, unknown>;
    const source = view.source as Record<string, unknown> | undefined;
    if (typeof view.name !== "string" || !source || typeof source.uri !== "string" ||
        (view.namespace !== null && typeof view.namespace !== "string") ||
        !Array.isArray(view.definitions) || !view.definitions.every((definition) => typeof definition === "string")) {
      throw new Error("Spec42 returned a malformed nonstandard view.");
    }
    return { name: view.name, namespace: view.namespace as string | null, documentUri: source.uri, definitions: view.definitions as string[] };
  });
  return { modelDigest: candidate.modelDigest, views, nonstandardViews };
}

/** The picker group of the authored views that cannot be drawn, listed after every other group. */
export const NONSTANDARD_VIEWS_GROUP = "Views that cannot be drawn";

/** Why a nonstandard view is not drawn, naming the view definitions that type it. */
export function nonstandardViewReason(view: NonstandardView): string {
  if (view.definitions.length === 0) {
    return `${view.name} has no view definition that types it, so no view kind draws it. ` +
      "Type it by a standard view definition such as GeneralView.";
  }
  return `${view.name} is typed by ${view.definitions.join(", ")}, which is not a standard view definition and ` +
    "specializes none, so no view kind draws it. Type it by a standard view definition such as GeneralView, or specialize one.";
}

/** The picker label of a view that cannot be drawn: its qualified name and why, in short, since a
 * disabled option's tooltip may never show. */
export function nonstandardViewLabel(view: NonstandardView): string {
  const name = view.namespace ? `${view.namespace}::${view.name}` : view.name;
  return `${name} · not a standard view kind`;
}

export function diagramViewsForDocument(
  catalog: DiagramViewCatalog,
  documentUri: string
): Array<typeof DIAGRAM_VIEWS[number]> {
  const authoredKinds = new Set(catalog.views
    .filter((view) => view.reference.kind !== "default-view" && view.source.uri === documentUri)
    .map((view) => view.kind));
  return DIAGRAM_VIEWS.filter((view) => authoredKinds.has(view.id));
}

/** One selectable entry in the diagram view's dropdown. */
export type DiagramViewOption = {
  handle: string;
  kind: DiagramViewId;
  name: string;
  label: string;
  /** Canonical definition document; grouping uses its semantic owner namespace. */
  documentUri: string;
  group: string;
  /** A default view, which the model does not author; listed after the authored views. */
  isDefault: boolean;
  kindLabel?: string;
  definition?: SourceNavigation;
};

/** The picker group of the default views, listed after every authored namespace. */
export const DEFAULT_VIEWS_GROUP = "Default views";

const DIAGRAM_VIEW_LABELS = new Map<DiagramViewId, string>(
  DIAGRAM_VIEWS.map((view) => [view.id, view.label]),
);

function basename(uri: string): string {
  const trimmed = uri.replace(/[/\\]+$/, "");
  const slash = Math.max(trimmed.lastIndexOf("/"), trimmed.lastIndexOf("\\"));
  const tail = slash >= 0 ? trimmed.slice(slash + 1) : trimmed;
  try {
    return decodeURIComponent(tail);
  } catch {
    return tail;
  }
}

/** The last `count` path segments of `uri`, decoded: `b/model.sysml` for two. */
function pathTail(uri: string, count: number): string {
  const segments = uri.replace(/[/\\]+$/, "").split(/[/\\]/);
  const tail = segments.slice(-count).join("/");
  try {
    return decodeURIComponent(tail);
  } catch {
    return tail;
  }
}

function toOption(view: DiagramViewCatalog["views"][number]): DiagramViewOption {
  const kindLabel = DIAGRAM_VIEW_LABELS.get(view.kind) ?? view.kind;
  if (view.reference.kind === "default-view") {
    return {
      handle: view.handle,
      kind: view.kind,
      name: view.name,
      label: `${kindLabel} · ${basename(view.source.uri)}`,
      kindLabel,
      documentUri: view.source.uri,
      group: DEFAULT_VIEWS_GROUP,
      isDefault: true,
    };
  }
  return {
    handle: view.handle,
    kind: view.kind,
    name: view.name,
    label: view.name,
    kindLabel,
    documentUri: view.source.uri,
    group: view.namespace === null ? "(Root namespace)"
      : view.namespace === "" ? "(Unnamed namespace)"
      : view.namespace ?? "(Namespace unavailable)",
    isDefault: false,
    ...(view.source.range ? { definition: { ...view.source.range, uri: view.source.uri } } : {}),
  };
}

/** Namespace groups and view names sort alphabetically, independently of kind and file; the
 * default views follow every authored view. Older servers without ownership metadata get an
 * explicit unavailable group, not a guessed owner. */
export function allDiagramViewOptions(catalog: DiagramViewCatalog): DiagramViewOption[] {
  const options = catalog.views.map(toOption);
  // A default view is labelled by its file; files of the same name in different folders take as
  // much of their path as tells them apart.
  const defaults = options.filter((option) => option.isDefault);
  for (let segments = 2; segments <= 64; segments++) {
    const labels = new Map<string, number>();
    for (const option of defaults) labels.set(option.label, (labels.get(option.label) ?? 0) + 1);
    const clashing = defaults.filter((option) => (labels.get(option.label) ?? 0) > 1);
    if (clashing.length === 0) break;
    for (const option of clashing) option.label = `${option.kindLabel} · ${pathTail(option.documentUri, segments)}`;
  }
  const counts = new Map<string, number>();
  for (const option of options.filter((option) => !option.isDefault)) {
    for (const key of [JSON.stringify([option.group, option.name]), JSON.stringify([option.group, option.name, option.kind])]) {
      counts.set(key, (counts.get(key) ?? 0) + 1);
    }
  }
  for (const option of options.filter((option) => !option.isDefault)) {
    if ((counts.get(JSON.stringify([option.group, option.name])) ?? 0) > 1) {
      option.label = `${option.name} · ${option.kindLabel}`;
      if ((counts.get(JSON.stringify([option.group, option.name, option.kind])) ?? 0) > 1) {
        option.label += ` · ${basename(option.documentUri)}`;
      }
    }
  }
  const alphabetically = (a: string, b: string) => a.localeCompare(b, undefined, {sensitivity:"base", numeric:true}) || a.localeCompare(b);
  return options.sort((a, b) => Number(a.isDefault) - Number(b.isDefault) || alphabetically(a.group,b.group) || alphabetically(a.name,b.name) || a.kind.localeCompare(b.kind) || a.documentUri.localeCompare(b.documentUri) || a.handle.localeCompare(b.handle));
}

/** The views authored in `documentUri`, without its default view (used to pick a sensible
 * default when a file is active). */
export function authoredDiagramViewOptions(
  catalog: DiagramViewCatalog,
  documentUri: string,
): DiagramViewOption[] {
  return allDiagramViewOptions(catalog).filter((option) => !option.isDefault && option.documentUri === documentUri);
}

export function diagramViewKindForHandle(
  catalog: DiagramViewCatalog,
  handle: string,
): DiagramViewId | undefined {
  return catalog.views.find((view) => view.handle === handle)?.kind;
}

/**
 * Which handle a regeneration should target, given the panel's remembered handle and a freshly
 * fetched catalog. Keeps the current selection when it still exists; otherwise falls back to the
 * first authored view so a renamed or removed view does not dead-end the panel.
 */
export function resolveDiagramSelection(
  options: DiagramViewOption[],
  rememberedHandle: string | undefined,
): DiagramViewOption | undefined {
  if (rememberedHandle) {
    const kept = options.find((option) => option.handle === rememberedHandle);
    if (kept) return kept;
  }
  return options[0];
}

export function parseStateTransitionViewCatalog(value: unknown): StateTransitionViewCatalog {
  if (!value || typeof value !== "object") throw new Error("Spec42 returned an invalid state-transition catalog.");
  const candidate = value as Record<string, unknown>;
  if (typeof candidate.modelDigest !== "string" || !Array.isArray(candidate.views)) {
    throw new Error("Spec42 state-transition catalog is missing its model identity or views.");
  }
  const views = candidate.views.map((entry) => {
    if (!entry || typeof entry !== "object") throw new Error("Spec42 returned an invalid state-transition view.");
    const view = entry as Record<string, unknown>;
    const semanticId = view.semanticId ?? view.semantic_id;
    const machine = (view.exposedMachine ?? view.exposed_machine) as Record<string, unknown> | undefined;
    const source = view.source as Record<string, unknown> | undefined;
    const machineSemanticId = machine?.semanticId ?? machine?.semantic_id;
    if (typeof view.handle !== "string" || typeof semanticId !== "string" || typeof view.name !== "string" ||
        !machine || typeof machineSemanticId !== "string" || typeof machine.label !== "string" ||
        !source || typeof source.uri !== "string") {
      throw new Error("Spec42 returned malformed state-transition view identity.");
    }
    return {
      handle: view.handle,
      semanticId,
      name: view.name,
      exposedMachine: { semanticId: machineSemanticId, label: machine.label },
      source: { uri: source.uri },
    };
  });
  return { modelDigest: candidate.modelDigest, views };
}

// Says how big the view is, so the author can tell what to narrow rather than only that it failed.
export function oversizedProductMessage(text: string, bytes: number): string {
  const mib = (value: number) => (value / (1024 * 1024)).toFixed(1);
  let counts = "";
  try {
    const projection = (JSON.parse(text) as { projection?: Record<string, unknown> }).projection ?? {};
    const length = (value: unknown) => (Array.isArray(value) ? value.length : 0);
    counts = ` (${length(projection.nodes)} elements, ${length(projection.edges)} edges, ` +
      `${length(projection.relationships)} relationships)`;
  } catch { /* The size alone still explains the refusal. */ }
  return `This view's diagram product is ${mib(bytes)} MiB${counts}, over the ` +
    `${mib(MAX_DIAGRAM_PRODUCT_BYTES)} MiB viewer limit. Narrow what the view exposes, ` +
    "or split it into several views.";
}

export function parseLspDiagramResult(value: unknown): LspDiagramResult {
  if (!value || typeof value !== "object") throw new Error("Spec42 returned an invalid diagram result.");
  const candidate = value as Record<string, unknown>;
  if (typeof candidate.modelDigest !== "string" || typeof candidate.productJson !== "string" ||
      typeof candidate.durationUs !== "number") {
    throw new Error("Spec42 diagram result is missing its model digest or product.");
  }
  return {
    modelDigest: candidate.modelDigest,
    productJson: candidate.productJson,
    durationUs: candidate.durationUs,
  };
}

export const MAX_DIAGRAM_PRODUCT_BYTES = 16 * 1024 * 1024;

/** The sequence reasons name projected nodes; their explanations index them without guards. */
function isCompletenessReasonShape(reason: Record<string, unknown>, nodeCount: number): boolean {
  const nodes = (value: unknown) => Array.isArray(value) && value.every((index) => indexIn(index, nodeCount));
  switch (reason.code) {
    case "sequence-content-omitted":
      return nodes(reason.elements);
    case "sequence-ordering-cycle":
      return Array.isArray(reason.witness) && reason.witness.every((step) => {
        if (!step || typeof step !== "object") return false;
        const candidate = step as Record<string, unknown>;
        return indexIn(candidate.source, nodeCount) && indexIn(candidate.target, nodeCount) &&
          ["authored", "implied"].includes(String(candidate.provenance)) && nodes(candidate.events);
      });
    default:
      return true;
  }
}

function isRendering(value: unknown, referenceCount: number): boolean {
  if (value === undefined) return true;
  if (!value || typeof value !== "object") return false;
  const rendering = value as Record<string, unknown>;
  switch (rendering.status) {
    case "supported":
    case "unsupported":
      if (rendering.kind === "relationship-matrix" && rendering.status === "supported") {
        const matrix = rendering.matrix as Record<string, unknown> | undefined;
        if (!matrix || !["satisfaction", "verification", "derivation"].some(kind => kind === matrix.relationship) ||
            (matrix.rows !== "source" && matrix.rows !== "target")) return false;
      } else if (rendering.matrix !== undefined) return false;
      return indexIn(rendering.target, referenceCount) &&
        (rendering.status === "unsupported" && rendering.kind === null ||
          ["element-table", "interconnection-diagram", "tree-diagram", "textual-notation", "relationship-matrix"]
            .some(kind => kind === rendering.kind));
    case "unresolved":
    case "ambiguous":
      return true;
    default:
      return false;
  }
}

function isElementTable(value: unknown, rendering: unknown, referenceCount: number, sourceCount: number): boolean {
  const selection = rendering as Record<string, unknown> | undefined;
  const expected = selection?.status === "supported" && selection.kind === "element-table";
  if (!expected) return value === undefined;
  if (!value || typeof value !== "object") return false;
  const { columns, rows } = value as Record<string, unknown>;
  if (!Array.isArray(columns) || columns.length < 2 || !Array.isArray(rows)) return false;
  return columns.every((column, index) => {
    if (!column || typeof column !== "object") return false;
    if (index === 0) return column.kind === "identifier";
    if (index === 1) return column.kind === "name";
    if (index === 2 && column.kind === "documentation") return true;
    return column.kind === "view" && indexIn(column.reference, referenceCount) && typeof column.name === "string";
  }) && rows.every(row => row && indexIn(row.reference, referenceCount) &&
    indexIn(row.source, sourceCount) && Array.isArray(row.cells) && row.cells.length === columns.length &&
    row.cells.every((cell: unknown) => cell === null || typeof cell === "string") &&
    (row.editableAttributeColumns === undefined ||
      (Array.isArray(row.editableAttributeColumns) && row.editableAttributeColumns.every((column: unknown) =>
        indexIn(column, columns.length) && columns[column].kind === "view" && row.cells[column] !== null))));
}

export function parseDiagramProduct(text: string): DiagramProduct {
  const bytes = Buffer.byteLength(text, "utf8");
  if (bytes > MAX_DIAGRAM_PRODUCT_BYTES) throw new Error(oversizedProductMessage(text, bytes));
  let value: unknown;
  try { value = JSON.parse(text); }
  catch { throw new Error("Generated diagram product is not valid JSON."); }
  if (!value || typeof value !== "object") throw new Error("Generated diagram product is not an object.");
  const product = value as Record<string, unknown>;
  const view = product.selectedView as Record<string, unknown> | undefined;
  const completeness = product.completeness as Record<string, unknown> | undefined;
  const projection = product.projection as Record<string, unknown> | undefined;
  const documents = product.documents;
  const sources = product.sources;
  const references = product.references;
  if (product.schemaVersion !== DIAGRAM_PRODUCT_SCHEMA_VERSION || typeof product.modelDigest !== "string" ||
      !Array.isArray(documents) || !documents.every(isDiagramDocument) ||
      !Array.isArray(sources) || !sources.every((source) => isDiagramSource(source, documents.length)) ||
      !Array.isArray(references) || !references.every((reference) => isProductReference(reference, documents.length, sources.length, references.length)) ||
      !isRendering(product.rendering, references.length) ||
      !isElementTable(product.elementTable, product.rendering, references.length, sources.length) ||
      ((product.rendering as Record<string, unknown> | undefined)?.status === "supported" &&
        (product.rendering as Record<string, unknown>).kind === "textual-notation"
          ? typeof product.textualNotation !== "string"
          : product.textualNotation !== undefined) ||
      !view || !DIAGRAM_VIEWS.some((candidate) => candidate.id === view.kind) ||
      !indexIn(view.reference, references.length) || !indexIn(view.source, sources.length) || typeof view.name !== "string" ||
      !completeness || !["complete", "incomplete"].includes(String(completeness.status)) || !Array.isArray(completeness.reasons) ||
      !projection || projection.kind !== view.kind || !Array.isArray(projection.exposedRoots) ||
      !Array.isArray(projection.nodes) || !projection.exposedRoots.every((index) => indexIn(index, (projection.nodes as unknown[]).length)) ||
      !projection.nodes.every((node) => isDiagramNode(node, references.length, sources.length, (projection.nodes as unknown[]).length)) ||
      !Array.isArray(projection.relationships) ||
      !Array.isArray(projection.edges) || !projection.metadata || typeof projection.metadata !== "object" ||
      !isDiagramScene(projection.scene, String(view.kind), sources.length)) {
    throw new Error(`Generated diagram product does not match schema version ${DIAGRAM_PRODUCT_SCHEMA_VERSION}.`);
  }
  const presentationKeys = (projection.nodes as Array<{ presentationKey: string }>).map(node => node.presentationKey);
  const rendering = product.rendering as Record<string, unknown> | undefined;
  const crossKindInterconnection = rendering?.status === "supported" &&
    rendering.kind === "interconnection-diagram" && view.kind !== "interconnection-view";
  const interconnection = product.interconnectionMetadata as Record<string, unknown> | undefined;
  if (crossKindInterconnection
    ? !interconnection || !["parts", "ports", "connectors"].every(key => {
      const members = interconnection[key];
      return Array.isArray(members) && members.every(index => indexIn(index, (projection.nodes as unknown[]).length));
    }) || !Array.isArray(interconnection.portFamilies)
    : interconnection !== undefined) {
    throw new Error("Generated diagram product has invalid interconnection metadata.");
  }
  if (new Set(presentationKeys).size !== presentationKeys.length) {
    throw new Error("Generated diagram product has duplicate presentation keys.");
  }
  for (const reason of completeness.reasons) {
    if (!reason || typeof reason !== "object") throw new Error("Generated diagram product has a malformed completeness reason.");
    const candidate = reason as Record<string, unknown>;
    if (typeof candidate.code !== "string") {
      throw new Error("Generated diagram product has a malformed completeness reason.");
    }
    if (candidate.exposure !== undefined && !indexIn(candidate.exposure, references.length)) {
      throw new Error("Generated diagram product has an out-of-range completeness reference.");
    }
    if (!isCompletenessReasonShape(candidate, (projection.nodes as unknown[]).length)) {
      throw new Error("Generated diagram product has a malformed completeness reason.");
    }
  }
  if (!(projection.edges as unknown[]).every((edge) => isDiagramEdge(edge, references.length, sources.length, (projection.nodes as unknown[]).length)) ||
      !(projection.relationships as unknown[]).every((relationship) => isDiagramRelationship(relationship, references.length, sources.length, (projection.nodes as unknown[]).length))) {
    throw new Error("Generated diagram product contains an invalid graph index.");
  }
  return value as DiagramProduct;
}

function isDiagramScene(value: unknown, viewKind: string, sourceCount: number): boolean {
  if (!value || typeof value !== "object") return false;
  const scene = value as Record<string, unknown>;
  const expected = viewKind.replace(/-view$/, "");
  if (scene.kind !== expected) return false;
  if (scene.kind !== "state-transition") return true;
  const frame = scene.frame as Record<string, unknown> | null | undefined;
  const vertices = scene.vertices;
  const transitions = scene.transitions;
  if (frame !== null && (!frame || typeof frame.id !== "string" || typeof frame.label !== "string" ||
      !indexIn(frame.navigation, sourceCount))) return false;
  if (!Array.isArray(vertices) || !Array.isArray(transitions)) return false;
  if (!vertices.every((raw) => {
    if (!raw || typeof raw !== "object") return false;
    const vertex = raw as Record<string, unknown>;
    return typeof vertex.id === "string" && typeof vertex.label === "string" &&
      ["initial", "state", "final"].includes(String(vertex.kind)) && indexIn(vertex.navigation, sourceCount);
  })) return false;
  return transitions.every((raw) => {
    if (!raw || typeof raw !== "object") return false;
    const transition = raw as Record<string, unknown>;
    const trigger = transition.trigger as Record<string, unknown> | undefined;
    const guard = transition.guard as Record<string, unknown> | undefined;
    const effect = transition.effect as Record<string, unknown> | undefined;
    return typeof transition.id === "string" && (transition.label === null || typeof transition.label === "string") &&
      indexIn(transition.source, vertices.length) && indexIn(transition.target, vertices.length) &&
      indexIn(transition.navigation, sourceCount) && ["authored", "implied"].includes(String(transition.provenance)) &&
      isSceneTrigger(trigger, sourceCount) && isSceneFeature(guard, sourceCount) && isSceneFeature(effect, sourceCount);
  });
}

function isSceneTrigger(value: Record<string, unknown> | undefined, sourceCount: number): boolean {
  if (!value) return false;
  if (["absent", "unresolved", "ambiguous"].includes(String(value.status))) return true;
  if (value.status === "unsupported") return typeof value.code === "string" && typeof value.message === "string";
  return value.status === "accept" && typeof value.label === "string" && indexIn(value.navigation, sourceCount);
}

function isSceneFeature(value: Record<string, unknown> | undefined, sourceCount: number): boolean {
  if (!value) return false;
  if (["absent", "unresolved", "ambiguous", "recovery"].includes(String(value.status))) return true;
  if (value.status === "unsupported") return typeof value.code === "string" && typeof value.message === "string";
  return value.status === "supported" && typeof value.label === "string" && indexIn(value.navigation, sourceCount);
}

function indexIn(value: unknown, length: number): value is number {
  return nonNegativeInteger(value) && value < length;
}

function isDiagramDocument(value: unknown): boolean {
  if (!value || typeof value !== "object") return false;
  const document = value as Record<string, unknown>;
  return typeof document.uri === "string" && typeof document.sourceDomain === "string";
}

function isDiagramSource(value: unknown, documentCount: number): boolean {
  if (!value || typeof value !== "object") return false;
  const source = value as Record<string, unknown>;
  return indexIn(source.document, documentCount) && Array.isArray(source.range) && source.range.length === 4 &&
    source.range.every(nonNegativeInteger) && (source.range[2] > source.range[0] ||
      (source.range[2] === source.range[0] && source.range[3] >= source.range[1]));
}

function isProductReference(value: unknown, documentCount: number, sourceCount: number, referenceCount: number): boolean {
  if (!value || typeof value !== "object") return false;
  const reference = value as Record<string, unknown>;
  if (reference.kind === "qualified-name") return indexIn(reference.document, documentCount) && typeof reference.qualifiedName === "string";
  if (reference.kind === "default-view") return indexIn(reference.document, documentCount);
  if (reference.kind === "tooling-element-id") return typeof reference.elementId === "string" && typeof reference.sourceDomain === "string";
  if (reference.kind === "source-anchor") return indexIn(reference.source, sourceCount) && typeof reference.metaclass === "string" &&
    (reference.ownerQualifiedName === null || typeof reference.ownerQualifiedName === "string");
  return reference.kind === "relationship" && indexIn(reference.source, referenceCount) &&
    typeof reference.relationshipKind === "string" && nonNegativeInteger(reference.ordinal);
}

function isDiagramTyping(value: unknown, referenceCount: number): boolean {
  if (!value || typeof value !== "object") return false;
  const typing = value as Record<string, unknown>;
  if (["absent", "unresolved", "unsupported", "recovery", "incomplete"].includes(String(typing.status))) return true;
  if (typing.status === "ambiguous") {
    return Array.isArray(typing.candidates) && typing.candidates.every((candidate) => indexIn(candidate, referenceCount));
  }
  if (typing.status !== "resolved" && typing.status !== "partial") return false;
  return Array.isArray(typing.types) &&
    (typing.status === "partial" || typing.types.length > 0) && typing.types.every((raw) => {
    if (!raw || typeof raw !== "object") return false;
    const type = raw as Record<string, unknown>;
    return indexIn(type.reference, referenceCount) && typeof type.label === "string";
  });
}

function isDiagramNode(value: unknown, referenceCount: number, sourceCount: number, nodeCount: number): boolean {
  if (!value || typeof value !== "object") return false;
  const node = value as Record<string, unknown>;
  const compartments = node.compartments;
  return typeof node.presentationKey === "string" && node.presentationKey.length > 0 &&
    indexIn(node.reference, referenceCount) && indexIn(node.source, sourceCount) && typeof node.metaclass === "string" &&
    typeof node.notationRole === "string" && NOTATION_ROLES.has(node.notationRole) &&
    (node.name === null || typeof node.name === "string") && (node.owner === null || indexIn(node.owner, nodeCount)) &&
    isDiagramTyping(node.typing, referenceCount) &&
    Array.isArray(compartments) && compartments.every((raw) => {
      if (!raw || typeof raw !== "object") return false;
      const compartment = raw as Record<string, unknown>;
      return typeof compartment.kind === "string" && ["direct", "inherited"].includes(String(compartment.provenance)) &&
        Array.isArray(compartment.members) && compartment.members.every((member) => indexIn(member, nodeCount));
    });
}

function isDiagramEdge(value: unknown, referenceCount: number, sourceCount: number, nodeCount: number): boolean {
  if (!value || typeof value !== "object") return false;
  const edge = value as Record<string, unknown>;
  return indexIn(edge.reference, referenceCount) && indexIn(edge.source, nodeCount) && indexIn(edge.target, nodeCount) &&
    typeof edge.kind === "string" && typeof edge.provenance === "string" &&
    (edge.navigation === null || indexIn(edge.navigation, sourceCount));
}

function isDiagramRelationship(value: unknown, referenceCount: number, sourceCount: number, nodeCount: number): boolean {
  if (!value || typeof value !== "object") return false;
  const relationship = value as Record<string, unknown>;
  return indexIn(relationship.reference, referenceCount) && indexIn(relationship.source, nodeCount) &&
    typeof relationship.kind === "string" && typeof relationship.provenance === "string" &&
    (relationship.navigation === null || indexIn(relationship.navigation, sourceCount)) &&
    !!relationship.target && typeof relationship.target === "object";
}

export function isDiagramSemanticReference(value: unknown): value is DiagramSemanticReference {
  if (!value || typeof value !== "object") return false;
  const reference = value as Record<string, unknown>;
  // A default view belongs to a workspace document and names no element.
  if (reference.kind === "default-view") return typeof reference.document === "string";
  if (typeof reference.kind !== "string" || typeof reference.sourceDomain !== "string") return false;
  if (reference.kind === "qualified-name") {
    return typeof reference.document === "string" && typeof reference.qualifiedName === "string";
  }
  if (reference.kind === "tooling-element-id") return typeof reference.elementId === "string";
  if (reference.kind === "source-anchor") {
    return typeof reference.document === "string" && typeof reference.metaclass === "string" &&
      (reference.ownerQualifiedName === null || typeof reference.ownerQualifiedName === "string") &&
      !!reference.range && typeof reference.range === "object" &&
      !!parseSourceNavigation({ uri: reference.document, ...reference.range });
  }
  return reference.kind === "relationship" && typeof reference.document === "string" &&
    typeof reference.sourceQualifiedName === "string" && typeof reference.relationshipKind === "string" &&
    nonNegativeInteger(reference.ordinal);
}

function nonNegativeInteger(value: unknown): value is number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0;
}

export function parseSourceNavigation(value: unknown): SourceNavigation | undefined {
  if (!value || typeof value !== "object") return undefined;
  const candidate = value as Record<string, unknown>;
  if (
    typeof candidate.uri !== "string" ||
    !nonNegativeInteger(candidate.startLine) ||
    !nonNegativeInteger(candidate.startCharacter) ||
    !nonNegativeInteger(candidate.endLine) ||
    !nonNegativeInteger(candidate.endCharacter)
  ) return undefined;
  if (
    candidate.endLine < candidate.startLine ||
    (candidate.endLine === candidate.startLine && candidate.endCharacter < candidate.startCharacter)
  ) return undefined;
  return candidate as SourceNavigation;
}

export function isPathInsideWorkspace(filePath: string, workspaceRoots: string[]): boolean {
  const resolved = path.resolve(filePath);
  return workspaceRoots.some((root) => {
    const relative = path.relative(path.resolve(root), resolved);
    return relative === "" || (!relative.startsWith(`..${path.sep}`) && relative !== "..");
  });
}
