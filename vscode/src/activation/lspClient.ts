import { ANALYSIS_STATUS_CHANGED_METHOD } from "../generated/editor-status";
import { analysisRequestMiddleware } from "./pendingAnalysis";
import { MODEL_DOCUMENT_SELECTOR } from "./lspDocumentSelector";
import * as fs from "fs";
import * as path from "path";
import * as vscode from "vscode";
import {
  CloseAction,
  ErrorAction,
  ErrorHandler,
  LanguageClient,
  LanguageClientOptions,
  RevealOutputChannelOn,
  ServerOptions,
  State,
  TransportKind,
} from "vscode-languageclient/node";
import { getOutputChannel, log, logError, logStartupEvent, showChannel } from "../logger";
import { registerSpec42LmTools } from "../lmTools/spec42LmTools";
import { runSpec42Json } from "../lmTools/spec42Cli";
import type { SysandStatusViewModel } from "../library/libraryStatusViewModel";
import { LspModelProvider } from "../providers/lspModelProvider";
import { notifyWorkspaceLifecycleChanged } from "./workspaceLifecycle";
import {
  getConfigBoolean,
  getConfigString,
  getConfigStringArray,
  getDisabledLibraries,
  getKparLibraryPathOverrides,
  isDefaultServerPath,
} from "./configBridge";
import {
  getServerHealthDetail,
  getServerHealthState,
  setServerHealth,
  updateStatusBar,
} from "./statusBar";

type RawSysandStatus = {
  installed?: boolean;
  version?: string | null;
  executablePath?: string | null;
  projectRoot?: string | null;
  manifestPresent?: boolean;
  lockPresent?: boolean;
  dependencyRoots?: string[];
  warnings?: string[];
};

export type LspClientHandles = {
  client: LanguageClient;
  lspModelProvider: LspModelProvider;
  clientReadyPromise: Promise<void>;
  serverCommand: string;
  libraryPaths: string[];
  missingLibraryPaths: string[];
  workspaceRoot: string;
  readSysandStatus: () => Promise<SysandStatusViewModel>;
};

let client: LanguageClient | undefined;
let languageClientReady = false;
let restartCount = 0;
let manualStopInProgress = false;
let restartInProgress = false;
let restartPromise: Promise<void> | undefined;
let crashDialogShown = false;
let lspModelProvider: LspModelProvider | undefined;
let activeClientReadyPromise: Promise<void> | undefined;

export function isLanguageClientReady(): boolean {
  return languageClientReady;
}

export function getLanguageClient(): LanguageClient | undefined {
  return client;
}

export function getLspModelProvider(): LspModelProvider | undefined {
  return lspModelProvider;
}

async function showServerIssue(
  message: string,
  level: "warning" | "error"
): Promise<void> {
  const actions = ["Show Output", "Restart Server"];
  const selection =
    level === "error"
      ? await vscode.window.showErrorMessage(message, ...actions)
      : await vscode.window.showWarningMessage(message, ...actions);
  if (selection === "Show Output") {
    showChannel();
  } else if (selection === "Restart Server") {
    await vscode.commands.executeCommand("sysml.restartServer");
  }
}

function getBundledServerCommand(extensionPath: string): string {
  const platform = process.platform;
  const arch = process.arch;
  const binaryName = platform === "win32" ? "spec42.exe" : "spec42";
  const bundledPath = path.join(
    extensionPath,
    "server",
    `${platform}-${arch}`,
    binaryName
  );
  if (fs.existsSync(bundledPath)) {
    return bundledPath;
  }
  return "spec42";
}

function getDevelopmentServerSource(
  extensionPath: string,
  workspaceRoot: string
): string | undefined {
  const candidates = [
    path.resolve(
      extensionPath,
      "..",
      "target",
      "debug",
      process.platform === "win32" ? "spec42.exe" : "spec42"
    ),
    path.resolve(
      workspaceRoot || ".",
      "target",
      "debug",
      process.platform === "win32" ? "spec42.exe" : "spec42"
    ),
  ];
  return candidates.find((candidate) => fs.existsSync(candidate));
}

function prepareDevelopmentServerCommand(
  extensionPath: string,
  workspaceRoot: string,
  storagePath: string
): string | undefined {
  const source = getDevelopmentServerSource(extensionPath, workspaceRoot);
  if (!source) {
    return undefined;
  }
  try {
    fs.mkdirSync(storagePath, { recursive: true });
    const ext = process.platform === "win32" ? ".exe" : "";
    const staged = path.join(storagePath, `spec42-dev${ext}`);
    fs.copyFileSync(source, staged);
    return staged;
  } catch (err) {
    logError("Failed to stage development server binary", err);
    return source;
  }
}

