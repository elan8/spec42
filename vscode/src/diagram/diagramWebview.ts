import { DIAGRAM_EDITING } from "./diagramEditing";
import { diagramLimitations } from "./diagramLimitations";
import { populateViewSelect, withExportBackground, type ViewChoice } from "./viewPresentation";
import { prepareViewData } from "../../diagram-renderer/src/prepare";
import { isNativeDiagramView, renderVisualization, type RenderController } from "../../diagram-renderer/src/renderer";
import type { PreparedView, PreparedNode } from "../../diagram-renderer/src/prepare";
import type { DiagramProductIdentity, DisclosureState, RequestServerDraw, ViewportTransform } from "../../diagram-renderer/src/render/types";
import type { DiagramProduct } from "./diagramViewerCore";
import { isEmptyIncompleteDiagramProduct, remapDisclosureState } from "./diagramProductState";
import type { RenderMeasurement, RenderMeasurementIdentity, RenderMeasurementOutcome } from "./diagramPerformance";

declare function acquireVsCodeApi(): { postMessage(message: unknown): void };

type RenderMessage = {
  type: "render";
  productJson: string;
  views: ViewChoice[];
  selectedHandle: string;
  header: string;
  placeholder?: string;
  loading?: boolean;
  error?: string;
  measurement?: RenderMeasurementIdentity;
};

type DrawResponseMessage = {
  type: "drawResponse";
  requestId: number;
  modelDigest: string;
  viewHandle: string;
  presentationRevision: number;
  svg: string;
  /** Each drawn node's frame by presentation key, for a view whose nodes can be moved. */
  frames?: Record<string, NodeFrame>;
};

/** A drawn node's box in diagram coordinates, and the presentation key of the node it is in. */
type NodeFrame = { id: string; x: number; y: number; width: number; height: number; parent: string | null };

/** The frames of the drawing on screen, which a dropped node's new place is measured from. */
let drawnFrames: Record<string, NodeFrame> = {};

type DrawErrorMessage = {
  type: "drawError";
  requestId: number;
  message?: string;
};

const vscode = acquireVsCodeApi();

/** Draw includes prepare+layout+SVG, so this is longer than the old layout-only timeout.
 * No response is treated as a decline: keep the last SVG or show an inert placeholder. */
const DRAW_REQUEST_TIMEOUT_MS = 8_000;

let drawRequestSeq = 0;
const pendingDrawRequests = new Map<
  number,
  {
    settle: (svg: string | null) => void;
    identity: DiagramProductIdentity;
    presentationRevision: number;
  }
>();

const requestServerDraw: RequestServerDraw = (identity, presentationRevision, request, signal) => {
  if (signal.aborted) return Promise.resolve(null);
  const requestId = ++drawRequestSeq;
  return new Promise((resolve) => {
    let timeout: ReturnType<typeof setTimeout>;
    const settle = (svg: string | null): void => {
      pendingDrawRequests.delete(requestId);
      clearTimeout(timeout);
      resolve(svg);
    };
    timeout = setTimeout(() => settle(null), DRAW_REQUEST_TIMEOUT_MS);
    signal.addEventListener("abort", () => settle(null), { once: true });
    pendingDrawRequests.set(requestId, { settle, identity, presentationRevision });
    vscode.postMessage({
      type: "drawRequest",
      requestId,
      modelDigest: identity.modelDigest,
      viewHandle: identity.viewHandle,
      presentationRevision,
      product: request.product,
      width: request.width,
      height: request.height,
      colorScheme: request.colorScheme,
      disclosure: request.disclosure,
    });
  });
};

function onDrawResponse(message: DrawResponseMessage | DrawErrorMessage): void {
  const pending = pendingDrawRequests.get(message.requestId);
  if (!pending) return;
  if (message.type === "drawError") {
    pending.settle(null);
    return;
  }
  if (
    message.modelDigest !== pending.identity.modelDigest ||
    message.viewHandle !== pending.identity.viewHandle ||
    message.presentationRevision !== pending.presentationRevision
  ) {
    pending.settle(null);
    return;
  }
  drawnFrames = message.frames ?? {};
  pending.settle(message.svg);
}

