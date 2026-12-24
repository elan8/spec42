import { execFile } from "node:child_process";
import { createHash } from "node:crypto";
import { createReadStream, createWriteStream } from "node:fs";
import { mkdir, mkdtemp, realpath, rename, rm, stat, writeFile } from "node:fs/promises";
import { delimiter, dirname, extname, isAbsolute, join, relative, resolve, sep } from "node:path";
import { Readable, Transform } from "node:stream";
import { pipeline } from "node:stream/promises";
import { ReadableStream } from "node:stream/web";

export const DOC42_VERSION = "0.8.1";
export const DOC42_INSTALL_GUIDE = "https://elan8.github.io/doc42-release/installation";

const releaseUrl = `https://github.com/elan8/doc42-release/releases/download/v${DOC42_VERSION}`;
const packageLimit = 160 * 1024 * 1024;
const executableName = process.platform === "win32" ? "doc42.exe" : "doc42";

export const doc42Package = process.arch !== "x64" ? undefined : {
  win32: `doc42-${DOC42_VERSION}-windows-x64.zip`,
  linux: `doc42-${DOC42_VERSION}-linux-x64.tar.gz`,
}[process.platform as "win32" | "linux"];

export interface Doc42Installation {
  path: string;
  version: string;
  editorProtocol?: true;
  documentCatalog?: true;
  documentSelection?: true;
  defaultDocumentSelection?: true;
}

export interface Doc42Document {
  qualified_name: string;
  title?: string | null;
  subtitle?: string | null;
  number?: string | null;
  revision?: string | null;
  sources?: Doc42SourceMapping[];
}

export interface Doc42SourceMapping {
  provenance: {
    element: { qualified_name: string; short_name?: string };
    source: { path: string; line: number; column: number; end_line?: number; end_column?: number };
  };
  page: number;
  x: number;
  y: number;
}

/** Use the closest rendered occurrence, or the document declaration on unmapped pages. */
export function doc42SourceAt(
  mappings: readonly Doc42SourceMapping[], position: Pick<Doc42SourceMapping, "page" | "x" | "y">, documentName?: string,
): Doc42SourceMapping | undefined {
  const onPage = mappings.filter(mapping => mapping.page === position.page);
  const distance = (mapping: Doc42SourceMapping) => Math.hypot(mapping.x - position.x, mapping.y - position.y);
  if (onPage.length) return onPage.sort((a, b) => distance(a) - distance(b))[0];
  return mappings.find(mapping => mapping.provenance.element.qualified_name === documentName)
    ?? [...mappings].sort((a, b) => Math.abs(a.page - position.page) - Math.abs(b.page - position.page))[0];
}

export function doc42DocumentLabel(document: Doc42Document): string {
  return document.subtitle?.trim() || document.title?.trim() || document.qualified_name;
}

export interface Doc42Diagnostic {
  message: string;
  code: string;
  severity: "error" | "warning" | "information";
  location?: { uri: string; line: number; column: number };
}

interface BuildManifest {
  documents: (Doc42Document & { file: string })[];
  errors: number;
  warnings: number;
}

export interface ProcessResult {
  stdout: string;
  stderr: string;
  exitCode: number;
}

export function containsPath(root: string, file: string): boolean {
  const name = relative(root, file);
  return !isAbsolute(name) && name !== ".." && !name.startsWith(`..${sep}`);
}

export function resolveDoc42LibraryPaths(root: string, editorPaths: string[], doc42Paths: string[] | null): string[] {
  return (doc42Paths ?? editorPaths).filter(path => path.trim().length > 0).map(path => resolve(root, path));
}

