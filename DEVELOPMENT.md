# Development

Guidance for building, testing, and contributing to Spec42.

## User documentation and releases

The [versioned user guide](https://elan8.github.io/spec42/) is built from `docs/user/` and selected
generated reference pages. See [site authoring, preview and release policy](docs-site/README.md).
Update affected user guides before every major or minor release; patch releases also publish a
snapshot. Release preflight checks the site build and links. After publishing, verify that the
separate **Documentation** workflow succeeds and the new version appears in the selector.

### VS Code extension publication

The **Release** workflow builds and smoke-tests a VSIX per supported operating system and
architecture (`linux-x64`, `darwin-x64`, `darwin-arm64`, and `win32-x64`). The VSIXs attached to
the GitHub release are also published to Visual Studio Marketplace and Open VSX using GitHub
OIDC trusted publishing.

One-time setup for `elan8/spec42`:

1. In GitHub repository **Settings > Environments**, create `marketplace-release`. Under deployment
   branches and tags, select only release tags matching `v*`. Protect release tag creation and
   changes to `.github/workflows/release.yml` through repository rules. Leave required reviewers
   unset if automatic publication is desired.
2. In [Visual Studio Marketplace publisher management](https://marketplace.visualstudio.com/manage),
   open publisher `Elan8`, select **Trusted Publishing**, and create a policy with repository owner
   `elan8`, repository `spec42`, workflow `release.yml`, and environment `marketplace-release`.
3. In [Open VSX Trusted Publishers](https://open-vsx.org/user-settings/trusted-publishers), register
   the same repository, workflow and environment for namespace `Elan8`, extension `spec42`. The
   account must have signed the publisher agreement and own the verified namespace. If the extension
   has no active version, publish an existing VSIX manually first and then register its trusted publisher.
4. Merge the workflow changes before creating the next version tag. Push the version tag to run the
   release. The manual workflow can also publish when dispatched from the matching tag. A manual
   dispatch from a branch can create a GitHub release but does not publish to the registries.
5. Confirm that the release and both registry listings have all four target packages. If one registry
   fails, rerun the failed publishing job in GitHub Actions. Existing versions for each platform are
   skipped during retry. The workflow does not require `VSCE_PAT` or `OVSX_PAT` secrets.

See the [Microsoft trusted publishing instructions](https://code.visualstudio.com/api/working-with-extensions/publishing-extension#publish-with-github-actions-and-trusted-publishing)
and [Open VSX trusted publishing instructions](https://blogs.eclipse.org/post/tamas-cservenak/trusted-publishing-open-vsx).

## Architecture

The enduring architecture — which crate is the authority for what, the services consumers work
with, the crate map and the invariants the repository enforces — is [`design.md`](design.md). The
short version:

- `crates/sysml_source` is the source authority: the only crate that reads SysML text from disk,
  admits text as an identified document, or normalises a URI or a line ending.
- `crates/sysml_resolution` is the semantic authority: the only crate that calls the parser, holds
  parsed trees, lowers and resolves, decides diagnostics, computes library closure, and constructs
  and publishes a model. It is the only dependant of the parser and of `sysml_source`.
- `crates/sysml_query` is the facade and the only crate a consumer may name for anything SysML:
  `source`, `syntax`, `library` and `publication` services plus the typed `PublishedModel` queries,
  all obtained from one `Services` value per host process.
- `crates/sysml_diagnostics` owns transport-neutral diagnostic values and the host reporting policy
  over them. It decides nothing semantic.
- `crates/sysml_tokens` projects the facade's syntax token roles onto editor token indices, neutral
  over WASM and LSP hosts.
- `crates/kpar` owns KerML Project Archive (KPAR) read, pack, and validate support.
- `crates/language_service` owns protocol-neutral editor intelligence over typed queries. Hosts map
  its DTOs to LSP, HTTP, or Monaco contracts.
- `crates/library_catalog` owns library provisioning: bundled and managed standard/domain
  libraries, their configuration and data directories, resolved to library roots.
- `crates/workspace` is the batch host: engine, directory snapshots, validation, comparison, schema
  versions.
- `crates/session_actor` is a generic tokio actor over embedder-owned state; it knows nothing about
  SysML and is used by `lsp_server`.
- `crates/lsp_server` owns the LSP/runtime host: document lifecycle, workspace orchestration, LSP
  handlers, validation wiring, DTO assembly, and host adapters.
- `crates/server` (`spec42`) owns the CLI, LSP binary, and thin adapters over `workspace`,
  `library_catalog` and `lsp_server`.
- `generator-plugins` contains the repository-owned Rust WebAssembly generators. Diagram semantics
  enter plugins only through typed queries over the immutable publication.
- `vscode` owns the VS Code client, webviews, tests, packaging, and bundled asset staging. Its
  `diagram-renderer` package owns D3/ELK layout and drawing for generator-produced render products;
  it does not derive model semantics.

New capability lands in this order: implementation in the owning authority, a typed contract in
`sysml_query`, then use from a host. A consumer never computes a SysML answer from source text,
facade data, or names; if the answer is missing, extend the service.

## Language Service Structure

Protocol-neutral editor APIs live in `crates/language_service`.

- `dto.rs`: serde-friendly result types (`SourceLocation`, `HoverResult`, completion/rename/outline DTOs, `TextEditSuggestion`, …) using neutral source spans
- `workspace.rs`: `InMemoryWorkspace` builder and `WorkspaceSnapshot` trait
- `navigation.rs`, `references.rs`, `lookup.rs`, `symbol.rs`: hover, definition, references
- `completion.rs`: context detection, candidate ranking, `complete()`
- `outline.rs`, `workspace_symbols.rs`: document symbols, folding ranges, workspace symbol search
- `rename.rs`, `formatting.rs`, `code_actions.rs`: rename edits, document formatting, neutral quick fixes
- `text.rs`, `keywords.rs`: position/word helpers and keyword hover fallback

`lsp_server::workspace::snapshot` implements `WorkspaceSnapshot` for LSP `ServerState`. Feature modules under `lsp_runtime/features/` delegate to `language_service` and map DTOs to `tower_lsp` types (library-path policy and VS Code commands stay in `lsp_server`).

Headless tests: `crates/language_service/tests/` (`navigation/`, `completion/`, `outline/`, `inmemory_workspace`, `dto_roundtrip`, `dependency_guardrails`).

Protocol-neutral editor intelligence stays in the language-service crate; hosts map its DTOs to LSP/HTTP/Monaco.

## LSP Server Structure

The LSP implementation lives under `crates/lsp_server/src/lsp_runtime`.

- `capabilities.rs`: capability payload construction
- `documents.rs`: initialize, document lifecycle, workspace/library indexing, and configuration changes
- `diagnostics.rs`: parser/runtime orchestration plus mapping semantic diagnostics into LSP diagnostics
- `features/*`: completion, editing, navigation, symbols, formatting, and related LSP requests
- `custom.rs`: `sysml/*` custom method request logic
- `hierarchy.rs`, `navigation.rs`, `references_resolver.rs`, `symbols.rs`: feature helpers
- `mod.rs`: `tower-lsp` trait entrypoint that delegates to the modules above

Diagnostic rules are owned by `sysml_resolution` and read through `sysml_query`; `lsp_server` maps neutral diagnostics at the LSP boundary.

## Building

### Rust server

From the repository root:

```bash
cargo build --release
```

The binary is at `target/release/spec42` (Windows: `target/release/spec42.exe`). Put it on your `PATH` or set the extension setting `spec42.serverPath` to its path. Legacy `sysml-language-server.*` settings are still read for compatibility.

**F5 performance:** Launch Extension uses `target/debug/spec42.exe` by default, which is 3–5× slower on visualization and IBD work. For day-to-day extension development on large workspaces (e.g. power systems), point `spec42.serverPath` at the release binary after `cargo build --release`:

```json
"spec42.serverPath": "c:\\Git\\spec42\\target\\release\\spec42.exe"
```

Performance measurements are local review evidence; shared CI runners are not used as benchmark
gates. See [Performance Checks](#performance-checks) for the reproducible commands.

### Embedded standard library bundle

The `spec42` crate embeds the SysML v2 standard library by default. Builds are deterministic and do not download KPAR archives implicitly.

The pinned standard-library release is defined once in `config/standard-library.json`.
After changing that file, run:

```bash
node scripts/sync-standard-library-config.mjs
```

For normal embedded builds, fetch or place KPAR archives under the unified local cache:

```text
.cache/
  sysml-stdlib-kpar-<version>/     # OMG .kpar files (one per library)
  elan8-domain-libraries-<version>.kpar
```

Refresh the OMG stdlib and managed library archives with:

```bash
bash scripts/fetch-stdlib-bundle.sh
bash scripts/fetch-kpar-libraries-bundle.sh
```

Optional override for a custom stdlib cache directory:

```powershell
$env:SPEC42_STDLIB_KPAR_DIR = 'C:\path\to\sysml-stdlib-kpar-2026-05'
cargo build -p spec42
```

The stdlib fetch script sparse-checkouts `sysml.library.kpar/` at the pinned release tag (not `master`).
Use the `version` and `repo` values from `config/standard-library.json`.

For development checks that do not need the embedded library:

```bash
cargo test --workspace --no-default-features
```

### VS Code extension

```bash
cd vscode
npm install
npm run compile
```

## Authority Pipeline Policy

The workspace has a chain with exactly one dependant per link, and a facade in front of it:

```text
sysml-v2-parser ──► sysml_resolution ──► sysml_query ──► every consumer
source_identity ──► sysml_source ──────┘
```

The parser is pinned in the root `Cargo.toml` as a **git revision**. Four things enforce the
chain, and all of them are meant to stay:

- **`deny.toml`**, checked by `cargo deny check bans` in CI: three `[[bans.deny]]` stanzas ban the
  parser outside `sysml_resolution`, `sysml_resolution` outside `sysml_query`, and `sysml_source`
  outside `sysml_resolution`. This reads the resolved dependency graph (dev-dependencies included),
  so a rename or a transitive path is caught by construction. Only the `bans` check runs; the
  licence and advisory gates are deliberately off.
- **`crates/source_identity/tests/{parser_authority,authority_chain}.rs`**, std-only and below the
  whole chain, cover what the graph cannot see: manifest *shape* (the pin is a bare 40-hex git rev
  with no `version`/`branch`/`tag`/`path`, inherited with `workspace = true`), the `fuzz/` nested
  workspace, both lockfiles, and a repository-local facade under a different package name.
- **`crates/sysml_query/tests/architecture.rs`** pins the exact normal dependency sets of the chain
  crates, the facade, `session_actor`, `library_catalog` and `workspace`, lists every consumer as
  designated, and rejects any parser or graph type in the facade's public API.
- **`crates/sysml_query/tests/syntax_authority.rs`** is the guard for what a dependency graph
  cannot express: a consumer re-answering a syntax question from text. It keeps retired helpers
  deleted, rejects downstream functions that shadow a syntax/library/source query, bans parsed
  trees, strata and AST versions outside the authorities and SysML file reads outside
  `sysml_source`, and flags string probes, comparisons and `matches!` arms against reserved
  keywords, qualified-name fragments, operators and braces. Its exemptions are per file with a
  reason and, where one exists, a predicate; every deferred retirement is recorded in
  `planning/SYNTAX_FOLLOW_UPS.md`.

None of these subsumes another. Run `cargo deny check bans` locally before changing any manifest.

The boundary itself is a compile error, not a convention: a consumer holds a `ParsedSource`
handle whose tree is reachable only inside `sysml_resolution`, so a crate without that dependency
cannot walk, cache, or serialise a parser document even while holding one.

### Updating the parser

1. Change the `rev` in the root `Cargo.toml` `[workspace.dependencies]`, then run
   `cargo update -p 'git+https://github.com/elan8/sysml-v2-parser.git?rev=<old-rev>#sysml-v2-parser@<version>'`.
   The bare `cargo update -p sysml-v2-parser` form is ambiguous whenever more than one identity is
   momentarily resolvable, and it is silent about it -- use the fully qualified spec.
2. `cargo check --workspace --all-targets`, then `cargo test --workspace`. Integration tests live
   in one binary per crate (`tests/integration/main.rs` declaring one module per file): every
   `tests/*.rs` file is its own crate that links the whole stack, and the link step -- not the
   tests -- dominated a rebuild. Add a test as a module of that binary, not as a new file beside it.
3. `cargo snapshot update`, review `git diff -- tests/snapshots`, then `cargo snapshot check`
   (the alias in `.cargo/config.toml` runs the tool in release -- the debug profile is 10-30x
   slower on this workload). The snapshot corpus is the primary end-to-end evidence
   for a parser bump; it is not CI-gated, so the diff review is the gate.
4. Re-verify the entries in `planning/UPSTREAM_PARSER_GAPS.md` against the new revision and remove
   the ones it closes. If the bump changes the keyword vocabulary, update
   `crates/sysml_resolution/src/syntax/keywords.rs` and its pinned count.
5. `cargo tree -i sysml-v2-parser`, `cargo tree -i sysml_resolution` and
   `cargo tree -i sysml_source` must each print a single dependant, and `cargo deny check bans`
   must pass.

To build against a local parser checkout, uncomment the `[patch."https://…"]` block in
`.cargo/config.toml`. The patch key is the git URL -- a `[patch.crates-io]` entry resolves nothing,
because the workspace no longer depends on the published crate. Comment it out again before
producing evidence for a bump; an active patch changes what the graph resolves.

### Updating the OMG SysML release

The release (`config/standard-library.json`) pins the standard library, the vendored textual
BNF, the library fixtures under `tests/snapshots/sysml.library` and the OMG corpus baseline. One
command moves all of them:

```sh
node scripts/bump-sysml-release.mjs 2026-06 --plan   # what would change; writes nothing
node scripts/bump-sysml-release.mjs 2026-06          # do it
```

It fetches the tag, regenerates the library config from the release's own archives, replaces the
library fixtures (reporting which sources changed), re-vendors the BNF and updates the production
counts, renames the release and the archive names wherever the repository mentions them, runs the
generators, `cargo snapshot update` and the OMG corpus, and re-records the corpus baseline. It
prints a report with a **Review before committing** list. What it leaves for a person:

- **A library that is new in the release** has no resource URLs to take over from the config; the
  script stops and says which one to add.
- **Pins on a library version** (`versionConstraint` in a test) are reported, not changed: they
  say what a test means, and the bundled library satisfies a bare pin of the same major version.
- **Snapshot and corpus changes beyond digests** are summarised. Read them: they are the effect of
  the new release on Spec42, and the corpus line says how many diagnostics it gained or lost.
- A fixture that holds a formatted copy of its library file (spaces for tabs, SysML-reserved
  names quoted) is compared ignoring whitespace and quotes, so only real content changes
  rewrite it; a replaced one may need its reserved names quoted again.

Run the local gate afterwards, as for any change (`scripts/minici.sh`). The parser has its own
grammar pin (`docs/conformance-target` there) and is updated separately, above; bump the parser
first when the release changes the grammar. `Rehearse a SysML release` (Actions) runs the same
command with `--plan` against the newest release tag every week, so a bump never starts cold.

### Retiring a string heuristic

A consumer that answers a SysML question from text is exempt in `syntax_authority.rs` only while
`planning/SYNTAX_FOLLOW_UPS.md` records the typed query that retires it. To retire one: add the
query to the syntax service (implementation in `sysml_resolution::syntax`, contract in
`sysml_query::syntax`), migrate the callers, delete the heuristic, remove its exemption, and
remove its planning entry. Never add an exemption without a planning entry.

## Diagnostic quality workflow

- `spec42 check` post-processes diagnostics: deduplication and one root parse error per file (cascades in `relatedInformation`). By default, semantic checks still run on files with parse errors; use `--strict-diagnostics` for the legacy mode that skips semantic checks after a parse error and suppresses shadowed `unresolved_*` warnings.
- Parser-side cascade suppression and dialect-specific codes come from `sysml-v2-parser`; reporting policy lives in `sysml_diagnostics`.
- Corpus regression: set `MBSE_VACUUM_EXAMPLE_DIR` to a checkout of the public vacuum-cleaner example and run `cargo test -p lsp_server --test lsp_integration mbse_vacuum -- --ignored`.

## Workspace indexing limits

Large repositories may truncate file discovery per folder pattern. The VS Code setting `spec42.workspace.maxFilesPerPattern` (default in `vscode/package.json`) caps how many `.sysml` / `.kerml` files are indexed per glob pass. When truncation applies, go-to-definition and workspace symbols may be incomplete for files that were not indexed.

- **User docs:** [docs/user/TROUBLESHOOTING.md](docs/user/TROUBLESHOOTING.md) (increase the cap for large repos).
- **Fixture:** [vscode/testFixture/workspaces/large-workspace](vscode/testFixture/workspaces/large-workspace) sets `maxFilesPerPattern: 2` for manual truncation testing.
- **Integration:** `crates/lsp_server/tests/integration/workspace.rs` (large-workspace / perf paths pass a higher cap via LSP `initializationOptions`).

## Running Tests

Spec42 uses two Rust integration layers in CI:

| Layer | Scope | Typical runtime |
| --- | --- | --- |
| **Core (fast path)** | Workspace crates except slow `spec42` integration binaries; `spec42` unit tests; `multi_file_check` | Minutes |
| **Agent CLI surfaces** | CLI agent-tool integration tests on real fixtures | Several minutes (stdlib materialization) |

### Rust (core, fast path)

Run the local pre-push checks with `bash scripts/minici.sh`, or select a suite such as
`bash scripts/minici.sh tests-server`. On native Windows, miniCI explicitly skips the libfuzzer
seed-corpus step because its `no_main` binaries fail to link with MSVC (`LNK1561`). Server tests,
standard-library ratchets, and the remaining suites still run. Linux CI retains the fuzz check;
WSL with a Linux Rust toolchain runs it too.

The default run and the `lint` suite omit the full Rustdoc build. Run
`bash scripts/minici.sh docs` explicitly to check workspace API documentation with warnings denied.
This suite uses one build job to avoid parallel Rustdoc output contention. CI runs it as a separate
required job through the `Rust core checks` aggregator. Generated-document freshness checks remain
part of `lint` and the default local run.

```bash
cargo test --workspace --exclude server
cargo test -p server --lib
cargo test -p server --test integration multi_file_check
cargo clippy --workspace --all-targets -- -D warnings
```

All default workspace tests:

```bash
cargo test --workspace
```

Without embedded stdlib:

```bash
cargo test --workspace --no-default-features
```

### Rust (agent CLI surfaces)

CLI agent-tool tests share the same `perform_*` engine and KitchenTimer fixtures. They are **`#[ignore]` by default** so plain `cargo test` stays fast; run them with `--include-ignored` when changing `crates/server` agent CLI code:

```bash
cargo test -p server --test integration cli_ai_tools -- --include-ignored
cargo test -p server --test integration kitchen_timer_check -- --include-ignored
```

| Integration test | Surface |
| --- | --- |
| `cli_ai_tools` | CLI JSON output for `explain-diagnostic` / `model-export` |
| `kitchen_timer_check` | `perform_check` smoke on bundled example |
| `kpar_stdlib_embed_smoke` | Embedded OMG KPAR stdlib resolves `ScalarValues::Real` |
| `multi_file_check` | Multi-file workspace import smoke |

CI runs core and agent CLI layers as separate jobs (see `.github/workflows/ci.yml`).

Focused LSP integration tests:

```bash
cargo test -p lsp_server --test lsp_integration -- --test-threads=1
```

The LSP integration test modules live under `crates/lsp_server/tests/integration/`. Use
`harness::TestSession` for new tests to avoid duplicated initialize/open/request boilerplate.
The harness terminates and waits for every spawned server on exit, including test panics.
Synthetic file URIs use `file:///c:/spec42-lsp-tests/`: the drive-qualified path is valid on
Windows and remains an absolute path on Unix. For real files, use `Url::from_file_path` and
compare returned identities with the facade's `source::normalize_uri`.
Run one Cargo invocation at a time per target directory to avoid Windows executable locks.

### SysML v2 validation suite

The full validation suite over the official SysML v2 Release is ignored by default and informational in CI. To run it locally:

```bash
git clone --depth 1 https://github.com/Systems-Modeling/SysML-v2-Release.git sysml-v2-release
SYSML_V2_RELEASE_DIR=$PWD/sysml-v2-release cargo test -p lsp_server --test lsp_integration lsp_workspace_scan_sysml_release -- --nocapture
```

If `SYSML_V2_RELEASE_DIR` is not set or does not contain the expected validation directory, the test returns early without failing.

### VS Code

Use Node.js 22.12 or newer (CI uses Node.js 24). Regenerate npm lockfiles with npm 11;
npm 10 can fail while resolving Vitest's optional peer dependencies. Install the resulting
lockfiles with `npm ci` in both `vscode/diagram-renderer` and `vscode` before compiling.

The extension's `glob` and `minimatch` overrides select patched releases while upstream
dependency ranges still require vulnerable major versions. Keep the packaging and test tools
on versions using the named-export APIs; the language client uses the `Minimatch` constructor.
Remove these overrides when upstream ranges admit patched versions. Verify editor workflows,
test discovery, coverage and VSIX packaging when changing this dependency group.

```bash
cd vscode
npm install
npm run compile
npm test
```

Extension tests run inside a downloaded VS Code instance. Tests that require the language server only assert fully when `spec42` is on `PATH` or `SPEC42_SERVER_PATH` points to the in-repo binary. In CI, the server is built and added to the environment before `npm test`.

Useful focused suites:

```bash
npm run test:multi-file          # multi-file workspace smoke
npm run test:ux-unit             # status bar and examples provider
npm run test:library-unit        # library status view model
```

Default `npm test` (`.vscode-test.mjs`) runs the extension smoke and editor integration suites.

### VS Code smoke troubleshooting

- **`Server process exited with code 0` in the SysML output channel** is normal during an intentional `sysml.restartServer` stop. It does not by itself indicate failure.
- Look instead for **`restartServer failed`**, **`extension server crashed`**, or a **`waitFor` timeout** in the test host console (`[spec42-test][...]` lines when `SPEC42_TEST_DEBUG=1`).
- CI sets `SPEC42_SERVER_PATH` for smoke runs; test fixtures should not hardcode machine-specific `spec42.serverPath` values.

### Packaging Checks

```bash
cd vscode
npm run package
```

The package prepublish hook builds and stages the repository-owned diagram Wasm generator, stages
the example and domain-library content, and then compiles the extension. Packaging therefore
requires the pinned Rust toolchain and the `wasm32-unknown-unknown` target; the generated Wasm is not
checked into source control.

## Performance Checks

Spec42 emits structured performance logs when `spec42.performanceLogging.enabled` is true.
Performance measurements are gathered locally on controlled hardware and reviewed with the change;
they are not CI gates.

### Editor notification baseline

Build the optimized normal LSP host with its pinned libraries, then measure single full-text edits and bursts without
writing the edited source file:

```powershell
cargo build --offline --release -p server --bin spec42
python scripts/benchmark-editor.py --server target/release/spec42.exe --server-arg=lsp --profile release --workspace ../sysml-robot-vacuum-cleaner --document ../sysml-robot-vacuum-cleaner/model/Root.sysml --iterations 20 --burst-size 10 --output target/editor-robot-vacuum.json
```

Choose an existing source document in the workspace for `--document`.
Use `--change-kind incremental` to send ordered UTF-16 range edits instead of full-text updates.
For another host, use `--server-arg` for its LSP command-line arguments.
The report keeps raw messages, per-version samples, p50/p95/max, binary/input/configuration hashes,
revision, dirty-tree state, build-profile label and host metadata. Check the profile against the
actual binary build; the runner does not build or download anything.
The normal host's `sysml/libraryStatus` response is retained and must confirm the pinned standard
library is available. Missing-library-context diagnostics fail a representative run. The core test
host intentionally has no libraries by default: use `--allow-missing-libraries` only for explicitly
labelled discovery/negative-control runs, which do not establish representative editor performance.

The #192 probe records edit ingestion separately from version-correlated diagnostic delivery.
By default, each single edit and the final version of each burst must receive matching versioned
`publishDiagnostics` and a publication phase record. Intermediate burst versions without an observed
notification remain `coalesced_or_unobserved`; their diagnostic latency is `null`, never the final
version's latency. `--completion-scope handler` explicitly retains the older handler-only baseline
scope for binaries that predate versioned diagnostic delivery.

Hosts emit `backend:publication` records with a complete `editorVersions` map and model digest, plus
preparation and queue time, construction wall time, canonical parse/lower/resolve/evaluate/index/check
costs, admission and diagnostic fanout. The construction `resolutionTotalMs` contains its
resolve/evaluate/index/check subphases; do not add it to those subphases. `namespaceChecksMs` sums
the namespace checks of documents that may be checked at the same time, so it can exceed `checksMs`;
do not add it to the containing check duration. Missing phase records remain explicit `null` values.

`libraryClosureMs` measures canonical source selection against the immutable admitted library
inventory, including open-library overlays. It is within `preparationMs`, separately from
`sourceParseMs`. Library filesystem inventory preparation belongs to source discovery, not each
editor revision. Restart parity tests compare complete model digests and workspace diagnostic
publications after configuration, import, cross-file and library-file changes.

`backend:startupScanPhases` and `backend:didChangeConfigurationReindex` measure source discovery,
syntax preparation and source admission. `analysisScheduled: true` means that semantic work was
scheduled; it is not a semantic-completion barrier. Use `backend:publication` and exact editor
versions for construction and diagnostic completion. Library-search source preparation runs off
the actor and is guarded by both the configuration epoch and the observed filesystem revision.

On Windows the runner records cumulative process user/kernel CPU time, working set, commit charge
and process-lifetime peaks after receiving each completion. The resource observation has its own
timestamp; it is not synchronized with a semantic phase. Unsupported platforms or counter errors
stay explicit as unavailable. Compare CPU deltas with `resources_before_edits`, rather than treating
the cumulative counters as per-edit CPU time.

Windows can change a background process's execution QoS during a run. If both retained baseline
and candidate binaries slow down under system-managed scheduling, keep those reports and isolate
the effect before attributing it to a code change. `--windows-high-qos` is an explicit measurement
control: it disables execution-speed throttling for the disposable measured child, preserves other
power-policy flags, and records the requested policy's readback. An API failure fails the run;
there is no silent fallback. It changes neither global Windows settings nor normal editor policy.
Compare both binaries under the same explicit policy and retain the system-managed controls.
These controlled diagnostic timings do not establish background-editor performance. Confirm
normal-policy editor behavior separately with the focused native view benchmark below. See
[Windows QoS](https://learn.microsoft.com/en-us/windows/win32/procthread/quality-of-service) and
[the process power-throttling contract](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/ns-processthreadsapi-process_power_throttling_state).

Failed or timed-out runs retain a failed report and stderr; timings from debug runs are
smoke-test evidence only.

### VS Code view refresh

After building the optimized host, run `npm ci` in `vscode/diagram-renderer` and `vscode`, then
`npm run compile` in `vscode`. Use an existing VS Code installation and a workspace with an authored
native view. No benchmark command downloads VS Code or model libraries. For example, from `vscode`:

```powershell
node scripts/benchmark-view-refresh.mjs --code C:/tools/VSCode/Code.exe --server ../target/release/spec42.exe --workspace ../../sysml-robot-vacuum-cleaner --document ../../sysml-robot-vacuum-cleaner/model/Root.sysml --library-input ../.cache/sysml-stdlib-kpar-2026-05 --library-input ../../sysml-domain-libraries/model --output ../target/editor-view-robot.json
```

Supply every admitted external source/archive root with `--library-input`, and the same pinned bundle
environment as the host build. Verify `sysml/libraryStatus` with the normal host and these library
settings before collecting representative measurements. The runner rejects missing-library-context
diagnostics and records byte hashes of the declared inputs, binaries and compiled runner before/after.
Library-input arguments identify evidence; they do not configure server admissions.

Each invocation creates a new isolated profile next to its report, disables auto-save, and leaves
the real model files unchanged. It measures single edits and bursts with the view closed, visible,
then hidden. Defaults collect 20 single edits and 20 bursts of 10 while visible; closed and hidden
states each exercise one single edit and one burst to check that no refresh occurs. Use
`--inactive-iterations 20` for equal workload counts when comparing resource use across states.
The native SysML output log correlates the final editor version's publication digest
with generation, drawing and the current view's render acknowledgement. Closed/hidden views must
perform no refresh for the measured digest. Their latency remains absent. Intermediate burst
versions are not assigned the final version's latency.

A frame observation means a mounted SVG followed by two visible browser animation-frame callbacks
and an ExtensionHost acknowledgement. It is not a GPU/compositor timestamp. Reported webview/draw
spans are nested and must not be added together. `editToFrameAckMs` uses one ExtensionHost monotonic
clock; persisted-log polling delays the next edit but does not enter that span. CPU/memory counters
cover only the ExtensionHost including the benchmark driver, excluding the server, renderer and GPU. Viewport/disclosure reuse
flags describe the renderer's actual state; they do not establish preservation of non-default state.

The launcher requests hidden startup by default. Use `--visible` for an explicitly requested visible
run and keep its window focused throughout. Reports without a focused window for every visible sample
are labelled `background-probe-only`; they cannot establish a representative visible-view baseline.
Keep raw reports, profiles/logs, build identity and launch options. Repeat controlled runs before
choosing release thresholds; shared CI hardware does not enforce timing gates.

### Query benchmarks

A representation change is admitted with a benchmark showing it neutral-or-better on the bundled standard-library corpus. The six cases are the cold build, the warm relink one keystroke costs, and the four keystroke-path queries:

```
cargo bench -p spec42-query-bench
cargo run --release -p spec42-query-bench --bin spec42-query-bench-allocations -- \
  --output /tmp/spec42-query-allocations.json
```

The first reports wall time and divan's allocation profile per case. The second writes a versioned
JSON report with allocation counts, bytes, per-element normalization, a dependency-complete corpus
digest, build/toolchain/host metadata, and the exact measurement configuration (the two cannot
share a binary, because each installs its own `#[global_allocator]`). Keep the before/after JSON
artifacts with the change under review; they are structured review evidence, not CI thresholds.

`tools/semantic_benchmark` remains the JSON-reporting cold-build tool with a phase breakdown. Its
report retains raw samples, percentile summaries, corpus identity, configuration, and environment
metadata. The divan set remains the admission benchmark; none of these host timings are CI gates.

## AI assistants

**VS Code extension (Copilot Agent):** requires `engines.vscode` **^1.99.0** for Language Model Tools. Four tools in `vscode/package.json` `contributes.languageModelTools` are registered from `vscode/src/lmTools/` and invoke the same `spec42` binary as the LSP (`check`, `doctor`, `explain-diagnostic`, `model-export` with `--format json`).

**Other AI hosts (Copilot, Cursor, …):** use the CLI directly plus a per-host skill/instructions doc. Setup: [`docs/user/AI-ASSISTANTS.md`](docs/user/AI-ASSISTANTS.md).

Tests (see [Running Tests](#running-tests) → agent CLI surfaces):

```bash
cargo test -p server --test integration cli_ai_tools -- --include-ignored
cargo test -p server --test integration kitchen_timer_check -- --include-ignored
cd vscode && npm run compile && npm run test:lm-cli-unit
```

`cli_ai_tools` asserts CLI JSON output for `explain-diagnostic` / `model-export` on the KitchenTimer fixture.

## Validation Pipeline

`spec42 check` uses the same validation engine as the editor host.

Diagnostics are published in two stages:

1. Parser diagnostics, carried by the `ParsedSource` the syntax service returns for a document
2. Semantic diagnostics published by `sysml_resolution`, adapted through `sysml_diagnostics`

Semantic diagnostic codes and mapping behavior are covered by focused tests in
`crates/lsp_server/tests/integration/diagnostics.rs`.

## Examples and domain libraries

Example workspaces are versioned as a Git submodule at the **repository root**:

- `examples/` → [elan8/sysml-examples](https://github.com/elan8/sysml-examples)

Elan8 domain libraries are **bundled inside the Spec42 server binary** as a **KPAR** archive. Pins live in [`config/libraries/`](config/libraries) (`domain.json`). CI fetches or packs them with `scripts/fetch-kpar-libraries-bundle.sh` before building.

The OMG standard library is bundled from `sysml.library.kpar` at the pinned SysML v2 Release tag (see `config/standard-library.json`). CI fetches only that directory via sparse git checkout in `scripts/fetch-stdlib-bundle.sh` before building.

For local development, `build.rs` prefers, in order (per managed library):

1. `SPEC42_KPAR_LIBRARY_SOURCE_DIR_<ID>`, packed on the fly. The source root must contain its authoritative `.project.json` at the pinned version; anything else fails the build.
2. A sibling checkout from `pack.siblingRelative` in the library config, packed the same way. A sibling without `.project.json` or at another version is skipped with a build warning.
3. The archive an earlier build embedded, when it is still usable.
4. `SPEC42_KPAR_LIBRARY_BUNDLE_<ID>` (path to `.kpar`, CI/release; legacy `SPEC42_DOMAIN_LIBRARIES_BUNDLE_ZIP` still maps to domain), then the cached `.cache/<artifact>` from the library pin.

Packing from source is always `spec42 bundle` of the checkout, with the config's `pack.archivePrefix` and `pack.exclude`. The library's own release workflow packs the same way, so a local pack of a release tag is byte-identical to the published archive. `scripts/fetch-kpar-libraries-bundle.sh` uses the same fields when no release asset can be downloaded.

Domain library releases are published from [elan8/sysml-domain-libraries](https://github.com/elan8/sysml-domain-libraries) via the `release-kpar` GitHub Action when a `v*` tag is pushed. Pack locally with:

```bash
cargo run -p server --no-default-features --bin spec42 -- bundle ../sysml-domain-libraries -o elan8-domain-libraries-0.4.0.kpar \
  --exclude .git --exclude docs --exclude scripts --exclude examples --exclude model/Examples.sysml
```

`vscode/.gitignore` ignores `vscode/examples` so duplicate checkouts under `vscode/` are not committed. If you see the same example folders twice in the Spec42 **Examples** view, remove the extra copy under `vscode/examples` and keep the root submodule.

The VS Code **Examples** sidebar lists folders from the canonical root `examples/` only (not both `vscode/examples` and `../examples`). Hidden directories such as `.github` are excluded.

## Testing the Extension Manually

On macOS, prepare a packaged, isolated QA installation with:

```bash
scripts/setup-macos-vscode-qa.sh
```

The script builds the repository generator plugins and embedded-stdlib server, installs locked npm
dependencies, packages and installs the VSIX beneath the repository-local, gitignored
`.cache/vscode-qa-<ABI token>` directory, creates a compact state-transition QA workspace, and opens
it with isolated extension and user-data directories. The durable profile retains workspace trust
and QA-specific settings across rebuilds. Pass `--no-open` to prepare the environment without
launching VS Code. Set `SPEC42_VSCODE_QA_DIR` to use a different state directory, including a
throwaway directory when testing profile initialization.

For the lighter Extension Development Host workflow:

1. Build the Rust server: `cargo build` or `cargo build --release`.
2. Open the `vscode/` folder in VS Code.
3. Press F5 to launch the Extension Development Host.
4. Open a folder containing `.sysml` or `.kerml` files.
5. Use Feature Inspector, hover, definition, references, and `spec42 check` to compare editor and CLI behavior.

## Concurrent publication stress

Build the real workloads explicitly, then repeat the full snapshot corpus and full LSP integration
suite together. The runner performs no builds or downloads. Cargo's JSON output identifies the
integration executable without guessing a hashed filename:

```sh
cargo build --release -p spec42-snapshot
cargo test -p lsp_server --test lsp_integration --no-run --message-format=json > target/lsp-test-artifacts.json
python3 scripts/stress-publication.py --lsp-artifacts target/lsp-test-artifacts.json --repetitions 25 --jobs 2 --cpu-workers 2
```

`--cpu-workers` adds independent busy processes; use the local CPU count to reproduce full CPU
contention. Each workload has a 900-second outer budget by default. The snapshot operation gets a
30-second shorter budget so its active-fixture dump reaches the log before outer termination. The
LSP harness additionally ends each stalled server after 300 seconds and reports its thread states
and stderr. A timeout ends the owned process tree, returns a failure and retains the diagnostic log.
`target/publication-stress/summary.json` records the commit, workload, concurrency, repetitions,
budgets, exit codes, durations and per-run log paths. Any failed repetition makes the command fail.

The required **Rust tests (pinned SysML release)** job reads the repository and tag from
`config/standard-library.json`, checks out that exact release and runs
`lsp_workspace_scan_sysml_release`. Its result participates in **Rust core checks**; missing release
input is a gate failure rather than a skipped test.