/** The presentation key and frame of the drawn node with this id, when it can be moved. */
function frameOf(nodeId: string): [string, NodeFrame] | undefined {
  return Object.entries(drawnFrames).find(([, frame]) => frame.id === nodeId);
}

/** Report where a dragged node was dropped, relative to the node it is drawn inside. */
function moveNode(nodeId: string, dx: number, dy: number): void {
  const found = frameOf(nodeId);
  if (!found) return;
  const [key, frame] = found;
  const parent = frame.parent ? drawnFrames[frame.parent] : undefined;
  vscode.postMessage({
    type: "moveNode",
    node: key,
    x: Math.round(frame.x + dx - (parent?.x ?? 0)),
    y: Math.round(frame.y + dy - (parent?.y ?? 0)),
  });
}

const canvas = must<HTMLElement>("diagram");
const viewSelect = must<HTMLSelectElement>("view-select");
const statusEl = must<HTMLElement>("status");
const viewKindEl = must<HTMLElement>("view-kind");
let visibleViews: ViewChoice[] = [];

let mounted: { controller: RenderController; product: DiagramProduct; identity: DiagramProductIdentity } | undefined;
let currentProduct: DiagramProduct | undefined;
let currentPrepared: PreparedView | undefined;
let currentIdentity: DiagramProductIdentity | undefined;
let retainedPresentation: { product: DiagramProduct; viewHandle: string; disclosure: DisclosureState; viewport: ViewportTransform | undefined } | undefined;
let renderGeneration = 0;
let renderAbort: AbortController | undefined;

function must<T extends HTMLElement>(id: string): T {
  const element = document.getElementById(id);
  if (!element) throw new Error(`diagram webview shell is missing #${id}`);
  return element as T;
}

function currentColorScheme(): "light" | "dark" {
  const classes = document.body.className;
  return classes.includes("vscode-light") || classes.includes("vscode-high-contrast-light") ? "light" : "dark";
}

function themeClassSignature(): string {
  return ["vscode-high-contrast-light", "vscode-light", "vscode-high-contrast", "vscode-dark"]
    .filter((name) => document.body.classList.contains(name))
    .join(" ");
}

function beginRender(): { generation: number; signal: AbortSignal } {
  const generation = ++renderGeneration;
  renderAbort?.abort();
  const abort = new AbortController();
  renderAbort = abort;
  return { generation, signal: abort.signal };
}

function isCurrentRender(generation: number, signal: AbortSignal): boolean {
  return generation === renderGeneration && !signal.aborted;
}

function capturePresentation(): void {
  if (!mounted) return;
  const viewport = mounted.controller.getViewport();
  if (!viewport) return; // An inert/failed mount cannot replace the last presented state.
  retainedPresentation = {
    product: mounted.product, viewHandle: mounted.identity.viewHandle,
    disclosure: mounted.controller.getDisclosureState(), viewport,
  };
}

function presentationFor(product: DiagramProduct, viewHandle: string): {viewport: ViewportTransform | undefined; disclosure: DisclosureState | undefined} {
  capturePresentation();
  const retained = retainedPresentation?.viewHandle === viewHandle ? retainedPresentation : undefined;
  return {viewport:retained?.viewport, disclosure:remapDisclosureState(retained?.product, product, retained?.disclosure)};
}

function clearRenderState(): void {
  capturePresentation();
  mounted?.controller.destroy();
  mounted = undefined;
  currentProduct = undefined;
  currentPrepared = undefined;
  currentIdentity = undefined;
}

