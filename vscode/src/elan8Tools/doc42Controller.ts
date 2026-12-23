import { copyFile, mkdtemp, mkdir, rm, stat } from "node:fs/promises";
import { basename, dirname, isAbsolute, join, relative, sep } from "node:path";
import * as vscode from "vscode";
import {
  DOC42_INSTALL_GUIDE, DOC42_VERSION, Doc42Diagnostic, Doc42Document, Doc42Installation,
  containsPath, doc42DocumentLabel, doc42Package, findDoc42, installDoc42, parseDoc42Json, readBuiltPdfs,
  resolveDoc42LibraryPaths, runDoc42,
} from "./doc42Cli";
import { Doc42Preview, Doc42Result } from "./doc42Preview";
import { Doc42LiveBuild } from "./doc42LiveBuild";
import { Doc42EditorProcess, WatchEvent } from "./doc42EditorProcess";
import { Doc42InputWatcher } from "./doc42InputWatcher";
import { checkElan8Token, elan8TokensPage, enterElan8TokenLabel, saveElan8Token } from "./elan8Token";
import { Elan8ToolsView, ToolGroup, toolAction } from "./elan8ToolsView";
import { appendLibraryPathArgs } from "../lmTools/spec42CliArgs";

const command = {
  install: "spec42.doc42.install",
  guide: "spec42.doc42.installationGuide",
  login: "spec42.elan8Tools.enterApiToken",
  checkToken: "spec42.elan8Tools.checkToken",
  plans: "spec42.elan8Tools.plans",
  generate: "spec42.doc42.generate",
  generateAll: "spec42.doc42.generateAll",
  live: "spec42.doc42.livePreview",
  findInPdf: "spec42.doc42.findInPdf",
  check: "spec42.doc42.check",
  addDocumentGuide: "spec42.doc42.addDocumentGuide",
  open: "spec42.doc42.openLastPdf",
  refresh: "spec42.elan8Tools.refresh",
};

interface CheckReport {
  documents: Doc42Document[];
  errors: number;
  warnings: number;
  diagnostics: Doc42Diagnostic[];
}

interface Project {
  root: string;
  libraries: string[];
}

interface BuiltPdfs {
  run: string;
  results: Doc42Result[];
  warnings: number;
}

interface DocumentCatalog {
  key: string;
  documents?: Doc42Document[];
  diagnostics?: CheckReport;
  error?: string;
  request?: Promise<void>;
  abort?: AbortController;
}

const plansLabel = "View plans and trials";
const plansUrl = "https://www.elan8.com/pricing#plans";

export function registerElan8Tools(context: vscode.ExtensionContext, serverCommand: string): void {
  const doc42 = new Doc42Controller(context, serverCommand);
  const tool = new ToolGroup("Doc42", "file-pdf", true, signal => doc42.actions(signal));
  tool.id = "doc42";
  tool.description = "PDFs";
  tool.tooltip = new vscode.MarkdownString(
    "**Doc42**\n\nGenerate engineering PDFs from your SysML v2 model.\n\n"
    + "Doc42 Viewer updates the PDF as project inputs change, including unsaved edits with compatible Doc42 versions.\n\n"
    + "Listing and checking documents are free. PDF generation requires an Elan8 subscription that includes Doc42 or an active trial.",
  );
  const plans = toolAction("Plans and trials", command.plans, "link-external");
  plans.tooltip = "See Elan8 plans, included apps, and available trials. Spec42 modeling and validation are free.";
  const tokenCheck = toolAction("Check token…", command.checkToken, "checklist");
  const tokenCheckHint = "Check this workstation’s Elan8 API token online.";
  tokenCheck.tooltip = tokenCheckHint;
  const tokenEntry = toolAction("Enter token…", command.login, "edit");
  tokenEntry.tooltip = "Verify and save an Elan8 API token for this workstation.";
  const token = new ToolGroup("Elan8 API token", "key", false, async () => [
    tokenCheck,
    tokenEntry,
  ]);
  token.id = "elan8-api-token";
  token.tooltip = "Check or enter the API token used by Elan8 apps on this workstation.";
  const localDesktop = vscode.env.uiKind === vscode.UIKind.Desktop && !vscode.env.remoteName;
  const view = new Elan8ToolsView(localDesktop ? [plans, tool, token] : [plans, tool]);
  const tree = vscode.window.createTreeView("spec42Elan8Tools", { treeDataProvider: view });
  const watcher = vscode.workspace.createFileSystemWatcher("**/{*.sysml,*.kerml,*.kpar,.project.json,spec42.toml,sysand-lock.toml,env.toml,.gitignore,.ignore}");
  let timer: NodeJS.Timeout | undefined;
  const refreshSoon = () => {
    clearTimeout(timer);
    timer = setTimeout(() => { doc42.refreshPreviewCatalog(); view.refresh(); }, 400);
  };
  const inputsChanged = () => { doc42.invalidateCatalogs(); refreshSoon(); };
  context.subscriptions.push(doc42, view, tree,
    watcher, watcher.onDidCreate(inputsChanged), watcher.onDidChange(inputsChanged), watcher.onDidDelete(inputsChanged),
    doc42.onDidChangeLiveValidity(refreshSoon),
    { dispose: () => clearTimeout(timer) },
    vscode.workspace.onDidGrantWorkspaceTrust(() => view.refresh()),
    vscode.workspace.onDidChangeWorkspaceFolders(() => { doc42.refreshAccess(); view.refresh(); }),
    vscode.workspace.onDidChangeConfiguration(event => {
      if (event.affectsConfiguration("spec42.libraryPaths") || event.affectsConfiguration("spec42.doc42.libraryPaths")) {
        doc42.invalidateCatalogs(); view.refresh();
      }
    }),
    vscode.commands.registerCommand(command.refresh, () => {
      doc42.refreshAccess();
      tokenCheck.description = undefined;
      tokenCheck.tooltip = tokenCheckHint;
      view.refresh();
    }),
    vscode.commands.registerCommand(command.guide, () => vscode.env.openExternal(vscode.Uri.parse(DOC42_INSTALL_GUIDE))),
    vscode.commands.registerCommand(command.plans, () => vscode.env.openExternal(vscode.Uri.parse(plansUrl))),
    vscode.commands.registerCommand(command.addDocumentGuide, () => vscode.env.openExternal(vscode.Uri.parse(addDocumentGuide))),
    vscode.commands.registerCommand(command.install, async () => { await doc42.install(); view.refresh(); }),
    vscode.commands.registerCommand(command.login, async () => {
      if (!localDesktop) return;
      await doc42.enterApiToken();
      tokenCheck.description = undefined;
      tokenCheck.tooltip = tokenCheckHint;
      view.refresh();
    }),
    vscode.commands.registerCommand(command.checkToken, async () => {
      if (!localDesktop) return;
      const status = await doc42.checkToken();
      if (!status) return;
      tokenCheck.description = status;
      tokenCheck.tooltip = `${tokenCheckHint} Last check · ${status}`;
      doc42.refreshAccess();
      view.refresh();
    }),
    vscode.commands.registerCommand(command.check, (root?: string, all = false) =>
      doc42.chooseAndRun("check", root, all ? "all" : undefined)),
    vscode.commands.registerCommand(command.generate, async (root?: string, name?: string) => {
      await doc42.chooseAndRun("build", root, name === undefined ? undefined : { name });
      view.refresh();
    }),
    vscode.commands.registerCommand(command.generateAll, async (root?: string) => {
      await doc42.chooseAndRun("build", root, "all");
      view.refresh();
    }),
    vscode.commands.registerCommand(command.live, async (root?: string) => {
      await doc42.chooseAndRun("build", root, undefined, { live: true });
      view.refresh();
    }),
    vscode.commands.registerCommand(command.open, (root?: string) => doc42.openLast(root)),
    vscode.commands.registerCommand(command.findInPdf, () => doc42.findInPdf()),
  );
}

