import { DIAGRAM_EDITING } from "./diagramEditing";
import { DIAGRAM_PRODUCT_SCHEMA_VERSION } from "../generated/diagram-product/schemaVersion";
import * as vscode from "vscode";
import { diagramLimitations } from "./diagramLimitations";
import { ANALYSIS_STATUS_CHANGED_METHOD } from "../generated/editor-status";
import type { DiagramPresentationParams, DiagramPresentationResult, DiagramSelection, KnownDiagramProduct } from "../generated/diagram-presentation";
import { DIAGRAM_PRESENTATION_METHOD } from "../generated/diagram-presentation";
import { DiagramRefreshQueue } from "./diagramRefreshQueue";
import { LSPErrorCodes, ResponseError, State } from "vscode-languageclient/node";
import type { LspClientHandles } from "../activation/lspClient";
import { createViewAt, createViewInEditor } from "./createView";
import { isPerformanceLoggingEnabled, logPerfEvent } from "../logger";
import { RenderMeasurementTracker, type RenderMeasurementIdentity } from "./diagramPerformance";
import {
  allDiagramViewOptions,
  NONSTANDARD_VIEWS_GROUP,
  nonstandardViewLabel,
  nonstandardViewReason,
  type DiagramProduct,
  type DiagramViewCatalog,
  type DiagramViewOption,
  type SourceNavigation,
  isPathInsideWorkspace,
  parseDiagramProduct,
  parseDiagramViewCatalog,
  parseSourceNavigation,
  productContainsSourceTarget,
  visibleSourceColumn,
} from "./diagramViewerCore";

export const DIAGRAM_VIEW_ID = "spec42DiagramView";

type RenderedArtifact = {
  product: DiagramProduct;
  productJson: string;
  durationUs: number;
  projectUri: string;
  /** What the server accepts editing in this view's table; empty until it answers. */
  editTargets?: ModelEditTarget[];
};
/** A table entry the server can edit: `spec42/modelEdit`'s `target`. */
type ModelEditTarget =
  | { kind: "name"; row: number }
  | { kind: "shortName"; row: number }
  | { kind: "documentation"; row: number }
  | { kind: "featureValue"; row: number; column: number }
  | { kind: "addRow" }
  | { kind: "delete"; row: number }
  | { kind: "matrixCell"; row: number; column: number }
  | { kind: "renameNode"; node: string }
  | { kind: "deleteNode"; node: string }
  | { kind: "addUsage"; node: string; usage: NodeUsage; typedBy?: string }
  | { kind: "exposeElement"; qualifiedName: string }
  | { kind: "connectFrom"; node: string }
  | { kind: "createView"; node: string }
  | { kind: "connect"; from: string; to: string; typedBy?: string };
type NodeUsage = "part" | "port" | "attribute";
/** `spec42/viewSuggestions`: an element to suggest views of, where Create View is offered. */
type ViewSubject = { name: string; uri: string; range: { start: { line: number; character: number } }; views: string[] };
/** Where a reader put a node, relative to the node it is drawn inside. */
type LayoutPosition = { x: number; y: number };
/** The saved layout of the view on screen: `spec42/viewLayout`'s answer and its positions. */
type ViewLayout = {
  viewHandle: string;
  modelDigest: string;
  /** `undefined` for a document outside every project root: positions last for the session. */
  file?: vscode.Uri;
  hasManifest: boolean;
  viewKey: string;
  /** Where positions not saved to a file are kept for the session: the view in its project. */
  sessionKey: string;
  /** Layout key by presentation key. */
  keys: Record<string, string>;
  /** Position by layout key. */
  positions: Record<string, LayoutPosition>;
};
/** The format version of a `.spec42/layout` file. */
const LAYOUT_FILE_VERSION = 1;

/** The named element an applied edit declared, as `spec42/modelEdit` reports it. */
type CreatedElement = { qualifiedName: string; location: { uri: string; range: { start: { line: number; character: number } } } };
type ModelEditResult =
  | { state: "ready"; text: string; documentUri: string }
  | { state: "applied"; created?: CreatedElement };
/** A node context-menu action: what the menu entry asks the server to do. */
export type NodeEditAction = "rename" | "delete" | "connect" | NodeUsage;
const MODEL_EDIT_KINDS: readonly ModelEditTarget["kind"][] = ["name", "shortName", "documentation", "featureValue", "addRow", "delete"];
type TableEditTarget = { id: number; artifact: RenderedArtifact; viewHandle: string; target: ModelEditTarget };

/** A payload the webview can draw without any further round trip. */
type RenderMessage = {
  type: "render";
  productJson: string;
  views: Array<{ handle: string; label: string; group: string; kindLabel?: string; definition?: import("./diagramViewerCore").SourceNavigation; disabled?: boolean; reason?: string }>;
  selectedHandle: string;
  header: string;
  placeholder?: string;
  loading?: boolean;
  error?: string;
  measurement?: RenderMeasurementIdentity;
};

const MODEL_GLOB = "**/*.{sysml,kerml}";
/** The server's source action that declares a document's default view in the model. */
const ADD_DEFAULT_VIEW_KIND = "source.spec42.addDefaultView";
/** If the webview never reports `ready`, its bundle probably failed to load — re-inject once. */
const WEBVIEW_READY_TIMEOUT_MS = 4_000;

function artifactHeader(artifact: RenderedArtifact): string {
  if (artifact.product.completeness.status === "complete") return "Complete projection";
  const count = artifact.product.completeness.reasons.length;
  return `Incomplete projection · ${count} ${count === 1 ? "limitation" : "limitations"}`;
}

function isModelDocument(document: vscode.TextDocument | undefined): document is vscode.TextDocument {
  return (
    !!document &&
    document.uri.scheme === "file" &&
    (document.languageId === "sysml" || document.languageId === "kerml")
  );
}

/**
 * The diagram view in the secondary side bar. Project-scoped: it lists every authored diagram
 * view in the model and regenerates the selected one whenever the publication changes.
 */
export class DiagramViewProvider implements vscode.WebviewViewProvider, vscode.Disposable {
  private view: vscode.WebviewView | undefined;
  private options: DiagramViewOption[] = [];
  private selectedHandle: string | undefined;
  /** Browser view rows whose members the user has opened: their keys, sent with every
   * `spec42/diagram` request so the opened branches stay loaded across regenerations. Keys are
   * stable while the model's structure is, so a model edit keeps them; switching views clears. */
  private readonly expandedBranches = new Set<string>();
  private anchorUri: string | undefined;
  private lastArtifact: RenderedArtifact | undefined;
  private tableEditId = 0;
  private layout: ViewLayout | undefined;
  /** Positions of views in loose documents, which have no layout file, by view key. */
  private readonly sessionLayouts = new Map<string, Record<string, LayoutPosition>>();
  /** Folders without a manifest whose layouts the reader chose not to save, this session. */
  private readonly unsavedLayoutFolders = new Set<string>();
  /** An element an edit created, until the refreshed view shows whether it appears. */
  private pendingCreated: { created: CreatedElement; viewHandle: string; modelDigest: string } | undefined;
  private tableEdit: (TableEditTarget & { document: vscode.TextDocument; version: number }) | undefined;
  private readonly refreshes = new DiagramRefreshQueue();
  private activeRequest: vscode.CancellationTokenSource | undefined;
  private selection: DiagramSelection | null = null;
  private catalog: DiagramViewCatalog | undefined;
  private knownProduct: KnownDiagramProduct | null = null;
  private presentationState: "loading" | "updating" | "ready" | "empty" | "failed" = "loading";
  private activeDrawCancellation: vscode.CancellationTokenSource | undefined;
  private webviewReady = false;
  private pendingRender: RenderMessage | undefined;
  private webviewWatchdog: ReturnType<typeof setTimeout> | undefined;
  private readonly disposables: vscode.Disposable[] = [];
  private readonly renderMeasurements = new RenderMeasurementTracker();
  private actionContext: { hasFrame: boolean; canGoToDefinition: boolean; canAddView: boolean } | undefined;
  /** A view Add View to Model declared, to select once a publication lists it. */
  /** A view to select once a publication lists it: declared at a line, or named. */
  private pendingAddedView: ({ uri: string; line: number } | { qualifiedName: string }) & { refreshes: number } | undefined;

  private logPerformance(event: string, fields: Record<string, unknown>): void {
    logPerfEvent(`view:${event}`, { ...fields, extensionHostMs: performance.now() });
  }

