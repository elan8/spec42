# Spec42 design

This document states the enduring architecture of Spec42: which crate is the authority for what,
how consumers reach the model, and which invariants the repository enforces. It changes only when a
new product requirement changes the architecture. It does not record migration history, open work,
test procedures, or performance figures.

Where things live:

| Concern | Document |
|---|---|
| Repository policy for new and modified code | [`AGENTS.md`](AGENTS.md) |
| Build, test, release, and parser-bump procedures | [`DEVELOPMENT.md`](DEVELOPMENT.md) |
| Contracts of individual query products | [`docs/architecture/`](docs/architecture/) |
| Active decisions, blockers, and remaining work | [`planning/`](planning/) |

## One semantic system

Every semantic fact category has one authoritative owner and representation for a model state, and
every surface uses the same semantic results for identical inputs. `AGENTS.md` states that policy;
this document states the structure that makes it true.

## The authority pipeline

An **authority** is the only crate that may perform a given operation. Spec42 has two, arranged in
one chain, behind one facade:

| Authority | Crate | The only place that may… |
|---|---|---|
| Source | `sysml_source` | read a SysML file from disk, admit text as a document, normalise a URI or line endings, compute a content digest |
| Semantic | `sysml_resolution` | call the parser, hold a parsed tree, lower an AST, resolve names, evaluate, decide a diagnostic, compute a library closure, build or publish a model, own a publication's lifecycle |

`sysml_query` is the **facade**: the only crate a consumer may name for anything SysML. It exposes
the authorities as typed services and contains no semantic logic of its own.

`sysml_contract` is the **vocabulary**: the value types every SysML answer is spoken in — element
kinds, visibilities, relationship families, outcome and prerequisite enums, positions and ranges,
diagnostic codes, opaque identity newtypes, the sealed view traits, and the semantic contract
version. It computes nothing, holds no state, and names no authority. The authority *implements*
the contract; the facade *re-exports* it verbatim; consumers reach it only through the facade.
*Why:* a contract the authority defines is not a contract — every internal rename is an API break
and every field is a pinned representation. A contract the authority implements lets the authority
change layout freely and makes a vocabulary change a deliberate, versioned act.

Each link in the chain has exactly one dependant:

```text
sysml-v2-parser ──────────────────────► sysml_resolution ──► sysml_query ──► consumers
source_identity ──► sysml_contract ──► sysml_source ──────┘
```

Invariants of the pipeline:

- **One parse.** A source revision is parsed once. The editor's syntax queries and the semantic
  build share the same parsed tree through a memoised handle; no consumer can cause a second parse
  of identical content.
- **Memoisation is invisible.** Caches, memos, and stratum reuse are implementation details behind
  service handles. A consumer cannot tell a warm hit from a cold computation, and cannot hold,
  serialise, or rebuild a cached value. A persistent (on-disk) tier may be introduced only with a
  benchmark showing it beats recomputation on the bundled standard-library corpus; at current
  corpus sizes parsing is cheaper than deserialising.
- **No file I/O below or beside the source authority.** `sysml_resolution` never reads a file; hosts
  never read SysML text.
- **Analysis is a service, not a consumer algorithm.** If an answer is derived from SysML syntax or
  semantics — declared packages, import closure, token roles, anything — the derivation lives in the
  semantic authority and is reached through a typed query. A consumer that needs a new answer
  extends the service; it does not compute the answer from facade data, source text, or names.
  *Why:* two derivations of one fact drift; the repository has already shipped divergent severity
  labels and file-admission predicates from exactly this pattern.
- **Semantic views are borrowed; owned values are explicit boundaries.** A publication query exposes
  `Copy` values, exhaustive enums, opaque ids, and `&'m` accessors or iterators over authority-owned
  storage. Stable cross-publication tokens, requests, errors, protocol values, and deliberately
  materialised boundary results may own text or collections, but are not semantic storage and do not
  expose the authority's representation. An element handle is an identity, not a string;
  materialising its text is an explicit boundary operation. *Why:* accidental owned query fields
  allocate on every keystroke and pin the authority's representation, while named boundary values
  make the necessary ownership and compatibility cost visible.