type Selection = { name: string } | "all";
const addDocumentGuide = "https://github.com/elan8/doc42-release/blob/main/docs/getting-started.md#create-your-own-document";

class Doc42Controller implements vscode.Disposable {
  private readonly lifetime = new AbortController();
  private readonly preview: Doc42Preview;
  private readonly storage: string;
  private readonly outputRoot: string;
  private access?: { executable: string; expires: number; usable: Promise<boolean>; verified?: boolean };
  private installation?: { result: Awaited<ReturnType<typeof findDoc42>>; expires: number };
  private installationRequest?: ReturnType<typeof findDoc42>;
  private catalogs = new Map<string, DocumentCatalog>();
  private nativeCatalogRoot?: string;
  private nativeSelection?: { root: string; select(name: string): void };
  private busy = false;
  private liveSession?: vscode.Disposable;
  private liveOutputs: string[] = [];
  private readonly liveValidity = new vscode.EventEmitter<void>();
  readonly onDidChangeLiveValidity = this.liveValidity.event;

  constructor(private readonly context: vscode.ExtensionContext, private readonly serverCommand: string) {
    this.storage = join(context.globalStorageUri.fsPath, "tools", "doc42");
    this.outputRoot = join((context.storageUri ?? context.globalStorageUri).fsPath, "doc42-results");
    this.preview = new Doc42Preview(context.extensionUri, this.outputRoot,
      (result, name) => this.chooseAndRun("build", result.project, { name }, { live: true, switchDocument: true }),
      () => {
        this.stopLive();
        for (const directory of this.liveOutputs.splice(0)) void rm(directory, { recursive: true, force: true }).catch(() => {});
      }, () => this.cleanLiveOutputs());
  }

  findInPdf(): Promise<void> { return this.preview.findInPdf(); }

  async actions(signal: AbortSignal): Promise<vscode.TreeItem[]> {
    const guide = toolAction("Installation guide", command.guide, "link-external");
    if (!this.supported) {
      const unavailable = new vscode.TreeItem("Requires local Windows or Linux x64");
      unavailable.iconPath = new vscode.ThemeIcon("info");
      return [unavailable, guide];
    }
    if (!this.trusted) {
      const restricted = new vscode.TreeItem("Trust this workspace to run Doc42");
      restricted.iconPath = new vscode.ThemeIcon("shield");
      return [restricted, guide];
    }
    if (!this.installation || Date.now() >= this.installation.expires) {
      void this.find(signal).catch(() => {});
      if (!this.installation) return [this.loadingItem("Finding Doc42…"), guide];
    }
    const install = this.installation.result;
    if (!install.compatible) {
      const last = this.folders.some(folder => this.lastResults(folder.uri.fsPath).length)
        ? [toolAction("Open last build…", command.open, "file-pdf")] : [];
      const button = toolAction("Install Doc42", command.install, "cloud-download");
      button.description = install?.incompatible ? `Requires ${DOC42_VERSION}; found ${install.incompatible.version}` : undefined;
      return [button, ...last, guide];
    }
    const executable = install.compatible.path;
    const access = this.accessStatus(executable);
    const folders = this.folders;
    const active = vscode.window.activeTextEditor?.document.uri;
    const activeFolder = active && vscode.workspace.getWorkspaceFolder(active);
    let projects: vscode.TreeItem[];
    if (folders.length === 0) {
      projects = [new vscode.TreeItem("Open a model project folder to find documents")];
    } else if (folders.length === 1) {
      projects = this.projectActions(folders[0]);
    } else {
      projects = folders.map(folder => {
        const item = new ToolGroup(folder.name, "folder", folder === activeFolder,
          async () => this.projectActions(folder));
        item.id = `doc42-project:${folder.uri.toString()}`;
        item.tooltip = folder.uri.fsPath;
        return item;
      });
    }
    return [...projects, access, guide];
  }

  refreshAccess(): void {
    this.access = undefined;
    this.installation = undefined;
    this.installationRequest = undefined;
    this.invalidateCatalogs();
  }