export function runDoc42(
  executable: string,
  args: string[],
  options: { cwd?: string; signal?: AbortSignal; timeout?: number } = {},
): Promise<ProcessResult> {
  const { signal, ...processOptions } = options;
  return new Promise((resolve, reject) => {
    signal?.throwIfAborted();
    const child = execFile(executable, args, {
      ...processOptions,
      windowsHide: true,
      maxBuffer: 16 * 1024 * 1024,
    }, (error, stdout, stderr) => {
      signal?.removeEventListener("abort", cancel);
      if (signal?.aborted) {
        reject(signal.reason);
      } else if (error && typeof error.code !== "number") {
        reject(error);
      } else {
        resolve({ stdout, stderr, exitCode: typeof error?.code === "number" ? error.code : 0 });
      }
    });
    const cancel = () => { child.kill(); };
    signal?.addEventListener("abort", cancel, { once: true });
    child.stdin?.on("error", () => {
      // The exit callback reports failures if the process closes stdin early.
    });
    child.stdin?.end();
  });
}

export function parseDoc42Json<T>(result: ProcessResult, acceptedCodes = [0]): T {
  if (!acceptedCodes.includes(result.exitCode)) {
    throw new Error(result.stderr.trim() || `Doc42 exited with code ${result.exitCode}.`);
  }
  return JSON.parse(result.stdout) as T;
}

export async function readBuiltPdfs(output: ProcessResult, root: string, run: string, names: string[]) {
  const manifest = parseDoc42Json<BuildManifest>(output);
  const remaining = new Set(names);
  if (manifest.errors !== 0 || !names.length || manifest.documents.length !== names.length
    || !manifest.documents.every(document => remaining.delete(document.qualified_name)) || remaining.size) {
    throw new Error("Doc42 did not return a successful manifest for the selected documents.");
  }
  const seen = new Set<string>();
  const outputDirectory = await realpath(run);
  const documents = [];
  for (const document of manifest.documents) {
    const file = resolve(root, document.file);
    if (dirname(file) !== run || extname(file).toLowerCase() !== ".pdf") {
      throw new Error("Doc42 returned a PDF path outside the build output or with an invalid extension.");
    }
    const actualFile = await realpath(file);
    if (!containsPath(outputDirectory, actualFile) || seen.has(actualFile) || !(await stat(actualFile)).isFile()) {
      throw new Error("Doc42 returned an invalid or duplicate PDF.");
    }
    seen.add(actualFile);
    documents.push({ ...document, file });
  }
  return { documents, warnings: manifest.warnings };
}

async function readVersion(executable: string, signal: AbortSignal): Promise<string | undefined> {
  try {
    const file = await stat(executable);
    if (!file.isFile()) return undefined;
    const result = await runDoc42(executable, ["--version"], { signal, timeout: 5000 });
    return result.exitCode === 0 ? /^doc42 (\d+\.\d+\.\d+)\s*$/.exec(result.stdout)?.[1] : undefined;
  } catch {
    signal.throwIfAborted();
    return undefined;
  }
}

export async function findDoc42(storage: string, workspaceRoots: string[], signal: AbortSignal) {
  const managed = join(storage, DOC42_VERSION, executableName);
  const external = (process.env.PATH ?? "").split(delimiter)
    .filter(isAbsolute)
    .map(directory => join(directory, executableName))
    .filter(executable => !workspaceRoots.some(root => containsPath(root, executable)));
  let incompatible: Doc42Installation | undefined;
  let legacy: Doc42Installation | undefined;
  for (const executable of new Set([managed, ...external])) {
    signal.throwIfAborted();
    const version = await readVersion(executable, signal);
    if (version === DOC42_VERSION) {
      legacy ??= { path: executable, version };
    } else if (version) {
      try {
        const protocol = parseDoc42Json<{ contract_version?: number; cli_contract_version?: number; document_catalog?: boolean; document_selection?: boolean; default_document_selection?: boolean }>(
          await runDoc42(executable, ["watch", "--editor-protocol"], { signal, timeout: 5000 }));
        if (protocol.contract_version === 1 && protocol.cli_contract_version === 1) {
          return { compatible: { path: executable, version, editorProtocol: true as const,
            documentCatalog: protocol.document_catalog === true ? true as const : undefined,
            documentSelection: protocol.document_selection === true ? true as const : undefined,
            defaultDocumentSelection: protocol.default_document_selection === true ? true as const : undefined }, incompatible };
        }
      } catch {
        signal.throwIfAborted();
      }
    }
    if (version && version !== DOC42_VERSION && !incompatible) incompatible = { path: executable, version };
  }
  return { compatible: legacy, incompatible };
}

