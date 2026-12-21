import { basename, dirname, isAbsolute, join, resolve } from "node:path";
import { randomBytes } from "node:crypto";
import * as vscode from "vscode";
import { Doc42SourceMapping } from "./doc42Cli";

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
  private live = false;
  private liveStatus = "";
  private sourceEditor?: vscode.TextEditor;

  constructor(private readonly extensionUri: vscode.Uri, private readonly outputRoot: string,
    private readonly onLive: (result: Doc42Result, enabled: boolean) => void,
    private readonly onSwitch: (result: Doc42Result, live: boolean) => Promise<void>,
    private readonly onClose: () => void, private readonly onDisplayed: () => void) {}

  get column(): vscode.ViewColumn | undefined { return this.panel?.viewColumn; }
  get isOpen(): boolean { return Boolean(this.panel); }

  open(result: Doc42Result, column = this.column ?? vscode.ViewColumn.Beside): void {
    if (this.panel && result.file && this.result?.file === result.file) {
      this.panel.reveal();
      return;
    }
    this.dispose();
    const file = result.file ? vscode.Uri.file(result.file) : undefined;
    const assets = vscode.Uri.joinPath(this.extensionUri, "media", "pdfjs");
    const panel = vscode.window.createWebviewPanel("spec42.doc42Preview", result.title, {
      viewColumn: column, preserveFocus: true,
    }, {
      enableScripts: true,
      retainContextWhenHidden: true,
      localResourceRoots: [assets, vscode.Uri.file(this.outputRoot)],
    });
    this.panel = panel;
    this.result = result;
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
          if (!file) return;
          const contents = await vscode.workspace.fs.readFile(file);
          const destination = await vscode.window.showSaveDialog({
            defaultUri: vscode.Uri.file(join(result.project, basename(result.file))),
            filters: { PDF: ["pdf"] },
          });
          if (destination) await vscode.workspace.fs.writeFile(destination, contents);
        } else if (message === "open" && file && !await vscode.env.openExternal(file)) {
          throw new Error("No external PDF viewer could be opened. Use Save As to copy the file.");
        } else if (message === "live" && result.name) {
          this.onLive(result, !this.live);
        } else if (message === "switch-document") {
          await this.onSwitch(result, this.live);
        } else if (message === "find-in-pdf") {
          await this.findInPdf();
        } else if (typeof message === "object" && message !== null && "type" in message && message.type === "source-page" && "page" in message && typeof message.page === "number") {
          await this.goToSource(message.page);
        } else if (message === "ready") {
          this.sendStatus();
          if (this.pending) this.sendPdf();
        } else if (typeof message === "object" && message !== null && "type" in message && "url" in message && this.pending && this.pending.url === message.url) {
          if (message.type === "displayed") {
            this.result = this.pending.result;
            panel.title = this.result.title;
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
      this.live = false;
      this.liveStatus = "";
      void vscode.commands.executeCommand("setContext", "spec42.doc42.navigation", false);
      this.onClose();
    });

    const nonce = randomBytes(16).toString("hex");
    const assetUri = panel.webview.asWebviewUri(assets);
    const pdfUri = file ? panel.webview.asWebviewUri(file) : "";
    const source = panel.webview.cspSource;
    panel.webview.html = `<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'nonce-${nonce}' ${source}; style-src 'nonce-${nonce}'; connect-src ${source}; worker-src blob:; img-src blob: data:; font-src blob: data:;">
  <title>Doc42 PDF preview</title>
  <style nonce="${nonce}">
    body { margin: 0; height: 100vh; display: flex; flex-direction: column; overflow: hidden; }
    header { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; padding: 8px 12px; background: var(--vscode-editor-background); border-bottom: 1px solid var(--vscode-panel-border); }
    .zoom-controls { display: flex; gap: 4px; align-items: center; }
    button { padding: 4px 9px; color: var(--vscode-button-secondaryForeground); background: var(--vscode-button-secondaryBackground); border: 1px solid transparent; border-radius: 2px; cursor: pointer; font: inherit; }
    button:hover:enabled { background: var(--vscode-button-secondaryHoverBackground); }
    button:focus-visible { outline: 1px solid var(--vscode-focusBorder); }
    button:disabled { opacity: .5; cursor: default; }
    button[aria-pressed="true"] { border-color: var(--vscode-focusBorder); }
    #live[aria-pressed="true"] { color: var(--vscode-button-foreground); background: var(--vscode-button-background); }
    #live[aria-pressed="true"]:hover { background: var(--vscode-button-hoverBackground); }
    .live-controls, .export-controls { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
    #status { flex: 1; }
    #live-status { color: var(--vscode-descriptionForeground); }
    #zoom-level { min-width: 4em; text-align: center; }
    #viewport { flex: 1; min-height: 0; position: relative; overflow: auto; overflow-anchor: none; scrollbar-gutter: stable; background: var(--vscode-editorWidget-background); }
    #viewport:focus-visible { outline: 1px solid var(--vscode-focusBorder); outline-offset: -1px; }
    #pages { box-sizing: border-box; min-width: 100%; width: max-content; padding: 12px; display: flex; flex-direction: column; gap: 16px; align-items: center; }
    .pdf-page { position: relative; display: grid; place-items: center; overflow: hidden; background: white; color: #333; box-shadow: 0 1px 6px #0005; }
    .pdf-page canvas { position: absolute; inset: 0; display: block; width: 100%; height: 100%; }
    .pdf-page p { margin: 12px; text-align: center; }
  </style>
</head>
<body data-pdf="${pdfUri}">
  <header aria-label="PDF controls">
    <div class="zoom-controls" role="group" aria-label="Zoom controls">
      <button id="fit-page" aria-pressed="true" disabled>Fit Page</button>
      <button id="zoom-out" aria-label="Zoom out" disabled>−</button>
      <span id="zoom-level" aria-label="Zoom level">—</span>
      <button id="zoom-in" aria-label="Zoom in" disabled>+</button>
    </div>
    <span id="status" role="status">${result.file ? "Loading PDF…" : "Waiting for first PDF…"}</span>
    <button id="switch-document" title="Choose another Doc42 document in this project" aria-label="Switch Doc42 document">Document…</button>
    <button id="go-to-source" disabled title="Open the source of an item on this PDF page">Source…</button>
    <button id="find-in-pdf" disabled title="Find PDF occurrences of the current editor selection">Find in PDF…</button>
    ${result.name ? '<div class="live-controls"><button id="live" aria-pressed="false" title="Automatically regenerate when project inputs change">Live Preview</button><span id="live-status" role="status"></span></div>' : ''}
    <div class="export-controls"><button id="save" ${result.file ? "" : "disabled"}>Save As…</button><button id="open" ${result.file ? "" : "disabled"}>Open Externally</button></div>
  </header>
  <main id="viewport" aria-label="PDF pages" tabindex="0"><div id="pages"></div></main>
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

  setLive(enabled: boolean): void {
    this.live = enabled;
    this.setLiveStatus(enabled ? "Updating…" : "");
  }

  setLiveStatus(status: string): void {
    this.liveStatus = status;
    this.sendStatus();
  }

  private sendStatus(): void {
    const navigation = Boolean(this.navigationResult());
    void vscode.commands.executeCommand("setContext", "spec42.doc42.navigation", navigation);
    void this.panel?.webview.postMessage({ type: "live-status", enabled: this.live, status: this.liveStatus, navigation });
  }

  private navigationResult(): Doc42Result | undefined {
    return this.live && this.liveStatus.startsWith("Current") && this.result?.sources?.length ? this.result : undefined;
  }

  private sourceUri(result: Doc42Result, mapping: Doc42SourceMapping): vscode.Uri | undefined {
    const path = mapping.provenance.source?.path;
    if (!path || (!isAbsolute(path) && /^[a-z][a-z\d+.-]*:/i.test(path))) return undefined;
    return vscode.Uri.file(resolve(result.project, path));
  }

  private async goToSource(page: number): Promise<void> {
    const result = this.navigationResult();
    if (!result) return;
    const choices = result.sources!.filter(source => source.page === page && this.sourceUri(result, source)).map(source => ({
      label: source.provenance.element.qualified_name,
      description: `${source.provenance.source.path}:${source.provenance.source.line}`,
      source,
    }));
    if (!choices.length) {
      void vscode.window.showInformationMessage("Doc42: This page has no mapped source location.");
      return;
    }
    const selection = await vscode.window.showQuickPick(choices, { title: `Doc42 source on page ${page}` });
    if (!selection || result !== this.navigationResult()) return;
    const uri = this.sourceUri(result, selection.source)!;
    const source = selection.source.provenance.source;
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
    void this.panel?.webview.postMessage({ type: "pdf", url: this.pending?.url });
  }

  retains(directory: string): boolean {
    return [this.result, this.pending?.result].some(result => result && dirname(result.file) === directory);
  }
}