- **A sealed publication holds no parse tree.** Every location, range, and name a query can return is
  settled into the model at the publication barrier; the parse tree is owned by the syntax service
  only. *Why:* retaining trees multiplies resident memory by the corpus and turns every navigation
  query into a source-text scan.
- **Representation changes are admitted with a benchmark.** A change to storage layout, indexing, or
  reuse lands only with the bench set (`cargo bench` on the bundled standard-library corpus: cold
  build, warm relink, and the keystroke-path queries) showing neutral-or-better. *Why:* the memoisation
  invariant says consumers cannot tell; the bench is how maintainers can.

## Services

Consumers reach the model through five services on the facade. All handles are cheap to clone and
share one set of authorities per host process.

| Service (`sysml_query::…`) | Handle | Owns |
|---|---|---|
| `source::SourceService` | `SourceDocument` | admission of text as an identified document; URI normalisation; line-ending policy; the document language (KerML or SysML, from the path extension unless the host declares it; a semantic input committed to every source identity); providers (filesystem with ignore rules, in-memory, library roots); content digests |
| `syntax::SyntaxService` | `ParsedSource` | the parser call and parse memo; syntax-fidelity queries over a parsed tree: outline, folding, token roles, package declarations, closure facts, reserved keywords; formatting-preservation checks |
| `library::LibraryClosureService` | `LibraryClosure` | the package index over library roots and the transitive import closure a workspace needs, with its seed signature |
| `publication::PublicationService` and `PublicationSession` | `PublishedModel`, `BuildToken`, `SessionLifecycle` | partitioning admitted documents by provenance, library-stratum reuse, constructing the immutable publication; the publication lifecycle, its input revision and build token, and the barrier that atomically admits a finished build with its dependent projections |
| `PublishedModel` queries | `navigation()`, `types()`, `diagnostics()`, … | typed, opaque semantic queries over one immutable publication |

A host obtains every handle from one `Services` value (`Services::new()`); sources come from the
filesystem provider or `SourceService::admit_memory` for WebAssembly, fuzzing, conformance, and
benchmarks. There is exactly one `Services` per host process.

New capability lands in this order: implementation in the owning authority, a typed contract in
`sysml_query`, then use from a host. Never the reverse.

## Filesystem project inputs

Source selection is owned by `sysml_source`: host discovery ceilings, nearest `.project.json`
boundaries, and project-root `spec42.toml` include/exclude rules. `library_paths` in that file
are additional library roots. Both hosts use that selection and those roots, together with
`--library-path` and `spec42.libraryPaths`; editor opens and watched-file events cannot add
excluded files to a project. Spec42 does not read `syside.toml`. Explicitly admitted in-memory
sources remain the embedder's responsibility. Configuration is read on discovery rather than
cached independently of the publication's inputs.

`library_catalog` owns dependency admission from KPAR resource usages and locally installed,
versioned Sysand lock/environment metadata. Both hosts consume its selected roots and explicit
failure states. The lock pins resource identity and version; environment metadata owns installed
paths. Hosts never guess identities or roots from display names, arbitrary TOML strings, or folder
layouts, and analysis never installs or fetches packages. A dependency failure cannot admit the
unfiltered catalog as a fallback. The configured standard-library baseline remains mandatory and
separate from project dependency selection.

## Phases inside the semantic authority

The authority is one crate but not one module. Construction is a sequence of phases, each a
module under `sysml_resolution/src/` with one writer that consumes the previous phase's product
and yields the next as a distinct type:

```text
pipeline ─► lower ─► resolve ─► evaluate ─► index ─► diagnose (including checks) ─► publication
            Lowered   Resolved   Evaluated   Indexed  ──────────────────────────────────► Complete
```