  async checkToken(): Promise<string | undefined> {
    const status = await this.progress("Checking Elan8 API token online", signal => checkElan8Token(signal));
    if (!status) return;
    const result = {
      valid: { label: "Valid", message: "Elan8 accepted this workstation’s API token." },
      noAccess: { label: "Valid · no license", message: "The API token is valid. Elan8 could not issue a new license for its account." },
      missing: { label: "Missing", message: "No Elan8 API token was found on this workstation." },
      invalid: { label: "Invalid", message: "The Elan8 API token is malformed, expired, or revoked." },
      unverified: { label: "Unverified", message: "The Elan8 API token could not be verified. Try again when Elan8 is reachable." },
    }[status];
    if (status === "missing" || status === "invalid") {
      void vscode.window.showInformationMessage(result.message, "Open Elan8 API tokens").then(action => {
        if (action) return vscode.env.openExternal(vscode.Uri.parse(elan8TokensPage));
      });
    } else {
      void vscode.window.showInformationMessage(result.message);
    }
    return result.label;
  }

  private accessStatus(executable: string): vscode.TreeItem {
    // Model-file edits can refresh the tree often. Doc42 owns the signed license cache.
    if (this.access?.executable !== executable || Date.now() >= this.access.expires) {
      const usable = runDoc42(executable, ["license"], { signal: this.lifetime.signal, timeout: 5000 })
        .then(result => result.exitCode === 0, () => false);
      const access = { executable, expires: Date.now() + 60_000, usable, verified: undefined as boolean | undefined };
      this.access = access;
      void usable.then(verified => { access.verified = verified; this.liveValidity.fire(); });
    }
    if (this.access.verified === undefined) return this.loadingItem("Checking Doc42 access…");
    if (this.access.verified) {
      const item = new vscode.TreeItem("Doc42 access verified");
      item.iconPath = new vscode.ThemeIcon("pass");
      return item;
    }
    const item = toolAction(enterElan8TokenLabel, command.login, "key");
    item.tooltip = "Doc42 access has not been verified. Enter the token for an account with Doc42 access.";
    return item;
  }

  private projectActions(folder: vscode.WorkspaceFolder): vscode.TreeItem[] {
    const root = folder.uri.fsPath;
    const checkProject = toolAction("Check project", command.check, "checklist", root, true);
    const addDocument = toolAction("Add a Doc42 document…", command.addDocumentGuide, "link-external");
    const viewer = toolAction("Open Doc42 Viewer", command.live, "open-preview", root);
    viewer.tooltip = "Open Doc42 Viewer beside the editor. Switch documents and export PDFs in the viewer.";
    const actions = [viewer, toolAction("Generate All PDFs", command.generateAll, "play", root), checkProject];
    if (this.lastResults(root).length) {
      actions.push(toolAction("Open last build…", command.open, "file-pdf", root));
    }
    return [...actions, addDocument];
  }

  async install(): Promise<void> {
    if (!this.supported) {
      await vscode.env.openExternal(vscode.Uri.parse(DOC42_INSTALL_GUIDE));
      return;
    }
    if (!this.requireTrust()) return;
    await this.exclusive(async () => {
      await this.progress("Installing Doc42", async (signal, progress) => {
        if ((await this.find(signal)).compatible) return;
        progress.report({ message: `Downloading Doc42 ${DOC42_VERSION}…` });
        await installDoc42(this.storage, signal, message => progress.report({ message }));
        this.refreshAccess();
        void vscode.window.showInformationMessage(`Doc42 ${DOC42_VERSION} is ready to use.`);
      });
    });
  }

  async enterApiToken(): Promise<void> {
    await this.exclusive(async () => {
      await this.saveApiToken();
    });
  }

  async chooseAndRun(mode: "build" | "check", root?: string, selection?: Selection,
    options: { live?: boolean; switchDocument?: boolean } = {}): Promise<void> {
    if (!this.requireTrust() || !this.supported) return;
    await this.exclusive(async () => {
      const { live = false, switchDocument = false } = options;
      const column = this.preview.column;
      const project = await this.selectProject(root);
      if (!project) return;
      if (live && switchDocument && selection && selection !== "all" && this.nativeSelection?.root === project.root) {
        this.nativeSelection.select(selection.name);
        return;
      }
      if (live && !selection && this.preview.project === project.root) {
        this.preview.reveal();
        if (this.liveSession) return;
        if (this.preview.documentName) selection = { name: this.preview.documentName };
      }
      const installation = await this.requireInstallation(this.lifetime.signal);
      const native = live && mode === "build" && installation.editorProtocol;
      if (!native && !await this.saveProjectEdits(project)) return;
      const autoSelect = native && installation.defaultDocumentSelection && selection === undefined;
      const selected = selection ?? (autoSelect ? undefined : await this.chooseDocument(installation.path, project, mode,
        live ? "live" : undefined));
      if (native && (autoSelect || selected && selected !== "all")) {
        const licensed = this.access?.executable === installation.path && this.access.verified && Date.now() < this.access.expires
          ? { exitCode: 0, stdout: "", stderr: "" }
          : await this.progress("Checking Doc42 access", signal => runDoc42(installation.path, ["license"], { signal }));
        if (!licensed) return;
        this.access = { executable: installation.path, expires: Date.now() + 60_000, usable: Promise.resolve(licensed.exitCode === 0), verified: licensed.exitCode === 0 };
        if (licensed.exitCode !== 0) {
          const action = await vscode.window.showErrorMessage(licensed.stderr.trim() || "Doc42 needs an active Elan8 license.", enterElan8TokenLabel, plansLabel);
          if (action === plansLabel) { await vscode.commands.executeCommand(command.plans); return; }
          if (action !== enterElan8TokenLabel || !await this.saveApiToken()) return;
        }
        this.startNative(project, selected && selected !== "all" ? selected.name : undefined, installation, column);
        return;
      }
      if (!selected || (!native && !selection && !await this.saveProjectEdits(project))) return;
      const args = this.modelArgs(project);
      const checkArgs = selected === "all" ? args : [...args, "--doc", selected.name];
      let report = await this.check(installation.path, project.root, checkArgs);
      if (!report) return;
      if (report.errors || mode === "check") {
        await this.showDiagnostics(report);
        return;
      }
      if (!report.documents.length) {
        await this.showAddDocumentGuide();
        return;
      }

      const licensed = await this.progress("Checking Doc42 access", async signal =>
        runDoc42(installation.path, ["license"], { signal }),
      );
      if (!licensed) return;
      this.access = { executable: installation.path, expires: Date.now() + 60_000, usable: Promise.resolve(licensed.exitCode === 0), verified: licensed.exitCode === 0 };
      if (licensed.exitCode !== 0) {
        const action = await vscode.window.showErrorMessage(
          licensed.stderr.trim() || "Doc42 needs an active Elan8 license to generate PDFs.",
          enterElan8TokenLabel,
          plansLabel,
        );
        if (action === plansLabel) {
          await vscode.commands.executeCommand(command.plans);
          return;
        }
        if (action !== enterElan8TokenLabel || !await this.saveApiToken()) return;
        if (!await this.saveProjectEdits(project)) return;
        report = await this.check(installation.path, project.root, checkArgs);
        if (!report) return;
        if (report.errors) {
          await this.showDiagnostics(report);
          return;
        }
      }

      const buildArgs = selected === "all" ? [...args, "--all"] : checkArgs;
      const names = selected === "all" ? report.documents.map(document => document.qualified_name) : [selected.name];
      if (!names.length) {
        await this.showAddDocumentGuide();
        return;
      }
      const checked = report;
      const label = selected === "all" ? "Generating all Doc42 PDFs" : "Generating Doc42 PDF";
      const results = await this.progress(label, signal =>
        this.generate(installation.path, project, buildArgs, names, checked, signal),
      );
      if (results) await this.openResults(results, { column });
    });
  }