  constructor(
    private readonly context: vscode.ExtensionContext,
    private readonly handles: LspClientHandles,
  ) {
    this.disposables.push(
      // These are wakes to read the backend's current state, including failures and same-digest
      // completions. Register before the initial request so a completion cannot be lost.
      this.handles.client.onNotification(ANALYSIS_STATUS_CHANGED_METHOD, () => this.requestRefresh()),
      // A server restart rebuilds the publication from scratch; the notification for that build
      // can land before this view resolves, so treat "Running" as a reason to request current state.
      vscode.workspace.onDidCreateFiles(() => this.requestRefresh()),
      vscode.workspace.onDidDeleteFiles(() => this.requestRefresh()),
      vscode.workspace.onDidChangeWorkspaceFolders(() => { this.anchorUri = undefined; this.requestRefresh(); }),
      this.handles.client.onDidChangeState(({ newState }) => {
        if (newState === State.Running) this.requestRefresh();
        else {
          this.cancelPresentation();
          this.presentationState = newState === State.Starting ? "loading" : "failed";
          this.showStatus(newState === State.Starting ? "Starting language server..." : "Language server stopped");
          this.syncActionContext();
        }
      }),
    );
  }

  dispose(): void {
    this.renderMeasurements.invalidate();
    if (this.webviewWatchdog) clearTimeout(this.webviewWatchdog);
    this.cancelPresentation();
    this.activeDrawCancellation?.cancel();
    this.activeDrawCancellation?.dispose();
    for (const disposable of this.disposables.splice(0)) disposable.dispose();
  }

  resolveWebviewView(webviewView: vscode.WebviewView): void {
    this.view = webviewView;
    this.webviewReady = false;
    this.pendingRender = undefined;
    webviewView.webview.options = {
      enableScripts: true,
      localResourceRoots: [vscode.Uri.joinPath(this.context.extensionUri, "media")],
    };
    webviewView.webview.html = this.shellHtml(webviewView.webview);
    webviewView.webview.onDidReceiveMessage((message) => this.onWebviewMessage(message), undefined, this.disposables);
    webviewView.onDidChangeVisibility(() => {
      this.logPerformance("visibility", { visible: webviewView.visible });
      if (webviewView.visible) this.requestRefresh();
      else { this.renderMeasurements.invalidate(); this.cancelPresentation(); }
    }, undefined, this.disposables);
    webviewView.onDidDispose(() => {
      if (this.view === webviewView) {
        this.view = undefined;
        this.webviewReady = false;
        this.pendingRender = undefined;
        this.renderMeasurements.invalidate();
        this.cancelPresentation();
      }
    }, undefined, this.disposables);

    this.armWebviewWatchdog();
    if (this.lastArtifact) this.postRender(undefined, "Updating view…");
    else this.postLoading();
    void this.handles.clientReadyPromise.then(() => this.requestRefresh(), () => undefined);
    this.requestRefresh();
  }

  /** Re-inject the shell if the webview never reported `ready` — its script bundle probably
   * failed to load, and without this the panel would sit on a stale placeholder forever. */
  private armWebviewWatchdog(): void {
    if (this.webviewWatchdog) clearTimeout(this.webviewWatchdog);
    this.webviewWatchdog = setTimeout(() => {
      this.webviewWatchdog = undefined;
      if (this.webviewReady || !this.view) return;
      this.webviewReady = false;
      this.renderMeasurements.invalidate();
      this.view.webview.html = this.shellHtml(this.view.webview);
      // The re-injected script sends a fresh `ready`; queue what should be on screen for it.
      if (!this.pendingRender) {
        if (this.lastArtifact) this.postRender();
        else this.postLoading();
      }
      this.armWebviewWatchdog();
    }, WEBVIEW_READY_TIMEOUT_MS);
  }

  private cancelPresentation(): void {
    this.refreshes.cancel();
    this.activeRequest?.cancel();
    this.activeRequest?.dispose();
    this.activeRequest = undefined;
    void this.view?.webview.postMessage({ type: "busy", busy: false });
  }

  private requestRefresh(): void {
    this.refreshes.request();
    this.renderMeasurements.invalidate();
    this.pumpRefresh();
  }

  private pumpRefresh(): void {
    if (!this.view?.visible || this.handles.client.state !== State.Running) return;
    const ticket = this.refreshes.begin();
    if (ticket === undefined) return;
    void this.regenerate(ticket).finally(() => {
      this.refreshes.finish(ticket);
      this.pumpRefresh();
    });
  }

  async open(): Promise<void> {
    await vscode.commands.executeCommand(`${DIAGRAM_VIEW_ID}.focus`);
    this.requestRefresh();
  }

  /** Show the authored view with this qualified name: at once when listed, else once a
   * publication lists it, as after Create View declared it. */
  async showView(qualifiedName: unknown): Promise<void> {
    if (typeof qualifiedName !== "string") return;
    await vscode.commands.executeCommand(`${DIAGRAM_VIEW_ID}.focus`);
    const listed = this.catalog?.views.find((view) =>
      view.reference.kind === "qualified-name" && view.reference.qualifiedName === qualifiedName);
    if (listed) {
      this.selection = { kind: listed.kind, reference: listed.reference };
      this.selectedHandle = listed.handle;
      this.knownProduct = null;
      this.expandedBranches.clear();
    } else {
      this.pendingAddedView = { qualifiedName, refreshes: 0 };
    }
    this.requestRefresh();
  }

  /** View title action: fit and center the whole drawing. */
  home(): void {
    void this.view?.webview.postMessage({ type: "resetView" });
  }

  /** View title action: open the selected view's declaration. */
  async goToDefinition(): Promise<void> {
    const target = this.selectedDefinition();
    if (!target) {
      await vscode.window.showInformationMessage("The selected view has no source definition to open.");
      return;
    }
    await this.navigate({ type: "openSource", target });
  }

  /** View title action: choose an export format, then save it through the webview renderer. */
  async exportView(): Promise<void> {
    if (!this.lastArtifact) {
      await vscode.window.showInformationMessage("Open a Spec42 view before exporting it.");
      return;
    }
    type ExportChoice = vscode.QuickPickItem & { action: "svg" | "png" | "json"; transparent?: boolean };
    const choices: ExportChoice[] = [
      { label: "$(file-media) SVG", description: "Vector image", action: "svg", transparent: false },
      { label: "$(file-media) SVG, transparent background", description: "Element fills are kept", action: "svg", transparent: true },
      { label: "$(file-media) PNG", description: "Raster image at 2× scale", action: "png", transparent: false },
      { label: "$(file-media) PNG, transparent background", description: "Element fills are kept", action: "png", transparent: true },
      { label: "$(json) Copy view JSON", description: "The generated diagram product", action: "json" },
    ];
    const choice = await vscode.window.showQuickPick(choices, { title: "Export view", placeHolder: "Choose an export format" });
    if (!choice) return;
    if (choice.action === "json") {
      await this.copyJson();
      return;
    }
    void this.view?.webview.postMessage({ type: "requestExport", format: choice.action, transparent: choice.transparent === true });
  }

  /** View title action: declare the selected default view in its document, then open it there
   * as the authored view it becomes. The server's source action spells the `view` usage. */
  async addViewToModel(): Promise<void> {
    const option = this.options.find((candidate) => candidate.handle === this.selectedHandle);
    if (!option?.isDefault) {
      await vscode.window.showInformationMessage("Select a default view to add it to the model.");
      return;
    }
    const uri = vscode.Uri.parse(option.documentUri);
    const document = await vscode.workspace.openTextDocument(uri);
    // The server offers the action once its publication has caught up with the editor's text,
    // which a document just opened or edited may not have yet.
    let action: vscode.CodeAction | undefined;
    for (let attempt = 0; attempt < 20 && !action; attempt++) {
      if (attempt > 0) await new Promise<void>((resolve) => setTimeout(resolve, 250));
      const actions = await vscode.commands.executeCommand<vscode.CodeAction[]>(
        "vscode.executeCodeActionProvider", uri, new vscode.Range(0, 0, 0, 0), ADD_DEFAULT_VIEW_KIND,
      );
      action = actions?.find((candidate) => candidate.kind?.value === ADD_DEFAULT_VIEW_KIND && candidate.edit);
    }
    if (!action?.edit) {
      await vscode.window.showWarningMessage("The view could not be added: the document has errors that stop Spec42 from analysing it.");
      return;
    }
    const inserted = action.edit.get(uri)[0]?.range.start.line;
    if (!await vscode.workspace.applyEdit(action.edit)) {
      await vscode.window.showWarningMessage("The view could not be added: the document changed meanwhile.");
      return;
    }
    const editor = await vscode.window.showTextDocument(document, { preview: false });
    const end = document.lineAt(document.lineCount - 1).range.end;
    editor.revealRange(new vscode.Range(end, end));
    // Select the added view once a publication lists it: the authored view declared where the
    // edit inserted text. Until then the panel keeps showing what it shows.
    if (inserted !== undefined) this.pendingAddedView = { uri: uri.toString(), line: inserted, refreshes: 0 };
    this.requestRefresh();
  }