- A phase reads only earlier products and writes only its own store; the previous product is
  moved, not borrowed mutably, so there is no write-back and no half-built model to observe.
- Every derived fact has one writer. Evaluation is decided in `evaluate`, never at lowering time.
  The settled type closure and unit outcomes are built from resolved facts before authored
  evaluation and carried into the indexes that publish them. Authored and contextual quantity
  folding use the same unit identities and preserve the authored spelling for display. Indexed
  construction first binds contextual expression records and static result types, then invokes the same evaluator with
  those frozen bindings to settle contextual values. The index derives expression dimensions from
  settled operand types, unit bindings, and the standard library's quantity power factors before
  publishing `Indexed`. Shared expression
  records live at the semantic boundary in `expression`; the evaluator does not depend on index
  construction code.
  Authored and contextual evaluation stores remain distinct, with no write-back to authored values.
  The final `diagnose` barrier runs the conformance checks and publishes their diagnostics together
  with parser, unsupported-construct, and resolution diagnostics; there is currently no separate
  published `Checked` product.
- `model/query` reads `Complete` only. Projections (diagram scenes, navigation) read settled indexes;
  they do not derive at projection time.
- No `use super::*` outside `#[cfg(test)]`; a phase names what it depends on.
- Tests that build a full model and assert on its canonical projection are contract tests and live
  in `tests/`; only tests of interning, arena growth, solver bounds, and memo lifecycle stay inline.

*Why:* the crate is half the repository. Without phase boundaries the sole authority becomes the
sole file nobody can safely change — the same failure the authority pipeline exists to prevent,
one level down.

## Crate map

```mermaid
flowchart BT
    parser["sysml-v2-parser<br/><i>grammar (external, git-pinned)</i>"]
    identity["source_identity<br/><i>content digests · std-only guard home</i>"]
    source["sysml_source<br/><b>Source authority</b>"]
    resolution["sysml_resolution<br/><b>Semantic authority</b>"]
    query["sysml_query<br/><b>The facade</b>"]

    diagnostics["sysml_diagnostics"]
    tokens["sysml_tokens"]
    kpar["kpar"]
    langsvc["language_service"]
    catalog["library_catalog"]
    actor["session_actor<br/><i>tokio only</i>"]
    workspace["workspace<br/><i>batch host</i>"]
    lsp["lsp_server<br/><i>editor host</i>"]
    server["server<br/><i>CLI / MCP host</i>"]
    gen["generator_api / generator_host<br/>generator_conformance"]
    tools["tools/* · fuzz/"]

    source --> identity
    resolution --> parser
    resolution --> source
    query --> resolution

    diagnostics --> query
    tokens --> query
    kpar --> query
    langsvc --> query
    gen --> query
    gen -->|source formatting| langsvc
    tools --> query
    catalog --> kpar
    workspace --> query
    workspace --> catalog
    workspace --> langsvc
    workspace --> diagnostics
    lsp --> actor
    lsp --> catalog
    lsp --> langsvc
    lsp --> tokens
    lsp --> diagnostics
    lsp --> query
    server -->|launch only| lsp
    server --> workspace
    server --> catalog
    server --> query

    classDef authority fill:#fde68a,stroke:#b45309,color:#111
    classDef facade fill:#bfdbfe,stroke:#1d4ed8,color:#111
    classDef consumer fill:#e5e7eb,stroke:#6b7280,color:#111
    classDef host fill:#d1fae5,stroke:#047857,color:#111
    class parser,source,resolution,identity authority
    class query facade
    class diagnostics,tokens,kpar,langsvc,catalog,actor,gen,tools consumer
    class workspace,lsp,server host
```

Yellow is the authority chain; blue is the facade; grey crates are library consumers; green crates
are hosts. No grey or green edge reaches yellow.