function openSource(node: PreparedNode): void {
  const range = node.range;
  const uri = node.uri ?? node.sourcePath;
  if (!uri || !range?.start || !range.end) return;
  vscode.postMessage({
    type: "openSource",
    target: {
      uri,
      startLine: range.start.line,
      startCharacter: range.start.character ?? 0,
      endLine: range.end.line ?? range.start.line,
      endCharacter: range.end.character ?? range.start.character ?? 0,
    },
  });
}

async function mountPrepared(
  generation: number,
  signal: AbortSignal,
  prepared: PreparedView,
  product: DiagramProduct,
  productIdentity: DiagramProductIdentity,
  disclosureState?: DisclosureState,
  viewport?: ViewportTransform,
): Promise<void> {
  capturePresentation();
  mounted?.controller.destroy();
  mounted = undefined;
  const next = await renderVisualization(canvas, prepared, {
    theme: { colorScheme: currentColorScheme() },
    productIdentity,
    product,
    requestDraw: isNativeDiagramView(prepared.view) ? requestServerDraw : undefined,
    disclosureState,
    viewport,
    abortSignal: signal,
    onNodeClick: openSource,
    ...(DIAGRAM_EDITING ? { onNodeMove: moveNode, canMoveNode: (nodeId: string) => frameOf(nodeId) !== undefined } : {}),
    loadBranch: (key) => vscode.postMessage({ type: "loadBranch", key }),
  });
  if (!isCurrentRender(generation, signal)) {
    next.destroy();
    return;
  }
  mounted = { controller: next, product, identity: productIdentity };
  annotateNodeEdits();
  capturePresentation();
}

/** The model edits the server accepts on each diagram node, by presentation key. */
let nodeEdits = new Map<string, Set<string>>();

/**
 * Give each drawn node the context its VS Code context menu reads: the node's presentation key
 * and which edits the server accepts on it.
 */
function annotateNodeEdits(): void {
  const nodes = mounted?.product.projection.nodes ?? [];
  for (const element of canvas.querySelectorAll<SVGElement>("[data-node-id^='n:']")) {
    const node = nodes[Number(element.getAttribute("data-node-id")?.slice(2))];
    const edits = node ? nodeEdits.get(node.presentationKey) : undefined;
    if (!node || !edits?.size) {
      element.removeAttribute("data-vscode-context");
      continue;
    }
    element.setAttribute("data-vscode-context", JSON.stringify({
      webviewSection: "diagramNode",
      preventDefaultContextMenuItems: true,
      node: node.presentationKey,
      spec42Rename: edits.has("renameNode"),
      spec42Delete: edits.has("deleteNode"),
      spec42AddPart: edits.has("addUsage:part"),
      spec42AddPort: edits.has("addUsage:port"),
      spec42AddAttribute: edits.has("addUsage:attribute"),
      spec42Connect: edits.has("connectFrom"),
      spec42CreateView: edits.has("createView"),
    }));
  }
  // An edge whose origin is neither of its ends was declared by its own element (a `connect`, a
  // `satisfy`, a flow): deleting that element deletes the relationship the edge draws.
  const edges = mounted?.product.projection.edges ?? [];
  for (const element of canvas.querySelectorAll<SVGElement>("[data-edge-id^='e:']")) {
    const edge = edges[Number(element.getAttribute("data-edge-id")?.slice(2))];
    const origin = edge && edge.origin !== edge.source && edge.origin !== edge.target ? nodes[edge.origin] : undefined;
    if (!origin || !nodeEdits.get(origin.presentationKey)?.has("deleteNode")) {
      element.removeAttribute("data-vscode-context");
      continue;
    }
    element.setAttribute("data-vscode-context", JSON.stringify({
      webviewSection: "diagramEdge",
      preventDefaultContextMenuItems: true,
      node: origin.presentationKey,
      spec42Delete: true,
    }));
  }
}

function populateSelect(views: RenderMessage["views"], selectedHandle: string): void {
  visibleViews = views;
  populateViewSelect(viewSelect, views, selectedHandle);
  updateSelectedViewInfo();
}