  async openLast(root?: string): Promise<void> {
    if (!this.requireTrust()) return;
    await this.exclusive(async () => {
      const project = await this.selectProject(root, true);
      if (!project) return;
      await this.openResults(this.lastResults(project.root), { historical: true });
    });
  }

  private async openResults(results: Doc42Result[], options: { column?: vscode.ViewColumn; historical?: boolean } = {}): Promise<void> {
    const result = results.length === 1 ? results[0] : (await vscode.window.showQuickPick(
      results.map(result => ({ label: result.title, description: basename(result.file), result })),
      { title: "Open a generated Doc42 PDF" },
    ))?.result;
    if (!result) return;
    if (!await stat(result.file).then(file => file.isFile(), () => false)) {
      throw new Error("The generated PDF is no longer available. Generate it again.");
    }
    if (options.historical) {
      if (!await vscode.env.openExternal(vscode.Uri.file(result.file))) {
        throw new Error("No external PDF viewer could be opened.");
      }
      return;
    }
    this.preview.open(result, options.column);
    this.showCatalog(result.project);
    this.startLive(result);
  }

  private stopLive(): void {
    this.liveSession?.dispose();
    this.liveSession = undefined;
    this.nativeSelection = undefined;
    if (this.nativeCatalogRoot) {
      this.catalogs.get(this.nativeCatalogRoot)?.abort?.abort();
      this.catalogs.delete(this.nativeCatalogRoot);
      this.nativeCatalogRoot = undefined;
      this.liveValidity.fire();
    }
  }

  private startLive(result: Doc42Result): void {
    this.stopLive();
    const folder = this.folders.find(folder => folder.uri.fsPath === result.project);
    if (!folder || !this.trusted || !this.supported) {
      this.preview.setLiveStatus("Stale · Project is no longer available for live preview");
      return;
    }
    const abort = new AbortController();
    this.liveSession = { dispose: () => abort.abort() };
    this.preview.setLiveStatus("Updating PDF…");
    void this.requireInstallation(abort.signal).then(installation => {
      if (abort.signal.aborted) return;
      if (installation.editorProtocol && (result.name || installation.defaultDocumentSelection)) this.startNative(this.project(folder), result.name, installation);
      else if (result.name) this.startSavedLive(result);
      else {
        this.stopLive();
        this.preview.setLiveStatus("Stale · The document is unavailable for live preview");
      }
    }).catch(error => {
      if (!abort.signal.aborted) {
        this.stopLive();
        this.preview.setLiveStatus(`Stale · ${error instanceof Error ? error.message : String(error)}`);
      }
    });
  }

