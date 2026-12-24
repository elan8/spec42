import { basename, dirname, isAbsolute, join, resolve } from "node:path";
import { randomBytes } from "node:crypto";
import * as vscode from "vscode";
import { Doc42Document, Doc42SourceMapping, doc42DocumentLabel, doc42SourceAt } from "./doc42Cli";

export interface Doc42Result {
  file: string;
  title: string;
  project: string;
  name?: string;
  sources?: Doc42SourceMapping[];
}

export class Doc42Preview implements vscode.Disposable {
  private panel?: vscode.WebviewPanel;
  private result?: Doc42Result;
  private pending?: { result: Doc42Result; url: string; status: string };
  private liveStatus = "Updating PDF…";
  private sourceEditor?: vscode.TextEditor;
  private documents: Doc42Document[] = [];
  private documentsReady = false;
  private selectedName?: string;

  constructor(private readonly extensionUri: vscode.Uri, private readonly outputRoot: string,
    private readonly onSwitch: (result: Doc42Result, name: string) => Promise<void>,
    private readonly onClose: () => void, private readonly onDisplayed: () => void) {}

  get column(): vscode.ViewColumn | undefined { return this.panel?.viewColumn; }
  get isOpen(): boolean { return Boolean(this.panel); }
  get documentName(): string | undefined { return this.selectedName; }
  get project(): string | undefined { return this.result?.project; }
  reveal(): void { this.panel?.reveal(); }