function updateSelectedViewInfo(): void {
  const view = visibleViews.find((choice) => choice.handle === viewSelect.value);
  viewKindEl.textContent = view?.kindLabel ?? "";
}

function setStatus(header: string, error: string | undefined): void {
  statusEl.textContent = "";
  if (error) {
    const marker = document.createElement("span");
    marker.className = "error";
    marker.textContent = `stale: ${error} · `;
    statusEl.appendChild(marker);
  }
  statusEl.appendChild(document.createTextNode(header));
}

function showLimitations(product?: DiagramProduct, viewHandle?: string): void {
  const host = must<HTMLElement>("limitations");
  const wasOpen = host.querySelector("details")?.open ?? false;
  host.replaceChildren();
  const limitations = product ? diagramLimitations(product) : [];
  host.hidden = limitations.length === 0;
  if (!product || limitations.length === 0) return;
  const details = document.createElement("details");
  details.open = wasOpen;
  const summary = document.createElement("summary");
  summary.textContent = `Projection limitations (${limitations.length})`;
  details.appendChild(summary);
  const list = document.createElement("ul");
  for (const limitation of limitations) {
    const item = document.createElement("li");
    const code = document.createElement("code");
    code.textContent = limitation.code;
    const text = document.createElement("p");
    text.textContent = limitation.explanation;
    item.append(code, text);
    for (const link of limitation.links) {
      const button = document.createElement("button");
      button.type = "button";
      button.textContent = link.label;
      button.addEventListener("click", () => vscode.postMessage({ type: "openSource", target: link.target }));
      item.appendChild(button);
    }
    list.appendChild(item);
  }
  const copy = document.createElement("button");
  copy.type = "button";
  copy.textContent = "Copy structured details";
  copy.addEventListener("click", () => vscode.postMessage({ type: "copyLimitations", modelDigest: product.modelDigest, viewHandle }));
  details.append(list, copy);
  host.appendChild(details);
}

type RenderProgress = Pick<RenderMeasurement, "webviewPrepareMs" | "webviewRenderMs" | "viewportReused" | "disclosureReused">;

/** Hidden documents and superseded renders cannot supply a visible frame observation. */
function nextVisibleFrame(signal: AbortSignal): Promise<boolean> {
  if (signal.aborted || document.visibilityState !== "visible") return Promise.resolve(false);
  return new Promise(resolve => {
    let frame = 0;
    const finish = (observed: boolean): void => {
      cancelAnimationFrame(frame);
      signal.removeEventListener("abort", cancelled);
      document.removeEventListener("visibilitychange", visibilityChanged);
      resolve(observed);
    };
    const cancelled = (): void => finish(false);
    const visibilityChanged = (): void => { if (document.visibilityState !== "visible") finish(false); };
    signal.addEventListener("abort", cancelled, { once: true });
    document.addEventListener("visibilitychange", visibilityChanged);
    frame = requestAnimationFrame(() => finish(document.visibilityState === "visible"));
  });
}

async function render(message: RenderMessage): Promise<void> {
  const { generation, signal } = beginRender();
  const started = performance.now();
  const progress: RenderProgress = { webviewPrepareMs: 0, webviewRenderMs: 0, viewportReused: false, disclosureReused: false };
  let outcome: RenderMeasurementOutcome | undefined;
  try {
    outcome = await renderCurrent(message, generation, signal, progress);
  } catch (error) {
    // A render that throws (a malformed product, a failed layout) must not leave the previous
    // view's SVG on the canvas looking current. A superseded render's failure is irrelevant.
    if (!isCurrentRender(generation, signal)) return;
    clearRenderState();
    showLimitations();
    const reason = error instanceof Error ? error.message : String(error);
    canvas.replaceChildren(withText(`The view could not be rendered: ${reason}`));
    outcome = "failed";
  }
  if (message.measurement && outcome && isCurrentRender(generation, signal)) {
    const frameStarted = performance.now();
    let framesObserved = 0;
    if (outcome === "rendered") {
      while (framesObserved < 2 && await nextVisibleFrame(signal)) framesObserved++;
    }
    if (!isCurrentRender(generation, signal)) return;
    const finished = performance.now();
    vscode.postMessage({
      ...message.measurement,
      ...(currentIdentity ? { modelDigest: currentIdentity.modelDigest, viewHandle: currentIdentity.viewHandle } : {}),
      type: "renderComplete", outcome, ...progress,
      webviewTotalMs: finished - started, frameWaitMs: finished - frameStarted,
      framesObserved, visible: document.visibilityState === "visible",
    } satisfies RenderMeasurement);
  }
}