  private startSavedLive(result: Doc42Result): void {
    this.stopLive();
    const name = result.name;
    const folder = this.folders.find(folder => folder.uri.fsPath === result.project);
    if (!name || !folder || !this.trusted || !this.supported) {
      this.preview.setLiveStatus("Stale · Project is no longer available for live preview");
      return;
    }
    this.preview.setLiveStatus("Updating PDF…");
    let failed = false;
    let libraries = this.project(folder).libraries;
    const unsaved = () => vscode.workspace.textDocuments.some(document => document.isDirty && document.uri.scheme === "file"
      && [result.project, ...libraries].some(root => containsPath(root, document.fileName)));
    const unsavedStatus = "Stale · Save project edits to update the PDF with this Doc42 version";
    let wasDirty = unsaved();
    const build = new Doc42LiveBuild<BuiltPdfs>({
      build: async signal => {
        const project = this.project(folder);
        const declared = await this.projectLibraryPaths(project.root, signal);
        libraries = [...project.libraries, ...declared];
        await watcher.update(libraries, signal);
        const installation = await this.requireInstallation(signal);
        const args = [...this.modelArgs(project), "--doc", name];
        return this.buildPdfs(installation.path, project, args, [name], signal);
      },
      publish: built => {
        this.liveOutputs.push(built.run);
        this.preview.update(built.results[0], unsaved() ? unsavedStatus
          : built.warnings ? `Current · saved files · ${built.warnings} warning(s)` : "Current · saved files");
        this.cleanLiveOutputs();
        if (failed) {
          failed = false;
          this.liveValidity.fire();
        }
      },
      discard: built => { void rm(built.run, { recursive: true, force: true }).catch(() => {}); },
      updating: () => this.preview.setLiveStatus("Updating…"),
      failed: error => {
        this.preview.setLiveStatus(`Stale · ${error instanceof Error ? error.message : String(error)}`);
        if (!failed) {
          failed = true;
          this.liveValidity.fire();
        }
      },
    });
    const watcher = new Doc42InputWatcher(folder.uri.fsPath, this.outputRoot, () => build.request());
    const updateDirtyState = () => {
      const dirty = unsaved();
      if (dirty && !wasDirty) this.preview.setLiveStatus(unsavedStatus);
      if (!dirty && wasDirty) build.request();
      wasDirty = dirty;
    };
    const editorChanges = [
      vscode.workspace.onDidChangeTextDocument(updateDirtyState),
      vscode.workspace.onDidSaveTextDocument(updateDirtyState),
      vscode.workspace.onDidOpenTextDocument(updateDirtyState),
      vscode.workspace.onDidCloseTextDocument(updateDirtyState),
    ];
    const configuration = vscode.workspace.onDidChangeConfiguration(event => {
      if (event.affectsConfiguration("spec42.libraryPaths", folder.uri) || event.affectsConfiguration("spec42.doc42.libraryPaths", folder.uri)) {
        build.request();
      }
    });
    const folders = vscode.workspace.onDidChangeWorkspaceFolders(() => {
      if (!this.folders.some(item => item.uri.fsPath === result.project)) {
        this.stopLive();
        this.preview.setLiveStatus("Stale · Project folder is no longer open");
      }
    });
    this.liveSession = { dispose: () => {
      build.dispose();
      configuration.dispose();
      folders.dispose();
      watcher.dispose();
      for (const subscription of editorChanges) subscription.dispose();
    } };
    build.request();
  }

  private startNative(project: Project, name: string | undefined, installation: Doc42Installation, column?: vscode.ViewColumn): void {
    const catalog = this.catalogs.get(project.root);
    this.stopLive();
    if (catalog?.documents && catalog.key === this.catalogKey(installation.path, project)) {
      this.catalogs.set(project.root, { key: catalog.key, documents: catalog.documents, diagnostics: catalog.diagnostics });
    }
    if (!this.preview.isOpen || this.preview.project !== project.root) {
      this.preview.open({ project: project.root, name, title: name ?? "Doc42 Viewer", file: "" }, column);
    }
    if (name) this.preview.selectDocument(project.root, name);
    this.showCatalog(project.root);
    this.preview.setLiveStatus("Updating PDF…");
    if (installation.documentCatalog) this.nativeCatalogRoot = project.root;
    let disposed = false;
    let process: Doc42EditorProcess | undefined;
    let failed = false;
    let dirtyPaths = new Set<string>();
    if (installation.documentSelection) this.nativeSelection = {
      root: project.root,
      select: selected => {
        name = selected;
        this.preview.selectDocument(project.root, name);
        this.preview.setLiveStatus("Updating PDF…");
        process?.request();
      },
    };
    const subscriptions: vscode.Disposable[] = [];
    const reportFailure = (error: unknown) => {
      if (disposed) return;
      this.preview.setLiveStatus(`Stale · ${error instanceof Error ? error.message : String(error)}`);
      if (!failed) { failed = true; this.liveValidity.fire(); }
    };
    const transportFailure = (error: unknown) => {
      if (disposed) return;
      reportFailure(error);
      this.stopLive();
    };
    this.liveSession = { dispose: () => {
      disposed = true;
      for (const subscription of subscriptions) subscription.dispose();
      process?.dispose();
    } };
    const relevant = (document: vscode.TextDocument) => document.uri.scheme === "file"
      && containsPath(project.root, document.fileName) && !containsPath(this.outputRoot, document.fileName)
      && !relative(project.root, document.fileName).split(sep).includes(".git");
    const publish = async (event: WatchEvent, current: () => boolean, nativeRun: string) => {
      if (!name && current() && !disposed && event.document_catalog?.length) {
        name = event.state === "current" ? event.documents[0]?.qualified_name : event.document_catalog[0].qualified_name;
        if (name) this.preview.selectDocument(project.root, name);
      }
      if (event.document_catalog && current() && !disposed
        && (this.catalogs.get(project.root)?.key !== this.catalogKey(installation.path, project)
          || JSON.stringify(this.catalogs.get(project.root)?.documents) !== JSON.stringify(event.document_catalog))) {
        this.catalogs.get(project.root)?.abort?.abort();
        this.catalogs.set(project.root, { key: this.catalogKey(installation.path, project), documents: event.document_catalog });
        this.showCatalog(project.root);
        this.liveValidity.fire();
      }
      if (event.state === "building" || event.state === "superseded") {
        this.preview.setLiveStatus("Updating PDF…");
        return;
      }
      if (event.state === "failed") {
        reportFailure(event.diagnostics.find(item => item.severity === "error")?.message ?? "Document generation failed");
        return;
      }
      if (event.state !== "current") return;
      if (!name) throw new Error("Doc42 did not select a document.");
      const selectedName = name;
      const warnings = event.diagnostics.filter(item => item.severity === "warning").length;
      const manifest = { documents: event.documents, errors: event.diagnostics.filter(item => item.severity === "error").length, warnings };
      const built = await readBuiltPdfs({ stdout: JSON.stringify(manifest), stderr: "", exitCode: 0 }, project.root, nativeRun, [selectedName]);
      if (!current() || disposed) return;
      const run = await mkdtemp(join(this.outputRoot, "build-"));
      const document = built.documents[0];
      const file = join(run, basename(document.file));
      try {
        await copyFile(document.file, file);
        if (!current() || disposed) { await rm(run, { recursive: true, force: true }); return; }
      } catch (error) {
        await rm(run, { recursive: true, force: true }).catch(() => {});
        throw error;
      }
      this.liveOutputs.push(run);
      this.preview.update({ file, title: doc42DocumentLabel(document), project: project.root, name: selectedName, sources: document.sources },
        warnings ? `Current · ${warnings} warning(s)` : "Current · live edits");
      this.cleanLiveOutputs();
      if (failed) { failed = false; this.liveValidity.fire(); }
    };
    void (async () => {
      await mkdir(this.outputRoot, { recursive: true });
      const run = await mkdtemp(join(this.outputRoot, "watch-"));
      if (disposed) { await rm(run, { recursive: true, force: true }); return; }
      process = new Doc42EditorProcess(installation.path,
        ["watch", ...this.modelArgs(project), ...(name ? ["--doc", name] : []), "--out", run, "--editor"], project.root, {
          document: installation.documentSelection ? () => name : undefined,
          files: () => {
            const files = vscode.workspace.textDocuments.filter(document => document.isDirty && relevant(document))
              .map(document => ({ path: document.fileName, text: document.getText() }));
            dirtyPaths = new Set(files.map(file => file.path));
            return files;
          },
          updating: () => this.preview.setLiveStatus("Updating PDF…"),
          event: (event, current) => { void publish(event, current, run).catch(error => { if (current()) reportFailure(error); }); },
          failed: transportFailure,
          closed: () => { void rm(run, { recursive: true, force: true }).catch(() => {}); },
        });
      const request = (document: vscode.TextDocument) => {
        // Clean editor focus/open events do not change the snapshot. A formerly dirty
        // document still needs a replacement snapshot when saved, undone or closed.
        if (relevant(document) && (document.isDirty || dirtyPaths.has(document.fileName))) process?.request();
      };
      subscriptions.push(
        vscode.workspace.onDidChangeTextDocument(event => request(event.document)),
        vscode.workspace.onDidSaveTextDocument(request),
        vscode.workspace.onDidOpenTextDocument(request),
        vscode.workspace.onDidCloseTextDocument(request),
        vscode.workspace.onDidChangeWorkspaceFolders(() => {
          if (!this.folders.some(folder => folder.uri.fsPath === project.root)) {
            this.stopLive();
            this.preview.setLiveStatus("Stale · Project folder is no longer open");
          }
        }),
        vscode.workspace.onDidChangeConfiguration(event => {
          const folder = this.folders.find(item => item.uri.fsPath === project.root);
          if (folder && (event.affectsConfiguration("spec42.libraryPaths", folder.uri) || event.affectsConfiguration("spec42.doc42.libraryPaths", folder.uri))) {
            this.startNative(this.project(folder), name, installation);
          }
        }),
      );
      process.request();
    })().catch(transportFailure);
  }