  open(result: Doc42Result, column = this.column ?? vscode.ViewColumn.Beside): void {
    if (this.panel && result.file && this.result?.file === result.file) {
      this.panel.reveal();
      return;
    }
    this.dispose();
    const file = result.file ? vscode.Uri.file(result.file) : undefined;
    const assets = vscode.Uri.joinPath(this.extensionUri, "media", "pdfjs");
    const codicons = vscode.Uri.joinPath(this.extensionUri, "media", "codicons");
    const panel = vscode.window.createWebviewPanel("spec42.doc42Preview", "Doc42 Viewer", {
      viewColumn: column, preserveFocus: true,
    }, {
      enableScripts: true,
      retainContextWhenHidden: true,
      localResourceRoots: [assets, codicons, vscode.Uri.file(this.outputRoot)],
    });
    panel.iconPath = new vscode.ThemeIcon("file-pdf");
    this.panel = panel;
    this.result = result;
    this.liveStatus = "Updating PDF…";
    this.selectedName = result.name;
    this.sourceEditor = vscode.window.activeTextEditor;
    const activeEditor = vscode.window.onDidChangeActiveTextEditor(editor => {
      if (editor) this.sourceEditor = editor;
    });
    const visibility = panel.onDidChangeViewState(event => {
      if (!event.webviewPanel.visible) return;
      this.sendStatus();
      if (this.pending) this.sendPdf();
    });
    const messages = panel.webview.onDidReceiveMessage(async (message: unknown) => {
      try {
        const result = this.result;
        if (!result) return;
        const file = result.file ? vscode.Uri.file(result.file) : undefined;
        if (message === "save") {
          if (!file || !this.liveStatus.startsWith("Current")) return;
          const contents = await vscode.workspace.fs.readFile(file);
          const destination = await vscode.window.showSaveDialog({
            defaultUri: vscode.Uri.file(join(result.project, basename(result.file))),
            filters: { PDF: ["pdf"] },
          });
          if (destination) await vscode.workspace.fs.writeFile(destination, contents);
        } else if (message === "open") {
          if (file && this.liveStatus.startsWith("Current") && !await vscode.env.openExternal(file)) {
            throw new Error("No external PDF viewer could be opened. Use Save As to copy the file.");
          }
        } else if (typeof message === "object" && message !== null && "type" in message && message.type === "switch-document"
          && "name" in message && typeof message.name === "string" && message.name !== this.selectedName
          && this.documents.some(document => document.qualified_name === message.name)) {
          await this.onSwitch(result, message.name);
          this.sendStatus();
        } else if (message === "find-in-pdf") {
          await this.findInPdf();
        } else if (typeof message === "object" && message !== null && "type" in message && message.type === "source-position"
          && "page" in message && typeof message.page === "number" && Number.isInteger(message.page) && message.page > 0
          && "x" in message && typeof message.x === "number" && Number.isFinite(message.x)
          && "y" in message && typeof message.y === "number" && Number.isFinite(message.y)) {
          await this.goToSource({ page: message.page, x: message.x, y: message.y });
        } else if (message === "ready") {
          this.sendStatus();
          if (this.pending) this.sendPdf();
        } else if (typeof message === "object" && message !== null && "type" in message && "url" in message && this.pending && this.pending.url === message.url) {
          if (message.type === "displayed") {
            this.result = this.pending.result;
            if (this.liveStatus === "Displaying…") this.setLiveStatus(this.pending.status);
          } else if (message.type === "display-error") {
            if (this.liveStatus === "Displaying…") this.setLiveStatus("Stale · PDF could not be displayed");
          } else return;
          this.pending = undefined;
          this.onDisplayed();
        }
      } catch (error) {
        void vscode.window.showErrorMessage(`Doc42: ${error instanceof Error ? error.message : String(error)}`);
      }
    });
    panel.onDidDispose(() => {
      messages.dispose();
      visibility.dispose();
      activeEditor.dispose();
      this.sourceEditor = undefined;
      this.panel = undefined;
      this.result = undefined;
      this.pending = undefined;
      this.liveStatus = "";
      this.documents = [];
      this.documentsReady = false;
      this.selectedName = undefined;
      void vscode.commands.executeCommand("setContext", "spec42.doc42.navigation", false);
      this.onClose();
    });

    const nonce = randomBytes(16).toString("hex");
    const assetUri = panel.webview.asWebviewUri(assets);
    const iconCss = panel.webview.asWebviewUri(vscode.Uri.joinPath(codicons, "codicon.css"));
    const pdfUri = file ? panel.webview.asWebviewUri(file) : "";
    const source = panel.webview.cspSource;
    panel.webview.html = `<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'nonce-${nonce}' ${source}; style-src 'nonce-${nonce}' ${source}; connect-src ${source}; worker-src blob:; img-src blob: data:; font-src ${source} blob: data:;">
  <title>Doc42 PDF preview</title>
  <link rel="stylesheet" href="${iconCss}">
  <style nonce="${nonce}">
    body { margin: 0; height: 100vh; display: flex; flex-direction: column; overflow: hidden; font-family: var(--vscode-font-family); }
    header { display: flex; gap: 3px; align-items: center; flex: none; flex-wrap: nowrap; padding: 4px 6px; background: var(--vscode-editor-background); border-bottom: 1px solid var(--vscode-panel-border); overflow-x: auto; scrollbar-width: thin; white-space: nowrap; }
    .toolbar-group { display: flex; gap: 1px; align-items: center; flex: 0 0 auto; }
    .toolbar-group[hidden] { display: none; }
    .toolbar-group + .toolbar-group { border-left: 1px solid var(--vscode-panel-border); padding-left: 3px; }
    button { box-sizing: border-box; display: inline-grid; place-items: center; width: 25px; height: 25px; flex: none; padding: 0; color: var(--vscode-foreground); background: transparent; border: 1px solid transparent; border-radius: 4px; cursor: pointer; font: inherit; }
    button:hover:enabled { background: var(--vscode-toolbar-hoverBackground, var(--vscode-button-secondaryHoverBackground)); }
    button:focus-visible { outline: 1px solid var(--vscode-focusBorder); }
    button:disabled { opacity: .5; cursor: default; }
    button[aria-pressed="true"] { background: var(--vscode-toolbar-activeBackground, var(--vscode-button-secondaryBackground)); border-color: var(--vscode-focusBorder); }
    #status, #zoom-level { text-align: center; font-size: 11px; font-variant-numeric: tabular-nums; color: var(--vscode-descriptionForeground); }
    #status { min-width: 3em; }
    #zoom-level { min-width: 3em; }
    #live-status { display: inline-flex; gap: 4px; align-items: center; flex: none; font-size: 11px; color: var(--vscode-descriptionForeground); margin: 0 3px; }
    #live-status::before { content: ""; width: 8px; height: 8px; border: 1px solid currentColor; border-radius: 50%; flex: none; }
    #live-status[data-state="building"]::before { color: var(--vscode-progressBar-background); border-right-color: transparent; animation: spin .75s linear infinite; }
    #live-status[data-state="failed"]::before { color: var(--vscode-editorWarning-foreground); background: currentColor; }
    #switch-document { box-sizing: border-box; flex: 1 1 170px; min-width: 85px; width: 0; height: 26px; padding: 2px 6px; font: inherit; text-overflow: ellipsis; color: var(--vscode-dropdown-foreground); background: var(--vscode-dropdown-background); border: 1px solid var(--vscode-dropdown-border, var(--vscode-panel-border)); border-radius: 3px; }
    #switch-document:focus-visible { outline: 1px solid var(--vscode-focusBorder); }
    #preview-body { display: flex; flex: 1; min-height: 0; position: relative; }
    #build-indicator { position: absolute; z-index: 1; top: 16px; left: 50%; transform: translateX(-50%); display: flex; gap: 9px; align-items: center; max-width: calc(100% - 40px); padding: 10px 15px; border: 1px solid var(--vscode-widget-border, var(--vscode-panel-border)); border-radius: 6px; color: var(--vscode-notifications-foreground); background: var(--vscode-notifications-background); box-shadow: 0 3px 12px var(--vscode-widget-shadow); pointer-events: none; }
    #build-indicator[hidden] { display: none; }
    #build-indicator[data-state="failed"] { border-color: var(--vscode-editorWarning-foreground); }
    #build-indicator[data-state="failed"] .spinner { display: none; }
    .spinner { width: 14px; height: 14px; flex: none; border: 2px solid var(--vscode-progressBar-background); border-right-color: transparent; border-radius: 50%; animation: spin .75s linear infinite; }
    @keyframes spin { to { transform: rotate(360deg); } }
    @media (prefers-reduced-motion: reduce) { .spinner, #live-status[data-state="building"]::before { animation: none; } }
    #viewport { flex: 1; min-height: 0; position: relative; overflow: auto; overflow-anchor: none; scrollbar-gutter: stable; background: var(--vscode-editorWidget-background); }
    #viewport:focus-visible { outline: 1px solid var(--vscode-focusBorder); outline-offset: -1px; }
    #pages { box-sizing: border-box; min-width: 100%; width: max-content; padding: 12px; display: flex; flex-direction: column; gap: 16px; align-items: center; }
    .pdf-page { position: relative; display: grid; place-items: center; overflow: hidden; background: white; color: #333; box-shadow: 0 1px 6px #0005; }
    .pdf-page canvas { position: absolute; inset: 0; display: block; width: 100%; height: 100%; }
    .pdf-page p { margin: 12px; text-align: center; }
  </style>
</head>
<body data-pdf="${pdfUri}">
  <header role="toolbar" aria-label="PDF controls">
    <select id="switch-document" aria-label="Switch Doc42 document" title="Switch Doc42 document" disabled></select>
    <div class="toolbar-group" role="group" aria-label="Zoom controls">
      <button id="fit-page" aria-label="Fit page" title="Fit page" aria-pressed="true" disabled><span class="codicon codicon-screen-normal" aria-hidden="true"></span></button>
      <button id="zoom-out" aria-label="Zoom out" title="Zoom out" disabled><span class="codicon codicon-zoom-out" aria-hidden="true"></span></button>
      <span id="zoom-level" aria-label="Zoom level">—</span>
      <button id="zoom-in" aria-label="Zoom in" title="Zoom in" disabled><span class="codicon codicon-zoom-in" aria-hidden="true"></span></button>
      <span id="status" role="status" title="${result.file ? "Loading PDF…" : "Waiting for first PDF…"}">—</span>
    </div>
    <div class="toolbar-group" role="group" aria-label="Source navigation">
      <button id="go-to-source" aria-label="Open source" disabled title="Open source nearest the clicked or visible PDF position"><span class="codicon codicon-go-to-file" aria-hidden="true"></span></button>
      <button id="find-in-pdf" aria-label="Find in PDF" disabled title="Find the editor selection in the PDF"><span class="codicon codicon-search" aria-hidden="true"></span></button>
    </div>
    <div id="build-status-group" class="toolbar-group"><span id="live-status" role="status" data-state="building" title="Building PDF…">Building</span></div>
    <div class="toolbar-group" role="group" aria-label="PDF export"><button id="save" aria-label="Save PDF as" title="Save PDF as…" disabled><span class="codicon codicon-save-as" aria-hidden="true"></span></button><button id="open" aria-label="Open PDF externally" title="Open PDF externally" disabled><span class="codicon codicon-link-external" aria-hidden="true"></span></button></div>
  </header>
  <div id="preview-body">
    <main id="viewport" aria-label="PDF pages" tabindex="0"><div id="pages"></div></main>
    <div id="build-indicator" role="status" aria-live="polite" hidden><span class="spinner" aria-hidden="true"></span><span id="build-message"></span></div>
  </div>
  <script type="module" nonce="${nonce}" src="${assetUri}/preview.mjs"></script>
</body>
</html>`;
  }