| Crate | Role | May depend on (SysML crates) |
|---|---|---|
| `source_identity` | typed content digests and manifests; home of the std-only authority guards | — |
| `sysml_contract` | the semantic vocabulary and its version; value types, opaque ids, sealed views; computes nothing | `source_identity` |
| `sysml_source` | source authority | `source_identity`, `sysml_contract` |
| `sysml_resolution` | semantic authority; implements `sysml_contract` | `sysml-v2-parser`, `sysml_source`, `sysml_contract` |
| `sysml_query` | facade | `sysml_resolution` |
| `sysml_diagnostics` | transport-neutral diagnostic values and reporting policy; decides nothing semantic | `sysml_query` |
| `sysml_tokens` | projection of facade token roles onto editor token indices; host-neutral | `sysml_query` |
| `kpar` | KerML Project Archive read, pack, and validate | `sysml_query` |
| `language_service` | protocol-neutral editor intelligence over typed queries | `sysml_query` |
| `library_catalog` | library provisioning: bundled and managed standard/domain libraries, configuration, data directories; yields library roots | `kpar` |
| `session_actor` | generic asynchronous mailbox over embedder state; knows nothing about SysML | — |
| `workspace` | batch host: engine, directory snapshot, validation path and reports, comparison, schema versions | `sysml_query`, `library_catalog`, `language_service`, `sysml_diagnostics` |
| `lsp_server` | editor host: session, LSP handlers, host adapters; owns no validation pipeline and no batch entry point | consumers above, not `workspace` |
| `server` | CLI, MCP, and LSP binary; validation through `workspace`, `lsp_server` is a launch edge only | consumers above |
| `generator_api`, `generator_host`, `generator_conformance` | sandboxed generators over typed model queries | `sysml_query`, `language_service` for source formatting |

## Hosts

A host adapts explicit service inputs and outputs to a transport, an editor, a process, or a
filesystem policy. Hosts may own: where files come from and which are ignored, protocol mapping,
presentation (labels, symbol kinds, snippets, hover prose), scheduling, and configuration. Hosts may
not own: parsing, parsed trees, caches of derived values, library closure, semantic decisions, or
publication lifecycle state outside a `PublicationSession`.

| Host | Shape |
|---|---|
| Batch (`workspace`) | load a directory through the source service, publish once through the publication service, query, compare; no session |
| Editor (`lsp_server`) | keeps `ServerState` inside a `session_actor` mailbox; `ServerState` holds the `PublicationSession` and, per document, a `SourceDocument` and its `ParsedSource`; every parse goes through the syntax service |
| CLI / MCP (`server`) | thin adapters over the batch host: validation, reports, generation; reaches `lsp_server` only to launch the editor host (`run_lsp`, config, tracing, custom RPC); one `Services` shared by both |
| Generators | receive an immutable `PublishedModel` and typed queries; never source text |

### Desired inputs and coherent editor publications

The editor ingests source changes in protocol order into its desired source state. Background
analysis may coalesce complete desired snapshots, never incremental text deltas. Each project
bounds analysis to one active construction and one replaceable pending desired state.

A host publication pairs the canonical sealed model with the opaque source/syntax handles and
source-scope configuration from the inputs it admitted. These source handles remain host-owned:
the sealed model still holds no parsed tree. Desired inputs may advance independently, while
semantic readers retain the prior coherent source/model pair. The session's input-revision token
guards preparation before it receives a build generation; the build token guards final admission.
Source handles, model and dependent projections cross that final barrier together. A failed or
superseded build leaves the previous pair intact. Input freshness and retained failures are owned
by `PublicationSession`, separately from startup readiness.