  private async projectLibraryPaths(root: string, signal: AbortSignal): Promise<string[]> {
    const output = await runDoc42(this.serverCommand, ["project-library-paths", root], { cwd: root, signal, timeout: 5000 });
    if (output.exitCode !== 0) throw new Error(output.stderr.trim() || `Spec42 exited with code ${output.exitCode}.`);
    const paths: unknown = JSON.parse(output.stdout);
    if (!Array.isArray(paths) || !paths.every(path => typeof path === "string" && isAbsolute(path))) {
      throw new Error("Spec42 returned invalid project library paths.");
    }
    return paths;
  }

  private cleanLiveOutputs(): void {
    this.liveOutputs = this.liveOutputs.filter(directory => {
      if (this.preview.retains(directory)) return true;
      void rm(directory, { recursive: true, force: true }).catch(() => {});
      return false;
    });
  }

  dispose(): void {
    this.lifetime.abort();
    this.stopLive();
    this.preview.dispose();
    this.liveValidity.dispose();
  }

  private get supported(): boolean {
    return Boolean(doc42Package) && vscode.env.uiKind === vscode.UIKind.Desktop && !vscode.env.remoteName;
  }

  private get trusted(): boolean {
    return vscode.workspace.isTrusted;
  }

  private get folders(): vscode.WorkspaceFolder[] {
    return (vscode.workspace.workspaceFolders ?? []).filter(folder => folder.uri.scheme === "file");
  }

  private requireTrust(): boolean {
    if (this.trusted) return true;
    void vscode.window.showWarningMessage("Trust this workspace to run Doc42.");
    return false;
  }

  private async find(signal: AbortSignal) {
    signal.throwIfAborted();
    if (this.installation && Date.now() < this.installation.expires) return this.installation.result;
    if (!this.installationRequest) {
      const request = findDoc42(this.storage, this.folders.map(folder => folder.uri.fsPath), this.lifetime.signal);
      this.installationRequest = request;
      void request.then(result => {
        if (this.installationRequest !== request) return;
        this.installation = { result, expires: Date.now() + 60_000 };
        this.installationRequest = undefined;
        this.liveValidity.fire();
      }, () => { if (this.installationRequest === request) this.installationRequest = undefined; });
    }
    const result = await this.installationRequest;
    signal.throwIfAborted();
    return result;
  }

  private async requireInstallation(signal: AbortSignal) {
    const { compatible } = await this.find(signal);
    if (!compatible) throw new Error(`Install Doc42 ${DOC42_VERSION} from ModelApps first.`);
    return compatible;
  }

  private async saveApiToken(): Promise<boolean> {
    const token = (await vscode.window.showInputBox({
      title: "Enter Elan8 API token",
      prompt: "Paste a valid Elan8 API token",
      password: true,
      ignoreFocusOut: true,
      validateInput: value => value.trim() ? undefined : "Enter your Elan8 API token.",
    }))?.trim();
    if (!token) return false;
    let status;
    try {
      status = await this.progress("Verifying Elan8 API token", signal => saveElan8Token(token, signal));
    } catch {
      void vscode.window.showErrorMessage("Could not write to the shared Elan8 API token store.");
      return false;
    }
    if (!status) return false;
    if (status === "invalid" || status === "unverified" || status === "missing") {
      void vscode.window.showErrorMessage(status === "invalid"
        ? "Enter an Elan8 API token that is valid and has not expired."
        : "Could not verify the Elan8 API token. Try again when Elan8 is reachable.");
      return false;
    }
    this.refreshAccess();
    const message = process.env.ELAN8_TOKEN?.trim()
      ? "Elan8 API token saved. Tools in this session use the ELAN8_TOKEN environment variable first."
      : status === "noAccess"
        ? "Elan8 API token saved. Elan8 could not issue a new license for its account."
        : "Elan8 API token saved.";
    void vscode.window.showInformationMessage(message);
    return true;
  }

