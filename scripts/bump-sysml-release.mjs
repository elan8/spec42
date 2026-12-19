#!/usr/bin/env node
/**
 * Move Spec42 to another release of the OMG SysML v2 release repository.
 *
 *   node scripts/bump-sysml-release.mjs <tag> [options]
 *
 * One command replaces the hand work of a bump:
 *   1. fetch the release (a git checkout of the tag, cached under .cache);
 *   2. regenerate config/standard-library.json from the release's own library archives;
 *   3. install the archives into the standard-library cache the build embeds;
 *   4. replace the library sources in tests/snapshots/sysml.library, and say which changed;
 *   5. re-vendor the textual BNF and update the production counts it is pinned to;
 *   6. rename the release and the library archives wherever the repository names them;
 *   7. run the generators (VS Code defaults, textual and graphical inventories, docs meta);
 *   8. regenerate every snapshot, and say what changed apart from digests;
 *   9. run the OMG corpus, print what it gained and lost, and re-record its baseline.
 *
 * Nothing is typed by hand; what is left for a person is the report's "review" list and the
 * diff. Run with `--plan` to see steps 1-6 without writing anything.
 *
 * Options:
 *   --plan               report what would change; write nothing, run no build
 *   --release-dir DIR    use this git checkout of the release instead of fetching one
 *   --binary PATH        use this spec42 binary for the corpus instead of building one
 *   --skip-snapshots     skip step 8
 *   --skip-corpus        skip step 9
 *   --report FILE        also write the report to FILE (Markdown)
 *
 * Needs `git`, `node`, and for steps 8-9 a built workspace (`cargo`). Set
 * SPEC42_KPAR_LIBRARY_BUNDLE_DOMAIN as for any local build.
 */
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { execFileSync, spawnSync } from "node:child_process";
import {
  escapeRegExp,
  extractProductions,
  fixtureSource,
  libraryFixtures,
  readJson,
  readKparLibraries,
  releaseLibrarySources,
  releaseMentionFiles,
  renderStandardLibraryConfig,
  repoRoot,
} from "./lib/sysml-release.mjs";
import { baselineFromReport } from "./omg-corpus-baseline.mjs";

