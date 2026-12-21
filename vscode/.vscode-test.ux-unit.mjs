import { defineConfig } from "@vscode/test-cli";
import path from "path";
import { fileURLToPath } from "url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const vscodeTestVersion = process.env.VSCODE_TEST_VERSION || "1.106.0";
const testOut = process.env.SPEC42_VSCODE_TEST_OUT || "out";

export default defineConfig({
  files: [
    path.join(__dirname, testOut, "test/suite/documentation.test.js"),
    path.join(__dirname, testOut, "test/suite/doc42InputWatcher.test.js"),
    path.join(__dirname, testOut, "test/suite/lspDocumentSelector.test.js"),
    path.join(__dirname, testOut, "test/suite/diagramViewProvider.test.js"),
    path.join(__dirname, testOut, "test/suite/examplesViewProvider.test.js"),
    path.join(__dirname, testOut, "test/suite/statusBar.test.js"),
    path.join(__dirname, testOut, "test/suite/pendingAnalysis.test.js"),
    path.join(__dirname, testOut, "test/suite/workspaceDiagnostics.test.js"),
    path.join(__dirname, testOut, "test/suite/featureInspectorViewProvider.test.js"),
    path.join(__dirname, testOut, "test/suite/featureInspectorViewModel.test.js"),
  ],
  extensionDevelopmentPath: __dirname,
  workspaceFolder: path.resolve(__dirname, "testFixture", "workspaces", "ux-unit"),
  version: vscodeTestVersion,
  mocha: {
    timeout: 20000,
    ui: "bdd",
  },
});
