import { spawn, ChildProcessWithoutNullStreams } from "node:child_process";
import { createInterface } from "node:readline";
import { Doc42Diagnostic, Doc42Document } from "./doc42Cli";

export interface EditorFile { path: string; text: string }
export interface WatchEvent {
  contract_version: 1;
  revision: number;
  editor_revision: number;
  published_editor_revision?: number;
  state: "building" | "current" | "draft" | "failed" | "superseded";
  documents: (Doc42Document & { file: string })[];
  document_catalog?: Doc42Document[];
  diagnostics: Doc42Diagnostic[];
}

export function parseWatchEvent(line: string): WatchEvent {
  const event = JSON.parse(line) as WatchEvent;
  if (event.contract_version !== 1 || !Number.isSafeInteger(event.revision)
    || !Number.isSafeInteger(event.editor_revision)
    || !["building", "current", "draft", "failed", "superseded"].includes(event.state)
    || !Array.isArray(event.documents) || !Array.isArray(event.diagnostics)
    || (event.document_catalog !== undefined && (!Array.isArray(event.document_catalog)
      || !event.document_catalog.every(document => typeof document?.qualified_name === "string")))) {
    throw new Error("Doc42 returned an incompatible editor status event.");
  }
  if ((event.state === "current" || event.state === "draft") && event.published_editor_revision !== event.editor_revision) {
    throw new Error("Doc42 returned a PDF for a different editor revision.");
  }
  return event;
}

/** Transport for a local Doc42 watcher. Keep at most one pending editor snapshot under backpressure. */
export class Doc42EditorProcess {
  private readonly child: ChildProcessWithoutNullStreams;
  private revision = 0;
  private sent = 0;
  private attempt = 0;
  private timer?: ReturnType<typeof setTimeout>;
  private blocked = false;
  private disposed = false;
  private stderr = "";

  constructor(executable: string, args: string[], cwd: string, private readonly callbacks: {
    files(): EditorFile[];
    document?(): string | undefined;
    updating(): void;
    event(event: WatchEvent, current: () => boolean): void;
    failed(error: unknown): void;
    closed(): void;
  }) {
    this.child = spawn(executable, args, { cwd, windowsHide: true });
    this.child.stderr.setEncoding("utf8").on("data", chunk => { this.stderr = (this.stderr + chunk).slice(-8192); });
    const lines = createInterface({ input: this.child.stdout });
    lines.on("line", line => {
      if (this.disposed) return;
      try {
        const event = parseWatchEvent(line);
        if (event.editor_revision !== this.revision || event.revision < this.attempt) return;
        this.attempt = event.revision;
        this.callbacks.event(event, () => !this.disposed && event.editor_revision === this.revision && event.revision === this.attempt);
      } catch (error) { this.fail(error); }
    });
    this.child.stdin.on("drain", () => { this.blocked = false; if (!this.timer) this.flush(); });
    this.child.stdin.on("error", error => this.fail(error));
    this.child.on("error", error => this.fail(error));
    this.child.on("close", code => {
      lines.close();
      if (!this.disposed) this.fail(new Error(this.stderr.trim() || `Doc42 watch exited (${code ?? "terminated"}).`));
      this.callbacks.closed();
    });
  }

  request(): void {
    if (this.disposed) return;
    this.revision++;
    this.callbacks.updating();
    clearTimeout(this.timer);
    this.timer = setTimeout(() => { this.timer = undefined; this.flush(); }, 120);
  }

  private flush(): void {
    if (this.disposed || this.blocked || this.sent === this.revision) return;
    this.sent = this.revision;
    try {
      this.blocked = !this.child.stdin.write(JSON.stringify({ contract_version: 1, revision: this.sent,
        files: this.callbacks.files(), document: this.callbacks.document?.() }) + "\n");
    } catch (error) { this.fail(error); }
  }

  private fail(error: unknown): void {
    if (this.disposed) return;
    this.callbacks.failed(error);
    this.dispose();
  }

  dispose(): void {
    if (this.disposed) return;
    this.disposed = true;
    clearTimeout(this.timer);
    this.child.stdin.end();
    this.child.kill();
  }
}