async function renderCurrent(message: RenderMessage, generation: number, signal: AbortSignal, progress: RenderProgress): Promise<RenderMeasurementOutcome | undefined> {
  const prepareStarted = performance.now();
  populateSelect(message.views, message.selectedHandle);
  setStatus(message.header, message.error);
  closeTableEditorFor(message.selectedHandle);
  showTableEditActions([]);
  matrixCellsEditable = false;
  nodeEdits = new Map();

  if (message.placeholder) {
    showLimitations();
    // A failed or empty panel offers no views of the model it no longer shows.
    if (!message.loading) showViewSuggestions([]);
    if (!isCurrentRender(generation, signal)) return;
    clearRenderState();
    canvas.replaceChildren(message.loading ? withLoading(message.placeholder) : withText(message.placeholder));
    return;
  }

  let product: DiagramProduct;
  try {
    product = JSON.parse(message.productJson) as DiagramProduct;
  } catch {
    if (!isCurrentRender(generation, signal)) return;
    clearRenderState();
    showLimitations();
    canvas.replaceChildren(withText("The generated diagram product was not valid JSON."));
    progress.webviewPrepareMs = performance.now() - prepareStarted;
    return "failed";
  }

  showLimitations(product, message.selectedHandle);
  if (!message.error) applyEditAffordances(message.selectedHandle, product.modelDigest);
  const rendering = product.rendering?.status;
  if (rendering && rendering !== "supported") {
    if (!isCurrentRender(generation, signal)) return;
    clearRenderState();
    const limitation = diagramLimitations(product).find(reason => reason.code === `view-rendering-${rendering}`);
    canvas.replaceChildren(withText(limitation?.explanation ?? "The selected rendering is unavailable."));
    progress.webviewPrepareMs = performance.now() - prepareStarted;
    return "unavailable";
  }
  if (isEmptyIncompleteDiagramProduct(product)) {
    if (!isCurrentRender(generation, signal)) return;
    clearRenderState();
    const reasons = diagramLimitations(product).map((reason) => reason.explanation).join(" ") || "the projection is empty";
    canvas.replaceChildren(withText(`Nothing to draw yet — ${reasons}.`));
    progress.webviewPrepareMs = performance.now() - prepareStarted;
    return "empty";
  }

  const {viewport, disclosure} = presentationFor(product, message.selectedHandle);
  currentProduct = product;

  const prepared = prepareViewData(product);
  currentPrepared = prepared;
  const productIdentity: DiagramProductIdentity = {
    modelDigest: product.modelDigest,
    viewHandle: message.selectedHandle,
  };
  currentIdentity = productIdentity;
  progress.webviewPrepareMs = performance.now() - prepareStarted;
  const renderStarted = performance.now();
  try {
    await mountPrepared(generation, signal, prepared, product, productIdentity, disclosure, viewport);
  } finally {
    progress.webviewRenderMs = performance.now() - renderStarted;
  }
  if (!isCurrentRender(generation, signal)) return;
  const mountedViewport = mounted?.controller.getViewport();
  progress.viewportReused = viewport !== undefined && mountedViewport !== undefined &&
    Math.abs(viewport.x - mountedViewport.x) < 0.000001 &&
    Math.abs(viewport.y - mountedViewport.y) < 0.000001 &&
    Math.abs(viewport.k - mountedViewport.k) < 0.000001;
  progress.disclosureReused = disclosure !== undefined && JSON.stringify(disclosure) === JSON.stringify(mounted?.controller.getDisclosureState());
  return mountedViewport ? "rendered" : "unavailable";
}