  /** The authored view Add View to Model declared, once `catalog` lists it. Gives up after a
   * few publications that do not, rather than overriding the user's choice indefinitely. */
  private addedViewIn(catalog: DiagramViewCatalog): DiagramViewCatalog["views"][number] | undefined {
    const pending = this.pendingAddedView;
    if (!pending) return undefined;
    const view = catalog.views.find((candidate) => "qualifiedName" in pending
      ? candidate.reference.kind === "qualified-name" && candidate.reference.qualifiedName === pending.qualifiedName
      : candidate.reference.kind !== "default-view" &&
        candidate.source.uri === pending.uri && (candidate.source.range?.startLine ?? -1) >= pending.line);
    if (view || ++pending.refreshes > 10) this.pendingAddedView = undefined;
    return view;
  }

  private selectedDefinition(): SourceNavigation | undefined {
    return this.options.find((option) => option.handle === this.selectedHandle)?.definition;
  }

  /** Enables the view title actions; navigation needs a current presentation, export a frame. */
  private syncActionContext(): void {
    const next = {
      hasFrame: this.lastArtifact !== undefined,
      canGoToDefinition: this.presentationState === "ready" && this.selectedDefinition() !== undefined,
      canAddView: this.presentationState === "ready" &&
        this.options.some((option) => option.handle === this.selectedHandle && option.isDefault),
    };
    if (this.actionContext?.hasFrame !== next.hasFrame) {
      void vscode.commands.executeCommand("setContext", "spec42.diagram.hasFrame", next.hasFrame);
    }
    if (this.actionContext?.canGoToDefinition !== next.canGoToDefinition) {
      void vscode.commands.executeCommand("setContext", "spec42.diagram.canGoToDefinition", next.canGoToDefinition);
    }
    if (this.actionContext?.canAddView !== next.canAddView) {
      void vscode.commands.executeCommand("setContext", "spec42.diagram.canAddView", next.canAddView);
    }
    this.actionContext = next;
  }

  async copyJson(): Promise<void> {
    if (!this.lastArtifact) {
      await vscode.window.showInformationMessage("Open a Spec42 view before copying its JSON.");
      return;
    }
    // The server sends compact JSON; indent the copy for the person reading it.
    await vscode.env.clipboard.writeText(`${JSON.stringify(this.lastArtifact.product, null, 2)}\n`);
    await vscode.window.showInformationMessage("Copied the generated view JSON.");
  }

  private onWebviewMessage(message: unknown): void {
    if (!message || typeof message !== "object") return;
    const kind = (message as { type?: unknown }).type;
    if (kind === "renderComplete") {
      if (!isPerformanceLoggingEnabled()) return;
      const measurement = this.renderMeasurements.complete(message, performance.now());
      if (measurement && this.view?.visible && this.presentationState === "ready") {
        this.logPerformance("renderComplete", measurement);
      }
      return;
    }
    if (kind === "ready") {
      this.webviewReady = true;
      if (this.webviewWatchdog) { clearTimeout(this.webviewWatchdog); this.webviewWatchdog = undefined; }
      if (this.pendingRender) {
        void this.view?.webview.postMessage(this.pendingRender);
        this.pendingRender = undefined;
      }
      return;
    }
    if (kind === "copyJson") { void this.copyJson(); return; }
    if (kind === "editTable") {
      const target = (message as { kind?: unknown }).kind;
      if (MODEL_EDIT_KINDS.includes(target as ModelEditTarget["kind"])) void this.openTableEditor(target as ModelEditTarget["kind"]);
      return;
    }
    if (kind === "saveTableEdit") { void this.saveTableEdit(message); return; }
    if (kind === "toggleMatrixCell") { void this.toggleMatrixCell(message); return; }
    if (kind === "moveNode") { void this.moveNode(message); return; }
    if (kind === "createViewAt") {
      const { uri, line, character } = message as { uri?: unknown; line?: unknown; character?: unknown };
      if (typeof uri === "string" && typeof line === "number" && typeof character === "number") {
        void createViewAt(vscode.Uri.parse(uri), new vscode.Position(line, character));
      }
      return;
    }
    if (kind === "cancelTableEdit") {
      if (this.tableEdit?.id === (message as { id?: unknown }).id) this.tableEdit = undefined;
      return;
    }
    if (kind === "switchView") {
      const handle = (message as { handle?: unknown }).handle;
      if (typeof handle === "string" && handle !== this.selectedHandle) {
        const view = this.catalog?.views.find((view) => view.handle === handle);
        if (!view) return;
        this.selectedHandle = handle;
        this.selection = { kind: view.kind, reference: view.reference };
        this.expandedBranches.clear();
        this.syncActionContext();
        this.requestRefresh();
      }
      return;
    }
    if (kind === "loadBranch") {
      // A browser row whose members are not in the product yet: ask for them and redraw.
      const key = (message as { key?: unknown }).key;
      if (typeof key === "string" && key && !this.expandedBranches.has(key)) {
        this.expandedBranches.add(key);
        this.requestRefresh();
      }
      return;
    }
    if (kind === "export") {
      const format = (message as { format?: unknown }).format;
      const data = (message as { data?: unknown }).data;
      if ((format === "svg" || format === "png") && typeof data === "string") {
        void this.saveExport(format, data);
      }
      return;
    }
    if (kind === "copyLimitations") {
      const request = message as { modelDigest?: string; viewHandle?: string };
      const artifact = this.lastArtifact;
      if (artifact && request.modelDigest === artifact.product.modelDigest && request.viewHandle === this.selectedHandle) {
        // Only the limitations: each canonical reason beside its explanation and the source sites
        // its product-local indexes name, so the copy stands alone without the whole product.
        const product = artifact.product;
        const details = diagramLimitations(product).map((detail, index) => ({
          ...detail,
          reason: product.completeness.reasons[index],
        }));
        void vscode.env.clipboard.writeText(JSON.stringify({
          view: product.selectedView.name,
          modelDigest: product.modelDigest,
          status: product.completeness.status,
          limitations: details,
        }, null, 2));
      }
      return;
    }
    if (kind === "openSource") {
      void this.navigate(message);
    }
    if (kind === "drawRequest") {
      void this.requestDraw(message);
    }
  }

  /** Select a project context without opening a source editor or creating analysis inputs. */
  private async resolveAnchorUri(): Promise<string | undefined> {
    const active = vscode.window.activeTextEditor?.document;
    if (isModelDocument(active) && vscode.workspace.getWorkspaceFolder(active.uri)) {
      this.anchorUri = active.uri.toString();
      return this.anchorUri;
    }
    const open = vscode.workspace.textDocuments.find((document) => isModelDocument(document) && vscode.workspace.getWorkspaceFolder(document.uri));
    if (open) {
      this.anchorUri = open.uri.toString();
      return this.anchorUri;
    }
    if (this.anchorUri) {
      try {
        await vscode.workspace.fs.stat(vscode.Uri.parse(this.anchorUri));
        return this.anchorUri;
      } catch {
        this.anchorUri = undefined;
      }
    }
    const found = await vscode.workspace.findFiles(MODEL_GLOB, "**/node_modules/**", 1);
    this.anchorUri = found[0]?.toString();
    return this.anchorUri;
  }