function resolveServerCommand(
  context: vscode.ExtensionContext,
  workspaceRoot: string,
  serverPath: string | undefined
): { serverCommand: string; devServerCommand: string | undefined } {
  const devServerCommand =
    context.extensionMode === vscode.ExtensionMode.Development
      ? prepareDevelopmentServerCommand(
          context.extensionPath,
          workspaceRoot,
          path.join(context.globalStorageUri.fsPath, "dev-server")
        )
      : undefined;

  let serverCommand: string;
  if (devServerCommand && (!serverPath || isDefaultServerPath(serverPath))) {
    serverCommand = devServerCommand;
  } else if (!serverPath || isDefaultServerPath(serverPath)) {
    serverCommand = getBundledServerCommand(context.extensionPath);
  } else if (path.isAbsolute(serverPath) || path.win32.isAbsolute(serverPath)) {
    serverCommand = serverPath;
  } else {
    serverCommand = path.resolve(workspaceRoot, serverPath);
  }

  if (
    process.platform === "win32" &&
    !fs.existsSync(serverCommand) &&
    !serverCommand.endsWith(".exe")
  ) {
    const withExe = `${serverCommand}.exe`;
    if (fs.existsSync(withExe)) {
      serverCommand = withExe;
    }
  }

  return { serverCommand, devServerCommand };
}

function normalizeSysandStatus(
  status: RawSysandStatus | undefined
): SysandStatusViewModel {
  return {
    installed: !!status?.installed,
    executablePath: status?.executablePath ?? undefined,
    version: status?.version ?? undefined,
    projectRoot: status?.projectRoot ?? undefined,
    manifestPresent: !!status?.manifestPresent,
    lockPresent: !!status?.lockPresent,
    dependencyRoots: Array.isArray(status?.dependencyRoots)
      ? status.dependencyRoots
      : [],
    warnings: Array.isArray(status?.warnings) ? status.warnings : [],
  };
}