async function redrawPreservingDisclosure(): Promise<void> {
  if (!currentProduct || !currentPrepared || !currentIdentity) return;
  const {viewport, disclosure} = presentationFor(currentProduct, currentIdentity.viewHandle);
  const { generation, signal } = beginRender();
  await mountPrepared(generation, signal, currentPrepared, currentProduct, currentIdentity, disclosure, viewport);
}

function withText(text: string): HTMLElement {
  const div = document.createElement("div");
  div.className = "empty";
  div.textContent = text;
  return div;
}

function withLoading(text: string): HTMLElement {
  const div = withText(text);
  div.classList.add("loading");
  const spinner = document.createElement("span");
  spinner.className = "loading-spinner";
  spinner.setAttribute("aria-hidden", "true");
  div.prepend(spinner);
  div.setAttribute("role", "status");
  div.setAttribute("aria-live", "polite");
  return div;
}

async function standaloneSvg(transparent: boolean): Promise<string> {
  if (!currentProduct || !currentIdentity) throw new Error("Open a view before exporting it.");
  const controller = mounted?.controller;
  if (!controller) throw new Error("Wait for the view to finish rendering before exporting it.");
  const scheme = "light" as const;
  if (currentPrepared && isNativeDiagramView(currentPrepared.view)) {
    const svg = await requestServerDraw(
      currentIdentity,
      Date.now(),
      {
        product: currentProduct,
        width: 1600,
        height: 1000,
        colorScheme: scheme,
        disclosure: controller.getDisclosureState(),
      },
      new AbortController().signal,
    );
    if (!svg) throw new Error("Could not export the view while the language server is unavailable.");
    return withExportBackground(svg, transparent);
  }
  const prepared: PreparedView = prepareViewData(currentProduct);
  const holder = document.createElement("div");
  holder.style.cssText = "position:absolute;left:-99999px;top:0;width:1600px;height:1000px;pointer-events:none";
  document.body.appendChild(holder);
  try {
    const offscreen = await renderVisualization(holder, prepared, {
      theme: { colorScheme: scheme },
      delegateZoom: true,
      disclosureState: controller.getDisclosureState(),
    });
    const svg = offscreen.exportSvg();
    offscreen.destroy();
    return withExportBackground(svg, transparent);
  } finally {
    holder.remove();
  }
}

async function svgToPng(svg: string, scale = 2): Promise<string> {
  const source = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
  const image = new Image();
  await new Promise<void>((resolve, reject) => {
    image.onload = () => resolve();
    image.onerror = () => reject(new Error("the view SVG could not be rasterized"));
    image.src = source;
  });
  const viewBox = /viewBox="\s*(-?[\d.]+)\s+(-?[\d.]+)\s+(-?[\d.]+)\s+(-?[\d.]+)"/.exec(svg);
  const width = viewBox ? Math.max(1, Math.ceil(parseFloat(viewBox[3]))) : image.naturalWidth || 1600;
  const height = viewBox ? Math.max(1, Math.ceil(parseFloat(viewBox[4]))) : image.naturalHeight || 1000;
  const target = document.createElement("canvas");
  target.width = width * scale;
  target.height = height * scale;
  const context = target.getContext("2d");
  if (!context) throw new Error("this webview has no 2D canvas context");
  context.scale(scale, scale);
  context.drawImage(image, 0, 0, width, height);
  return target.toDataURL("image/png");
}