  /** Forwards a webview "drawRequest" to `spec42/draw` and posts back "drawResponse" or
   * "drawError". Cancellation is advisory: a new request cancels whichever one is in flight,
   * but the webview is what actually decides whether a response is still current -- it tracks
   * its own request id and re-checks the echoed identity/revision. There is no client drawing
   * fallback when this fails. */
  private async requestDraw(message: unknown): Promise<void> {
    const requestId = (message as { requestId?: unknown }).requestId;
    const modelDigest = (message as { modelDigest?: unknown }).modelDigest;
    const viewHandle = (message as { viewHandle?: unknown }).viewHandle;
    const presentationRevision = (message as { presentationRevision?: unknown }).presentationRevision;
    const product = (message as { product?: unknown }).product;
    const width = (message as { width?: unknown }).width;
    const height = (message as { height?: unknown }).height;
    const colorScheme = (message as { colorScheme?: unknown }).colorScheme;
    const disclosure = (message as { disclosure?: unknown }).disclosure;
    if (
      typeof requestId !== "number" ||
      typeof modelDigest !== "string" ||
      typeof viewHandle !== "string" ||
      typeof presentationRevision !== "number" ||
      product === undefined
    ) {
      return;
    }

    this.activeDrawCancellation?.cancel();
    this.activeDrawCancellation?.dispose();
    const cancellation = new vscode.CancellationTokenSource();
    this.activeDrawCancellation = cancellation;
    const drawStarted = performance.now();

    try {
      const result = await this.handles.client.sendRequest(
        "spec42/draw",
        { modelDigest, viewHandle, presentationRevision, product, width, height, colorScheme, disclosure,
          positions: this.drawPositions(modelDigest, viewHandle) },
        cancellation.token,
      );
      if (cancellation.token.isCancellationRequested) return;
      const drawn = result as {
        modelDigest: string;
        viewHandle: string;
        presentationRevision: number;
        svg: string;
        frames?: Record<string, unknown>;
      };
      this.logPerformance("drawComplete", {
        modelDigest: drawn.modelDigest, viewHandle: drawn.viewHandle,
        presentationRevision: drawn.presentationRevision, clientDrawMs: performance.now() - drawStarted,
      });
      void this.view?.webview.postMessage({
        type: "drawResponse",
        requestId,
        modelDigest: drawn.modelDigest,
        viewHandle: drawn.viewHandle,
        presentationRevision: drawn.presentationRevision,
        svg: drawn.svg,
        frames: drawn.frames,
      });
    } catch (error) {
      if (cancellation.token.isCancellationRequested) return;
      this.logPerformance("drawFailed", {
        modelDigest, viewHandle, presentationRevision, clientDrawMs: performance.now() - drawStarted,
      });
      void this.view?.webview.postMessage({
        type: "drawError",
        requestId,
        message: describeError(error),
      });
    }
  }

  private showStatus(header: string, error?: string): void {
    if (this.lastArtifact && this.webviewReady) {
      void this.view?.webview.postMessage({ type: "status", header, error });
    } else if (this.lastArtifact) this.postRender(error, header);
    else this.postPlaceholder(error ?? header);
  }

  private async regenerate(ticket: number): Promise<void> {
    const cancellation = new vscode.CancellationTokenSource();
    this.activeRequest = cancellation;
    const current = () => this.refreshes.isCurrent(ticket) && !cancellation.token.isCancellationRequested;
    const started = performance.now();
    this.presentationState = this.lastArtifact ? "updating" : "loading";
    if (this.lastArtifact) this.showStatus("Updating view…");
    else this.postLoading();
    void this.view?.webview.postMessage({ type: "busy", busy: true });
    try {
      const anchorUri = await this.resolveAnchorUri();
      if (!current()) return;
      if (!anchorUri) {
        this.presentationState = "empty";
        this.lastArtifact = undefined;
        this.knownProduct = null;
        this.options = [];
        this.postPlaceholder("This workspace has no SysML files.");
        return;
      }
      const active = vscode.window.activeTextEditor?.document;
      const params: DiagramPresentationParams = {
        projectUri: anchorUri, selection: this.selection,
        preferredDocumentUri: isModelDocument(active) ? active.uri.toString() : null,
        expanded: [...this.expandedBranches].sort(), knownProduct: this.knownProduct,
      };
      const result = await this.handles.client.sendRequest<DiagramPresentationResult>(DIAGRAM_PRESENTATION_METHOD, params, cancellation.token);
      if (!current()) return;
      switch (result.state) {
        case "updating":
          this.presentationState = "updating";
          this.showStatus("Updating view…");
          return; // Completion is delivered by the backend lifecycle wake, never a timer.
        case "superseded":
          this.refreshes.request();
          return; // The owner rejected this completed work; query the new owner state once.
        case "failed":
        case "unavailable":
          this.presentationState = "failed";
          this.showStatus("View unavailable", result.message);
          return;
        case "cancelled":
          this.presentationState = "failed";
          this.showStatus("Analysis cancelled", "The previous publication is retained.");
          return;
        case "empty":
          this.presentationState = "empty";
          const empty = parseDiagramViewCatalog({ modelDigest: result.modelDigest, views: [], nonstandardViews: result.nonstandardViews });
          this.catalog = empty;
          this.options = [];
          this.expandedBranches.clear();
          this.selection = null;
          this.selectedHandle = undefined;
          this.knownProduct = null;
          this.lastArtifact = undefined;
          this.postPlaceholder(result.nonstandardViews.length > 0
            ? "The model's views are typed by view definitions Spec42 cannot draw; the Views list says why. Create a standard view from an element below, or run Create View... on an element's name."
            : "The model declares no views yet. Create one from an element below, or run Create View... on an element's name.");
          void this.loadViewSuggestions(empty, anchorUri);
          return;
        case "unchanged":
          if (!this.lastArtifact) throw new Error("The server reported an unchanged diagram without a retained product.");
          this.presentationState = "ready";
          this.showStatus(artifactHeader(this.lastArtifact));
          return;
        case "ready": {
          const catalog = parseDiagramViewCatalog(result);
          const selected = catalog.views.find((view) => view.handle === result.selectedHandle);
          const product = parseDiagramProduct(result.productJson);
          if (!selected || selected.kind !== product.selectedView.kind || selected.kind !== result.selection.kind ||
            JSON.stringify(selected.reference) !== JSON.stringify(result.selection.reference) || product.modelDigest !== result.modelDigest) {
            throw new Error("The diagram presentation response is incoherent.");
          }
          this.catalog = catalog;
          this.options = allDiagramViewOptions(catalog);
          const added = this.addedViewIn(catalog);
          if (added && added.handle !== result.selectedHandle) {
            this.selection = { kind: added.kind, reference: added.reference };
            this.selectedHandle = added.handle;
            this.knownProduct = null;
            this.expandedBranches.clear();
            this.requestRefresh();
            return;
          }
          this.selectedHandle = result.selectedHandle;
          this.selection = result.selection;
          this.expandedBranches.clear();
          for (const key of result.expanded) this.expandedBranches.add(key);
          this.knownProduct = { modelDigest: result.modelDigest, selection: result.selection, expanded: result.expanded };
          this.lastArtifact = { product, productJson: result.productJson, durationUs: result.durationUs, projectUri: anchorUri };
          this.presentationState = "ready";
          this.logPerformance("generated", { modelDigest: result.modelDigest, viewHandle: result.selectedHandle, generationMs: performance.now() - started, serverGenerationMs: result.durationUs / 1000, semanticStateVersion: result.semanticStateVersion });
          if (DIAGRAM_EDITING) await this.loadLayout(this.lastArtifact, result.selectedHandle);
          if (!current()) return;
          this.postRender();
          if (DIAGRAM_EDITING) void this.loadEditAffordances(this.lastArtifact, result.selectedHandle);
          void this.loadViewSuggestions(catalog, this.lastArtifact.projectUri);
          void this.explainCreated();
          return;
        }
        default: throw new Error("The server returned an unknown diagram presentation state.");
      }
    } catch (error) {
      if (!current()) return;
      this.presentationState = "failed";
      this.showStatus("Could not generate a view", describeError(error));
    } finally {
      if (current()) void this.view?.webview.postMessage({ type: "busy", busy: this.presentationState === "updating" });
      if (this.activeRequest === cancellation) this.activeRequest = undefined;
      cancellation.dispose();
      this.syncActionContext();
    }
  }

  private viewList(): RenderMessage["views"] {
    const views: RenderMessage["views"] = this.options.map((option) => ({ handle: option.handle, label: option.label, group: option.group, kindLabel: option.kindLabel, definition: option.definition }));
    // Listed, disabled, so the picker says why an authored view is missing instead of hiding it.
    (this.catalog?.nonstandardViews ?? []).forEach((view, index) => views.push({
      handle: `nonstandard:${index}`, label: nonstandardViewLabel(view), group: NONSTANDARD_VIEWS_GROUP,
      disabled: true, reason: nonstandardViewReason(view),
    }));
    return views;
  }

  private postPlaceholder(placeholder: string): void {
    this.send({
      type: "render",
      productJson: JSON.stringify(emptyProduct()),
      views: this.viewList(),
      selectedHandle: this.selectedHandle ?? "",
      header: placeholder,
      placeholder,
    });
  }

  private postLoading(): void {
    this.send({
      type: "render",
      productJson: JSON.stringify(emptyProduct()),
      views: this.viewList(),
      selectedHandle: this.selectedHandle ?? "",
      header: "Loading view…",
      placeholder: "Loading view…",
      loading: true,
    });
  }

  private postRender(error?: string, header?: string): void {
    const artifact = this.lastArtifact;
    if (!artifact) {
      this.postPlaceholder(error ?? "No view generated yet.");
      return;
    }
    this.send({
      type: "render",
      productJson: artifact.productJson,
      views: this.viewList(),
      selectedHandle: this.selectedHandle ?? "",
      header: header ?? artifactHeader(artifact),
      error,
      ...(isPerformanceLoggingEnabled() && !error && this.presentationState === "ready" ? {
        measurement: this.renderMeasurements.begin(artifact.product.modelDigest, this.selectedHandle ?? "", performance.now()),
      } : {}),
    });
  }