  private async selectProject(root?: string, onlyWithResults = false): Promise<Project | undefined> {
    const folders = this.folders.filter(folder => !onlyWithResults || this.lastResults(folder.uri.fsPath).length);
    if (root !== undefined) {
      const folder = folders.find(folder => folder.uri.fsPath === root);
      if (!folder) throw new Error("The selected project is no longer available.");
      return this.project(folder);
    }
    if (!folders.length) {
      void vscode.window.showInformationMessage(onlyWithResults
        ? "No generated PDF is available." : "Open the model project folder in VS Code to use Doc42.");
      return;
    }
    const active = vscode.window.activeTextEditor?.document.uri;
    const activeFolder = active && vscode.workspace.getWorkspaceFolder(active);
    const folder = folders.find(item => item.uri.toString() === activeFolder?.uri.toString())
      ?? (folders.length === 1 ? folders[0] : (await vscode.window.showQuickPick(
        folders.map(folder => ({ label: folder.name, description: folder.uri.fsPath, folder })),
        { title: "Choose a Doc42 project folder" },
      ))?.folder);
    return folder && this.project(folder);
  }

  private project(folder: vscode.WorkspaceFolder): Project {
    const root = folder.uri.fsPath;
    const configuration = vscode.workspace.getConfiguration("spec42", folder.uri);
    const libraries = resolveDoc42LibraryPaths(
      root, configuration.get<string[]>("libraryPaths", []), configuration.get<string[] | null>("doc42.libraryPaths", null),
    );
    return { root, libraries };
  }

  private modelArgs(project: Project): string[] {
    return appendLibraryPathArgs([project.root, "--workspace-root", project.root, "--json"], project.libraries);
  }

  private async list(executable: string, project: Project, signal: AbortSignal): Promise<Doc42Document[]> {
    return parseDoc42Json<Doc42Document[]>(await runDoc42(executable, ["list", ...this.modelArgs(project)], {
      cwd: project.root, signal,
    }));
  }

  private loadingItem(label: string): vscode.TreeItem {
    const item = new vscode.TreeItem(label);
    item.iconPath = new vscode.ThemeIcon("loading~spin");
    return item;
  }

  invalidateCatalogs(): void {
    for (const root of this.catalogs.keys()) {
      if (root !== this.nativeCatalogRoot) {
        this.catalogs.get(root)?.abort?.abort();
        this.catalogs.delete(root);
      }
    }
  }

  refreshPreviewCatalog(): void {
    const root = this.preview.project;
    const folder = this.folders.find(folder => folder.uri.fsPath === root);
    const installation = this.installation?.result.compatible;
    if (folder && installation && root !== this.nativeCatalogRoot) this.catalog(installation.path, this.project(folder));
  }

  private catalogKey(executable: string, project: Project): string {
    return JSON.stringify([executable, project.libraries]);
  }

  private showCatalog(root: string): void {
    const catalog = this.catalogs.get(root);
    if (catalog?.documents) this.preview.setDocuments(root, catalog.documents);
  }

  private catalog(executable: string, project: Project): DocumentCatalog {
    const key = this.catalogKey(executable, project);
    const existing = this.catalogs.get(project.root);
    if (existing?.key === key) return existing;
    if (this.nativeCatalogRoot === project.root) return existing ?? { key };
    existing?.abort?.abort();
    const entry: DocumentCatalog = { key };
    const abort = new AbortController();
    entry.abort = abort;
    const signal = AbortSignal.any([abort.signal, this.lifetime.signal]);
    this.catalogs.set(project.root, entry);
    entry.request = (async () => {
      try {
        let documents = await this.list(executable, project, signal);
        if (!documents.length) {
          entry.diagnostics = await this.readCheckReport(executable, project.root, this.modelArgs(project), signal);
          documents = entry.diagnostics.documents;
        }
        entry.documents = documents;
      } catch (error) {
        entry.error = error instanceof Error ? error.message : String(error);
      } finally {
        entry.request = undefined;
        entry.abort = undefined;
        if (this.catalogs.get(project.root) === entry && !this.lifetime.signal.aborted) {
          this.showCatalog(project.root);
          this.liveValidity.fire();
        }
      }
    })();
    return entry;
  }

  private async chooseDocument(executable: string, project: Project, mode: "build" | "check", preview?: "live"): Promise<Selection | undefined> {
    let catalog = this.catalog(executable, project);
    while (catalog.request) {
      const completed = await this.progress("Finding Doc42 documents", async signal => {
        await catalog.request;
        signal.throwIfAborted();
        return true;
      });
      if (!completed) return;
      catalog = this.catalog(executable, project);
    }
    if (catalog.error) throw new Error(catalog.error);
    const documents = catalog.documents;
    if (!documents) return;
    if (!documents.length) {
      if (mode === "check") {
        const report = await this.check(executable, project.root, this.modelArgs(project));
        if (!report) return;
        if (report.diagnostics.length) {
          await this.showDiagnostics(report);
          return;
        }
      }
      await this.showAddDocumentGuide();
      return;
    }
    if (preview === "live") return { name: documents[0].qualified_name };
    const items = documents.map(document => ({
      label: doc42DocumentLabel(document),
      description: this.documentDetails(document),
      detail: document.qualified_name,
      selection: { name: document.qualified_name } as Selection,
    }));
    if (mode === "build" && !preview) {
      items.unshift({ label: "Generate All", description: "", detail: "", selection: "all" });
    }
    return (await vscode.window.showQuickPick(items, {
      title: mode === "build" ? "Generate Doc42 PDFs" : "Check a Doc42 document",
      matchOnDetail: true,
    }))?.selection;
  }

  private documentDetails(document: Doc42Document): string {
    return [document.number, document.revision && `rev ${document.revision}`].filter(Boolean).join(" · ");
  }