  dispose(): void {
    this.panel?.dispose();
  }

  invalidate(files: string[]): void {
    if (this.result && files.includes(this.result.file)) this.dispose();
  }

  setLiveStatus(status: string): void {
    this.liveStatus = status;
    this.sendStatus();
  }

  selectDocument(project: string, name: string): void {
    if (this.result?.project !== project) return;
    this.selectedName = name;
    this.sendStatus();
  }

  setDocuments(project: string, documents: Doc42Document[]): void {
    if (this.result?.project !== project) return;
    this.documents = documents;
    this.documentsReady = true;
    this.sendStatus();
  }

  private sendStatus(): void {
    const navigation = Boolean(this.navigationResult());
    void vscode.commands.executeCommand("setContext", "spec42.doc42.navigation", navigation);
    const documents = this.documents.map(document => ({ name: document.qualified_name,
      label: [doc42DocumentLabel(document), document.number].filter(Boolean).join(" · ") }));
    const selected = this.selectedName;
    if (selected && !documents.some(document => document.name === selected)) {
      documents.unshift({ name: selected, label: this.result?.name === selected ? this.result.title : selected });
    }
    void this.panel?.webview.postMessage({ type: "live-status", status: this.liveStatus, navigation,
      documents, selected, documentsReady: this.documentsReady });
  }