  private send(message: RenderMessage): void {
    if (!message.measurement) this.renderMeasurements.invalidate();
    if (this.webviewReady) {
      void this.view?.webview.postMessage(message);
    } else {
      this.pendingRender = message;
    }
  }

  private async saveExport(format: "svg" | "png", data: string): Promise<void> {
    const base = this.lastArtifact?.product.selectedView.name?.replace(/[^\w.-]+/g, "_") || "view";
    const folder = vscode.workspace.workspaceFolders?.[0]?.uri;
    const defaultUri = folder
      ? vscode.Uri.joinPath(folder, `${base}.${format}`)
      : vscode.Uri.file(`${base}.${format}`);
    const target = await vscode.window.showSaveDialog({
      defaultUri,
      filters: format === "svg" ? { "SVG image": ["svg"] } : { "PNG image": ["png"] },
    });
    if (!target) return;
    let bytes: Uint8Array;
    if (format === "svg") {
      bytes = Buffer.from(data, "utf8");
    } else {
      const comma = data.indexOf(",");
      bytes = Buffer.from(comma >= 0 ? data.slice(comma + 1) : data, "base64");
    }
    try {
      await vscode.workspace.fs.writeFile(target, bytes);
      await vscode.window.showInformationMessage(`Saved ${vscode.workspace.asRelativePath(target)}.`);
    } catch (error) {
      await vscode.window.showErrorMessage(`Could not save the view: ${describeError(error)}`);
    }
  }

  /** Read where the view's layout is filed and the positions saved in it. */
  private async loadLayout(artifact: RenderedArtifact, viewHandle: string): Promise<void> {
    this.layout = undefined;
    try {
      const answer = await this.handles.client.sendRequest<{
        file: string | null; hasManifest: boolean; viewKey: string; keys: Record<string, string>;
      }>("spec42/viewLayout", { projectUri: artifact.projectUri, modelDigest: artifact.product.modelDigest, viewHandle });
      const file = answer.file ? vscode.Uri.parse(answer.file) : undefined;
      // A default view's key names only its kind, so the session keeps it per project.
      const sessionKey = `${artifact.projectUri}\n${answer.viewKey}`;
      // Positions kept for the session were not written to the file, so they are the newer.
      const positions = this.sessionLayouts.get(sessionKey)
        ?? (file ? (await readLayoutFile(file)).views[answer.viewKey]?.nodes ?? {} : {});
      this.layout = { viewHandle, modelDigest: artifact.product.modelDigest, file, hasManifest: answer.hasManifest,
        viewKey: answer.viewKey, sessionKey, keys: answer.keys, positions };
      void vscode.commands.executeCommand("setContext", "spec42.diagram.hasManualLayout", Object.keys(positions).length > 0);
    } catch {
      // A view whose layout cannot be located is drawn as laid out.
    }
  }

  /** The saved positions of the view being drawn, by presentation key. */
  private drawPositions(modelDigest: string, viewHandle: string): Record<string, LayoutPosition> | undefined {
    if (!DIAGRAM_EDITING) return undefined;
    const layout = this.layout;
    if (!layout || layout.viewHandle !== viewHandle || layout.modelDigest !== modelDigest) return undefined;
    const positions: Record<string, LayoutPosition> = {};
    for (const [node, key] of Object.entries(layout.keys)) {
      const position = layout.positions[key];
      if (position) positions[node] = position;
    }
    return positions;
  }

  /** Keep a node where the reader dropped it, save that, and draw the view again. */
  private async moveNode(message: unknown): Promise<void> {
    const { node, x, y } = message as { node?: unknown; x?: unknown; y?: unknown };
    const layout = this.layout;
    if (!layout || layout.viewHandle !== this.selectedHandle || typeof node !== "string" ||
        typeof x !== "number" || typeof y !== "number") return;
    const key = layout.keys[node];
    if (!key) {
      void vscode.window.showWarningMessage("This element's place cannot be saved: it has no name that identifies it in the view.");
      return;
    }
    layout.positions = { ...layout.positions, [key]: { x: Math.round(x), y: Math.round(y) } };
    await this.saveLayout(layout);
    this.postRender();
  }

  /** Forget the moved positions of the view on screen, so it is laid out automatically again. */
  async resetLayout(): Promise<void> {
    const layout = this.layout;
    if (!layout || layout.viewHandle !== this.selectedHandle) return;
    layout.positions = {};
    await this.saveLayout(layout);
    this.postRender();
  }

  private async saveLayout(layout: ViewLayout): Promise<void> {
    void vscode.commands.executeCommand("setContext", "spec42.diagram.hasManualLayout", Object.keys(layout.positions).length > 0);
    if (!layout.file || (!layout.hasManifest && !(await this.confirmLayoutFolder(layout.file)))) {
      this.sessionLayouts.set(layout.sessionKey, layout.positions);
      return;
    }
    try {
      await writeLayoutView(layout.file, layout.viewKey, layout.positions);
      this.sessionLayouts.delete(layout.sessionKey);
    } catch (error) {
      void vscode.window.showWarningMessage(`Could not save the view layout: ${describeError(error)}`);
    }
  }

  /**
   * In a folder without a `.project.json`, ask whether layouts may be saved there: the folder is
   * only the root because it was opened as one. "Save Here" is remembered for the workspace;
   * "Not Now" until the window closes.
   */
  private async confirmLayoutFolder(file: vscode.Uri): Promise<boolean> {
    const folder = vscode.Uri.joinPath(file, "..").toString().split("/.spec42/")[0];
    if (this.context.workspaceState.get<boolean>(`spec42.layoutFolder:${folder}`)) return true;
    if (this.unsavedLayoutFolders.has(folder)) return false;
    const save = "Save Here";
    const choice = await vscode.window.showInformationMessage(
      `Save diagram layout in ${vscode.workspace.asRelativePath(vscode.Uri.parse(folder))}/.spec42/? ` +
      "This folder has no .project.json, so the layout is found again only when the same folder is opened. " +
      "Adding a .project.json keeps it with the model wherever it is opened.",
      save, "Not Now",
    );
    if (choice !== save) {
      this.unsavedLayoutFolders.add(folder);
      return false;
    }
    await this.context.workspaceState.update(`spec42.layoutFolder:${folder}`, true);
    return true;
  }

  /** In a model without authored views, offer views of its main elements in the panel. */
  private async loadViewSuggestions(catalog: DiagramViewCatalog, projectUri: string): Promise<void> {
    let subjects: ViewSubject[] = [];
    if (!catalog.views.some((view) => view.reference.kind !== "default-view")) {
      try {
        subjects = (await this.handles.client.sendRequest<{ subjects: ViewSubject[] }>(
          "spec42/viewSuggestions", { projectUri })).subjects;
      } catch {
        // Without suggestions the panel shows only its message.
      }
    }
    if (catalog !== this.catalog) return;
    void this.view?.webview.postMessage({ type: "viewSuggestions", subjects });
  }

  /** Ask the server which table entries it accepts editing, and show the matching actions. */
  private async loadEditAffordances(artifact: RenderedArtifact, viewHandle: string): Promise<void> {
    try {
      const result = await this.handles.client.sendRequest<{ targets: ModelEditTarget[] }>("spec42/modelEditAffordances", {
        projectUri: artifact.projectUri, modelDigest: artifact.product.modelDigest, viewHandle,
      });
      if (artifact !== this.lastArtifact || viewHandle !== this.selectedHandle) return;
      artifact.editTargets = result.targets;
      const kinds = [...new Set(result.targets.map((target) => target.kind))];
      void this.view?.webview.postMessage({ type: "tableEditAffordances", handle: viewHandle, digest: artifact.product.modelDigest, kinds, targets: result.targets });
    } catch {
      // A view the server cannot plan edits for stays read-only.
    }
  }