  private async showAddDocumentGuide(): Promise<void> {
    const action = await vscode.window.showInformationMessage("No Doc42 documents found.", "Add a Doc42 document…");
    if (action) await vscode.commands.executeCommand(command.addDocumentGuide);
  }

  private async saveProjectEdits(project: Project): Promise<boolean> {
    const dirty = vscode.workspace.textDocuments.filter(document => document.isDirty && document.uri.scheme === "file"
      && [project.root, ...project.libraries].some(root => containsPath(root, document.uri.fsPath)));
    if (!dirty.length) return true;
    const action = await vscode.window.showWarningMessage(
      "Doc42 uses saved files. Save changes in the selected project and its configured libraries?",
      { modal: true }, "Save and Continue",
    );
    if (!action) return false;
    for (const document of dirty) {
      if (!await document.save()) throw new Error(`Could not save ${basename(document.uri.fsPath)}.`);
    }
    return true;
  }

  private check(executable: string, cwd: string, args: string[]) {
    return this.progress("Checking Doc42 inputs", signal => this.readCheckReport(executable, cwd, args, signal));
  }

  private async readCheckReport(executable: string, cwd: string, args: string[], signal: AbortSignal): Promise<CheckReport> {
    return parseDoc42Json<CheckReport>(await runDoc42(executable, ["check", ...args], { cwd, signal }), [0, 1]);
  }

  private async showDiagnostics(report: CheckReport): Promise<void> {
    if (!report.diagnostics.length) {
      void vscode.window.showInformationMessage("Doc42 check passed.");
      return;
    }
    const result = await vscode.window.showQuickPick(report.diagnostics.map(diagnostic => ({
      label: diagnostic.message,
      description: `${diagnostic.severity} · ${diagnostic.code}`,
      detail: diagnostic.location ? `${vscode.Uri.parse(diagnostic.location.uri).fsPath}:${diagnostic.location.line + 1}` : undefined,
      diagnostic,
    })), { title: `Doc42 check · ${report.errors} errors, ${report.warnings} warnings`, matchOnDescription: true, matchOnDetail: true });
    const location = result?.diagnostic.location;
    if (!location) return;
    const uri = vscode.Uri.parse(location.uri);
    if (uri.scheme === "file") {
      const point = new vscode.Position(location.line, location.column);
      await vscode.window.showTextDocument(uri, { selection: new vscode.Range(point, point) });
    }
  }

  private async generate(
    executable: string, project: Project, args: string[], names: string[], report: CheckReport, signal: AbortSignal,
  ): Promise<Doc42Result[]> {
    const { run, results, warnings } = await this.buildPdfs(executable, project, args, names, signal);
    let published = false;
    try {
      signal.throwIfAborted();
      const previous = this.lastResults(project.root);
      await this.context.workspaceState.update(this.resultKey(project.root), results);
      published = true;
      // Both older single-PDF results and the current batch format own one build directory.
      if (previous.length) {
        this.preview.invalidate(previous.map(result => result.file));
        await rm(dirname(previous[0].file), { recursive: true, force: true }).catch(() => {});
      }
      if (warnings > 0) {
        void vscode.window.showWarningMessage(
          `Doc42 generated ${results.length} PDF(s) with ${warnings} warning(s).`, "Show check results",
        ).then(action => {
          if (action) void this.exclusive(() => this.showDiagnostics(report));
        });
      }
      return results;
    } finally {
      if (!published) await rm(run, { recursive: true, force: true }).catch(() => {});
    }
  }

  private async buildPdfs(
    executable: string, project: Project, args: string[], names: string[], signal: AbortSignal,
  ): Promise<BuiltPdfs> {
    await mkdir(this.outputRoot, { recursive: true });
    const run = await mkdtemp(join(this.outputRoot, "build-"));
    try {
      const output = await runDoc42(executable, ["build", ...args, "--out", run], { cwd: project.root, signal });
      const built = await readBuiltPdfs(output, project.root, run, names);
      signal.throwIfAborted();
      const results = built.documents.map(document => ({
        file: document.file, title: doc42DocumentLabel(document), project: project.root, name: document.qualified_name, sources: document.sources,
      }));
      return { run, results, warnings: built.warnings };
    } catch (error) {
      await rm(run, { recursive: true, force: true }).catch(() => {});
      throw error;
    }
  }

  private resultKey(project: string): string {
    return `doc42.lastPdf:${project}`;
  }

  private lastResults(project: string): Doc42Result[] {
    const saved = this.context.workspaceState.get<Doc42Result | Doc42Result[]>(this.resultKey(project));
    const results = Array.isArray(saved) ? saved : saved ? [saved] : [];
    return results.filter(result => result.project === project && dirname(dirname(result.file)) === this.outputRoot
      && basename(dirname(result.file)).startsWith("build-"));
  }

  private async exclusive(run: () => Promise<void>): Promise<void> {
    if (this.busy) {
      void vscode.window.showInformationMessage("Doc42 is already working.");
      return;
    }
    this.busy = true;
    try {
      await run();
    } catch (error) {
      if (!this.lifetime.signal.aborted) {
        void vscode.window.showErrorMessage(`Doc42: ${error instanceof Error ? error.message : String(error)}`);
      }
    } finally {
      this.busy = false;
    }
  }

  private progress<T>(
    title: string, run: (signal: AbortSignal, progress: vscode.Progress<{ message?: string }>) => Promise<T>,
  ): Thenable<T | undefined> {
    return vscode.window.withProgress({ location: vscode.ProgressLocation.Notification, title, cancellable: true },
      async (progress, token) => {
        const operation = new AbortController();
        const cancellation = token.onCancellationRequested(() => operation.abort());
        if (token.isCancellationRequested) operation.abort();
        const signal = AbortSignal.any([operation.signal, this.lifetime.signal]);
        try {
          signal.throwIfAborted();
          return await run(signal, progress);
        } catch (error) {
          if (!signal.aborted) throw error;
          return undefined;
        } finally {
          cancellation.dispose();
        }
      },
    );
  }
}