export function startLanguageClient(
  context: vscode.ExtensionContext,
  startupTraceId: string,
  onClientReady: () => void,
  logStartupPhase: (phase: string, extra?: Record<string, unknown>) => void,
  logPerf?: (event: string, extra?: Record<string, unknown>) => void
): LspClientHandles {
  const envServerPath = (process.env.SPEC42_SERVER_PATH || "").trim();
  const serverPath = envServerPath || getConfigString("serverPath");
  const libraryPathsRaw = getConfigStringArray("libraryPaths") ?? [];
  const workspaceRoot = vscode.workspace.workspaceFolders?.[0]?.uri.fsPath ?? "";
  const customLibraryPaths = libraryPathsRaw.map((p) =>
    path.isAbsolute(p) ? p : path.resolve(workspaceRoot, p)
  );
  const libraryPaths = customLibraryPaths.filter(
    (value, index, all) => all.indexOf(value) === index
  );
  const disabledLibraries = getDisabledLibraries();
  const kparLibraryPathOverridesRaw = getKparLibraryPathOverrides();
  const kparLibraryPathOverrides: Record<string, string> = {};
  for (const [id, rawPath] of Object.entries(kparLibraryPathOverridesRaw)) {
    kparLibraryPathOverrides[id] = path.isAbsolute(rawPath)
      ? rawPath
      : path.resolve(workspaceRoot, rawPath);
  }
  logPerf?.("activate:configResolved", {
    workspaceFolderCount: vscode.workspace.workspaceFolders?.length ?? 0,
    libraryPathCount: libraryPaths.length,
    customLibraryPathCount: customLibraryPaths.length,
    disabledLibraryCount: disabledLibraries.length,
    kparLibraryPathOverrideCount: Object.keys(kparLibraryPathOverrides).length,
  });

  const serverCommandResolutionStartedAt = Date.now();
  const { serverCommand, devServerCommand } = resolveServerCommand(
    context,
    workspaceRoot,
    serverPath
  );

  if (
    serverPath &&
    !isDefaultServerPath(serverPath) &&
    !fs.existsSync(serverCommand)
  ) {
    void showServerIssue(
      `Configured SysML server path does not exist: ${serverCommand}. Startup will likely fail until this is corrected.`,
      "warning"
    );
  }

  const serverArgs = ["lsp"];
  for (const id of disabledLibraries) {
    serverArgs.push("--disable-kpar-library", id);
  }
  for (const [id, resolvedPath] of Object.entries(kparLibraryPathOverrides)) {
    serverArgs.push("--kpar-library-path", `${id}=${resolvedPath}`);
  }
  logPerf?.("activate:serverCommandResolved", {
    totalMs: Date.now() - serverCommandResolutionStartedAt,
    serverCommand,
    serverArgs,
    hasExplicitServerPath: !!serverPath,
    usingDevServer: serverCommand === devServerCommand,
  });
  const missingLibraryPaths = libraryPaths.filter((p) => !fs.existsSync(p));
  if (missingLibraryPaths.length > 0) {
    void showServerIssue(
      `Some SysML library paths do not exist and will be ignored: ${missingLibraryPaths.join(", ")}`,
      "warning"
    );
  }
  const missingKparLibraryPaths = Object.entries(kparLibraryPathOverrides).filter(
    ([, resolvedPath]) => !fs.existsSync(resolvedPath)
  );
  if (missingKparLibraryPaths.length > 0) {
    void showServerIssue(
      `Some spec42.kparLibraryPaths entries do not exist and will be ignored: ${missingKparLibraryPaths
        .map(([id, resolvedPath]) => `${id}=${resolvedPath}`)
        .join(", ")}`,
      "warning"
    );
  }

  const readSysandStatus = async (): Promise<SysandStatusViewModel> => {
    const status = (await runSpec42Json(
      serverCommand,
      ["sysand", "status", "--format", "json"],
      workspaceRoot
    )) as RawSysandStatus;
    return normalizeSysandStatus(status);
  };

  log("Server command:", serverCommand, "args:", serverArgs, "libraryPaths:", libraryPaths);
  registerSpec42LmTools(context, {
    serverCommand,
    workspaceRoot,
    libraryPaths,
  });

  if (getConfigBoolean("debug", false) || process.env.SPEC42_LOG_SERVER_COMMAND === "1") {
    try {
      // eslint-disable-next-line no-console
      console.log("[SysML] Server command:", serverCommand, "args:", serverArgs);
    } catch {
      // ignore
    }
  }

  const errorHandler: ErrorHandler = {
    error: async (error, _message, count) => {
      restartCount = Math.max(restartCount, count ?? 0);
      const detail =
        error instanceof Error ? error.message : String(error ?? "unknown error");
      setServerHealth(context, "degraded", `Connection error: ${detail}`);
      logError("Language client transport error", error);
      if ((count ?? 0) >= 3) {
        await showServerIssue(
          `The SysML language server is unstable (${count} transport errors). Check the SysML output channel for details.`,
          "warning"
        );
      }
      return { action: ErrorAction.Continue, handled: true };
    },
    closed: async () => {
      if (manualStopInProgress || restartInProgress) {
        setServerHealth(context, "starting", "Restarting SysML language server.");
        return { action: CloseAction.DoNotRestart, handled: true };
      }
      const shouldRestart = restartCount < 4;
      if (shouldRestart) {
        restartCount += 1;
        setServerHealth(
          context,
          "restarting",
          `Server process exited unexpectedly. Restart attempt ${restartCount} of 4.`
        );
        await showServerIssue(
          `The SysML language server stopped unexpectedly and will be restarted (attempt ${restartCount} of 4).`,
          "warning"
        );
        return { action: CloseAction.Restart, handled: true };
      }
      setServerHealth(
        context,
        "crashed",
        "Server process exited repeatedly. Automatic restart has been stopped."
      );
      if (!crashDialogShown) {
        crashDialogShown = true;
        await showServerIssue(
          "The SysML language server keeps crashing. Automatic restart has been stopped.",
          "error"
        );
      }
      return { action: CloseAction.DoNotRestart, handled: true };
    },
  };

  const serverOptions: ServerOptions = {
    command: serverCommand,
    args: serverArgs,
    transport: TransportKind.stdio,
  };

  const clientOptions: LanguageClientOptions = {
    middleware: analysisRequestMiddleware,
    documentSelector: MODEL_DOCUMENT_SELECTOR,
    synchronize: {
      configurationSection: ["spec42.inlayHints"],
      fileEvents: [
        vscode.workspace.createFileSystemWatcher("**/*.{sysml,kerml}"),
        vscode.workspace.createFileSystemWatcher("**/{.project.json,spec42.toml,sysand-lock.toml,env.toml}"),
      ],
    },
    initializationOptions: {
      libraryPaths,
      startupTraceId,
      inlayHints: {
        evaluatedValues: getConfigBoolean("inlayHints.evaluatedValues", true),
        implicitTypes: getConfigBoolean("inlayHints.implicitTypes", true),
      },
      codeLens: {
        enabled: false,
      },
      performanceLogging: {
        enabled: getConfigBoolean("performanceLogging.enabled", false),
      },
      semanticTokens: {
        debug: getConfigBoolean("semanticTokens.debug", false),
      },
      diagnostics: {
        includeLibraryPaths: getConfigBoolean("development.diagnoseLibraryPaths", false),
      },
    },
    initializationFailedHandler: (error) => {
      const detail =
        error instanceof Error
          ? error.message
          : String(error ?? "unknown initialization error");
      setServerHealth(context, "crashed", `Initialization failed: ${detail}`);
      logError("Language client initialization failed", error);
      void showServerIssue(
        `Failed to initialize the SysML language server: ${detail}`,
        "error"
      );
      return false;
    },
    errorHandler,
    outputChannel: getOutputChannel(),
    revealOutputChannelOn: RevealOutputChannelOn.Error,
    connectionOptions: {
      maxRestartCount: 4,
    },
  };

  client = new LanguageClient(
    "sysmlLanguageServer",
    "SysML Language Server",
    serverOptions,
    clientOptions
  );

  // tower-lsp's current capability type exposes type hierarchy through experimental.
  // Reuse the language client's standard provider, including its opaque item data handling.
  const hierarchyClient = client;
  client.registerFeature({
    fillClientCapabilities() {},
    initialize(capabilities, documentSelector) {
      if (!capabilities.typeHierarchyProvider &&
          capabilities.experimental?.typeHierarchyProvider === true && documentSelector) {
        hierarchyClient.getFeature("textDocument/prepareTypeHierarchy").register({
          id: "spec42.experimental.typeHierarchy",
          registerOptions: { documentSelector },
        });
      }
    },
    clear() {},
    getState: () => ({ kind: "static" as const }),
  });

  context.subscriptions.push(
    client.onDidChangeState(({ newState }) => {
      if (newState === State.Starting) {
        setServerHealth(context, "starting", "Starting SysML language server.");
      } else if (newState === State.Running) {
        restartCount = 0;
        crashDialogShown = false;
        setServerHealth(context, "ready", "SysML language server is ready.");
        notifyWorkspaceLifecycleChanged();
      } else if (newState === State.Stopped && !manualStopInProgress) {
        setServerHealth(context, "crashed", "SysML language server is stopped.");
      }
    })
  );

  context.subscriptions.push(
    client.onNotification(ANALYSIS_STATUS_CHANGED_METHOD, () => updateStatusBar(context)),
    client.onNotification("spec42/publicationChanged", () => updateStatusBar(context))
  );
  const clientReadyPromise = client.start().then(() => {
      restartCount = 0;
      crashDialogShown = false;
      languageClientReady = true;
      setServerHealth(context, "ready", "SysML language server is ready.");
      notifyWorkspaceLifecycleChanged();
      log("Language client ready, waiting for semantic index before workspace model load");
      logStartupPhase("languageClient:ready");
      onClientReady();
    })
    .catch((error) => {
      const detail =
        error instanceof Error ? error.message : String(error ?? "unknown startup failure");
      languageClientReady = false;
      setServerHealth(context, "crashed", `Startup failed: ${detail}`);
      logError("Language client failed to start", error);
      void showServerIssue(
        `Failed to start the SysML language server: ${detail}`,
        "error"
      );
    });

  activeClientReadyPromise = clientReadyPromise;

  log("Language client started");
  logStartupPhase("languageClient:start");

  lspModelProvider = new LspModelProvider(client, clientReadyPromise);

  return {
    client,
    lspModelProvider,
    clientReadyPromise,
    serverCommand,
    libraryPaths,
    missingLibraryPaths,
    workspaceRoot,
    readSysandStatus,
  };
}