  private async openTableEditor(kind: ModelEditTarget["kind"]): Promise<void> {
    const artifact = this.lastArtifact;
    const viewHandle = this.selectedHandle;
    const table = artifact?.product.elementTable;
    if (!artifact || !viewHandle || !table || this.presentationState !== "ready") return;
    const choices = (artifact.editTargets ?? []).filter((target) => target.kind === kind).flatMap((target) => {
      if (target.kind === "renameNode" || target.kind === "deleteNode" || target.kind === "addUsage" ||
          target.kind === "matrixCell" || target.kind === "exposeElement" ||
          target.kind === "connectFrom" || target.kind === "connect" || target.kind === "createView") return [];
      if (target.kind === "addRow") return { label: "New requirement", description: undefined, target };
      const row = table.rows[target.row];
      const name = row?.cells[1] ?? row?.cells[0] ?? "Unnamed element";
      const column = target.kind === "featureValue" ? table.columns[target.column] : undefined;
      return {
        label: column?.kind === "view" ? name + " · " + column.name : name,
        description: target.kind === "featureValue" ? row?.cells[target.column] ?? undefined
          : row?.cells[1] && row.cells[0] ? row.cells[0] : undefined,
        target,
      };
    });
    if (choices.length === 0) return;
    const choice = choices.length === 1 ? choices[0] : await vscode.window.showQuickPick(choices, {
      placeHolder: kind === "name" ? "Choose an element to rename"
        : kind === "shortName" ? "Choose an element whose identifier to edit"
        : kind === "delete" ? "Choose an element to delete"
        : kind === "documentation" ? "Choose an element whose documentation to edit"
        : "Choose a value to edit",
    });
    if (!choice) return;
    if (artifact !== this.lastArtifact || viewHandle !== this.selectedHandle || this.presentationState !== "ready") {
      void vscode.window.showWarningMessage("The view changed. Choose the table entry again.");
      return;
    }
    const id = ++this.tableEditId;
    const edit = { id, artifact, viewHandle, target: choice.target };
    if (choice.target.kind === "delete") {
      const confirmed = await vscode.window.showWarningMessage(
        `Delete ${choice.label} from the model?`, { modal: true, detail: "The declaration is removed from the SysML text. Undo in the editor restores it." }, "Delete");
      if (confirmed !== "Delete") return;
      try {
        const result = await this.requestTableEdit(edit, "");
        if (result.state !== "applied") throw new Error("The element was not deleted.");
      } catch (error) {
        void vscode.window.showWarningMessage(this.tableEditError(error));
      }
      return;
    }
    try {
      const result = await this.requestTableEdit(edit);
      if (artifact !== this.lastArtifact || viewHandle !== this.selectedHandle || id !== this.tableEditId) return;
      if (result.state !== "ready") throw new Error("The table editor could not open.");
      // Admit the target to editor synchronization so applying always has a client version.
      const document = await vscode.workspace.openTextDocument(vscode.Uri.parse(result.documentUri));
      if (artifact !== this.lastArtifact || viewHandle !== this.selectedHandle || id !== this.tableEditId) return;
      this.tableEdit = { ...edit, document, version: document.version };
      void this.view?.webview.postMessage({ type: "tableEditor", id, name: choice.label, text: result.text, kind });
    } catch (error) {
      void vscode.window.showWarningMessage(this.tableEditError(error));
    }
  }

  /** Create View on a diagram node: the views that fit its element, at the element's name. */
  async createViewForNode(context: unknown): Promise<void> {
    const key = (context as { node?: unknown } | undefined)?.node;
    const product = this.lastArtifact?.product;
    const node = product?.projection.nodes.find((candidate) => candidate.presentationKey === key);
    const source = node ? product?.sources[node.source] : undefined;
    const document = source ? product?.documents[source.document] : undefined;
    if (!source || !document) return;
    await createViewAt(vscode.Uri.parse(document.uri), new vscode.Position(source.range[0], source.range[1]));
  }

  /** Rename, delete or add a usage to the element a diagram node shows, from its context menu. */
  async nodeEdit(action: NodeEditAction, context: unknown): Promise<void> {
    const node = (context as { node?: unknown } | undefined)?.node;
    const artifact = this.lastArtifact;
    const viewHandle = this.selectedHandle;
    if (typeof node !== "string" || !artifact || !viewHandle || this.presentationState !== "ready") return;
    const offered = artifact.editTargets ?? [];
    const nodes = artifact.product.projection.nodes;
    const name = nodes.find((candidate) => candidate.presentationKey === node)?.name ?? "this relationship";
    if (action === "connect") {
      if (!offered.some((target) => target.kind === "connectFrom" && target.node === node)) return;
      const ends = offered.flatMap((target) => {
        if (target.kind !== "connectFrom" || target.node === node) return [];
        const end = nodes.find((candidate) => candidate.presentationKey === target.node);
        const owner = typeof end?.owner === "number" ? nodes[end.owner]?.name : undefined;
        return [{ label: end?.name ?? "Unnamed", description: owner ? `in ${owner}` : undefined, node: target.node }];
      });
      const end = await vscode.window.showQuickPick(ends, { title: `Connect ${name} to`, placeHolder: "Choose the other end" });
      if (!end) return;
      try {
        const edit = { id: ++this.tableEditId, artifact, viewHandle, target: { kind: "connect" as const, from: node, to: end.node } };
        // An interface connects ports; between parts the connection is a plain one.
        const isPort = (key: string) => nodes.find((candidate) => candidate.presentationKey === key)?.metaclass === "PortUsage";
        const typedBy = isPort(node) && isPort(end.node) ? await this.pickInterface(edit) : undefined;
        if (typedBy === null) return;
        const result = await this.requestTableEdit(
          { ...edit, target: typedBy ? { ...edit.target, typedBy } : edit.target }, "");
        if (result.state !== "applied") throw new Error("The connection was not added.");
      } catch (error) {
        void vscode.window.showWarningMessage(this.tableEditError(error));
      }
      return;
    }
    const target: ModelEditTarget = action === "rename" ? { kind: "renameNode", node }
      : action === "delete" ? { kind: "deleteNode", node }
      : { kind: "addUsage", node, usage: action };
    if (!offered.some((candidate) => JSON.stringify(candidate) === JSON.stringify(target))) return;
    const edit = { id: ++this.tableEditId, artifact, viewHandle, target };
    try {
      let value = "";
      if (action === "delete") {
        const confirmed = await vscode.window.showWarningMessage(`Delete ${name} from the model?`,
          { modal: true, detail: "The declaration is removed from the SysML text. Undo in the editor restores it." }, "Delete");
        if (confirmed !== "Delete") return;
      } else {
        const prepared = await this.requestTableEdit(edit);
        if (prepared.state !== "ready") throw new Error("The edit could not be prepared.");
        const entered = await vscode.window.showInputBox(action === "rename"
          ? { title: `Rename ${name}`, value: prepared.text, prompt: "New name" }
          : { title: `Add ${action} to ${name}`, prompt: `Name of the new ${action}` });
        if (entered === undefined) return;
        value = entered;
        if (target.kind === "addUsage") {
          const typedBy = await this.pickUsageType(edit, target.usage);
          if (typedBy === null) return;
          if (typedBy !== undefined) edit.target = { ...target, typedBy };
        }
      }
      if (artifact !== this.lastArtifact || viewHandle !== this.selectedHandle) {
        throw new Error("The view changed. Try again from the refreshed view.");
      }
      const result = await this.requestTableEdit(edit, value);
      if (result.state !== "applied") throw new Error("The edit was not applied.");
    } catch (error) {
      void vscode.window.showWarningMessage(this.tableEditError(error));
    }
  }

  /**
   * Choose whether a connection is a plain `connect` or an interface usage typed by one of the
   * model's interface definitions. `undefined` is a plain connection; `null` cancels.
   */
  private async pickInterface(edit: TableEditTarget): Promise<string | undefined | null> {
    const { artifact, viewHandle } = edit;
    // Without the list, the connection is still added as a plain one.
    const types = await this.handles.client.sendRequest<{ types: string[] }>("spec42/modelEditTypes", {
      projectUri: artifact.projectUri, modelDigest: artifact.product.modelDigest, viewHandle, usage: "interface",
    }).then((result) => result.types, () => []);
    if (types.length === 0) return undefined;
    const plain = { label: "Connection", description: "A plain connect" };
    const choice = await vscode.window.showQuickPick(
      [plain, ...types.map((name) => {
        const separator = name.lastIndexOf("::");
        return { label: separator < 0 ? name : name.slice(separator + 2), description: name };
      })],
      { title: "Connect as", placeHolder: "A plain connection or an interface definition", matchOnDescription: true },
    );
    if (!choice) return null;
    return choice === plain ? undefined : choice.description;
  }