async function exportImage(format: "svg" | "png", transparent: boolean): Promise<void> {
  try {
    const svg = await standaloneSvg(transparent);
    const data = format === "svg" ? svg : await svgToPng(svg);
    vscode.postMessage({ type: "export", format, data });
  } catch (error) {
    setStatus(error instanceof Error ? error.message : String(error), "export failed");
  }
}

viewSelect.addEventListener("change", () => {
  updateSelectedViewInfo();
  closeTableEditorFor(viewSelect.value);
  vscode.postMessage({ type: "switchView", handle: viewSelect.value });
});

const tableEditor = must<HTMLDialogElement>("table-edit-editor");
const tableEditText = must<HTMLTextAreaElement>("table-edit-text");
const tableEditError = must<HTMLElement>("table-edit-error");
const tableEditSave = must<HTMLButtonElement>("table-edit-save");
const tableEditCancel = must<HTMLButtonElement>("table-edit-cancel");
let tableEditId: number | undefined;
/** The view the open table editor edits; switching to another view closes it. */
let tableEditView: string | undefined;

function closeTableEditorFor(view: string): void {
  if (tableEditor.open && tableEditView !== undefined && tableEditView !== view) tableEditor.close();
}

/** The table edit actions, each shown only when the server accepts at least one such edit. */
const tableEditActions = {
  name: "edit-name", shortName: "edit-short-name", documentation: "edit-documentation", featureValue: "edit-value",
  addRow: "edit-add-row", delete: "edit-delete",
} as const;

function showTableEditActions(kinds: readonly string[]): void {
  for (const [kind, id] of Object.entries(tableEditActions)) must<HTMLButtonElement>(id).hidden = !kinds.includes(kind);
}

for (const [kind, id] of Object.entries(tableEditActions)) {
  must<HTMLButtonElement>(id).addEventListener("click", () => vscode.postMessage({ type: "editTable", kind }));
}

type ViewSubject = { name: string; uri: string; range: { start: { line: number; character: number } }; views: string[] };

/** A model without authored views offers views of its main elements, one button each. */
function showViewSuggestions(subjects: readonly ViewSubject[]): void {
  const host = must<HTMLElement>("view-suggestions");
  host.replaceChildren();
  host.hidden = subjects.length === 0;
  if (subjects.length === 0) return;
  const intro = document.createElement("span");
  intro.textContent = "This model declares no views yet. Create a view of:";
  host.appendChild(intro);
  for (const subject of subjects) {
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = subject.name;
    button.title = subject.views.join(", ");
    button.addEventListener("click", () => vscode.postMessage({
      type: "createViewAt", uri: subject.uri, line: subject.range.start.line, character: subject.range.start.character,
    }));
    host.appendChild(button);
  }
}

/** Whether the server accepts toggling cells of the current relationship matrix. */
let matrixCellsEditable = false;

/** The edits the server last offered, kept so a re-render of the same view and model keeps them. */
type EditAffordances = { handle: string; digest: string; kinds: string[]; targets: { kind: string; node?: string; usage?: string }[] };
let editAffordances: EditAffordances | undefined;

function applyEditAffordances(handle: string, digest: string): void {
  if (editAffordances?.handle !== handle || editAffordances.digest !== digest) return;
  showTableEditActions(editAffordances.kinds);
  matrixCellsEditable = editAffordances.kinds.includes("matrixCell");
  nodeEdits = new Map();
  for (const target of editAffordances.targets) {
    if (target.node === undefined) continue;
    const edits = nodeEdits.get(target.node) ?? new Set<string>();
    edits.add(target.usage ? `${target.kind}:${target.usage}` : target.kind);
    nodeEdits.set(target.node, edits);
  }
}