export function releaseChecksum(checksums: string, archive: string): string {
  const entries = checksums.split(/\r?\n/)
    .map(line => /^([a-f\d]{64}) [ *](.+)$/i.exec(line))
    .filter(entry => entry?.[2] === archive);
  if (entries.length !== 1) throw new Error(`Expected one published checksum for ${archive}.`);
  return entries[0]![1].toLowerCase();
}

async function download(asset: string, signal: AbortSignal): Promise<Response> {
  const response = await fetch(`${releaseUrl}/${asset}`, {
    signal: AbortSignal.any([signal, AbortSignal.timeout(180_000)]),
  });
  if (!response.ok || !response.body) throw new Error(`Could not download ${asset} (HTTP ${response.status}).`);
  return response;
}

async function extractExecutable(archive: string, signal: AbortSignal): Promise<Buffer> {
  // Stream a single fixed archive member to stdout. The archive never chooses an output path.
  const tar = process.platform === "win32" && process.env.SystemRoot
    ? join(process.env.SystemRoot, "System32", "tar.exe") : "tar";
  return new Promise((resolve, reject) => {
    execFile(tar, ["-xOf", archive, executableName], {
      cwd: dirname(archive),
      encoding: "buffer",
      windowsHide: true,
      maxBuffer: packageLimit,
      signal,
    }, (error, stdout) => {
      if (error) reject(error);
      else resolve(stdout);
    });
  });
}

export async function installDoc42(
  storage: string, signal: AbortSignal, report: (message: string) => void,
): Promise<void> {
  if (!doc42Package) throw new Error("This platform has no managed Doc42 package.");
  await mkdir(storage, { recursive: true });
  const staging = await mkdtemp(join(storage, ".install-"));
  try {
    const archive = join(staging, doc42Package);
    const checksums = await download("SHA256SUMS.txt", signal);
    const expectedHash = releaseChecksum(await checksums.text(), doc42Package);
    const response = await download(doc42Package, signal);
    let received = 0;
    const limitSize = new Transform({
      transform(chunk: Buffer, _encoding, callback) {
        received += chunk.length;
        if (received > packageLimit) callback(new Error("The Doc42 download exceeded the package size limit."));
        else callback(null, chunk);
      },
    });
    await pipeline(
      Readable.fromWeb(response.body as ReadableStream<Uint8Array>),
      limitSize,
      createWriteStream(archive, { flags: "wx" }),
      { signal },
    );
    report("Verifying the release…");
    const hash = createHash("sha256");
    for await (const chunk of createReadStream(archive, { signal })) hash.update(chunk);
    if (hash.digest("hex") !== expectedHash) throw new Error("The Doc42 archive did not match its published checksum.");

    const candidate = join(staging, executableName);
    await writeFile(candidate, await extractExecutable(archive, signal), { flag: "wx", mode: 0o755 });
    if (await readVersion(candidate, signal) !== DOC42_VERSION) {
      throw new Error("The downloaded Doc42 executable could not report the expected version.");
    }
    const destination = join(storage, DOC42_VERSION);
    await mkdir(destination, { recursive: true });
    signal.throwIfAborted();
    const installed = join(destination, executableName);
    try {
      await rename(candidate, installed);
    } catch (error) {
      // Another VS Code window may have finished installing the same release.
      if (await readVersion(installed, signal) !== DOC42_VERSION) throw error;
    }
  } finally {
    await rm(staging, { recursive: true, force: true });
  }
}