const restartWaitMs = () => (process.env.CI ? 30000 : 15000);

async function delay(ms: number): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, ms));
}

async function waitForClientState(
  languageClient: LanguageClient,
  targetStates: ReadonlySet<State>,
  timeoutMs: number
): Promise<State> {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    const state = languageClient.state;
    if (targetStates.has(state)) {
      return state;
    }
    await delay(100);
  }
  throw new Error(
    `Language client did not reach ${[...targetStates].join("|")} within ${timeoutMs}ms (current: ${languageClient.state})`
  );
}

async function performLanguageClientRestart(
  context: vscode.ExtensionContext,
  handles: Pick<LspClientHandles, "client" | "lspModelProvider">,
  callbacks: {
    onBeforeRestart?: () => void;
    onRestartComplete: () => void;
  }
): Promise<void> {
  if (!handles.client) {
    throw new Error("SysML language server is not running.");
  }

  const stopTimeoutMs = process.env.CI ? 20000 : 10000;
  const waitTimeoutMs = restartWaitMs();

  callbacks.onBeforeRestart?.();
  languageClientReady = false;
  manualStopInProgress = true;
  restartInProgress = true;
  setServerHealth(context, "restarting", "Restarting SysML language server.");

  try {
    if (handles.client.state === State.Starting) {
      await handles.client.start();
    }

    if (handles.client.state === State.Running) {
      await handles.client.stop(stopTimeoutMs);
      await waitForClientState(handles.client, new Set([State.Stopped]), waitTimeoutMs);
    } else if (handles.client.state !== State.Stopped) {
      await waitForClientState(handles.client, new Set([State.Stopped]), waitTimeoutMs);
    }

    restartCount = 0;
    crashDialogShown = false;
    const startPromise = handles.client.start();
    activeClientReadyPromise = startPromise.then(() => undefined);
    await startPromise;
    callbacks.onRestartComplete();
    vscode.window.showInformationMessage("SysML language server restarted.");
  } finally {
    manualStopInProgress = false;
    restartInProgress = false;
  }
}