Accepted editor deltas and versions enter desired source state before parsing. Missing syntax is
explicitly pending. A preparation worker holds the syntax authority's opaque prepared batch,
which pins matching source/syntax leases across independent projects' memo sweeps. Admission
transfers these existing leases without a parse or memo lookup, and installs them only after
its captured input revision passes the actor barrier; it never replaces newer editor membership or
version metadata. Syntax-only requests may use matching desired syntax. Semantic positional requests
return `ContentModified` while analysis is pending, and an explicit failure when the current build
failed, rather than applying old semantic ranges to new text. Completion is the exception, because
it is asked exactly while that analysis is pending: it reads its context and replaced range from the
current editor text, queries the retained publication at the cursor translated into that
publication's revision, takes only names and kinds from it, and marks the result as predating the
source.

The diagram viewer uses a publication-scoped presentation request rather than positional-query
retries. One backend operation selects the canonical view and returns its catalog and product
from the same captured publication. Normal pending analysis is a typed result, followed by an
analysis-status wake after the owner's readiness transition, independently of diagnostic delivery.
Clients subscribe before querying and coalesce wakes received in flight. They retain the previous
frame while pending and reject completed work for obsolete requests. The backend rechecks owner
and publication version before delivery. Rendering never opens a source editor or creates semantic
inputs, and progress does not depend on polling, digest changes, or matching error prose.

Import completion and file-wide import repair require current source. The semantic authority
owns import candidates and validates proposed private imports together through its canonical
resolver, preserving existing bindings and rejecting ambiguous or incompatible results. These
counterfactual transactions never modify a publication. `language_service` materializes accepted
choices at syntax-owned anchors, preserving source-owned line-ending preferences. The LSP host
guards asynchronous results with the document's open interval, editor version and publication
identity. Completion delivers validated additional edits eagerly so immediate acceptance includes
the import, and guards subsequent resolve requests; file actions use a versioned document transaction.

Each input revision owns cancellation shared with its child build generations. Invalidation and
close cancel obsolete work; phase boundaries cooperate without treating cancellation as a fault.
Cancelled/failed work cannot install a partial library stratum or semantic publication. Syntax memo
retention respects live source and AST leases across projects and sweeps replaced edit history.
Completion delivery is independent of ordered source ingestion. Diagnostics are versioned, bounded
in fanout and checked against the current publication; editor refresh and status notifications are
wakes to requery the current owner, not independent stores of semantic freshness. A coalesced
completion republishes workspace diagnostics and open library diagnostics once, replacing the old
per-edit selective delivery plus a later full sweep. This is reporting scope over already-owned
diagnostics, not a host implementation of dependency semantics.

Configured-library rescans carry the owning project/configuration epoch through discovery and
parsing to source admission. Obsolete, foreign and closed-session completions cannot mutate desired
inputs. Editor deltas still enter in order while a rescan is pending, but semantic construction waits
for its library inputs. Saved scan results merge around open buffers. Unexpected discovery/parsing
worker failures retain the coherent publication and an explicit failed state across subsequent edits;
retrying the same configuration creates a new epoch. An open buffer from a removed library keeps its
source provenance for that editor interval and is withdrawn on close.
Each project retains at most one active configured-library discovery job and one replaceable
pending request containing the latest complete configuration. Obsolete jobs stop at discovery and
parsing boundaries; closing the project discards pending discovery. The discovery driver releases
its interval after source admission, independently of semantic construction. Readiness and
diagnostic delivery follow the current semantic publication through the owner's completion loop.
Startup uses this same queue and source-admission epoch. Until its sources are admitted, a new
configuration replaces the whole pending workspace/library discovery scope. An obsolete startup
scan cannot admit old libraries, lose the workspace scan, or signal readiness. Watched filesystem
batches invalidate older saved-source reads before I/O and hold source admission until the observed
batch is ingested; the last overlapping batch schedules fresh discovery for the current scope.
Library-search reads and parsing also run off the actor and cross an epoch guard at admission.
Discovery failures remain explicit and retry the complete pending scope; initial and reindex
readiness delivery is claimed once and follows semantic publication before diagnostics.
Source readiness and notification delivery form one explicit host transition state: discovery,
awaiting notification, sending, and announced. Startup discovery scope survives configuration
replacement until source admission. Disk observations retain their independent revision and fence;
semantic freshness remains owned by `PublicationSession`. These states cannot independently mark
pending discovery as announced or start another readiness send while one is in flight.