  /**
   * Choose the definition a new usage is typed by, from those the server offers for its kind.
   * `undefined` adds it untyped; `null` cancels.
   */
  private async pickUsageType(edit: TableEditTarget, usage: NodeUsage): Promise<string | undefined | null> {
    const { artifact, viewHandle } = edit;
    const { types } = await this.handles.client.sendRequest<{ types: string[] }>("spec42/modelEditTypes", {
      projectUri: artifact.projectUri, modelDigest: artifact.product.modelDigest, viewHandle, usage,
    });
    const untyped = { label: "No type", description: `Add an untyped ${usage}` };
    const choice = await vscode.window.showQuickPick(
      [untyped, ...types.map((name) => {
        const separator = name.lastIndexOf("::");
        return { label: separator < 0 ? name : name.slice(separator + 2), description: name };
      })],
      { title: `Type of the new ${usage}`, placeHolder: "Search definitions", matchOnDescription: true },
    );
    if (!choice) return null;
    return choice === untyped ? undefined : choice.description;
  }

  /** Add or remove the relationship a matrix cell stands for, as the server plans it. */
  private async toggleMatrixCell(message: unknown): Promise<void> {
    const { row, column } = message as { row?: unknown; column?: unknown };
    const artifact = this.lastArtifact;
    const viewHandle = this.selectedHandle;
    if (!artifact || !viewHandle || this.presentationState !== "ready" ||
        typeof row !== "number" || typeof column !== "number") return;
    const target = { kind: "matrixCell" as const, row, column };
    if (!(artifact.editTargets ?? []).some((offered) =>
      offered.kind === "matrixCell" && offered.row === row && offered.column === column)) return;
    try {
      const result = await this.requestTableEdit({ id: ++this.tableEditId, artifact, viewHandle, target }, "");
      if (result.state !== "applied") throw new Error("The relationship was not changed.");
    } catch (error) {
      void vscode.window.showWarningMessage(this.tableEditError(error));
    }
  }

  private async saveTableEdit(message: unknown): Promise<void> {
    const request = message as { id?: unknown; text?: unknown };
    const edit = this.tableEdit;
    if (!edit || edit.id !== request.id || typeof request.text !== "string") return;
    let error: string | undefined;
    try {
      if (edit.document.isClosed || edit.document.version !== edit.version ||
          edit.artifact !== this.lastArtifact || edit.viewHandle !== this.selectedHandle || this.presentationState !== "ready") {
        throw new Error("The view changed. Reopen the editor before applying this change.");
      }
      const result = await this.requestTableEdit(edit, request.text);
      if (result.state !== "applied") throw new Error("The table edit was not applied.");
      this.tableEdit = undefined;
    } catch (failure) {
      error = this.tableEditError(failure);
    }
    void this.view?.webview.postMessage({ type: "tableEditResult", id: edit.id, error });
  }

  private async requestTableEdit(edit: TableEditTarget, value?: string): Promise<ModelEditResult> {
    const { artifact, viewHandle, target } = edit;
    const result = await this.handles.client.sendRequest<ModelEditResult>(
      "spec42/modelEdit",
      { projectUri: artifact.projectUri, modelDigest: artifact.product.modelDigest, viewHandle, target, value },
    );
    if (result.state === "applied" && result.created) {
      const { qualifiedName, location } = result.created;
      const file = vscode.workspace.asRelativePath(vscode.Uri.parse(location.uri));
      vscode.window.setStatusBarMessage(`Added ${qualifiedName} at ${file}:${location.range.start.line + 1}`, 8000);
      this.pendingCreated = { created: result.created, viewHandle, modelDigest: artifact.product.modelDigest };
    }
    return result;
  }

  /**
   * Once the view has refreshed after an edit that created an element, say so when the view does
   * not show it, why, and what can be done: expose it, or open it in the source.
   */
  private async explainCreated(): Promise<void> {
    const pending = this.pendingCreated;
    const artifact = this.lastArtifact;
    if (!pending || !artifact || pending.viewHandle !== this.selectedHandle ||
        artifact.product.modelDigest === pending.modelDigest) return;
    this.pendingCreated = undefined;
    const { product } = artifact;
    const named = (reference: number) => {
      const target = product.references[reference];
      return target?.kind === "qualified-name" && target.qualifiedName === pending.created.qualifiedName;
    };
    if (product.projection.nodes.some((node) => named(node.reference)) ||
        product.elementTable?.rows.some((row) => named(row.reference))) return;
    const target: ModelEditTarget = { kind: "exposeElement", qualifiedName: pending.created.qualifiedName };
    const edit = { id: ++this.tableEditId, artifact, viewHandle: pending.viewHandle, target };
    let reason = "the view does not expose it";
    let canExpose = false;
    try {
      canExpose = (await this.requestTableEdit(edit)).state === "ready";
    } catch (error) {
      const code = error instanceof ResponseError ? (error.data as { code?: unknown } | undefined)?.code : undefined;
      reason = code === "filtered" ? "the view's filters exclude it"
        : code === "absent" ? "this default view does not show it; add the view to the model to choose what it exposes"
        : code === "already-exposed" ? "the view exposes it but does not draw it"
        : reason;
    }
    const expose = "Expose in View";
    const source = "Show in Source";
    const choice = await vscode.window.showInformationMessage(
      `Added ${pending.created.qualifiedName}. It is not shown in this view because ${reason}.`,
      ...(canExpose ? [expose, source] : [source]),
    );
    if (choice === expose) {
      try {
        await this.requestTableEdit(edit, "");
      } catch (error) {
        void vscode.window.showWarningMessage(this.tableEditError(error));
      }
    } else if (choice === source) {
      const { uri, range } = pending.created.location;
      const position = new vscode.Position(range.start.line, range.start.character);
      await vscode.window.showTextDocument(vscode.Uri.parse(uri), { selection: new vscode.Range(position, position) });
    }
  }

  private tableEditError(error: unknown): string {
    if (error instanceof ResponseError && error.code === LSPErrorCodes.ContentModified) {
      this.requestRefresh();
      return "The model changed. Reopen the table editor from the refreshed view.";
    }
    return describeError(error);
  }

  private async navigate(message: unknown): Promise<void> {
    // A retained frame is readable while analysis runs; its old source ranges are not current.
    if (this.presentationState !== "ready") return;
    if (!message || typeof message !== "object" || (message as { type?: unknown }).type !== "openSource") return;
    const target = parseSourceNavigation((message as { target?: unknown }).target);
    if (!target) return;
    let uri: vscode.Uri;
    try { uri = vscode.Uri.parse(target.uri, true); } catch { return; }
    const roots = vscode.workspace.workspaceFolders?.map((folder) => folder.uri.fsPath) ?? [];
    if (uri.scheme !== "file" || (!isPathInsideWorkspace(uri.fsPath, roots) &&
      !(this.lastArtifact && productContainsSourceTarget(this.lastArtifact.product, target)))) return;
    try {
      const document = await vscode.workspace.openTextDocument(uri);
      const maxLine = Math.max(0, document.lineCount - 1);
      if (target.startLine > maxLine || target.endLine > maxLine) return;
      const range = new vscode.Range(target.startLine, target.startCharacter, target.endLine, target.endCharacter);
      const existingColumn = visibleSourceColumn(
        uri.toString(),
        vscode.window.visibleTextEditors.map((editor) => ({
          uri: editor.document.uri.toString(),
          viewColumn: editor.viewColumn,
        })),
      );
      const editor = await vscode.window.showTextDocument(document, {
        viewColumn: existingColumn ?? vscode.ViewColumn.Active,
        preview: false,
      });
      editor.selection = new vscode.Selection(range.start, range.start);
      editor.revealRange(range, vscode.TextEditorRevealType.InCenterIfOutsideViewport);
    } catch { /* Invalid or unavailable provenance remains inert. */ }
  }