  private navigationResult(): Doc42Result | undefined {
    return this.liveStatus.startsWith("Current") && this.result?.sources?.length ? this.result : undefined;
  }

  private sourceUri(result: Doc42Result, mapping: Doc42SourceMapping): vscode.Uri | undefined {
    const path = mapping.provenance.source?.path;
    if (!path || (!isAbsolute(path) && /^[a-z][a-z\d+.-]*:/i.test(path))) return undefined;
    return vscode.Uri.file(resolve(result.project, path));
  }

  private async goToSource(target: Pick<Doc42SourceMapping, "page" | "x" | "y">): Promise<void> {
    const result = this.navigationResult();
    if (!result) return;
    const mapping = doc42SourceAt(result.sources!.filter(source => this.sourceUri(result, source)), target, result.name);
    if (!mapping) {
      void vscode.window.showInformationMessage("Doc42: No mapped source location is available.");
      return;
    }
    const uri = this.sourceUri(result, mapping)!;
    const source = mapping.provenance.source;
    const document = await vscode.workspace.openTextDocument(uri);
    if (result !== this.navigationResult()) return;
    const position = document.validatePosition(new vscode.Position(source.line - 1, source.column - 1));
    await vscode.window.showTextDocument(document, { viewColumn: this.sourceEditor?.viewColumn ?? vscode.ViewColumn.One, selection: new vscode.Range(position, position) });
  }

  async findInPdf(): Promise<void> {
    const result = this.navigationResult();
    const editor = this.sourceEditor;
    if (!result || !editor) return;
    const selection = editor.selection;
    const entries = result.sources!.filter(mapping => {
      const uri = this.sourceUri(result, mapping);
      if (!uri) return false;
      const key = (uri: vscode.Uri) => process.platform === "win32" ? uri.toString().toLowerCase() : uri.toString();
      if (key(uri) !== key(editor.document.uri)) return false;
      const source = mapping.provenance.source;
      const start = new vscode.Position(source.line - 1, source.column - 1);
      const end = new vscode.Position((source.end_line ?? source.line) - 1, (source.end_column ?? source.column) - 1);
      return new vscode.Range(start, end).intersection(selection) !== undefined;
    });
    if (!entries.length) {
      void vscode.window.showInformationMessage("Doc42: No PDF occurrences for this source selection.");
      return;
    }
    const selected = entries.length === 1 ? { mapping: entries[0] } : await vscode.window.showQuickPick(entries.map(mapping => ({
      label: `Page ${mapping.page} · ${mapping.provenance.element.qualified_name}`,
      description: `${mapping.provenance.source.path}:${mapping.provenance.source.line}`,
      mapping,
    })), { title: "Doc42 PDF occurrences" });
    if (selected && result === this.navigationResult()) {
      void this.panel?.webview.postMessage({ type: "navigate", page: selected.mapping.page, y: selected.mapping.y });
    }
  }

  update(result: Doc42Result, status: string): void {
    if (!this.panel) return;
    this.pending = { result, status, url: this.panel.webview.asWebviewUri(vscode.Uri.file(result.file)).toString() };
    this.setLiveStatus("Displaying…");
    this.sendPdf();
  }

  private sendPdf(): void {
    if (!this.pending) return;
    void this.panel?.webview.postMessage({ type: "pdf", url: this.pending.url,
      resetPage: this.result?.name !== this.pending.result.name });
  }

  retains(directory: string): boolean {
    return [this.result, this.pending?.result].some(result => result && dirname(result.file) === directory);
  }
}