export function registerRestartServerCommand(
  context: vscode.ExtensionContext,
  handles: Pick<LspClientHandles, "client" | "lspModelProvider">,
  callbacks: {
    onBeforeRestart?: () => void;
    onRestartComplete: () => void;
  }
): void {
  context.subscriptions.push(
    vscode.commands.registerCommand("sysml.restartServer", async () => {
      if (!handles.client) {
        vscode.window.showErrorMessage("SysML language server is not running.");
        return;
      }
      if (restartPromise) {
        return restartPromise;
      }
      restartPromise = (async () => {
        try {
          await performLanguageClientRestart(context, handles, callbacks);
        } catch (e) {
          languageClientReady = false;
          setServerHealth(
            context,
            "crashed",
            `Restart failed: ${e instanceof Error ? e.message : String(e)}`
          );
          logError("restartServer failed", e);
          vscode.window.showErrorMessage(`Failed to restart server: ${e}`);
          throw e;
        }
      })().finally(() => {
        restartPromise = undefined;
      });
      return restartPromise;
    })
  );
}

export function registerLanguageClientDebugCommands(
  context: vscode.ExtensionContext,
  handles: Pick<LspClientHandles, "client">
): void {
  context.subscriptions.push(
    vscode.commands.registerCommand("sysml.debug.waitForLanguageClientReady", async () => {
      if (!handles.client) {
        throw new Error("Language client is not available.");
      }
      if (handles.client.state === State.Running) {
        return;
      }
      if (handles.client.state === State.Starting && activeClientReadyPromise) {
        await activeClientReadyPromise;
        return;
      }
      if (handles.client.state === State.Stopped) {
        const startPromise = handles.client.start();
        activeClientReadyPromise = startPromise.then(() => undefined);
        await startPromise;
        return;
      }
      await waitForClientState(handles.client, new Set([State.Running]), restartWaitMs());
    }),
    vscode.commands.registerCommand("sysml.debug.getExtensionState", () => {
      return {
        serverHealthState: getServerHealthState(),
        serverHealthDetail: getServerHealthDetail(),
      };
    })
  );
}

export function registerServerConfigChangeHandler(
  context: vscode.ExtensionContext,
  lspModelProviderRef: LspModelProvider
): void {
  context.subscriptions.push(
    vscode.workspace.onDidChangeConfiguration((event) => {
      const verboseLoggingChanged =
        event.affectsConfiguration("spec42.logging.verbose") ||
        event.affectsConfiguration("spec42.debug") ||
        event.affectsConfiguration("sysml-language-server.debug");
      const performanceLoggingConfigChanged =
        event.affectsConfiguration("spec42.performanceLogging.enabled") ||
        event.affectsConfiguration("sysml-language-server.performanceLogging.enabled") ||
        event.affectsConfiguration("spec42.semanticTokens.debug") ||
        event.affectsConfiguration("spec42.disabledLibraries") ||
        event.affectsConfiguration("spec42.kparLibraryPaths") ||
        event.affectsConfiguration("spec42.development.diagnoseLibraryPaths");

      if (performanceLoggingConfigChanged) {
        void vscode.window
          .showInformationMessage(
            "A SysML server setting changed. Restart the SysML language server to apply it.",
            "Restart Server"
          )
          .then(async (selection) => {
            if (selection === "Restart Server") {
              await vscode.commands.executeCommand("sysml.restartServer");
            }
          });
      }
    })
  );
}

export function deactivateLanguageClient(): Thenable<void> | undefined {
  languageClientReady = false;
  return client?.stop();
}