// Double-clicking a relationship matrix cell adds or removes the relationship it stands for.
canvas.addEventListener("dblclick", (event) => {
  if (!matrixCellsEditable) return;
  const cell = (event.target as Element | null)?.closest?.(".grid-relationship-matrix-cell");
  const row = Number(cell?.getAttribute("data-row-index"));
  const column = Number(cell?.getAttribute("data-column-index"));
  if (!cell || !Number.isInteger(row) || !Number.isInteger(column)) return;
  event.preventDefault();
  vscode.postMessage({ type: "toggleMatrixCell", row, column });
});
must<HTMLFormElement>("table-edit-form").addEventListener("submit", (event) => {
  event.preventDefault();
  if (tableEditId === undefined || tableEditSave.disabled) return;
  tableEditError.textContent = "";
  tableEditSave.disabled = tableEditCancel.disabled = true;
  vscode.postMessage({ type: "saveTableEdit", id: tableEditId, text: tableEditText.value });
});
tableEditCancel.addEventListener("click", () => tableEditor.close());
tableEditor.addEventListener("cancel", (event) => {
  if (tableEditSave.disabled) event.preventDefault();
});
tableEditor.addEventListener("close", () => {
  if (tableEditId !== undefined) {
    vscode.postMessage({ type: "cancelTableEdit", id: tableEditId });
    tableEditId = undefined;
  }
});

window.addEventListener("message", (event: MessageEvent) => {
  const message = event.data as { type?: string } | null;
  if (!message) return;
  if (message.type === "render") {
    document.body.classList.remove("busy");
    void render(message as RenderMessage);
  } else if (message.type === "status") {
    const status = message as { type: "status"; header: string; error?: string };
    setStatus(status.header, status.error);
  } else if (message.type === "resetView") {
    // The view title's Home action: fit and center the whole drawing.
    mounted?.controller.reset();
  } else if (message.type === "requestExport") {
    // The view title's Export action chose a format; the extension host saves the result.
    const request = message as { format?: unknown; transparent?: unknown };
    if (request.format === "svg" || request.format === "png") {
      void exportImage(request.format, request.transparent === true);
    }
  } else if (message.type === "busy") {
    document.body.classList.toggle("busy", Boolean((message as { busy?: unknown }).busy));
  } else if (message.type === "viewSuggestions") {
    showViewSuggestions((message as { subjects: ViewSubject[] }).subjects);
  } else if (message.type === "tableEditAffordances") {
    editAffordances = message as EditAffordances;
    // A render still queued applies them once it has drawn this view and model.
    if (currentProduct) {
      applyEditAffordances(viewSelect.value, currentProduct.modelDigest);
      annotateNodeEdits();
    }
  } else if (message.type === "tableEditor") {
    const edit = message as { id: number; name: string; text: string; kind: string };
    tableEditId = edit.id;
    tableEditView = viewSelect.value;
    must<HTMLElement>("table-edit-title").textContent = edit.name;
    tableEditText.value = edit.text;
    tableEditText.rows = edit.kind === "documentation" ? 8 : 1;
    tableEditText.setAttribute("aria-label", edit.kind === "name" || edit.kind === "addRow" ? "Name" : edit.kind === "shortName" ? "Identifier"
      : edit.kind === "documentation" ? "Documentation" : "Value");
    tableEditError.textContent = "";
    tableEditSave.disabled = tableEditCancel.disabled = false;
    if (!tableEditor.open) tableEditor.showModal();
    tableEditText.focus();
  } else if (message.type === "tableEditResult") {
    const result = message as { id: number; error?: string };
    if (result.id !== tableEditId) return;
    tableEditSave.disabled = tableEditCancel.disabled = false;
    if (result.error) {
      tableEditError.textContent = result.error;
    } else {
      tableEditor.close();
    }
  } else if (message.type === "drawResponse" || message.type === "drawError") {
    onDrawResponse(message as DrawResponseMessage | DrawErrorMessage);
  }
});

vscode.postMessage({ type: "ready" });

let lastThemeSignature = themeClassSignature();
new MutationObserver(() => {
  const next = themeClassSignature();
  if (next === lastThemeSignature) return;
  lastThemeSignature = next;
  void redrawPreservingDisclosure();
}).observe(document.body, { attributes: true, attributeFilter: ["class"] });