const VALUE_OPTIONS = new Set(["--release-dir", "--binary", "--report"]);
const argv = process.argv.slice(2);
const positional = [];
const values = new Map();
const flags = new Set();
for (let index = 0; index < argv.length; index += 1) {
  const arg = argv[index];
  if (VALUE_OPTIONS.has(arg)) {
    if (index + 1 >= argv.length) throw new Error(`${arg} needs a value`);
    values.set(arg, argv[(index += 1)]);
  } else if (arg.startsWith("--")) {
    flags.add(arg);
  } else {
    positional.push(arg);
  }
}
const flag = (name) => flags.has(name);
const option = (name) => values.get(name);
const tag = positional[0];
if (!tag || flag("--help")) {
  console.error(fs.readFileSync(new URL(import.meta.url), "utf8").match(/\/\*\*([\s\S]*?)\*\//u)[1]
    .replace(/^ \* ?/gmu, ""));
  process.exit(tag ? 0 : 2);
}
const plan = flag("--plan");

const report = { changed: [], review: [], notes: [], corpus: [] };
const changed = (what, detail = "") => report.changed.push(detail ? `${what}: ${detail}` : what);
const review = (text) => report.review.push(text);
const note = (text) => report.notes.push(text);

const rel = (file) => path.relative(repoRoot, file).split(path.sep).join("/");
function writeIfChanged(file, content) {
  const before = fs.existsSync(file) ? fs.readFileSync(file, "utf8") : null;
  if (before === content) return false;
  if (!plan) {
    fs.mkdirSync(path.dirname(file), { recursive: true });
    fs.writeFileSync(file, content, "utf8");
  }
  return true;
}
function run(command, commandArgs, options = {}) {
  console.error(`$ ${[command, ...commandArgs].join(" ")}`);
  const result = spawnSync(command, commandArgs, { cwd: repoRoot, stdio: "inherit", ...options });
  if (result.status !== 0) throw new Error(`${command} ${commandArgs.join(" ")} failed (${result.status})`);
}

const configPath = path.join(repoRoot, "config", "standard-library.json");
const config = readJson(configPath);
const oldTag = config.version;
const oldLibraries = new Map(config.projects.map((project) => [project.name, project]));

// 1. The release -------------------------------------------------------------------------------
function acquireRelease() {
  const given = option("--release-dir");
  if (given) return path.resolve(given);
  const dir = path.join(repoRoot, ".cache", `sysml-v2-release-${tag}`);
  if (!fs.existsSync(path.join(dir, ".git"))) {
    fs.mkdirSync(path.dirname(dir), { recursive: true });
    run("git", ["clone", "--depth", "1", "--branch", tag,
      `https://github.com/${config.repo}.git`, dir]);
  }
  return dir;
}
const releaseDir = acquireRelease();
const releaseCommit = execFileSync("git", ["rev-parse", "HEAD"], { cwd: releaseDir }).toString().trim();
const releaseTag = execFileSync("git", ["describe", "--tags", "--exact-match"], { cwd: releaseDir })
  .toString().trim();
if (releaseTag !== tag) throw new Error(`${releaseDir} is at ${releaseTag}, not ${tag}`);
note(`Release ${tag} (${releaseCommit.slice(0, 8)}), previously ${oldTag}.`);

// 2. Library config, from the release's own archives ------------------------------------------
const kparDir = path.join(releaseDir, config.contentPath);
const libraries = readKparLibraries(kparDir);
const knownResources = new Set([...oldLibraries.values()].flatMap((project) => project.resources));
const projects = libraries.map((library) => {
  const previous = oldLibraries.get(library.name);
  if (!previous) {
    throw new Error(`New library "${library.name}" (${library.archive}) has no entry in ` +
      "config/standard-library.json to take its resource URLs from. Add one with its " +
      "`resources`, then run this again.");
  }
  return { archive: library.archive, name: library.name, version: library.version,
    resources: previous.resources };
});
// Keep the existing order: it is the order the catalog lists them in.
const order = [...oldLibraries.keys()];
projects.sort((a, b) => order.indexOf(a.name) - order.indexOf(b.name));
for (const missing of order.filter((name) => !libraries.some((library) => library.name === name))) {
  note(`Library "${missing}" is no longer shipped by ${tag}; it is dropped from the config.`);
}
const unclaimed = new Set(libraries.flatMap((library) => library.usage)
  .filter((resource) => !knownResources.has(resource)));
if (unclaimed.size) {
  note(`${unclaimed.size} usage resource(s) in the archives are claimed by no configured library ` +
    `(a project usage naming one is reported as unresolved): ${[...unclaimed].join(", ")}`);
}
const newConfig = { ...config, version: tag, projects };
if (writeIfChanged(configPath, renderStandardLibraryConfig(newConfig))) {
  changed("config/standard-library.json",
    `${oldTag} -> ${tag}; ${projects.length} libraries (${projects[0].version}, ${projects.at(-1).version})`);
}

// 3. The bundle cache the build embeds ----------------------------------------------------------
const cacheDir = path.join(repoRoot, ".cache", `sysml-stdlib-kpar-${tag}`);
const cacheMissing = libraries.some((library) => !fs.existsSync(path.join(cacheDir, library.archive)));
if (cacheMissing) changed(`.cache/sysml-stdlib-kpar-${tag}`, `${libraries.length} archives`);
if (!plan) {
  fs.mkdirSync(cacheDir, { recursive: true });
  for (const library of libraries) {
    fs.copyFileSync(path.join(kparDir, library.archive), path.join(cacheDir, library.archive));
  }
}

// 4. The checked-in library fixtures -------------------------------------------------------------
{
  const fixtures = libraryFixtures();
  const sources = releaseLibrarySources(releaseDir);
  const updated = [];
  for (const [key, file] of fixtures) {
    const source = sources.get(key);
    if (!source) {
      review(`Fixture ${rel(file)} names library file "${key}", which ${tag} no longer has.`);
      continue;
    }
    const text = fs.readFileSync(file, "utf8");
    const current = fixtureSource(text);
    const next = fs.readFileSync(source, "utf8").replace(/\r\n/g, "\n").replace(/\n+$/u, "");
    // A few fixtures hold an adjusted copy of their library file: spaces for tabs, doc comments
    // re-wrapped, and names that SysML reserves quoted (`'frame'` for `frame`). They are
    // unchanged unless the text itself differs, so compare without whitespace and quotes; a
    // change that only edits whitespace inside a comment is not worth a rewrite.
    const bare = (text) => text.replace(/[\s']+/gu, "");
    if (current.text === next || bare(current.text) === bare(next)) continue;
    updated.push(key);
    writeIfChanged(file, text.slice(0, current.start) + next + text.slice(current.end));
  }
  const unseen = [...sources.keys()].filter((key) => !fixtures.has(key));
  if (updated.length) {
    review("Library fixtures were replaced with the release's text. If `cargo snapshot update` " +
      "reports syntax errors in one, quote the SysML-reserved names the release leaves bare " +
      "(as the neighbouring fixtures do).");
  }
  if (updated.length) changed("library fixtures", `${updated.length} sources changed: ${updated.join(", ")}`);
  if (unseen.length) {
    review(`${unseen.length} library file(s) in ${tag} have no fixture in tests/snapshots/sysml.library: ${unseen.join(", ")}`);
  }
}

// 5. The vendored textual BNF and the pin that counts its productions ---------------------------
{
  const mapPath = path.join(repoRoot, "docs", "reference", "textual-syntax-map.json");
  let mapText = fs.readFileSync(mapPath, "utf8");
  const map = JSON.parse(mapText);
  // Edit the text rather than re-serialize it, so the file's own escaping stays as it is.
  const setPin = (key, value) => {
    const pattern = new RegExp(`("${key}":\\s*)(?:"[^"]*"|\\d+)`, "u");
    if (!pattern.test(mapText)) throw new Error(`textual-syntax-map.json has no pin.${key}`);
    mapText = mapText.replace(pattern, `$1${typeof value === "number" ? value : JSON.stringify(value)}`);
  };
  for (const [grammar, key, countKey] of [["SysML", "sysml_bnf", "sysml_bnf_productions"],
    ["KerML", "kerml_bnf", "kerml_bnf_productions"]]) {
    const upstream = path.join(releaseDir, "bnf", `${grammar}-textual-bnf.kebnf`);
    const vendored = path.join(repoRoot, map.pin[key]);
    // The vendored copies drop the file's trailing blank lines.
    const text = `${fs.readFileSync(upstream, "utf8").replace(/\n+$/u, "")}\n`;
    if (writeIfChanged(vendored, text)) changed(rel(vendored));
    const count = extractProductions(upstream).length;
    if (count !== map.pin[countKey]) {
      changed(`${rel(mapPath)} ${countKey}`, `${map.pin[countKey]} -> ${count}`);
      setPin(countKey, count);
    }
  }
  setPin("release_tag", tag);
  writeIfChanged(mapPath, mapText);
}

// 6. Everywhere else the release or a library archive is named ----------------------------------
{
  const stems = new Map();
  for (const [name, previous] of oldLibraries) {
    const next = projects.find((project) => project.name === name);
    if (next && next.archive !== previous.archive) {
      stems.set(previous.archive.replace(/\.kpar$/u, ""), next.archive.replace(/\.kpar$/u, ""));
    }
  }
  const tagPattern = oldTag === tag ? null
    : new RegExp(String.raw`(?<![\w.])${escapeRegExp(oldTag)}(?![\w]|-\d)`, "gu");
  const oldVersions = [...new Set([...oldLibraries.values()].map((project) => project.version))];
  const constraint = new RegExp(String.raw`versionConstraint["']?\s*[:=]\s*["'](${
    oldVersions.map(escapeRegExp).join("|")})["']`, "u");
  const touched = [];
  for (const file of releaseMentionFiles()) {
    const full = path.join(repoRoot, file);
    let text;
    try {
      const bytes = fs.readFileSync(full);
      if (bytes.length > 4 * 1024 * 1024 || bytes.includes(0)) continue;
      text = bytes.toString("utf8");
    } catch {
      continue;
    }
    let next = text;
    for (const [from, to] of stems) next = next.split(from).join(to);
    if (tagPattern) next = next.replace(tagPattern, tag);
    if (next !== text) {
      touched.push(file);
      writeIfChanged(full, next);
    }
    for (const [index, line] of (tagPattern ? next.split("\n").entries() : [])) {
      if (constraint.test(line)) {
        review(`${file}:${index + 1} pins a library version of ${oldTag} in a versionConstraint.`);
      }
    }
  }
  if (touched.length) changed("files naming the old release or archives", `${touched.length}: ${touched.join(", ")}`);
}

if (plan) {
  printReport();
  process.exit(0);
}

// Renamed archive stems change line lengths in the Rust sources they appear in.
run("cargo", ["fmt", "--all"]);

// 7. Generators ----------------------------------------------------------------------------------
const node = process.execPath;
run(node, ["scripts/sync-standard-library-config.mjs"]);
run(node, ["scripts/generate-textual-syntax-inventory.mjs"]);
run(node, ["scripts/generate-notation-inventory.mjs"], {
  env: { ...process.env, SYSML_V2_RELEASE_DIR: releaseDir } });
run(node, ["scripts/sync-docs-meta.mjs"]);

// 8. Snapshots -----------------------------------------------------------------------------------
if (!flag("--skip-snapshots")) {
  run("cargo", ["snapshot", "update"]);
  const diff = execFileSync("git", ["diff", "-U0", "--", "tests/snapshots", ":!tests/snapshots/sysml.library"],
    { cwd: repoRoot, maxBuffer: 256 * 1024 * 1024 }).toString("utf8");
  const substantive = diff.split("\n").filter((line) => /^[+-][^+-]/u.test(line))
    .filter((line) => !/source-digest|modelDigest|model_digest|blake3:/u.test(line));
  if (substantive.length) {
    review(`${substantive.length} snapshot line(s) changed beyond digests (outside sysml.library). ` +
      "Read `git diff -- tests/snapshots` before committing.");
  } else {
    note("Snapshot changes outside sysml.library are digests only.");
  }
}

// 9. OMG corpus ----------------------------------------------------------------------------------
if (!flag("--skip-corpus")) {
  let binary = option("--binary");
  if (!binary) {
    run("cargo", ["build", "--locked", "-p", "server", "--bin", "spec42"]);
    binary = path.join(process.env.CARGO_TARGET_DIR ?? path.join(repoRoot, "target"), "debug", "spec42");
  }
  const outDir = fs.mkdtempSync(path.join(process.env.TMPDIR ?? "/tmp", "omg-corpus-"));
  run(node, ["scripts/report-omg-corpus.mjs", binary, releaseDir, outDir]);
  const next = readJson(path.join(outDir, "diagnostics.json"));
  const baselinePath = path.join(repoRoot, "config", "omg-corpus-baseline.json");
  const before = readJson(baselinePath);
  const keyOf = (d) => JSON.stringify([d.file, d.severity, d.code, d.range]);
  for (const corpus of before.corpora) {
    const now = next.corpora.find((entry) => entry.corpus === corpus.corpus);
    const count = (list) => list.reduce((map, d) => map.set(keyOf(d), (map.get(keyOf(d)) ?? 0) + 1), new Map());
    const was = count(corpus.diagnostics);
    const is = count(now.diagnostics);
    const gained = [...is].reduce((sum, [key, n]) => sum + Math.max(0, n - (was.get(key) ?? 0)), 0);
    const lost = [...was].reduce((sum, [key, n]) => sum + Math.max(0, n - (is.get(key) ?? 0)), 0);
    report.corpus.push(`${corpus.corpus}: ${corpus.files} -> ${now.files} files, ` +
      `+${gained} / -${lost} diagnostics`);
    if (gained) review(`${corpus.corpus} gained ${gained} diagnostic(s) on ${tag}; triage before recording.`);
  }
  writeIfChanged(baselinePath, `${JSON.stringify(baselineFromReport(next), null, 2)}\n`);
  changed("config/omg-corpus-baseline.json", `${oldTag} -> ${tag}`);
}

printReport();

function printReport() {
  const lines = [`# SysML release bump: ${oldTag} -> ${tag}${plan ? " (plan)" : ""}`, ""];
  const section = (title, items) => {
    if (!items.length) return;
    lines.push(`## ${title}`, "", ...items.map((item) => `- ${item}`), "");
  };
  section("Notes", report.notes);
  section("Changed", report.changed);
  section("OMG corpus (new release vs the previous baseline)", report.corpus);
  section("Review before committing", report.review);
  lines.push(plan ? "Nothing was written." : "Next: review `git diff`, run the local gate, open the PR.", "");
  const text = lines.join("\n");
  console.log(text);
  const out = option("--report");
  if (out) fs.writeFileSync(out, text, "utf8");
}
