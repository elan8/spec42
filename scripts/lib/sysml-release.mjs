// Shared helpers for the pinned OMG SysML v2 release: the textual BNF, the library archives,
// the checked-in library fixtures and the files that name the release. Used by
// `generate-textual-syntax-inventory.mjs` and `bump-sysml-release.mjs`; node builtins only.
import fs from "node:fs";
import path from "node:path";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { readZipEntries } from "./simple-zip.mjs";

export const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");

export function readJson(file) {
  return JSON.parse(fs.readFileSync(file, "utf8"));
}

/** The sorted, de-duplicated production names a `.kebnf` grammar file defines. */
export function extractProductions(filePath) {
  const text = fs.readFileSync(filePath, "utf8");
  const names = [];
  for (const line of text.split(/\r?\n/)) {
    if (!line || !/^[A-Za-z]/.test(line)) continue;
    const match = line.match(/^([A-Za-z0-9_]+)/);
    if (!match) continue;
    const rest = line.slice(match[0].length).trimStart();
    if (rest.startsWith("=") || rest.includes(" =")) names.push(match[1]);
  }
  return [...new Set(names)].sort();
}

/**
 * The libraries a release ships as KPAR archives: the archive file name, and the name, version and
 * usage resources its own `.project.json` declares. The release is the source of truth for all
 * three, so the config is generated from it rather than typed.
 */
export function readKparLibraries(kparDir) {
  const files = fs.readdirSync(kparDir).filter((name) => name.endsWith(".kpar")).sort();
  if (files.length === 0) throw new Error(`no .kpar archives in ${kparDir}`);
  return files.map((archive) => {
    const entries = readZipEntries(fs.readFileSync(path.join(kparDir, archive)));
    const manifest = entries.get(".project.json");
    if (!manifest) throw new Error(`${archive} has no .project.json`);
    const project = JSON.parse(manifest.toString("utf8"));
    return {
      archive,
      name: project.name,
      version: project.version,
      usage: (project.usage ?? []).map((entry) => entry.resource),
    };
  });
}

/**
 * Render `config/standard-library.json` the way it is checked in: one project per line, so a
 * regenerated config diffs line by line.
 */
export function renderStandardLibraryConfig(config) {
  const projects = config.projects.map(
    (project) =>
      `    { "archive": ${JSON.stringify(project.archive)}, "name": ${JSON.stringify(project.name)}, ` +
      `"version": ${JSON.stringify(project.version)}, "resources": ${JSON.stringify(project.resources)
        .replace(/","/g, '", "')} }`,
  );
  return [
    "{",
    `  "version": ${JSON.stringify(config.version)},`,
    `  "repo": ${JSON.stringify(config.repo)},`,
    `  "format": ${JSON.stringify(config.format)},`,
    `  "contentPath": ${JSON.stringify(config.contentPath)},`,
    '  "projects": [',
    projects.join(",\n"),
    "  ]",
    "}",
    "",
  ].join("\n");
}

/**
 * The checked-in library fixtures under `tests/snapshots/sysml.library`, keyed by the library file
 * their description names (`Standard Library: Systems Library/Actions`).
 */
export function libraryFixtures(root = repoRoot) {
  const dir = path.join(root, "tests", "snapshots", "sysml.library");
  const fixtures = new Map();
  for (const name of fs.readdirSync(dir).filter((file) => file.endsWith(".md"))) {
    const file = path.join(dir, name);
    const match = fs.readFileSync(file, "utf8").match(/^description=Standard Library: (.*)$/m);
    if (!match) throw new Error(`${file} does not name its library file in its description`);
    fixtures.set(match[1].trim(), file);
  }
  return fixtures;
}

/** The `SOURCE` block of a fixture: its fence language, text and character range. */
export function fixtureSource(text) {
  const match = text.match(/# SOURCE\n~~~(\w+)\n([\s\S]*?)\n~~~\n# /);
  if (!match) throw new Error("fixture has no SOURCE block");
  const start = match.index + `# SOURCE\n~~~${match[1]}\n`.length;
  return { language: match[1], text: match[2], start, end: start + match[2].length };
}

/** Library source files (`.sysml`, `.kerml`) of a release, relative to `sysml.library`. */
export function releaseLibrarySources(releaseDir) {
  const base = path.join(releaseDir, "sysml.library");
  const found = new Map();
  const walk = (dir) => {
    for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
      const full = path.join(dir, entry.name);
      if (entry.isDirectory()) walk(full);
      else if (/\.(sysml|kerml)$/u.test(entry.name)) {
        const relative = path.relative(base, full).split(path.sep).join("/");
        found.set(relative.replace(/\.(sysml|kerml)$/u, ""), full);
      }
    }
  };
  walk(base);
  return found;
}

/** Tracked text files, minus the ones that must keep naming older releases. */
export function releaseMentionFiles(root = repoRoot) {
  const excluded = [
    /^CHANGELOG\.md$/u,
    /^tests\/snapshots\//u,
    /^\.cargo\/audit\.toml$/u,
    /^scripts\/(lib\/sysml-release|bump-sysml-release)\.mjs$/u,
    /(^|\/)node_modules\//u,
    /\.(png|jpe?g|gif|ico|woff2?|ttf|kpar|zip|wasm|lock)$/iu,
  ];
  const listed = execFileSync("git", ["ls-files", "-z"], { cwd: root, maxBuffer: 64 * 1024 * 1024 })
    .toString("utf8")
    .split("\0")
    .filter(Boolean);
  return listed.filter((file) => !excluded.some((pattern) => pattern.test(file)));
}

export function escapeRegExp(text) {
  return text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}