Discovery captures an immutable, content-identified `LibraryCatalog` from the canonical closure
authority. Publication preparation selects the closure for the latest authored syntax against this
inventory, without filesystem reads. Changing or removing imports therefore changes the selected
library set as on a fresh publication. Open library overlays replace their saved revisions while
preserving language, library role and root-relative identity. Workspace-selected sources remain
authored seeds independently of their configured library reporting role; removing that role keeps
the workspace source and drops obsolete library-location metadata. Library watch events fan out to
all admitting projects and refresh the inventory when its source revisions change. Save echoes do
not reload it. Loose projects initialize the inventory for explicitly opened sources without
recursively discovering unopened siblings. Search preparation crosses the source barrier before
readiness; recovery search entries cannot compete with committed semantic entries for one source.

### Project boundaries and library admission

A filesystem model is owned by its nearest ancestor `.project.json`, bounded by the host's
declared workspace or editor root. The root is a discovery ceiling, not necessarily one semantic
workspace: sibling and nested projects have independent publications. If no manifest exists before
the ceiling, the containing fallback project remains usable for small and experimental models.
Documents opened outside every editor root form an independent loose project rather than entering
an unrelated publication.

`library_catalog` owns the host-selected KerML/SysML language baseline, the local
dependency-candidate set, and the canonical project-admission operation. The baseline is an explicit
host input whose availability is `available`, `disabled`, or `unavailable`; it is independent of the
used-project list in `.project.json`. Every project admits the available baseline. An explicitly
disabled or unavailable baseline remains distinguishable in the published model so diagnostics can
explain the missing language context without pretending that it resolved.

Every authored `usage` is resolved by exact resource identity and compatible version. Project name
and version come from validated KPAR metadata; paths and filenames never infer dependency identity.
A usage naming a configured standard-library resource is a compatibility constraint on the selected
baseline, never a second source of roots: a match confirms the baseline without admitting a second
copy, and a version incompatible with an available baseline rejects admission explicitly. A disabled
or unavailable baseline leaves such a usage inert rather than failing admission — loading proceeds,
and the published model still carries the disabled or unavailable state so diagnostics explain the
missing language context. Every other satisfied usage is additive. An unresolved, invalid,
mismatched, ambiguous, or conflicting usage never falls back to a different candidate. Manifestless
projects additionally receive catalog defaults; manifest projects exclude unselected generic and
project-library roots.

`spec42 init` writes exact usages for the resolved standard-library resources, turning the selected
baseline into reproducible compatibility constraints without making those entries a second source of
library roots. Provisioning is explicit and local-only; project loading never fetches a dependency.

The batch host performs admission before publishing a snapshot. The editor host keeps one
`PublicationSession` per project root, routes every document-scoped request by URI, and applies the
same catalog admission before starting that session. Global editor requests either aggregate
independent results deterministically or require project provenance. Manifest changes replace the
affected project configuration while preserving editor-owned unsaved revisions; they never merge
project publications or expose an undeclared library.

Editor library settings replace the defaults used by existing manifestless projects and by future
project discovery. Manifest-owned admissions retain their selected roots until project rediscovery;
retrying a failed discovery uses that project's roots rather than editor defaults. A source may be
authored by one workspace project and admitted as a library by others. Editor and watched-file
mutations reach the authoring owner and every admitting consumer, with each owner updated once.
An admitted library outside the declared workspace roots stays with its consumers; opening it does
not create a competing loose publication. A pre-existing independent authoring owner is retained.
The registry computes one source-ownership plan for both live notifications and replacement-session
handoff, distinguishing workspace authors from library consumers independently of reporting role.
Replacement registries are staged with their unsaved buffers before the registry is swapped. An
open library overlay remains with its existing consumers across root removal until its editor
interval closes; newly admitting consumers receive that same buffer during rediscovery. Text
revision uses the source authority's revision operation so language and library location survive
edits even after the original root is removed.

