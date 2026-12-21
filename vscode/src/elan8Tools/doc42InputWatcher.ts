import { stat } from "node:fs/promises";
import { dirname, relative, sep } from "node:path";
import * as vscode from "vscode";
import { containsPath } from "./doc42Cli";

/** Watches the saved inputs of one live preview, including external library roots. */
export class Doc42InputWatcher implements vscode.Disposable {
  private readonly projectWatchers: vscode.Disposable[];
  private libraryWatchers: vscode.Disposable[] = [];
  private libraryPaths: string[] = [];
  private key = "";

  constructor(private readonly project: string, private readonly outputRoot: string, private readonly changed: () => void) {
    this.projectWatchers = this.listen(project, "**/*", uri => this.inputChanged(project, uri));
    this.projectWatchers.push(vscode.workspace.onDidSaveTextDocument(document => {
      if (document.uri.scheme === "file" && [this.project, ...this.libraryPaths].some(root => containsPath(root, document.fileName))) {
        this.inputChanged(this.project, document.uri);
      }
    }));
  }

  async update(paths: string[], signal: AbortSignal): Promise<void> {
    const external = [...new Set(paths.filter(root => !containsPath(this.project, root)))].sort();
    const targets = await Promise.all(external.map(async root => {
      // Observe the parent so an external library directory can be removed or created.
      // When ancestors are absent, watch the closest existing parent for the next component.
      let boundary = root;
      while (dirname(boundary) !== boundary && !await stat(dirname(boundary)).then(item => item.isDirectory(), () => false)) {
        boundary = dirname(boundary);
      }
      return { root, boundary, directory: await stat(root).then(item => item.isDirectory(), () => false) };
    }));
    signal.throwIfAborted();
    const key = JSON.stringify(targets);
    if (key === this.key) return;
    const next: vscode.Disposable[] = [];
    for (const { root, boundary, directory } of targets) {
      if (directory) next.push(...this.listen(root, "**/*", uri => this.inputChanged(root, uri)));
      if (dirname(boundary) !== boundary) next.push(...this.listen(dirname(boundary), "*", uri => {
        if (relative(boundary, uri.fsPath) === "") this.changed();
      }));
    }
    for (const watcher of this.libraryWatchers) watcher.dispose();
    this.libraryWatchers = next;
    this.libraryPaths = external;
    this.key = key;
  }

  private inputChanged(root: string, uri: vscode.Uri): void {
    if (!relative(root, uri.fsPath).split(sep).includes(".git") && !containsPath(this.outputRoot, uri.fsPath)) this.changed();
  }

  private listen(root: string, pattern: string, changed: (uri: vscode.Uri) => void): vscode.Disposable[] {
    const watcher = vscode.workspace.createFileSystemWatcher(new vscode.RelativePattern(vscode.Uri.file(root), pattern));
    return [watcher, watcher.onDidCreate(changed), watcher.onDidChange(changed), watcher.onDidDelete(changed)];
  }

  dispose(): void {
    for (const watcher of [...this.projectWatchers, ...this.libraryWatchers]) watcher.dispose();
  }
}