  private shellHtml(webview: vscode.Webview): string {
    const nonce = `${Date.now()}${Math.random().toString(36).slice(2)}`;
    const script = webview.asWebviewUri(vscode.Uri.joinPath(this.context.extensionUri, "media", "diagram-viewer.js"));
    return `<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src ${webview.cspSource} data:; style-src ${webview.cspSource} 'unsafe-inline'; script-src 'nonce-${nonce}' ${webview.cspSource};">
<style>
  html,body{height:100%}
  body{padding:0;margin:0;color:var(--vscode-foreground);background:var(--vscode-editor-background);display:flex;flex-direction:column;font:12px var(--vscode-font-family)}
  body.busy .canvas{opacity:.5}
  header{display:flex;flex-wrap:wrap;align-items:center;gap:4px 6px;padding:6px 8px;border-bottom:1px solid var(--vscode-panel-border)}
  header select{font:inherit;color:var(--vscode-foreground);background:var(--vscode-button-secondaryBackground);border:1px solid var(--vscode-panel-border);border-radius:3px;padding:2px 5px;cursor:pointer}
  header select{flex:1 1 140px;min-width:0;color:var(--vscode-dropdown-foreground);background:var(--vscode-dropdown-background);border-color:var(--vscode-dropdown-border,var(--vscode-panel-border))}
  header select option,header select optgroup{color:var(--vscode-dropdown-foreground);background:var(--vscode-dropdown-background)}
  header select:hover{background:var(--vscode-toolbar-hoverBackground)}
  .subline{flex-basis:100%;display:flex;gap:6px;min-width:0;color:var(--vscode-descriptionForeground)}
  .subline .view-kind:not(:empty)::after{content:"·";margin-left:6px}
  .status{flex:1 1 auto;min-width:0;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .status .error{color:var(--vscode-errorForeground);font-weight:600}
  .canvas{flex:1;min-height:0;position:relative}
  .limitations{padding:6px 10px;border-bottom:1px solid var(--vscode-panel-border);max-height:35vh;overflow:auto}
  .limitations summary{cursor:pointer;color:var(--vscode-textLink-foreground)}
  .limitations code{color:var(--vscode-descriptionForeground)}
  .limitations button{color:var(--vscode-button-foreground);background:var(--vscode-button-background);border:1px solid var(--vscode-contrastBorder,transparent);padding:3px 6px;margin:3px}
  .limitations button:focus-visible,.limitations summary:focus-visible{outline:1px solid var(--vscode-focusBorder);outline-offset:2px}
  .view-kind{color:var(--vscode-descriptionForeground)}
  .canvas .viz-bg{fill:transparent}
  .canvas svg{display:block;width:100%;height:100%}
  .empty{padding:24px 16px;color:var(--vscode-descriptionForeground);font:13px var(--vscode-font-family)}
  .loading{display:flex;align-items:center;gap:9px}
  .loading-spinner{width:13px;height:13px;border:2px solid var(--vscode-progressBar-background);border-right-color:transparent;border-radius:50%;animation:diagram-spin .8s linear infinite}
  @keyframes diagram-spin{to{transform:rotate(360deg)}}
  header button,dialog button{color:var(--vscode-button-foreground);background:var(--vscode-button-background);border:1px solid var(--vscode-contrastBorder,transparent);padding:4px 8px}
  header button:hover,dialog button:hover{background:var(--vscode-button-hoverBackground)}
  dialog button:disabled{opacity:.6}
  dialog{box-sizing:border-box;width:min(90%,540px);color:var(--vscode-editor-foreground);background:var(--vscode-editor-background);border:1px solid var(--vscode-panel-border);padding:16px}
  dialog form{display:grid;gap:12px}
  dialog textarea{box-sizing:border-box;width:100%;resize:vertical;color:var(--vscode-input-foreground);background:var(--vscode-input-background);border:1px solid var(--vscode-input-border,var(--vscode-panel-border))}
  .table-edit-actions{display:flex;justify-content:flex-end;gap:8px}
  #table-edit-error{color:var(--vscode-errorForeground)}
</style></head><body>
<header>
  <select id="view-select" title="Select a view by namespace" aria-label="View"></select>
  <button id="edit-name" type="button" hidden>Rename</button>
  <button id="edit-short-name" type="button" hidden>Edit identifier</button>
  <button id="edit-documentation" type="button" hidden>Edit documentation</button>
  <button id="edit-value" type="button" hidden>Edit value</button>
  <button id="edit-add-row" type="button" hidden>Add requirement</button>
  <button id="edit-delete" type="button" hidden>Delete</button>
  <div class="subline"><span class="view-kind" id="view-kind"></span><span class="status" id="status"></span></div>
</header>
<aside id="limitations" class="limitations" aria-label="Projection limitations" hidden></aside>
<aside id="view-suggestions" class="limitations" aria-label="Suggested views" hidden></aside>
<main id="diagram" class="canvas"></main>
<dialog id="table-edit-editor" aria-labelledby="table-edit-title">
  <form id="table-edit-form">
    <strong id="table-edit-title"></strong>
    <textarea id="table-edit-text" rows="8" aria-label="Requirement documentation"></textarea>
    <div id="table-edit-error" role="alert"></div>
    <div class="table-edit-actions">
      <button id="table-edit-cancel" type="button">Cancel</button>
      <button id="table-edit-save" type="submit">Apply</button>
    </div>
  </form>
</dialog>
<script nonce="${nonce}" src="${script}"></script></body></html>`;
  }
}

function emptyProduct(): DiagramProduct {
  return {
    schemaVersion: DIAGRAM_PRODUCT_SCHEMA_VERSION,
    modelDigest: "",
    documents: [],
    sources: [],
    references: [],
    selectedView: { reference: 0, kind: "general-view", name: "", source: 0 },
    completeness: { status: "incomplete", reasons: [] },
    projection: { kind: "general-view", exposedRoots: [], nodes: [], relationships: [], edges: [], metadata: {}, scene: { kind: "general" } },
  } as unknown as DiagramProduct;
}

function describeError(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/** The context-menu command of each node edit; contributed in package.json. */
const NODE_EDIT_COMMANDS: Record<NodeEditAction, string> = {
  rename: "spec42.diagram.renameElement",
  connect: "spec42.diagram.connect",
  delete: "spec42.diagram.deleteElement",
  part: "spec42.diagram.addPart",
  port: "spec42.diagram.addPort",
  attribute: "spec42.diagram.addAttribute",
};

/** The positions saved in a layout file, by view key. A missing or unreadable file has none. */
async function readLayoutFile(file: vscode.Uri): Promise<{ views: Record<string, { nodes: Record<string, LayoutPosition> }> }> {
  try {
    const parsed = JSON.parse(new TextDecoder().decode(await vscode.workspace.fs.readFile(file))) as
      { version?: unknown; views?: unknown };
    if (parsed.version === LAYOUT_FILE_VERSION && parsed.views && typeof parsed.views === "object") {
      return parsed as { views: Record<string, { nodes: Record<string, LayoutPosition> }> };
    }
  } catch {
    // Absent or not a layout file: the views in it are laid out automatically.
  }
  return { views: {} };
}

/** Replace one view's positions in its layout file, keeping the others; sorted for stable diffs. */
async function writeLayoutView(file: vscode.Uri, viewKey: string, positions: Record<string, LayoutPosition>): Promise<void> {
  const { views } = await readLayoutFile(file);
  if (Object.keys(positions).length > 0) views[viewKey] = { nodes: positions };
  else delete views[viewKey];
  if (Object.keys(views).length === 0) {
    await vscode.workspace.fs.delete(file).then(undefined, () => undefined);
    return;
  }
  const sorted = <T>(record: Record<string, T>): Record<string, T> =>
    Object.fromEntries(Object.entries(record).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)));
  const content = {
    version: LAYOUT_FILE_VERSION,
    views: Object.fromEntries(Object.entries(sorted(views)).map(([key, view]) => [key, { nodes: sorted(view.nodes) }])),
  };
  await vscode.workspace.fs.createDirectory(vscode.Uri.joinPath(file, ".."));
  await vscode.workspace.fs.writeFile(file, new TextEncoder().encode(`${JSON.stringify(content, null, 2)}\n`));
}

export function registerDiagramViewer(context: vscode.ExtensionContext, handles: LspClientHandles): void {
  const provider = new DiagramViewProvider(context, handles);
  context.subscriptions.push(
    provider,
    vscode.window.registerWebviewViewProvider(DIAGRAM_VIEW_ID, provider, {
      webviewOptions: { retainContextWhenHidden: true },
    }),
    vscode.commands.registerCommand("spec42.diagram.open", () => provider.open()),
    vscode.commands.registerCommand("spec42.diagram.showView", (qualifiedName: unknown) => provider.showView(qualifiedName)),
    vscode.commands.registerCommand("spec42.diagram.createView", (context: unknown) => provider.createViewForNode(context)),
    vscode.commands.registerCommand("spec42.createView", () => createViewInEditor()),
    vscode.commands.registerCommand("spec42.diagram.copyJson", () => provider.copyJson()),
    vscode.commands.registerCommand("spec42.diagram.home", () => provider.home()),
    vscode.commands.registerCommand("spec42.diagram.goToDefinition", () => provider.goToDefinition()),
    vscode.commands.registerCommand("spec42.diagram.export", () => provider.exportView()),
    vscode.commands.registerCommand("spec42.diagram.addViewToModel", () => provider.addViewToModel()),
    vscode.commands.registerCommand("spec42.diagram.resetLayout", () => provider.resetLayout()),
    // A drawn relationship is deleted through the element that declares it.
    vscode.commands.registerCommand("spec42.diagram.deleteConnection", (context: unknown) => provider.nodeEdit("delete", context)),
    ...(["rename", "delete", "connect", "part", "port", "attribute"] as const).map((action) =>
      vscode.commands.registerCommand(NODE_EDIT_COMMANDS[action], (context: unknown) => provider.nodeEdit(action, context))),
  );
}