## Publication lifecycle and identity

Diagram presentation state belongs to the editor, but its occurrence identity comes from the
canonical diagram query. The generator boundary hashes each occurrence's settled structural key
into an opaque presentation key; the diagram product carries that key on its node. Consumers may
remap disclosure state by exact key equality within the same selected view. Product-local indexes,
labels, qualified-name text and source ranges never establish cross-publication correspondence.
Missing or duplicate keys cannot transfer state. This preserves contextual occurrences while
allowing indexes and source positions to change. Generated wire bindings, product validation and
presentation-state regression tests enforce the boundary.

A publication is an immutable `PublishedModel` with a dependency-complete, owner-scoped identity
derived through domain-separated canonical encoding from the content digests of every admitted
document, their provenance, semantic configuration, and the semantic contract version. Cold, warm,
sequential, and parallel construction of the same inputs produce the same identity and observably
equivalent results.

`PublicationSession` owns the lifecycle for a long-lived host. Every semantic-input mutation
advances its owner-scoped input revision. A **build token** captures that revision, its build
generation, and the dependency-complete identity it must produce. A finished build is admitted only
when its owner, input revision, generation, and exact identity remain current. There is no separate
semantic relink token or host-side semantic commit path.

Successful admission atomically replaces the publication and every publication-derived host
projection, and advances a monotonically increasing **publication version**. Previously captured
publication tokens therefore never name a replacement model. Failed, cancelled, stale,
identity-mismatched, and out-of-order builds leave the last coherent publication and its projections
in place and report a typed outcome. While newer construction is pending, readers may continue using
that last coherent state. Syntax-recovery search data for deliberately unadmitted documents is kept
separate and never masquerades as a semantic projection.

Publication completeness is lossless: it records every applicable typed obstacle, including parse
recovery, unsupported syntax, and bounded non-convergence, in canonical order. Query outcomes retain
that publication provenance independently of whether the particular answer is resolved, ambiguous,
unsupported, or unavailable. Consumers may deliberately present partial read-only values, but edit
operations that mutate source require the facts they depend on to be complete. Artifact generation
may consume a partial read-only projection, but its result contract carries the publication
completeness so the caller can present, reject, or qualify that output without mistaking it for a
complete result. Incompleteness is a normal publication state, not a separate construction policy.

Library documents are resolved once into a library stratum keyed by their digests and reused across
publications whose library inputs are unchanged.

## Versioning and compatibility

| Surface | Versioned by | Stable across |
|---|---|---|
| semantic vocabulary | `sysml_contract::SEMANTIC_CONTRACT_VERSION`, hashed into every publication identity | a release; bumped when a contract type or derivation meaning changes |
| diagnostic codes | `DiagnosticCode` in `sysml_contract`; codes are never reused | all releases |
| KPAR archive | `kpar` schema version | documented in `docs/reference` |
| generator protocol | `generator_protocol` version | documented in `docs/generation` |

Cold, warm, sequential, and parallel builds of the same inputs yield the same identity; this is a
user-facing guarantee (reproducible validation in CI) and is tested as one.

## Amending this document

A change here is a change to the architecture. It lands as the first commit of the PR that
implements it, with: the invariant, its *why*, the enforcement row that makes it irreversible, and
the benchmark where representation is involved. A guard is never loosened to admit a change; the
change is redesigned or the invariant is amended here first.

## Enforcement

Each invariant above is checked in a place the constrained crates cannot disable.

| Invariant | Where it is enforced |
|---|---|
| the parser is a dependency of `sysml_resolution` only; `sysml_resolution` of `sysml_query` only; `sysml_source` of `sysml_resolution` only | `deny.toml` (`cargo deny check bans`, resolved graph, dev-dependencies included); `crates/source_identity/tests/parser_authority.rs` and `authority_chain.rs` (manifest shape, nested `fuzz/` workspace, both lockfiles, local facade renames) |
| exact dependency sets of the chain crates, the facade, `session_actor`, `workspace`, `lsp_server` (no `workspace`) and `server`; every downstream crate is a designated consumer; no async runtime in the chain; `walkdir`/`sha2`/`tempfile`/`toml`/`zip`/`insta` are workspace-inherited | `crates/sysml_query/tests/architecture.rs` (cargo metadata and a repository-wide TOML parse of every manifest) |
| the facade publishes no parser or graph type and no text-taking syntax entry point | `crates/sysml_query/tests/architecture.rs` (public API visitor) |
| no consumer re-implements a facade query, revives a retired heuristic, holds a parsed tree or stratum outside the allow-listed host fields, or reads SysML files | `crates/sysml_query/tests/syntax_authority.rs` (retired-name list, shadowed-name set, source-probe detector with predicate-backed exemptions, field and I/O bans) |
| a host declares no SysML text entry point and no document-keyed map outside the session's index, both against a shrinking allow-list | `crates/sysml_query/tests/architecture.rs` (AST visitors over `lsp_server/src` and `server/src`) |
| one `Services` per host; library filesystem discovery never on the edit path; closure selection belongs to the immutable canonical catalogue | `crates/lsp_server/tests/debt_guardrails.rs` |
| nearest-manifest project ownership, nested-project isolation, host-selected language-baseline availability and compatibility constraints, manifestless defaults, and exact local dependency admission are shared by batch and editor hosts | `crates/sysml_source` project-boundary tests; `crates/workspace/tests/integration/project_dependencies.rs`; `crates/library_catalog` dependency and explicit-project-library tests; `crates/lsp_server/src/lsp_runtime/project_registry.rs` tests and `crates/lsp_server/tests/integration/project_workspaces.rs` |
| reporting policy decides nothing semantic | `crates/sysml_diagnostics/tests/dependency_guardrails.rs` |
| phases only depend on earlier products; evaluation has one writer; a sealed publication holds no parse tree or source text | `crates/sysml_resolution/tests/integration/phase_order.rs` |
| asynchronous publication admits only a build whose owner, semantic-input revision, generation, and exact expected identity are still current; successful admission invalidates old publication tokens; superseded and failed builds retain the last coherent publication | `crates/sysml_resolution/src/publication/session.rs` unit tests and `crates/lsp_server/src/session/handle.rs` concurrency tests |
| publication and publication-derived host projections become observable atomically; recovery search data stays separate | deterministic snapshot-coherence tests in `crates/lsp_server/src/session/handle.rs` and LSP integration tests |
| cold/warm and sequential/parallel construction produce equivalent identities and observable projections | `crates/sysml_resolution/tests/integration/incremental_reuse.rs`, `incremental_vs_full.rs` (deterministic edit-sequence parity over publication digests and diagnostics, snapshotted with `insta`), and `construction_schedule_parity.rs`; every fixture is also built sequentially and in parallel by `spec42-snapshot` |
| diagnostic codes, severities, exact ranges, related information, and canonical ordering are public behavior | `crates/sysml_resolution/tests/integration/diagnostics_contract.rs` and authored `EXPECTED DIAGNOSTICS` assertions under `tests/snapshots/` |
| checked-in semantic projections and authored expectations remain current and blocker-consistent | required CI runs `cargo snapshot check`; the standalone runner owns the contract |
| normative evidence coverage debt remains explicit while coverage is incomplete | CI runs `cargo snapshot report --format json` and uploads the report even when its deliberate coverage-debt exit is non-zero |
| representation changes demonstrate neutral-or-better performance on the bundled standard-library corpus | structured local review evidence from the commands in `DEVELOPMENT.md`, including corpus and environment identity; timing and allocation measurements are deliberately not CI gates because shared runners do not provide a controlled performance environment |
