# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.67.0]

- **Upgrade notes.** Diagram products stay at schema 15 and the generator ABI is unchanged, so
  generator plugins need no rebuild. Model export is still schema 2. For a requirement that redefines another
  (`requirement r :>> r { ... }`, `requirement redefines r { ... }`) and for the requirements inside a `satisfy` body,
  the usage now has an authored `redefinition` relationship where it had an implied `subsetting`, the features
  redefined inside it resolve (they carry their `effective_name` and are listed as incoming relationships of the
  feature they redefine), and their contextual evaluations can change. A consumer that counts relationships will see
  more of them. The bundled standard library is still the OMG SysML v2
  **2026-05** release, and the parser is revision 7f0befa.
- **Linux builds run on Ubuntu 22.04 and Debian 12 again.** The 0.66.0 Linux server was built on
  an Ubuntu 24.04 runner and needed glibc 2.39, so it did not start on Ubuntu 22.04, Debian 12 or
  RHEL 9, and the VS Code extension bundles the same server. The Linux release is now built on
  Ubuntu 22.04 and needs glibc 2.35 or later; the release job fails if a build ever needs a newer
  glibc. This is stated in the getting-started guide.
- **Valid models the OMG Pilot accepts are accepted.** A use case body takes `perform` (`perform
  action brew : Brew;`, `perform brew;`) and `view` members, `expose` works in a `ref view` inside
  a part usage, and a calc `return` can carry both a typing and a subsetting
  (`return y : Real :> base = 2 * x;`, in either order). Views declared in a use case now appear in
  the diagram list. A requirement that redefines another, and a `satisfy` body that narrows the
  requirement it satisfies, can name the features of the requirement it redefines
  (`requirement r :>> r { attribute :>> a = ...; }`), so the OMG Annex A vehicle model has three fewer
  false `unresolved_reference` warnings (26 to 23). Across the 96 documents of the OMG examples
  corpus nothing else changes.
- **Faster `spec42 check` and `spec42 model-export` on large workspaces.** Annotation and
  specialization lookups, name and scope indexes, per-document diagnostics, source loading and
  parsing, and what a one-shot `spec42 check` keeps in memory were reworked, and declaration facts
  and contextual expression rows are stored compactly. On generated workspaces measured with
  release builds (a 1,024-file, 22 MiB workspace; a 4,097-file workspace with 131,072 metadata
  annotations; medians of three runs, as reported with these changes), `spec42 check` went from
  116 s to 58 s and from 7.6 GiB to 5.0 GiB peak on the first, and from 37 s to 19 s and from 2.5
  GiB to 1.7 GiB on the second. Looking up a constraint's or case's expression on a workspace of
  131,072 constraints went from 69 s to 26 s, and `model-export` with 32,768 annotations from 160 s
  to 94 s. The diagnostics, the export and the diagram products are unchanged. A worker pool for
  parsing now starts with the `spec42` binary; if it cannot start, `spec42` exits with code 2.
- **Doc42 Viewer.** **Open Doc42 Viewer** in ModelApps opens one fixed viewer tab with a compact
  toolbar: it previews the first document and switches between documents, shows building and stale
  states only when needed, and keeps the previous PDF while regenerating. You can navigate between the
  PDF and the SysML, KerML or prose source it was generated from. With a Doc42 that supports native watching, the PDF also updates from
  unsaved project model and prose buffers; with Doc42 0.8.x it previews saved files.
- **Platform-specific VS Code packages are published automatically.** The release builds a
  package per platform (Windows x64, Linux x64, macOS Intel and macOS Apple Silicon), checks each
  one's contents, and publishes them to the Visual Studio Marketplace and Open VSX by trusted
  publishing, so each package carries only its own server binary.
- Update the zip dependency to 9.10.0. The macOS check in CI runs on `macos-15`.

## [0.66.0]

- **Upgrade notes.** Diagram products stay at schema 15 and the generator ABI is unchanged, so
  generator plugins need no rebuild. Model export is still schema 2, but `projection.connectors`
  now also lists each `bind` statement with the kind `binding`: a consumer that treats every
  connector as a wire must skip those. The bundled standard library is the OMG SysML v2
  **2026-05** release.
- **A release of bug fixes and robustness.** The parser is 0.63.1 and the OMG release is
  2026-05. Both give the same diagnostics on the OMG example corpus as before, and the
  remaining corpus findings are recorded with their reasons.
- **Create View in VS Code.** The server now advertises the Create View code action kind, so the
  editor no longer filters the action out before it reaches the server. **Create View...** was
  silent on parts and part definitions in 0.65.0 for this reason.
- **Rename and find references** follow a feature through a dotted chain (`a.b.c`) and through
  the prefixes of a qualified name (`Pkg::Type::member`), and pass-through hops no longer appear
  as relationships of the element they pass through.
- **Model export** lists `bind` statements as `binding` connectors, and requirements, concerns
  and `satisfy` members declared in the body of an occurrence definition or an item definition
  are no longer dropped.
- **Fewer false diagnostics.** Every kind of action is accepted as the target of `perform` and
  of a succession, an unnamed state that redefines an inherited state is accepted, and products
  and quotients of quantities evaluate, with the units combined (`[m] * [m]` is `[m^2]`). A
  quantity written with a compound unit, such as `18 * 1 [J / K]` or `9.81 [m / s ^ 2]`, keeps
  its unit through arithmetic, so a value written as an expression over such quantities has a
  number. A prefixed unit such as `[kilo * ohm]` is still not evaluated.
- **Diagrams.** The implicit conjugated port definition of a port definition is no longer drawn
  beside it in a General View. A Sequence View projects only its lifelines, their events and
  its messages instead of everything their types contain, so its product no longer grows with
  how deeply those types nest: a scenario whose lifelines are typed four levels deep went from
  11,741 to 85 nodes and from 727 ms to 8 ms to project.
- **Performance.** Looking up a feature's cross feature and checking a document's conformance
  rules read the entries they need instead of scanning the whole model, so diagnostics on a
  workspace of thousands of documents are much faster. Symbol tables are shared between
  requests, and interned names are found through a hash index.
- **Libraries declared in `spec42.toml`.** The editor now watches the library folders a project
  declares, so a library that changes, or that appears after the project is open, refreshes the
  model without reopening the folder. The new command `spec42 project-library-paths DIR` reports
  those folders as JSON, including ones that do not exist yet, so an integration can watch them.
- **Doc42 preview.** Doc42 can refresh its PDF beside the SysML editor as project files and
  declared libraries change, and the preview toolbar switches between documents. The guide no
  longer describes how to use Doc42: that now lives only in the Doc42 documentation.
- Syntax highlighting keeps working while the workspace rebuilds instead of refusing requests.
- Update wasmtime to 51.0.2 for RUSTSEC-2026-0691, 0692 and 0693, and update the serde and
  walkdir dependencies.

## [0.65.1]

- Embed domain libraries 0.12.1, including the thermal package and the typed verification sampling column.
- Point the examples at the drone modelling demonstration.
- Update the SHA-2 and WebAssembly tooling dependencies.

## [0.65.0]

- **Upgrade notes.** Diagram products now use schema 15. Update consumers that read diagram
  JSON and rebuild WebAssembly generator plugins against the 0.65.0 generator protocol. The
  ABI number is still 7 and the compatibility token is now `0x9dda519780e072d4`. Model export
  still uses schema 2. Language clients that called `spec42/editRequirementDocumentation` or
  `spec42/editTableAttribute` use `spec42/modelEdit` instead, and element table rows no longer
  carry `editableAttributeColumns`. The bundled domain libraries are 0.10.0: migrate legacy
  table annotations to its document vocabulary, or pin the previous domain library.
- **Views follow the SysML `render` selection.** A view's rendering, including an inherited
  one, chooses how it is drawn: element tables with column views, requirement traceability
  edges, relationship matrices, tree and textual notation, and interconnection notation for a
  compatible General View. An unsupported pairing gets a drawing diagnostic. The renderings
  for satisfaction, verification and derivation matrices ship as the bundled **Spec42 view
  renderings** library.
- **Requirements tables and matrices.** Table cells show every attribute value, including
  inherited and computed ones. A requirement that documents nothing itself shows its
  definition's documentation, rows follow the order of the model, and the Identifier column
  is left out when no requirement has a short name. Satisfaction matrices list every exposed
  requirement and candidate element, and their legend names which end the rows hold.
- **General Views.** Packages are drawn as folders holding their members, so views that
  expose packages are no longer nearly empty. Elements that are not nested in one another,
  such as a specialization tree, are laid out left to right. Use cases are drawn in their
  standard notation: stick-figure actors, the subject and objective, and labelled include
  arrows. Satisfy and other relationship usages no longer appear as unnamed boxes when their
  ends are collapsed.
- **Create View.** **Create View...** declares a standard view of the package, part, state,
  action or use case at the cursor, from anywhere in its declaration or body and for nested
  usages too, and opens it. A model without views opens on these suggestions. The Views pane
  lists views typed by a non-standard view definition with the reason they cannot be drawn.
- **The Views pane is read-only.** Diagrams, tables and matrices show the model; the SysML text
  is the one place it is edited. `spec42 diagram --default` still renders a document's default
  General View.
- **Completion.** After `:`, `:>` or `redefines`, completion offers only the definitions or
  usages that fit the declaration's keyword. Items say where they come from (a file, the
  domain or rendering libraries, or the standard library) and are ordered workspace first.
  Choosing a package writes `Package::` and opens its members, offering only what the
  qualified name can reach. When nothing fits, completion offers to create the missing
  definition just above the element that uses it.
- **Computed values.** Evaluated expression values and implicit types show inline, each with
  its own setting. The Feature Inspector lists the values a part inherits, such as a rolled-up
  mass.
- **Diagnostics.** Unresolved references name their target, and value mismatches show the
  actual and expected types.
- **Language support.** The forms parsed by sysml-v2-parser 0.62.0 are accepted, including
  n-ary connect statements, KerML connectors and successions with body-owned ends, nested
  packages in behaviour and part bodies, structure usages in states, and shared members in
  views. KerML connectors and bare connect statements keep their authored visibility. An
  interconnection view that exposes an interface definition draws its end ports and flows.
- **Performance.** Diagram projection, layout and drawing no longer rescan the whole view for
  each element, so large views open and redraw markedly faster.
- **Marketplace.** The VS Code extension is now called "Spec42 – SysML v2 Editor & Diagrams".

## [0.64.0]

- **Quantities and units.** Units are evaluated by the unit they resolve to, so aliases
  such as `[SI::kg]` and `[SI::kilogram]` are the same unit in arithmetic and comparisons,
  and a local name that hides a unit is no longer taken for it. Operators that combine
  incompatible quantity dimensions are reported, and so is a measured quantity bound to a
  scalar feature. The standard Celsius unit is accepted on Celsius temperature values, and
  volts no longer raise a false dimension warning on electric potential differences.
- **Modeling.** Part and constraint usages in state bodies resolve and are validated.
  Attribute values are accepted as flow and message payloads. State definitions no longer
  report a missing initial transition, which SysML v2 leaves optional.
- **Diagnostics.** A failed required constraint names its enclosing requirement, and the
  constraint when it has a name.
- **Doc42 in the editor.** The ModelApps sidebar section installs Doc42, finds the document
  views in the workspace, builds one or all of them, and previews the PDFs with continuous
  scrolling, Fit Page and zoom. It checks and saves the workstation's Elan8 API token, shows
  whether Doc42 access is verified, and links to the Elan8 plans.
- **Conformance.** The nightly job reports diagnostics on the pinned OMG SysML v2 corpus per
  corpus and code, and fails on any change from the committed baseline.

## [0.63.0]

- **Upgrade notes.** Diagram products now use schema 13. Update consumers that read
  diagram JSON and rebuild WebAssembly generator plugins against the 0.63.0 generator
  protocol. The ABI number is still 7 and the compatibility token is now
  `0x120f57825dc9bd06`. Model export uses schema 2.
- **Model export.** Named connector end ports retain their resolved paths. Inherited
  roll-ups evaluate in each usage's context, and a non-constant result can list each
  unbound attribute by its authored name and effective feature token.
- **Modeling.** Port usages support event occurrence members and resolve their authored
  references. Explicit `while`, `loop`, and `for` body actions retain their declarations
  and owned members, including declared parameter uniqueness.
- **Diagrams.** General Views display the authored expression for anonymous required
  constraints. Interconnection tooltips show declared port multiplicities. State and
  action diagrams place unpositioned edge labels along longer route segments.
- **Dependencies.** Updated Wasmtime to 51.0.0 along with other Rust dependencies.

## [0.62.0]

- **Connection and reference modeling.** Connection definitions support action, state,
  exhibit state, calculation, constraint and perform members. Connection usages preserve a
  multiplicity after redefinition, as in `connection c :>> lines[3]`. Parser v0.61.0
  preserves reference subsetting across more usage kinds.
- **Model export.** Item definitions retain their `abstract` and `variation` modifiers.
- **Bundled domain library 0.9.0.** Adds translational and rotational mechanics parts,
  permanent-magnet and brushless DC motors, and a stepper motor. The bundled teaching examples
  match the current upstream revision.
- **User guides.** The versioned documentation has clearer setup and workflow guides,
  and a CLI reference covering local commands and CI use.
- **Dependency updates.** Wasmtime 50.0.3 includes upstream security fixes, and the Rust
  `url` dependency is updated to 2.5.9 in the main, fuzz and Zed lockfiles.
- **Compatibility.** The semantic contract remains `state-trigger-labels-v74`, diagram
  products use schema 12, model export uses schema 2, and generators use ABI 7. Doc42 0.8.1
  embeds domain library 0.6.0. For models you plan to use in both tools, use vocabulary
  available in both bundles.

## [0.61.1] - 2026-11-17

- **Upgrade notes.** No contract, schema or ABI changes: the semantic contract stays
  `state-trigger-labels-v74`, diagram products stay schema 12, model export schema 2 and the
  generator ABI version 7.

- **Named accept payloads now resolve in transition guards and effects.** In
  `transition t first a accept command : Command if command.enabled then b;`, the guard reported
  `unresolved_reference` for `command.enabled` even though the payload type was known. Attributes
  of the payload, including inherited and nested ones, now resolve; misspelled names are still
  reported. This also removes the same false warning from the SysML v2 Annex A simple vehicle model.

## [0.61.0] - 2026-11-16

- **Upgrade notes.** No contract, schema or ABI changes: the semantic contract stays
  `state-trigger-labels-v74`, diagram products stay schema 12, model export schema 2 and the
  generator ABI version 7. Building from source uses Rust 1.100.0, pinned in
  `rust-toolchain.toml`.

- **Diagram views no longer run out of memory on enumerations.** A view whose elements have an
  enumeration-typed or self-typed feature showed every ordering of the values, so an enumeration
  with eight values could exhaust memory. Each value or recursive feature is now shown once.

- **Versioned user guides.** Each stable release publishes searchable user guides for its version.
  Help in the extension opens the guide that matches the installed release, with direct links to
  getting started and troubleshooting.

- **Domain library 0.6.0 is bundled**, with diagram depth and verdict-file metadata in its
  vocabulary.

- **Published models expose behaviour.** The published model gives state machines without
  requiring a state-transition view, the steps of an action with the expressions they settle,
  send steps (including a no-argument constructor as the signal), and canonical directional
  binding occurrence paths.

- **Dependency updates**, including `sha2` 0.11, `syn` 3, `quick-xml` 0.42 and `ts-rs` 12. Digests,
  generated TypeScript bindings and published identities are unchanged.

## [0.60.2] - 2026-11-10

- **Upgrade notes.** Project settings now live in `spec42.toml`; Spec42 no longer reads
  `syside.toml`. Copy settings needed by Spec42 into `spec42.toml`, and move external library
  folders from `include` to `library_paths`. Keep `syside.toml` if another tool needs it.
  `include` and `exclude` select in-project sources; patterns that leave the project are errors.
  Model export schema 2 adds `envelope.admitted.workspace`. The semantic contract stays
  `state-trigger-labels-v74`, diagram products stay schema 12, and the generator ABI stays version 7.

- **Project configuration no longer silently empties a model.** `spec42.toml` source filters and
  `library_paths` work in the CLI and language server, including projects with `.project.json`
  dependencies. A check or export fails when every requested source was excluded. Explicitly
  targeted library documents continue to report diagnostics.

- **Model exports can include referenced library definitions.** Use
  `model-export --library-elements referenced` to include typing, specialization, subsetting,
  and redefinition targets transitively, together with their owned library members. Unrelated
  definitions remain out of the export. The default `none` keeps workspace-only elements;
  `all` includes all admitted library and external elements, excluding the standard library.

- **Views can use definitions that specialize standard views.** A view typed by a library
  definition such as `view def ContextView :> GeneralView` no longer reports
  `view_type_non_standard`.

## [0.60.1] - 2026-11-08

- **Upgrade notes.** No contract, schema or ABI changes: the semantic contract stays
  `state-trigger-labels-v74`, diagram products stay schema 12, model export schema 2 and the
  generator ABI version 7.

- **Diagrams with quantity units no longer stop with an internal error.** A state machine or
  action whose expressions use quantity units, such as a transition effect that assigns
  `remaining + 60 [s]`, stopped `spec42 diagram` and every consumer of the diagram product
  since 0.58.0. Relationship kinds that no diagram has a notation for, such as a quantity's
  unit, are now skipped, and nothing that was drawn before changes.

## [0.60.0] - 2026-11-08

- **Upgrade notes.** No contract, schema or ABI changes: the semantic contract stays
  `state-trigger-labels-v74`, diagram products stay schema 12, model export schema 2 and the
  generator ABI version 7. Only diagram drawing changes, so action flow and interconnection
  figures may lay out differently from 0.59.2.

- **Action flow parameters stand on the top and bottom edges.** In an action flow drawn top to
  bottom, an action's inputs stand on its top edge and its outputs on its bottom edge (SysML v2
  `param-t` and `param-b`), so flows between them run straight down instead of looping out to
  the sides. Parameters are packed from the left end of the edge, which keeps its middle free for
  successions; a succession that layout still runs through a parameter or its name is rerouted
  around them. An action that holds its own flow keeps its parameters on its sides, as do all
  actions in a left-to-right flow.

- **A bus on a closed part is one port.** In an interconnection view limited in depth, a port with
  nested ports, such as a wiring harness modelled as a bus of signal ports, is drawn on a closed
  part as that one port, and the connections to its signals end on it, so a harness shows as one
  line per end. An open part still shows the nested ports its parts connect to. The port-family
  legend lists only the families of the connections that are drawn.

- **Ports without a direction face what they connect to.** An interconnection view turns a port
  with no direction, such as a bus port, towards the parts its connectors lead to, so connectors
  no longer loop around their part or the whole view.

## [0.59.2] - 2026-11-07

- **Upgrade notes.** No contract, schema or ABI changes: the semantic contract stays
  `state-trigger-labels-v74`, diagram products stay schema 12, model export schema 2 and the
  generator ABI version 7.

- **Qualified references resolve through visible memberships.** Looking up an element by a
  qualified name, as document generators do for names written in prose, now follows public
  imports, aliases and inherited members, the way names in SysML source already resolve.
  `Aliases::mass` finds `Budgets::mass` when `Aliases` declares `public import Budgets::*;`, and
  `Architecture::Module::latency` reaches `latency` through `alias Module for Parts::Integration;`.
  Private imports are still not followed, a member a namespace owns still wins over an imported
  one, and a name that ends at an alias still names the alias.

## [0.59.1] - 2026-11-06

- **Upgrade notes.** The semantic contract version is now `state-trigger-labels-v74`, so earlier
  publications and serialised models are not reused. The generator ABI, diagram schema 12 and
  model export schema 2 are unchanged.

- **State diagrams show what triggers a transition.** Timed triggers such as
  `accept after dwellTime` and typed payloads such as `accept c : InvokeReset` appear on the
  arrow, where they were missing or replaced by the transition's name, which now shows in its
  tooltip. Entry, do and exit actions that refer to an action by name are listed in their state.
- **Easier-to-read state and sequence diagrams.** States are larger and closer together, and a
  state with no actions centres its name. A transition from a nested state to one outside its
  container no longer runs along the container's border. Sequence headers keep long part and
  type names in full instead of shortening them.
- **Copilot edits no longer add stale diagnostics.** The VS Code extension only sends files and
  unsaved new documents to the language server, so Copilot chat edit histories, code blocks and
  revision previews no longer count as extra copies of your models.
- **`spec42 diagram` warns about an empty view.** When a view's expose and filter declarations
  select nothing, the command prints `warning[empty_diagram]` on stderr. The JSON on stdout is
  unchanged.

## [0.59.0] - 2026-11-05

- **Upgrade notes.** **Models may report new errors and warnings.** A computed value whose type
  is unrelated to its feature is now an error (`attribute n : Boolean = 1 + 2`), and one that
  narrows it without proof is a warning (`attribute n : Natural = 11 - 1`), for bound values and
  defaults alike. Reference values and `satisfy … by` operands are checked against the receiving
  feature or requirement subject: an error when the types cannot share an instance (a class and a
  data type, or disjoint types), a warning otherwise. A constraint inherited by a usage that binds
  all its inputs and evaluates to false now warns at that usage. The semantic contract version is
  now `diagram-syntax-diagnostics-v73`, so earlier publications and serialised models are
  not reused. **Model export is schema 2**: expression trees add `invocation`, `sequence` and
  `meta-cast` nodes, and elements add `effective_name`, `effective_qualified_name`,
  `multiplicity_expressions`, `exposure`, `evaluation`, `analysis`, `membership.role` and
  `trigger_kind`. Diagram products are **schema 12**, adding unsupported-syntax diagnostics and
  their source ranges; consumers must accept the new schema and regenerate diagram products.
  The generator ABI stays **version 7**, but its compatibility token has changed:
  **rebuild generator plugins against this release.** An unsupported invocation node now lists
  its callee before its arguments, and `featureDirection`
  is set on every directed member, not only ports, so guests must not use it to recognise a port.
  Direct consumers of the parser AST must handle serialization version **292**.
  **Update the backend and VS Code extension together**: the Views panel now requests
  `spec42/diagramPresentation`, which older servers do not support.

- **Values are type-checked.** Scalar results are typed from the library's operator and function
  signatures, so `Integer` arithmetic bound to `Natural` is no longer accepted just because it
  folds to a nonnegative number, while `Positive` sums and products stay `Positive`. Operator
  signatures resolve without importing the function packages. The few library findings that need
  constraint reasoning to prove are warnings, tracked in #437.
- **Inherited constraints are evaluated in context.** When a usage supplies every input of a
  constraint or derived value it inherits, Spec42 evaluates it there, including through unnamed
  redefinitions and contextual `self` and `that` references. A false verdict is reported at the
  usage, with the authored constraint linked. Unbound inputs, cycles and unsupported calculations
  stay explicitly unresolved rather than failing.
- **Model exports carry what the model settles.** Exports keep effective names for unnamed
  redefinitions (no more `Pkg::c::`), the expressions behind multiplicity bounds and their values,
  whether an `expose` is recursive, evaluation values and analysis verdicts, and function, calc and
  `meta` expressions as structured nodes. State exports keep port members, `when`/`at`/`after`
  trigger kinds and arguments, entry/do/exit roles, and transition effects with their typing.
- **State machines.** Shorthand transitions (`state a; accept E then b;`) keep their source and
  are drawn, dotted endpoints such as `first p.x` keep their roles, and effects such as
  `do action notify : Notify` are modelled as perform actions. A transition may cross into a
  sibling composite state; transitions between parallel regions and unrelated machines are still
  reported. Declared `entry`/`do`/`exit` actions are `PerformActionUsage`s, and state bodies may
  declare ports.
- **Name resolution.** A recursive import (`P::**`) imports the inherited public members of the
  namespaces it reaches, such as the features a requirement subject gets from its type, honouring
  visibility and local redefinitions. It does not reach into members nested inside inherited
  features, which kept the OMG Annex A model free of false `ambiguous_reference` errors. Imports that keep changing between passes are reported as nonconverged
  instead of stalling. A feature chain after `->select { … }` resolves through the selection
  result.
- **Views.** View definitions and usages may declare attributes such as a document number or a
  section heading. `render Views::asElementTable;` no longer reports
  `view_rendering_invalid_target`.
- **Views panel.** Fit View, Go to View Definition and Export are icons in the panel title.
  The export menu offers SVG, PNG, transparent backgrounds and Copy view JSON. The header keeps
  the view selector with the view kind and status beneath it.
- **File icons.** SysML and KerML files use the Elan8 icon in light and dark themes, unless the
  selected file icon theme supplies its own matching icons.
- **Reliable view updates.** Views refresh from analysis notifications, with the catalog and
  drawing taken from the same publication. Switching views while analysis is pending recovers
  automatically, and unsupported syntax has clickable diagnostic locations in the view details.
- **Diagrams.** General views show the effective `in`/`out` direction of members inherited under
  a conjugated port, label an unnamed redefinition with the name it redefines and leave other
  unnamed members unlabelled instead of using the metaclass name, and interconnection views of a
  part definition draw one frame instead of two.
- **Zed releases.** Releases still include the Zed extension artifact, but no longer automatically
  submit an update to the Zed extension registry.

## [0.58.1] - 2026-11-01

- **Upgrade notes.** The semantic contract version is now `measurement-reference-operands-v63`, so
  earlier publications and serialised models are not reused. The generator ABI and diagram schema
  are unchanged.

- **Coordinate frames and scales in `[ ]` are accepted.** The library defines `[` for any
  measurement reference, not only units. `(0, 0, 0) [spatialCF]` and `20 ['°C_abs']` no longer
  report `unknown_unit_symbol`, which clears those warnings on valid OMG models, including Annex A.
  A name that is not a measurement reference still reports it.

## [0.58.0] - 2026-11-01

- **Upgrade notes.** **Models may report new errors.** The parser now follows the grammar more
  strictly: a `/* */` comment between the tokens of a declaration, a `;` after a result expression
  (`1 + 2;`), `library standard package`, `final name;` and `final state name;` are parse errors,
  and a qualified name resolves only through public members. Use `//` or `//* */` notes, remove the
  `;`, write `standard library package`, finish a state machine with a transition to `done`, and
  reach private or protected members by simple name from inside their namespace. A unit in `[ ]`
  must now be in scope: `30 [A]` needs an import of `SI::ampere` or `SI::*`, or `SI::A`. Diagram products are **schema 11**, with node `presentationKey` and
  `multiplicity` and interconnection `metadata.portFamilies`; consumers must accept
  `schemaVersion` 11. The generator ABI is **version 7** with semantic API **0.5.0**: **a generator
  plugin built against 0.57.0 must be rebuilt.** The semantic contract version is now
  `state-done-finality-v62`, so earlier publications and serialised models are not reused. Hierarchy
  clients must retain item data in follow-up requests. Building the VS Code extension requires
  Node.js 22.12 or newer, and regenerating its lockfiles requires npm 11.

- **Responsive editing.** Rapid changes replace obsolete analysis instead of queueing it, the
  editor shows the current analysis status, and the previous source and analysis stay coherent
  when a rebuild fails. Stale editor updates no longer replace newer text or a reopened buffer,
  and views keep their viewport and disclosure across publications. Library configuration rescans
  are bounded, and project and library changes preserve unsaved editors.
- **Imports repair themselves.** Quick fixes import or qualify a referenced element, create a
  missing definition, and make an implicit redefinition explicit. Completion offers out-of-scope
  types and adds their private import in one step, and **Add all unambiguous missing imports**
  repairs a whole file.
- **Completion keeps up while you type.** It no longer opens on every space or hijacks Enter, and
  offers only a namespace's or feature's members after `::` and `.`.
- **Diagnostics catch more real mistakes.**
  - Non-Boolean guards are reported on transitions and on conditional successions, and non-Boolean
    constraint, assert and require bodies are judged by their result type, not only when they fold
    to a literal.
  - A definition that specializes a usage, or a usage that subsets, redefines or references a
    definition, is reported.
  - A qualified name to a private or protected member names that member and links to it.
  - A `;` directly after a closing `}` is reported.
  - A bracketed unit resolves by name, so a unit out of scope is reported, and a name that is not a
    unit reports `unknown_unit_symbol`.
  - `duplicate_root_package` warns when two root packages in a workspace share a name.
  - `multiple_final_states` is retired, and a transition to `done` or to an inherited state no
    longer reports `transition_endpoint_invalid_context`.
  - A body still open at end of input keeps its members, and an import without visibility keeps its
    target, so one unfinished line no longer hides the rest of the file.
  - The validation guide documents how follow-on diagnostics are reported.
- **Name resolution follows the specification.** `import all` imports members whatever their
  visibility, a nested package honours its visibility, and references through an alias, including
  one re-exported by a public import, resolve to the aliased element. Importing a single member
  brings in its short name too, so `import SI::ampere` makes `A` visible.
- **More valid models parse.** Case and analysis bodies accept control nodes, `item` members and
  structured action nodes. `include` accepts feature chains and a full usage declaration.
- **Sequence views are reliable.** Repeated and anonymous messages no longer produce false ordering
  cycles, useful partial drawings are preserved, and projection limitations are shown with
  actionable detail.
- **State Transition Views show `done`.** A transition to `done` is drawn, ending at a final node.
  It was dropped before.
- **Action flows read better.** Parameters use SysML parameter notation instead of port squares, a
  nested action draws its own start and done inside it, `then assign` connects to the member before
  it, and named terminate and assign nodes are single nodes.
- **Interconnection views** colour connectors by port family, so related and conjugated ports
  share a colour, and show a legend.
- **Diagram labels** show a usage's multiplicity (`joints : Motor [6]`) instead of drawing
  multiplicity and expression internals as boxes.
- **Editor fixes.** Multiline documentation formatting, folding, structured loop semantics, nested
  state readability, and semantic highlighting of statement keywords, action names and terminate
  targets. Navigation, rename, formatting, outlines and selection are safe with Unicode text and
  current editor versions. Readiness is announced before diagnostics are published.
- **Generators** retain resolved relationships beside unsettled ones, receive named metaclasses for
  every element kind, and can query expression trees, connector feature chains and the succession
  a `then` member declares.
- **Security.** Update the archive reader, WebAssembly runtime and extension dependencies to fix
  security advisories.
- **Performance measurement.** Opt-in measurements cover edit-to-view refresh and diagram rendering
  phases, and live editor benchmarks use reproducible inputs.

## [0.57.0] - 2026-10-22

- **Upgrade notes.** Diagram products are **schema 7**: browser metadata carries `rows` (row
  key, membership, member state), and grid metadata carries a `layout`, node-index `columns`, and
  cells naming the edge they show; consumers must accept `schemaVersion` 7. The generator ABI
  fingerprint changed: **a generator plugin built against 0.56.0 must be rebuilt.** The semantic
  contract version is now `spec-rule-burndown-element-kinds-v52`, so earlier publications and
  serialised models are not reused. The informational `view_expose_empty` diagnostic is gone. Join
  and control nodes no longer report `missing_library_anchor`. Projects can now limit their
  sources with `syside.toml` `include`/`exclude`. The bundled domain libraries are now
  [0.5.0](https://github.com/elan8/sysml-domain-libraries/releases/tag/v0.5.0), which adds
  systems-engineering roles, document composition and software architecture vocabulary; existing
  0.4.0 definitions keep their names.

- **Diagrams of real models read better.**
  - Sequence views draw lifelines in declaration order, headed `name : Type`, and label messages
    `name : Payload`.
  - State transitions are labelled `trigger [guard] / effect` with their authored guard and
    effect, each label laid out on its own transition.
  - Action flows run from one parameter square to the other, around actions and parameter names,
    and an action holding a flow shows its own parameters on its border.
  - Interconnection ports stand on their part's boundary, and a flow along a connector is drawn as
    an arrow on that connector instead of a second line.
  - General-view edge labels such as «allocate» keep clear of nodes and other lines.
  - Every standard view is drawn in its native SysML `«view»` frame.
- **Browser views are membership trees** of the exposed elements in declaration order, inherited
  members marked with `^`; deeper branches load when they are expanded, so large models stay
  responsive.
- **Grid views are relationship matrices** of the allocations, dependencies, bindings and
  specializations between the exposed elements (rows are source ends, columns target ends), or a
  table of the exposed elements when none relates them.
- **Views panel.** The VS Code Diagram panel is now **Views**: views are grouped by owning
  namespace and sorted by name, *Go to definition* opens a view's declaration, the canvas follows
  the editor theme, the viewport survives refreshes, and SVG/PNG export uses a white or transparent
  background.
- **Feature Inspector** leads with the element's qualified name, its kind and its documentation.
- **Views typed by inherited view definitions and Boolean metaclass filters** are listed and
  drawn, and a state-transition or action-flow view is no longer also listed as an interconnection
  view.
- **Syntax highlighting** colours `flow` and `message` usages in every owning body.
- **Calculation expressions resolve their callbacks and indexed accesses.** A collection
  callback such as `sum(contributions->select { in c; c.active })` keeps its body in its own
  scope, so its parameters and locals resolve there instead of in the caller. Indexed member
  access such as `edges#(i).vertices` resolves the member through the indexed result's type,
  including nested indices and casts (`(edges#(i) as Edge).vertices`). Calculation aliases and
  bare returns are accepted. Evaluating callbacks and indexed occurrences remains explicitly
  unsupported; see [Calculation expressions](docs/user/CALCULATION-EXPRESSIONS.md).

- **Quieter view validation.** Remove the informational `view_expose_empty` check from
  Spec42, including the CLI and VS Code. Unresolved expose targets are still reported.

- **Generator runtime security.** Upgrade Wasmtime to 48.0.7, addressing
  RUSTSEC-2026-0378 and RUSTSEC-2026-0379.

- **Project source scope and installed Sysand dependencies.** CLI and VS Code share project-root
  `syside.toml` source selection and load locked dependencies from Sysand environment metadata,
  with explicit errors for missing, stale, or unsupported installations and no implicit downloads.

- **Smaller diagram products (schema 6).** A diagram product now carries only authored
  relationships. The library-implied subsetting, type featuring and redefinitions of every
  projected element, and the references, sources and library documents they pulled in, were most
  of its bytes, and no drawing read them; they remain available through the semantic query. The
  language server also sends products as compact JSON. Together, a product the editor receives is
  about a third of its previous size (35% across the example and robot-vacuum views), so large
  views stay well clear of the editor's 16 MiB limit, and a view that still exceeds it is
  reported with its size and element counts. `spec42 diagram --view … --stats` shows where a
  product's bytes go. This release ships it as part of schema 7 (see the upgrade notes); the
  existing field names and shapes are unchanged, and `spec42 diagram --format json` still writes
  pretty-printed JSON.

- **Bounded concurrent publication checks.** Snapshot runs time out with phase, active-fixture
  and thread-state evidence. A repeatable stress runner exercises snapshot and LSP integration
  workloads together, preserves individual logs and kills timed-out process trees.

- **Project analysis reliability.** Relative custom-library paths use the original first workspace
  folder at startup and after configuration changes. Missing-file containment uses the same Windows
  drive-letter identity as admitted library roots. Project diagnostic counts remain visible
  while the server is rebuilding. A failed publication reports its phase and source identity, and
  the editor warns when the previous analysis remains visible.

- **Parser 0.58.0 / AST 284.** Retains all usage typing targets (except `occurrence` usages,
  which the parser still types with a single target), extended body members,
  nested action definitions and case usages, variants, and complete state-action declarations,
  specializations and values. `model-export` and generator consumers should process every authored
  typing relationship; a usage may have several targets. State-action names and values now appear
  in the existing declaration and expression contracts. The wire schema is unchanged.

- **Domain libraries 0.4.0, packed by `spec42 bundle` everywhere.** Pins the redesigned Elan8
  domain libraries (generic and technical vocabulary under `model/`, with `Elan8` as the umbrella
  package); archive paths are now `model/generic/...` and `model/technical/...`. A library
  checkout is packed from its own `.project.json` with the config's `pack.exclude`, exactly as its
  release is, in `spec42 bundle`, the library catalog build script and
  `scripts/fetch-kpar-libraries-bundle.sh`; `pack.kind` and the `domain-roots` layout are removed.
  A sibling checkout that is not the pinned version is skipped rather than packed under the pin.
  A library archive left by an earlier build is reused only when it is the pinned version, so a
  pin bump no longer embeds the previous library.

## [0.56.0] - 2026-10-17

- **Upgrade notes.** The semantic contract version is now
  `spec-rule-burndown-element-kinds-v49`; consumers of `model-export` and the published model
  must accept the new element kinds, derived collections and the diagram `Conjugation`
  relationship kind listed below. The diagram compatibility token changed: **a generator plugin
  built against 0.55.0 must be rebuilt.** The `method` managed library is no longer bundled.
  Results can change for models that were clean on 0.55.0: the non-normative
  `missing_final_state` advisory is gone, SysML definitions using KerML-only `disjoint from`
  headers report syntax errors, and new KerML/SysML validations can report on existing models.
  Pins sysml-v2-parser `3ac51ee4` (`PARSE_AST_VERSION` 283).

- **Workspaces with several documents no longer lose their semantic publication.** Per-document
  lowering left each authored reference pointing at the first document. A feature-reference
  check then read a later document's ranges against the first document's lines: the diagnostic
  landed in the wrong file, or the whole build failed with `ConstructionFailed`, as on a
  SysML-v2-Release workspace where `workspace/symbol` returned nothing.

- **Semantic metadata keywords supply inherited members (#279).** Keyword-implied
  specialization participates in name resolution, including chained semantic metadata and
  bare `#keyword def` declarations. SysML definitions using KerML-only `disjoint from` headers
  now report syntax errors; KerML classifier disjoining remains valid.

- **State behavior may remain active.** Stop emitting the non-normative
  `missing_final_state` advisory; SysML 2.0 does not require a transition to `done`.

- **Views and behavior follow declared model facts (#284–#287).** General, Browser and Grid
  views retain port-definition conjugation without panicking. Action bodies admit typed view
  usages, and semicolon entry/do/exit action declarations no longer produce false unresolved
  references. Sequence messages follow event successions and transfer causality rather than
  message names; cyclic ordering remains explicit. Adds the diagram `Conjugation` relationship
  kind and advances the semantic vocabulary to v49; pins parser AST 282.

- **Repeated redefinitions resolve inherited targets consistently (#255).** Sibling features no
  longer shadow a redefinition target as their effective names settle. Repeated anonymous ends
  retain namespace collision warnings without spurious target ambiguity; genuinely ambiguous
  inherited targets remain ambiguous.

- **State entry, do, and exit actions are derived collections.** `deriveStateDefinitionEntryAction`,
  `deriveStateDefinitionDoAction`, `deriveStateDefinitionExitAction`, and the matching state-usage
  rules project the first owned state subaction of that kind. `deriveStateDefinitionState` projects
  the nested state usages. Calculation, allocation, rendering, and view definitions project their
  matching owned usages. Case definitions and usages project their actor and subject parameters
  and their first objective requirement. A view projects its first rendering and its composite
  satisfied viewpoints. A port definition projects its conjugated port definition. A classifier
  projects its owned subclassifications, and a feature projects its first reference subsetting
  and cross subsetting, its cross feature, and its feature target. A function or expression
  projects its first owned return parameter. A behavior projects its steps. A multiplicity
  range projects its lower bound, upper bound, and bound sequence from the expressions it owns.

- **Feature chain targets and inverses are derived collections.** `deriveFeatureChainingFeature`
  projects the owned feature-chaining relationship, and `deriveFeatureOwnedFeatureInverting`
  projects an owned `inverse of` relationship. The other KerML element, namespace, and feature
  derivations stay uncovered where the pinned body branches, calls an operation, or needs a
  relationship identity this publication does not own.

- **A control node outside an action is reported.** `validateControlNodeOwningType` (SysML
  8.3.17.6) warns with `control_node_invalid_owner` when a decide, merge, fork, or join node is
  owned by a type that is neither an action definition nor an action usage, such as a constraint
  definition. Calculation and state definitions still qualify, because they specialize action
  definitions.

- **Nested usages take their library specializations.** Composite SysML usages now use the
  effective `isComposite` derivation, so a part inside an item subsets `Items::Item::subparts`,
  a step inside a behavior subsets `Performances::Performance::enclosedPerformances`, and the
  other contracted nested-usage checks resolve the same way. `event occurrence` consults the
  `EventOccurrenceUsage` contracts. A bare `connect` and an interface end count as owned ends,
  so binary connections and interfaces specialize `binaryConnections`, `BinaryInterface`, and
  `binaryInterfaces`. The XMI anchor `Items::Item::subitem` resolves to the library feature
  `Items::Item::subitems`. A two-ended connector typed by an association structure subsets
  `Objects::binaryLinkObjects`.

- **The Elan8 method libraries are no longer bundled.** `elan8/mbse-methodology` no longer ships a
  SysML library: its decisions, assumptions and risks overlap the standard `ModelingMetadata` and
  `RiskMetadata` libraries, and real models did not use the rest. The `method` managed library,
  its pin (`config/libraries/method.json`), its reference page and its CI bundle are removed; the
  domain libraries remain. `--disable-kpar-library method` and a `method` entry in
  `spec42.disabledLibraries` are still accepted and have no effect.

- **General views retain hierarchy and cross-links.** Ownership is drawn with nested boxes;
  filtered allocations between exposed endpoints are included even when their owner is outside
  the view. Reference membership stays distinct from composition, and allocation, redefinition
  and reference-subsetting symbols follow SysML 2.0 graphical notation.
  Explicit per-node expansion choices take precedence over the export depth default.
  Interconnection views retain connections owned outside separately exposed modules;
  closing a module also hides its internally owned boundary-to-boundary connections.
  Edge labels stay on routed segments, and interconnection exports include their full view frames.

- **The editor opens an interconnection view one part at a time (#262).** It drew every level
  of parts. It now starts with the exposed parts and their direct parts closed; a part with parts
  of its own carries the `+` / `-` control the general view has, and a connector ending inside a
  closed part ends on a proxy at its boundary. `spec42 diagram` output is unchanged.
- **Interconnection views follow the notation (#262).** A port shows the direction of its
  directed features and those of its definitions, reversed by a conjugated typing; the derived
  direction is a lowering fact kept apart from the authored one. A flow between features of two
  ports is drawn between those ports, with its item. Names and port labels are written in full,
  and a conjugated port is labelled `name : ~Type`.
- **General views follow the notation (#262).** Compartment labels are centred, italic and lower
  case, with `…` for members left out; a long member list continues in columns; typing,
  subsetting and specialization lines go around boxes instead of through them.
- **Diagram product and generator ABI (#262).** A diagram node carries `featureDirection`;
  `DiagramElement` gains `feature_direction`, which changes the compatibility token again.

- **Action flow views show the whole flow (#262).** Only `first a then b;` between two named
  actions was drawn. Now drawn as well:
  - the `then` shorthand. Its succession starts at the nearest occurrence usage written before it
    (SysML 7.17.4), settled where the body is lowered and published to the diagram projection;
  - start and done nodes; decision, merge, fork and join nodes; accept, send, perform,
    assignment, if and loop actions. Kinds the generator vocabulary has no name for take their
    notation role from the metamodel instead of `unsupported`;
  - parameters on the boundary of their action, inherited ones included, and flows between the
    actions that own two parameters. Accept and send actions carry their flags; a send action
    was drawn as a final node;
  - conditional successions with their guard in brackets, and `[else]`.
- **Two lowering corrections (#262).** `if g then x; else y;` without braces is a guarded and a
  default target succession of the body it is written in (8.2.2.17.8), not an `IfActionUsage`;
  `if g { … } else { … }` is unchanged. `then accept …;` is the anonymous `AcceptActionUsage` it
  declares, not a trigger on the enclosing action. No diagnostics change.
- **State transition views show state actions and nested states (#262).** Entry, do and exit
  actions are listed in a `state actions` compartment; a state that owns states shows them,
  their transitions and its initial node inside it. Three or more transitions with one trigger
  into one state share a line and one label. Both behaviour views are drawn in a frame carrying
  the view's name, and action flows and sequences are spaced by the labels they hold.
- **Diagram product and generator ABI (#262).** A diagram node carries `stateSubaction` and
  `successionGuard`, and `direction` is set for every directed feature; `schemaVersion` stays 5.
  `DiagramElement` gains `state_subaction` and `succession_guard`, which changes the
  compatibility token: **a generator plugin built against 0.55.0 must be rebuilt.**

- **Malformed textual notation is diagnosed precisely.** Unquoted reserved declaration names,
  bare imports, and semicolons terminating result expressions produce parser diagnostics.
  Quoted names remain valid, malformed names remain unresolved, and parsing and cache identity
  preserve the source language. Pins sysml-v2-parser `5d5455b4` (AST 280) and semantic contract
  v47 (#230).

- **Inherited names and literal bindings are checked.** Typed usages report inherited feature
  collisions and missing `:>>` operators. Namespace comparisons use metaclass conformance and
  effective names; scalar literals must satisfy every receiver type, including quantity types (#230).

- **Engineering constants evaluate through quantities and feature chains.** Same-unit arithmetic,
  numeric scaling, and `NumericalFunctions::sum`, `max`, and `min` fold constant operands.
  Feature chains honor usage redefinitions, compound unit literals retain their authored unit
  syntax, and operations needing unit conversion report an explicit failure (#259).

- **Feature queries preserve redefinition and member order.** Effective feature lists exclude
  replaced inherited features, ordered owned/nested derivations retain authored order, and a
  dedicated query exposes effective names with provenance while retaining authored names (#208).

## [0.55.0] - 2026-10-12

- **Feature Inspector starts with directly inherited features.** Features declared by more
  distant ancestors remain available under **Show all inherited features**, with their declaring
  types preserved.

- **Inspecting standard-library definitions works outside the workspace.** Navigating to a
  definition such as `Boolean` or `String` no longer produces feature-inspector errors about
  the document being outside the configured projects. Library inspection uses an admitted
  project publication and retains project context when navigating into shared libraries.
- **Upgrade notes.** The semantic contract version is now
  `spec-rule-burndown-element-kinds-v43`; consumers of `model-export` and the published model
  must accept the new element kinds and memberships listed below. Three changes alter results
  for models that were clean on 0.54.1: members without authored visibility are public in every
  namespace (#231), comment and documentation bodies are published processed instead of as
  authored (#210), and the many new KerML/SysML validations can report on existing models.
  Pins sysml-v2-parser `c28ca768` (`PARSE_AST_VERSION` 268).
- **An inherited `perform Pkg::action;` can be redefined by name.** `part variant :> family {
  perform action :>> providePower { ... } }` reported `unresolved_reference` when `family` wrote
  `perform Tree::providePower;`. An anonymous perform usage is named by the action it performs
  (`PerformActionUsage::namingFeature`); spec42 only derived names from redefinitions, so it
  resolved the name only when the action happened to be lexically visible. That name does not
  also implied-redefine the performed action, and a qualified redefinition can step through the
  perform (`action :>> providePower::generate`).
- **`perform` in an action usage body is accepted (#256).** `action group { perform stepA; }`
  reported `unexpected keyword perform in action body`; only an action definition body took the
  member, although both are the same `ActionBody`. A function tree can now be written with
  usages. Accepted with it: an action usage with a value (`action :>> generate = fourCylinder;`),
  `then while`, `then loop` and `then for` succession targets, `perform` inside a `timeslice` or
  other occurrence usage body, `perform a redefines b;`, and a keyword-less action body member
  that starts with `:`, `:>` or `:>>`. Pins sysml-v2-parser `c28ca768` (`PARSE_AST_VERSION` 268),
  the merge commit of `elan8/sysml-v2-parser#185`.

- **Diagram notation follows SysML 8.2.3 more closely.** An assessment of the general,
  interconnection, state transition and action flow views against the graphical notation is
  in `docs/reference/DIAGRAM-NOTATION-ASSESSMENT.md`. Fixed from it:
  - A transition ends in an open arrowhead and its label is plain text, not a framed box.
  - A state shows `Â«stateÂ»` above its name.
  - A part that shows its parts keeps the solid outline of a part; it was dashed, which is the
    notation of a reference.
  - A part drawn closed is marked by `...` in its lower left corner, and a connector that ends
    on a feature inside it ends on a proxy, a filled dot on the boundary labelled with the
    feature's path. Each proxy has its own row, like a port. Parallel relationships retain
    their identities and kinds when they share a proxy.
  - Names and types in an interconnection view are no longer cut at 18 characters, nor port
    labels at 20; the part is as wide as its labels need.
  - A port label sits outside the part, beside its port, and a port usage with an authored
    direction carries an arrow in its square. A part is as wide as its name and type.
  - In a general view the definition (typing) line is solid with a hollow triangle and two
    dots at the definition, and the subsetting line is solid with a hollow triangle. Both were
    dashed with an open arrowhead.
  - The shaded header of a part in an interconnection view holds its keyword, name and type;
    the type line hung below it. The shading no longer paints over the part's border.
  - Roots of an interconnection view that are not connected to each other are spread over
    columns with layout partitions instead of stacking in one. The same is prepared for the
    parts inside a container, but the pinned `elkrs` honours partitions on the top-level
    graph only.
  - A sequence view places lifelines 176 px apart and messages 52 px, and an exported one is
    as wide as its lifelines and title, so long titles are not cropped.
  - The figure of an interconnection view includes its ports and their labels.

- **Diagrams are laid out to be read on a page.** A figure exported for a document came out
  with text of 0.2 to 4 pt once it was fitted to an A4 page: boxes had a fixed size whatever
  they held, parts and states were 140 to 230 px apart, a state machine always ran left to
  right, and every figure was padded out to a 1280 x 900 canvas. The editor shows the same
  layout, so the same diagrams needed constant panning there.
  - A state is as large as its name and its `entry`/`do`/`exit` lines; a part in an
    interconnection view as large as its name, type and port labels. A container takes the size
    of its content.
  - Spacing is what orthogonal routing and labels need. In an interconnection view the gap
    between facing parts grows with the longest connector name it has to hold.
  - A state machine is laid out both across and down, and the one that is larger on an A4 page
    is kept, unless `stateLayoutDirection` chooses. It starts at its initial state.
  - A port of the outermost part of an interconnection view sits on the side its inner
    connectors lead away from.
  - An exported figure is as large as its content plus a 16 px margin; the background covers
    exactly the view box.
  - A general view that shows containment is laid out as a compact tree instead of one row
    for each depth: members without members of their own are listed below their owner, other
    members stand side by side and wrap into rows, and the wrap that is largest on an A4 page
    is kept. A box is as narrow as 120 px when its text allows.
  - `spec42 diagram --depth <levels|all>` (default `1`) limits how many levels a view draws
    below its exposed elements. In an interconnection view a part with deeper content is drawn
    closed, and a connector that ends inside it ends on a proxy on its boundary. In a general view deeper members stay listed in the compartments
    of the last level drawn, as in the editor before an element is expanded. The diagram
    product is unchanged. `diagram_draw::Nesting` and
    `pipeline::render_svg_from_payload_str_nested` expose the same choice to embedders; the
    editor still draws every level of an interconnection view.

- **`satisfy` of a requirement definition is reported (#251).** `satisfy ReqDef by drone;`
  reported nothing: `satisfy_invalid_endpoint_kind` accepted any requirement, definition or
  usage. `validateSatisfyRequirementUsageReference` requires a requirement usage. Write `satisfy
  requirement : ReqDef by drone;`.
- **A usage typed by a usage is reported (#251).** `out power : electricPower;`, where
  `electricPower` is an ISQ attribute usage, types a feature by a feature. `incompatible_type_kind`
  covered only a part typed by a part; it now covers every SysML usage, since `Usage::definition`
  is a Classifier. KerML features are not affected. Pins sysml-v2-parser `b4a26e22`
  (`PARSE_AST_VERSION` 267), which reads `ref x :> y` in an action body as a subsetting; before,
  the Systems Library's `ForLoopAction` would have been reported.
- **`#Tag` before a member of a part, requirement or action definition body annotates that
  member.** `part def P { #Tag calc c; }` and `requirement def R { #Tag attribute note; }`
  reported `unsupported_part_definition_member` / `unsupported_requirement_definition_member` and
  dropped the annotation; only `#Tag dependency` was bound there. These bodies now use the same
  binding as package and part usage bodies.

- **Keyword-less members of a `metadata def` are reference usages.** `metadata def M { :>
  annotatedElement : SysML::RequirementUsage; }` was lowered as an attribute, because the parser
  returned the same node for it as for `attribute x;`. An attribute implies `Base::DataValue`,
  which no metaclass specializes, so `metadata_annotated_element_incompatible` fired on every
  use of such a definition, including the standard library's `MeasureOfPerformance`,
  `CauseMetadata` and `DerivedRequirementMetadata`. The member is now a `DefaultReferenceUsage`
  (`ref :>> annotatedElement : T;` a `ReferenceUsage`), per the grammar. Their type references
  also seed the library closure, so `SysML::â€¦` resolves when only such a member names it. Pins
  sysml-v2-parser `7217b9e4` (`PARSE_AST_VERSION` 266).
- **Association end-type rules wait for the Links library.** An end with no authored type takes
  its type from the `Links::BinaryLink` / `Links::Link` end it redefines. Without that library
  `assoc Pair { end feature x; end feature y; }` reported `association_end_type_not_one` twice
  and `association_related_types_insufficient` once. An empty type set is now left unanswered
  when the publication has no resolved link anchor.
- **`#Tag` prefix metadata is owned through an OwningMembership.** It was published with a
  feature membership, so `#Security enum def Level { â€¦ }` reported
  `variation_owns_feature_membership` at the tag. `PrefixMetadataMember` is an OwningMembership,
  as `@Tag` already was.
- **`calc` usages keep their full prefix and every type.** `individual calc c;` and `calc c :
  C1, C2;` lower through the shared `OccurrenceUsagePrefix` and `Typings`, and a constraint body
  lowers its action-body members (`constraint def C { fork f; }`).

- **Body result expressions are elements.** A calculation, constraint, function or KerML type
  body expression is now its own Expression, owned through a `ResultExpressionMembership` (role
  `result-expression`) with its own result, and owns its evaluation, operand references and
  nested expressions; the owner's value and expression body are derived from it. The implied
  binding connector between the owner's result and the result expression's result is published,
  so `checkExpressionResultBindingConnector` and `checkFunctionResultBindingConnector` are decided
  (KerML 8.3.4.7.3/4).

- **Result expression memberships are checked.** A function, calculation or constraint body with
  more than one result expression reports `function_multiple_result_expressions`, an expression
  body `expression_multiple_result_expressions`, and a result expression in the body of a type
  that is neither reports `result_expression_membership_invalid_owner` (KerML 8.3.4.7.3/4/7).

- **Namespace-level `connection X;`, `interface X;` and `calc X;` are usages.** They take the
  usage library-specialization anchors (`Connections::connections`, `Interfaces::interfaces`,
  `Calculations::calculations`), and an interface usage now records its prefix modifiers,
  direction, multiplicity and `#` extension keywords; a calculation usage records `ref` and
  `ordered`/`nonunique`.

- **A type owns at most one multiplicity.** A KerML type with both a `[m..n]` and a
  `multiplicity` body member (or two such members) reports `type_multiple_multiplicities` at each
  extra one (KerML 8.3.3.1.10 validateTypeOwnedMultiplicity).

- **Directed control nodes are referential.** A `ControlNodePrefix` (`in fork g;`, `individual`,
  a portion kind, `#Tag`) is now lowered onto the control node, and a control node that is not
  composite reports `control_node_not_composite` (SysML 8.3.17.6 validateControlNodeIsComposite).

- **`*` is a LiteralInfinity expression.** An unbounded multiplicity bound (`[*]`, `[0..*]`) and a
  `*` written as a value are now published as `LiteralInfinity` elements specializing
  `Performances::literalInfinityEvaluations` (KerML 8.3.4.8.13), and a single-bound `[n]` keeps
  its authored form (no `lowerBound`) while its effective lower bound equals `n`. The generator
  wire `Metaclass` gains `LiteralInfinity`, so generator guests must be rebuilt.

- **Non-literal multiplicity bounds are type-checked.** A bound that references a feature (`[count]`)
  or does integer arithmetic over feature references now resolves those names, and a bound whose
  result is not an Integer (e.g. a `Real` feature) reports `multiplicity_bound_invalid`
  (KerML 8.3.4.11.2).

- **Filter conditions must be model-level evaluable.** A package or view `filter` whose condition
  references a feature featured by an ordinary type (so its value depends on an instance) reports
  `filter_condition_not_model_level_evaluable` (KerML 8.3.4.13.2).

- **Metadata annotated-element restrictions are checked.** A metadata feature whose metaclass
  restricts `annotatedElement` (for example `SemanticMetadata`, which annotates only types) now
  reports `metadata_annotated_element_incompatible` when it annotates an element of another
  metaclass, comparing against the reflective `KerML`/`SysML` library metaclasses.

- **Feature chains resolve through imports and check featured-within conformance.** Each `.` hop
  of a feature chain now also sees the previous feature's public imports, as a qualified name
  does, and a hop that is not featured within the previous chaining feature is reported as
  `feature_chaining_not_featured_within_previous` (KerML validateFeatureChainingFeatureConformance).

- **Non-integer literal multiplicity bounds are rejected.** A bound written from literals alone
  that is not an integer (`[1.5]`, `["a"]`, `[true]`) is published as a `NonIntegerLiteral`
  multiplicity bound and reported as `multiplicity_bound_invalid` (KerML 8.3.4.11.2).

- **`X.metadata` resolves its referenced element.** A metadata access expression's qualified name
  now resolves (any Element) as a `metadataAccessTarget` relationship from its
  `MetadataAccessExpression`, so the expression is no longer reported as unsupported. The diagram
  relationship vocabulary gains `metadataAccessTarget`.

- **Comments, documentation and textual representations are elements.** Every `comment`, `doc`
  and `rep` member is published as a `Comment`/`Documentation`/`TextualRepresentation` element
  owned by the namespace it is written in, carrying its body. Each `about` target of a comment is
  an `annotation` relationship from the Comment to the named element, so `comment about Thing`
  now annotates `Thing` rather than appearing as documentation of its package. The generator wire
  `Metaclass` vocabulary gains `Comment` (compatibility token changed; guests must be rebuilt).

- **Literal, null and metadata-access expressions are elements.** Every literal (`LiteralBoolean`,
  `LiteralInteger`, `LiteralRational`, `LiteralString`), `null`/`()` (`NullExpression`) and
  `X.metadata` (`MetadataAccessExpression`) is published as its own anonymous Expression of that
  metaclass -- a FeatureValue's value Expression, a multiplicity bound, an operator argument, or a
  node nested in a body -- and specializes its `Performances` library anchor
  (`literalIntegerEvaluations`, ...). The generator wire `Metaclass` vocabulary gains these
  metaclasses (compatibility token changed; guests must be rebuilt).

- **Conjugated specific types.** The new `specialization_specific_conjugated` error checks KerML
  `validateSpecializationSpecificNotConjugated` for owned specializations and standalone KerML
  relationship declarations (`subclassifier C specializes B;` where `C` conjugates a type).

- **Every state action form is a state subaction.** A bare `entry;` and the effect forms
  (`entry assign ...;`, `do send ...;`, `do accept ...;`) now publish the action that occupies the
  state's entry/do/exit membership and redefines `States::StateAction::entryAction`/`doAction`/
  `exitAction`, so SysML `checkActionUsageStateActionRedefinition` is evaluated. Effect operands
  and an entry/do/exit body on the reference form, which were silently dropped, are now reported
  as `unsupported_state_definition_member`.

- **Exhibit states.** `exhibit state s;` and `exhibit <path>;` now publish an ExhibitStateUsage
  (`exhibit-state`), a state usage that is also a perform action usage; the path form references
  the exhibited state, and the new `exhibit_target_invalid_kind` diagnostic checks SysML
  `validateExhibitStateUsageReference`. An exhibited state of a part specializes
  `Parts::Part::exhibitedStates` and keeps the `States::stateActions` default. A generated
  library rule set with no default-supertype rule (exhibit and perform usages, occurrence
  definitions) no longer hides the nearest general's default, so `occurrence def` now
  specializes `Occurrences::Occurrence` and `perform` usages `Actions::actions`.

- **State and transition role specializations.** A composite substate now subsets
  `States::StateAction::exclusiveStates` (or `substates` in a parallel state), a composite
  transition from a state in a state subsets `States::StateAction::stateTransitions`, and one in
  an action whose source is not a state subsets `Actions::Action::decisionTransitions`, so SysML
  `checkStateUsageExclusiveStateSpecialization`, `checkStateUsageSubstateSpecialization`,
  `checkTransitionUsageStateSpecialization` and `checkTransitionUsageActionSpecialization` are
  evaluated.

- **Trigger argument validation.** `accept when|at|after <argument>` now lowers its
  TriggerInvocationExpression with its kind. New diagnostics check SysML
  `validateTriggerInvocationExpressionWhenArgument` (`trigger_when_argument_not_boolean`),
  `validateTriggerInvocationExpressionAtArgument` (`trigger_at_argument_not_time_instant`) and
  `validateTriggerInvocationExpressionAfterArgument` (`trigger_after_argument_not_duration`) for a
  literal or feature-reference argument.

- **Constructor argument redefinitions.** A positional `new T(...)` argument now redefines the
  public feature of `T` at its position (owned features first, then inherited ones), and KerML
  `checkConstructorExpressionResultFeatureRedefinition` checks that every argument redefines
  exactly one public feature of the instantiated type.

- **Positional parameter redefinitions.** A parameter of a behavior, step, calculation or action
  now redefines the parameter at its position of every behavior or step its owner specializes
  (KerML `checkFeatureParameterRedefinition`), and a positional invocation argument redefines the
  callee's parameter at its position. The parameter and result redefinition checks report an
  unsupported prerequisite, rather than a verdict, while the publication has expressions or
  action parameters lowering does not represent.

- **Assignment target parameters.** An `assign` now owns its `target` parameter, whose
  `startingAt` feature owns the `accessedFeature`. They redefine the library's
  `startingAt`/`accessedFeature`, and the accessed feature redefines the assignment's referent, so
  SysML `checkAssignmentActionUsageStartingAtRedefinition`,
  `checkAssignmentActionUsageAccessedFeatureRedefinition` and
  `checkAssignmentActionUsageReferentRedefinition` are evaluated.

- **Result redefinitions.** A Function's or Expression's result now redefines the result of
  every Function or Expression its owner directly specializes, including the result it inherits
  (KerML `checkFeatureResultRedefinition`): a calculation's `return` redefines
  `Performances::Evaluation::result`, and an invocation's result redefines its Function's result
  and so takes its type.

- **Every invocation is its own expression.** A nested invocation or constructor (`f(g(x))`,
  `new A(new B())`), and one written directly in a constraint, calculation or filter body, is now
  its own Expression with its own result and argument features. A nested callee no longer types
  the expression it is nested in, a nested constructor settles its own instantiated type, and a
  calculation or constraint callee is classified as a Function, so its invocation's result is not
  typed by it. A subject, actor or stakeholder named as an argument is an `in` parameter.

- **Instantiation argument validation.** Each argument of a feature value's top-level invocation
  or `new T(...)` is now an argument feature, and a named argument redefines the parameter it
  names, resolved among the invoked type's members. New diagnostics check KerML
  `validateInvocationExpressionParameterRedefinition` (`invocation_argument_redefines_no_parameter`),
  `validateInvocationExpressionNoDuplicateParameterRedefinition`
  (`invocation_duplicate_parameter_redefinition`) and
  `validateConstructorExpressionNoDuplicateFeatureRedefinition`
  (`constructor_duplicate_feature_redefinition`) over named arguments. A named argument that
  names no member of the invoked type is now reported unresolved.

- **Feature reference referent validation.** KerML 8.3.4.8.5
  `validateFeatureReferenceExpressionReferentIsFeature` (`feature_reference_referent_not_feature`)
  reports a name used as a value that references a type or other non-feature. The operand of
  `meta`, a `->f g` function reference and an `accept T` payload type are not feature references.

- **Implied library specializations follow the metaclass hierarchy.** A generated
  `specializesFromLibrary` rule now applies to the specializations of its metaclass through the
  nearest rule-carrying metaclass, as the Pilot's `ImplicitGeneralizationMap` does: successions
  subset `Occurrences::happensBeforeLinks`, `bind` connectors `Links::selfLinks`, enumeration
  definitions specialize `Base::DataValue` and their literals subset `Base::dataValues`. The
  published metaclass vocabulary gains the abstract `Succession` and `ControlNode`. Dotted
  succession ends now resolve in the succession's owning namespace.

- **Cross subsetting validation.** New diagnostics check KerML 8.3.3.3.2
  `validateCrossSubsettingCrossingFeature` (`cross_subsetting_crossing_feature_invalid`) and
  `validateCrossSubsettingCrossedFeature` (`cross_subsetting_crossed_feature_invalid`).

- **Event occurrence references.** The new `event_occurrence_reference_not_occurrence` diagnostic
  checks SysML 8.3.9.2 `validateEventOccurrenceUsageReference`.

- **Asserted constraint references.** `assert <name>;` now lowers as an `AssertConstraintUsage`
  reference-subsetting the named feature instead of an unsupported member, and the new
  `assert_target_invalid_kind` diagnostic checks SysML 8.3.20.2
  `validateAssertConstraintUsageReference`.

- **State subaction kind validation.** New diagnostic `state_duplicate_subaction_kind` checks SysML
  8.3.18.5 `validateStateDefinitionStateSubactionKind` and 8.3.18.6
  `validateStateUsageStateSubactionKind`: a state owns at most one `entry`, `do` and `exit` action.

- **Invocation instantiated type validation.** KerML 8.3.4.8.8
  `validateInvocationExpressionInstantiatedType` (`invocation_instantiated_type_not_behavior`)
  reports an invocation `F(...)` whose callee is neither a behavior nor a feature typed by one;
  constructing a structure or data value requires `new T(...)`.

- **Return parameter memberships.** An authored `return` parameter now publishes its
  `ReturnParameterMembership` as the `return-parameter` membership role, and new diagnostics check
  KerML 8.3.4.7.8 `validateReturnParameterMembershipOwningType`
  (`return_parameter_membership_invalid_owner`) and, as the Pilot does, at most one owned return
  parameter per function or expression (`function_result_parameter_count`,
  `expression_result_parameter_count`).

- **Membership owner and metadata typing validations.** New diagnostics check SysML 8.3.26.2
  `validateExposeOwningNamespace` (`expose_invalid_owner`), 8.3.24.2
  `validateRequirementVerificationMembershipOwningType` (`verification_membership_invalid_owner`),
  8.3.21.7 `validateRequirementConstraintMembershipOwningType`
  (`requirement_constraint_invalid_owner`), 8.3.18.9 `validateTransitionUsageTriggerActions`
  (`transition_trigger_source_not_state`), and KerML 8.3.4.12.3
  `validateMetadataFeatureMetaclass` (`metadata_type_not_metaclass`) and
  `validateMetadataFeatureMetaclassNotAbstract` (`metadata_metaclass_abstract`).
  `transition_endpoint_invalid_state` now applies only to transitions owned by a state; a
  transition in an action body legitimately moves between actions.

- **Usage referentiality follows the SysML derivation.** The published `Usage::isReference` (and
  the composition every rule reads) now treats a directed usage, an end usage, a usage with no
  featuring type (such as a package-level part), an `event` occurrence, a perform action, and a
  port usage outside a port as referential, as the Pilot's usage post-processing does, so
  `validateUsageIsReferential` holds by construction. A package-level usage now reports
  `isReference = true`.

- **Feature variability and portion validations.** New diagnostics check KerML 1.0 8.3.3.3.4
  `validateFeatureIsVariable` (`variable_feature_owner_not_occurrence`), KerML
  `validateFeaturePortionNotVariable` (`portion_feature_is_variable`), KerML 8.3.4.10.2
  `validateFeatureValueIsInitial` (`initial_value_feature_not_variable`, an `:=` value on a
  feature that is not variable) and SysML 8.3.9.4 `validateOccurrenceUsagePortionKind`
  (`portion_owner_not_occurrence`), and KerML `validateFeatureValueOverriding`
  (`feature_value_overrides_non_default`, a value on a feature that redefines a feature whose
  value is bound rather than `default`).

- **Individual occurrence validations.** SysML 8.3.9.4 `validateOccurrenceUsageIndividualDefinition`
  (`occurrence_multiple_individual_definitions`) and `validateOccurrenceUsageIndividualUsage`
  (`individual_usage_without_individual_definition`) are now checked over each occurrence usage's
  effective types.

- **Namespace, type-relationship, subsetting and objective validations.** New diagnostics check
  KerML 8.3.2.4.2 `validateImportTopLevelVisibility` (`top_level_import_not_private`), KerML
  8.3.3.1.10 `validateType{Unioning,Intersecting,Differencing}TypesNotSelf`
  (`type_relationship_operand_is_self`) and KerML 8.3.3.3.10
  `validateSubsettingConstantConformance` (`subsetting_constant_mismatch`, for authored and
  implied subsettings and redefinitions); `duplicate_role_member` now also reports a second
  objective of a case definition or usage (SysML `validateCase{Definition,Usage}OnlyOneObjective`).

- **Feature chaining validations.** KerML 8.3.3.3.4 `validateFeatureChainingFeatureNotOne`
  (`feature_chaining_single_operand`) and `validateFeatureChainingFeaturesNotSelf`
  (`feature_chaining_includes_self`) are now checked, as are KerML
  `validateFeatureOwnedReferenceSubsetting` (`feature_multiple_reference_subsettings`) and
  `validateFeatureOwnedCrossSubsetting` (`feature_multiple_cross_subsettings`).

- **KerML classifier specialization kinds.** `incompatible_specializes_kind` now also reports KerML
  `validate{DataType,Class,Structure,Behavior}Specialization` violations for KerML classifiers and
  SysML definitions alike, at the specialization reference.

- **KerML namespace distinguishability.** `duplicate_namespace_member` now also reports same-named
  members of a package or KerML type when either member is a KerML element (or a usage form the
  SysML family table does not classify) and one member's metaclass conforms to the other's
  (KerML `Membership::isDistinguishableFrom`).

- **Redefinitions between features with the same featuring types.**
  `redefinition_featuring_type_incompatible` now also reports a redefinition whose redefining and
  redefined features have the same effective featuring types, such as a feature redefining a
  sibling (KerML `validateRedefinitionFeaturingTypes`).

- **Subsetted feature accessibility.** `subsetting_target_not_accessible` reports a subsetting or
  reference subsetting whose subsetted feature is featured by types none of the subsetting
  feature's featuring types specialize (KerML `validateSubsettingFeaturingTypes`).

- **Negative multiplicity bounds.** A signed integer literal bound (`[-1]`) is now published as a
  literal, and a negative bound is reported as `multiplicity_bound_invalid` (KerML
  `validateMultiplicityRangeBoundResultTypes`) instead of `invalid_multiplicity`, which now means
  only an upper bound below the lower bound.

- **Case objectives redefine the objectives they specialize.** An `objective` is now published as
  an `objective-requirement` (a `RequirementUsage` under an `ObjectiveMembership`, membership role
  `objective`) and implicitly redefines the objective of every case definition or case usage its
  owner specializes, including `Cases::Case::obj` (SysML `checkRequirementUsageObjectiveRedefinition`,
  now evaluated). Objective element identities change accordingly (kind `objective-requirement`).

- **Positional end redefinitions follow KerML `checkFeatureEndRedefinition`.** An owned end now
  redefines the end at its position in each direct supertype's full `endFeature` list (including
  ends the supertype inherits and the ends of implied library supertypes such as
  `Links::BinaryLink::source`/`target` or `Connections::BinaryConnection::source`/`target`), a
  bare connector end occupies its position, and the pairing is implied alongside an authored
  redefinition. The check is evaluated; an obligation involving a bare connector end is reported
  unresolved. An end's owned cross feature now also subsets the cross feature of every end it
  redefines (`checkFeatureOwnedCrossFeatureRedefinitionSpecialization`), and a connector end's
  `[m]` is published as its cross multiplicity rather than the end's own multiplicity.

- **Library-anchored implied redefinitions.** A `for` loop variable now redefines
  `Actions::ForLoopAction::var`, a feature-chain expression's source target redefines
  `ControlFunctions::'.'::source::target`, and an `entry`/`do`/`exit` action redefines
  `States::StateAction::entryAction`/`doAction`/`exitAction`, as implied relationships published
  alongside any authored redefinition. The KerML/SysML `checkForLoopActionUsageVarRedefinition`
  and both feature-chain redefinition checks are now evaluated instead of reported unsupported.

- **KerML association, connector, flow and end-feature validations.** New diagnostics check KerML
  1.0 8.3.3.3.4 / 8.3.4.4.2 / 8.3.4.5.2-3 / 8.3.4.9.2: an end feature with a non-1..1 multiplicity
  (`end_feature_multiplicity_not_one`), an association end without exactly one type
  (`association_end_type_not_one`), a concrete association or connector relating fewer than two
  types or features (`association_related_types_insufficient`,
  `connector_related_features_insufficient`), a non-binary binding (`binding_connector_not_binary`),
  a more-than-binary association or connector specializing `Links::BinaryLink`
  (`binary_association_end_count`, `binary_connector_end_count`), and a flow with more than one
  `of` payload (`flow_multiple_payload_features`). KerML `end feature` and bare
  connector ends now count toward the implied `BinaryLink` / `BinaryLinkObject` / `binaryLinks`
  specializations.

- **Variation rules.** A `variation` definition or usage is now effectively abstract (published as
  an implied modifier, distinct from an authored `abstract`), and new diagnostics report a
  variation that owns non-variant features (`variation_owns_feature_membership`) or specializes
  another variation (`variation_specializes_variation`).

- **Assignment targets must be variable.** `assign x := v;` now reports
  `assignment_target_not_time_varying` when `x` cannot have time-varying values (SysML
  `validateAssignmentActionUsage`), e.g. a package-owned attribute or a composite action.

- **Control-node succession validations.** Successions attached to `decide` / `merge` / `fork` /
  `join` nodes are now checked against SysML 8.3.17.6-13: authored end multiplicities
  (`control_node_incoming_multiplicity`, `control_node_outgoing_multiplicity`,
  `decision_node_outgoing_multiplicity`, `merge_node_incoming_multiplicity`) and at-most-one
  incoming/outgoing successions (`decision_node_multiple_incoming`, `fork_node_multiple_incoming`,
  `join_node_multiple_outgoing`, `merge_node_multiple_outgoing`). Succession end multiplicities
  (`first [m] a then [n] b`) are now published facts.
- **`metadata Tag about x;` is typed by `Tag`.** A `metadata` usage without `:` or `typed by`
  was published as an untyped usage *named* `Tag`. So the SysML training examples'
  `metadata SafetyFeature about â€¦` and `metadata ToolExecution { â€¦ }` had no metadata type, their
  body redefinitions did not resolve, and `metadata Thing about Thing;` reported spurious
  `ambiguous_reference` errors. Per `MetadataUsageDeclaration` the lone name is the type; a name
  is declared only before `:` / `typed by`. Pins sysml-v2-parser `827f9b44`.
- **`#Tag` prefix metadata in package and part-usage bodies annotates the member after it.**
  `#Tag requirement r;` in a package and `#moe attribute range;` in a part body were reported as
  `unsupported_package_member` / `unsupported_part_usage_member` and the annotation was dropped.
  They now publish a metadata annotation on that member, like `@Tag` and `#refinement
  dependency` already did. A tag with no member to bind to (before an `import`, say) is still
  reported as unsupported.
- **Metadata annotations no longer count as owned usages or metadata body features.** `@Tag`
  inside a `port def`, a port usage or a metadata usage's body reported
  `port_owned_usage_composite`, `port_nested_usage_composite` or `metadata_body_feature_invalid`.
  An annotation is owned through an OwningMembership, so it is not an `ownedUsage` or
  `ownedFeature` of its owner.
- **Members without authored visibility are public in every namespace (#231).** A member of a
  definition or usage with no `public`/`private`/`protected` keyword was treated as private,
  because only package members got the public default. So `import vehicle::*;` (a part usage) and
  `import Vehicle::*;` (a part definition) imported nothing, and inspection published
  `(visibility private)` for such members. KerML/SysML make every membership public by default
  except imports, which stay private. `expose vehicle::*` now uses the same rule instead of its
  own workaround.
- **Comment, documentation and textual-representation bodies are published as KerML defines
  them (#210).** The published body was the authored text between `/*` and `*/`, so a multi-line
  `doc` kept every continuation `*` and the indentation before it, and consumers (hover, reports,
  generated documents) each had to strip them. Bodies are now processed per KerML 8.2.3.3.2
  note 1: the white space after `/*` up to the first line break is dropped, and on each later
  line the leading white space, one `*`, and one following space are removed. Line structure
  (paragraphs, list items) is kept. `doc /* a wheel */` now publishes `"a wheel "` instead of
  `" a wheel "`.

## [0.54.1] - 2026-10-02

- **Short names are published wherever SysML's `Identification` allows them (#236).** A short name
  (`<'V1'>`) is legal on every definition and usage, but on `verification`, `analysis`, `case`,
  `state`, `exhibit state`, `concern` (and `concern def`), `viewpoint`, `rendering`, `enum`,
  `allocation`, `interface`, `metadata`, `assert constraint`, `succession`, `binding`,
  `transition`, directed parameters (`in`/`out`/`inout`), `stakeholder` and `dependency` it made
  the declaration fail to parse (`unsupported_grammar_form`, or an `unexpected keyword` error
  inside a body), so the element dropped out of the model. Each of these now publishes its short
  name, which also resolves as a name. Short-name-only (`verification <'V1'> : V;`) and
  anonymous declarations are accepted too, and `concern`/`case` usages are modelled inside part
  bodies. Pins sysml-v2-parser `3ccf83ea` (elan8/sysml-v2-parser#157 and #160).
  - A named `binding b bind x = y;` member now publishes its declared name as well; it was
    lowered as an anonymous binding.

- **Repeated `#derivation` connections resolve quickly (#239).** Each metadata annotation
  walked the specialization graph for every library feature value while looking up
  `SemanticMetadata::baseType`. That lookup now happens once per model, so a requirements
  model with hundreds of derivation connections resolves in seconds instead of minutes.

## [0.54.0] - 2026-10-01

- **Requirement derivation, and `#` prefix metadata on connections (#221, #222, #223).** Pins
  `elan8/sysml-v2-parser` to the `ConnectionUsage` prefix migration (elan8/sysml-v2-parser#152).
  - `#derivation`, `#original`, `#derive` (and `#multicausation`, `#cause`, `#effect`, ...) are
    lowered as ordinary prefix metadata, whose `SemanticMetadata` `baseType` specializes the
    annotated connection or end (a `#derivation connection def` specializes `Derivation`; an
    `#original` end subsets `originalRequirements`). The hard-coded derivation shorthand
    (`synthesize_derivation_shorthand`) is gone, so the metadata now resolves through
    `RequirementDerivation` like any other: a model that uses it without importing the library
    reports `unresolved_reference`, and ends keep their authored name (`end #original r1 : Req1`).
  - A `#derivation connection` (or any prefixed connection) inside a part usage body is modelled
    instead of reported as `unsupported_part_usage_member` (#221).
  - A `def`-less `connection d { end â€¦ }` is a `ConnectionUsage`, not a `ConnectionDefinition`
    (#222). Connection usages carry their full prefix, typing, multiplicity, `nonunique` and
    specialization clauses; standard-library connection features (`Connections::connections`,
    `DerivationConnections::derivations`, ...) are usages too, so a connector now implicitly
    *subsets* `connections` instead of being typed by it.
  - New `derivation_relationships()` query (`sysml_query`, `generator_api`, generator protocol
    operation `DerivationRelationships`): each `DerivationConnections::Derivation` connection
    usage with its `original`, `derived` and `unclassified` ends, with the same outcome shape as
    satisfy ends, including feature chains (#223). The generator compatibility token moves.

- **A feature-chain satisfying element resolves (#213).** `satisfy R by a.b` names a feature chain
  (SysML v2 8.2.2.21.2), and the chain as a whole is the satisfying feature (8.3.21.10). It used to
  publish `SatisfyEndpoint::Unsupported`; it now publishes `SatisfyEndpoint::FeatureChain` with the
  feature each segment resolves to, in order (`a`, then `b`), and the authored segments. A chain
  with an unresolved hop is `Unresolved`. The dotted operand keeps its `satisfyTarget` reference
  kind (it was `memberAccessOperand`), resolved hop by hop.
  - Generator ABI: `SatisfyEndpoint` gains `FeatureChain { path, authored }`. The wire schema
    fingerprint and compatibility token move, so every guest must be rebuilt.
- **`satisfy requirement r : R by x` publishes its requirement (#220).** The inline-declaration
  form of satisfy published its requirement end as `Unsupported` and dropped its `: R` typing. The
  satisfy usage is itself the declared requirement usage (SysML v2 8.4.17.3), so its requirement
  end is now the usage itself, typed by `R`. The satisfy usage's own specialization clauses
  (`:`, `:>`, `:>>`, `::>`, `crosses`) are lowered in both forms.

- **Interconnection connectors show their name or type (#215).** A connector is labelled with its
  authored name, else its type (`: PowerLink`); an anonymous, untyped `connect a to b` stays
  unlabelled instead of reading `connector`. Labels inside a container part are placed again:
  only the container's name header is an obstacle, not its whole box. A label with no clear place
  still falls back to the connector tooltip.

- **Formatter layout converges when a protected line ends in extra carriage returns.**
  A line that begins inside an unrestricted name, string, or block comment is copied
  verbatim. The line splitter removed only one trailing `\r`, so the next pass treated
  another as a CRLF ending and `format(format(text))` never settled. Nightly
  `sysml_formatter` fuzzing failed on that input
  ([run 36654784316](https://github.com/elan8/spec42/actions/runs/36654784316)).

- **Wasmtime 48.0.3.** `generator_host` was on 47.0.4, which is affected by
  [RUSTSEC-2026-0315](https://rustsec.org/advisories/RUSTSEC-2026-0315) and
  [RUSTSEC-2026-0316](https://rustsec.org/advisories/RUSTSEC-2026-0316). 48.0.3 is in
  the patched range for both, so the nightly full-tree `cargo audit` passes again.

- **`brace-expansion` 2.1.7 in the VS Code extension.** The extension shipped 2.1.4 (through
  `vscode-languageclient` â†’ `minimatch`), which is affected by
  [GHSA-q2hr-2g5m-vwhr](https://github.com/advisories/GHSA-q2hr-2g5m-vwhr),
  [GHSA-qhr7-859c-m2p7](https://github.com/advisories/GHSA-qhr7-859c-m2p7) and
  [GHSA-6j4f-fj2g-mc7p](https://github.com/advisories/GHSA-6j4f-fj2g-mc7p). 2.1.7 is in
  `minimatch`'s range and patched for all three, so the nightly npm audit of shipped packages
  passes again.

- **Graphical notation inventory matches the `2026-04` release tip.** The coverage JSON
  now records `subsetting` as supported, the same status the markdown inventory and the
  generator already used.

- **Nested view usages are modelled.** A `view` nested in a view usage or view definition body
  (`view def D { view intro; }`, `view doc : D { view :>> intro { ... } }`) used to fail to parse
  (`missing_body_or_semicolon`) and swallow the rest of the body. It now lowers as an owned view
  declaration, recursively, with its typing, `:>>`/`redefines`/`:>` relationships, multiplicity,
  and `expose` members, and implicitly subsets `View::subviews`.

- **View usages publish their whole declaration.** Every typing target (`view v : A, B;` used to
  publish only `A`), `::>`/`references` and `=>`/`crosses` relationships, the full
  `OccurrenceUsagePrefix` (`abstract`, `variation`, `derived`, `constant`, a direction,
  `individual`, a portion kind, `#Tag` extension keywords), and a value (`view v = w;`) now lower
  exactly as they do for part usages. Anonymous declarations (`view;`, `view : V;`) and these
  forms parsed as errors before. Pins `elan8/sysml-v2-parser@6097d83` (`main`: `#147` fixing
  `#146`, and `#149` fixing `#148`).

- **Diagrams are built natively; the diagram Wasm plugin is gone.** The diagram product (the
  schema-5 `diagram.json` that `diagram_draw` renders) is now the `diagram_product` crate, called
  directly by the LSP, the CLI and the snapshot tool. Output is byte-identical to the former
  plugin across every diagram snapshot.
  - New `spec42 diagram <path>` lists the model's diagram views; `--view <qualified name>` renders
    one as SVG, or as its diagram product with `--format json`. `--kind` and `--document` select
    among catalog entries that share a qualified name.
  - New LSP request `spec42/diagram` (`modelUri`, `handle`, optional `expectedModelDigest`) returns
    the product for a `spec42/diagramViews` handle. The VS Code diagram view uses it instead of
    sending `diagram.wasm` through `spec42/generate`.
  - A view typed by several standard view definitions (`view v : GeneralView,
    InterconnectionView`) renders as each kind. Its catalog entries used to share one handle, so
    every entry projected the first kind. Catalog handles are now per (view, kind).
  - A catalog handle stays valid for as long as its publication is current, including after the
    LSP's model-view cache has evicted and rebuilt that publication's view.
  - Removed: `generator-plugins/diagram`, `generators/diagram.wasm` in the VSIX and in the CLI
    platform archives (added in 0.53.1), the bundled-plugin lookup in `spec42 generate`, and the
    `spec42.diagramViewer.pluginPath` setting. `spec42 generate` and the generator ABI are
    unchanged for other plugins.

## [0.53.1] - 2026-09-24

- **CLI platform archives include the diagram Wasm plugin.** Each `spec42-<version>-<platform>`
  archive now ships `generators/diagram.wasm` beside the `spec42` binary, the same plugin the
  VSIX packages. `spec42 generate generators/diagram.wasm <model>` finds that file next to the
  executable when it is not in the working directory.

## [0.53.0] - 2026-09-24

- **`use case` usages accept a short name.** `UseCaseUsage` had no `short_name` field at all in
  the parser AST, unlike every sibling usage kind, so `use case <'S-01'> prepareEquipment { ... }`
  fell through to opaque body-element recovery instead of parsing. Pins
  `elan8/sysml-v2-parser@f60951e` (`main`), which includes the merged short-name support
  (`#144`) and the later stack-overflow probes (`#142`, `#145`). Those probes do not change
  the AST.

- **Three metadata/comment/redefinition export gaps fixed (#201).** A named `comment` (`comment
  aboutP about p /* ... */`) now mints a real, referenceable declaration, so a later `metadata ...
  about aboutP;` reference resolves instead of reporting `This reference does not resolve`. A
  marker `metadata m : Tag;` nested in an `item`/`attribute` body now publishes resolved typing in
  `model-export`, matching the identical syntax at package/part/action body level (both lowering
  paths now push a `FeatureTyping` reference). A `MetadataBodyUsage` redefinition (`order = 1;`
  inside a metadata usage body) now publishes its redefinition token as its own name, instead of an
  empty name and a qualified name ending in `::`.

- **Native diagram layout pins the elkrs crossings fix.** `crates/diagram_layout` now depends on
  `elan8/elkrs` at `84f95ae55688fe1e0d269d3a5080edf61b218c87` (merge of
  `fix-hierarchy-crossing-port-panic`). That revision no longer panics when a hierarchy-crossing
  edge uses a container port.

- **Model export and interconnection views keep derivation, conjugation, constraint
  equations, and delegation bindings.** A `#derivation` connection specializes
  `DerivationConnections::Derivation`, and its `#original` / `#derive` ends are named
  `originalRequirement` and `derivedRequirements` and redefine those library features.
  An unlabeled `end :>> name` publishes that name and its redefinition. A conjugated port
  (`port p : ~T`) exports `conjugated: true` beside the original type. Comparison
  constraints whose operands are dotted feature chains export as resolved operator trees.
  An interconnection view composes `bind a = b.c` from its two ends instead of reporting
  the dotted end as an unresolved connector.

- **Project diagnostics stay attached to the files on disk (#187, #188, #189, #190, #191, #192).**
  Closing an editor tab replaces an unsaved buffer with the on-disk source when that file exists,
  and refreshes dependent diagnostics. Watched-file events are grouped by project, so a
  delete/create rename is one semantic publication with no intermediate "file missing" error;
  unchanged save echoes are skipped. Renaming a `.sysml`/`.kerml` file from the VS Code Explorer
  uses `workspace/didRenameFiles` on that same path. A part usage used as the type of another part
  usage is an error with a related declaration location. The `unconnected_port` information
  diagnostic is retired.

- **Diagrams are drawn in Rust and served as SVG (#176, #181).** `diagram_draw` prepares and
  draws General, Interconnection, Sequence, Action-Flow, and State-Transition views, plus Browser,
  Grid, and Geometry. The webview mounts that SVG over `spec42/draw` and keeps zoom, pan,
  tooltips, and click-to-source; disclosure toggles ask the server to redraw. Headless
  `spec42 diagrams export` no longer uses QuickJS or ELK.js. Browser hierarchy collapse is
  presentation state on the draw request. `SPEC42_LAYOUT_ENGINE=legacy` declines the native draw
  and layout requests.

- **Interactive diagram relayout runs in the language server (#118, #119).** Disclosure changes
  send a versioned `spec42/layout` request. The server lays the client-supplied graph out with
  `elkrs` and echoes the model digest, view handle, and presentation revision so a late response
  is dropped. A new request cancels the one in flight. `elkrs` is in the default `spec42` binary.

- **Owned feature memberships publish canonical identities (#178).** Type feature-membership
  derivations return `MembershipId` values, including `deriveTypeOwnedFeatureMembership`.

- **Wrap in package applies to bare root members (#65).** A file whose top-level members or
  imports have no package, library package, or namespace wrapper offers the action. Applying it
  wraps the document in `package Generated`.

- **The bundled standard library keeps only upstream diagnostics (#135).** Spec42-owned
  diagnostics on the 2026-04 bundle are resolved, including SelfLink cycle equivalence,
  `crosses sameThing.self`, inherited `ref item` / `ref action` members, connector-end
  `references` in the owning namespace, `satisfy â€¦ by that`, and effective typing through
  `references` / `crosses`. The artifact ratchet admits all 94 standard-library documents. The
  two remaining errors are the upstream SI `MagneticDipoleMomentUnit` ambiguities.

- **Textual SysML/KerML grammar audit against the pinned BNF (#194).** Spec42 now keeps a
  production-level inventory (`docs/reference/TEXTUAL-SYNTAX-INVENTORY.md`) versioned with the
  parser revision and the bundled 2026-04 kebnf. Several validation fixtures that blamed parser
  gaps were using spellings the grammar does not contain (`if â€¦ then`, `then â€¦ do`, `abstract
  variation`, SysML `var`, KerML `connector â€¦ specializes`); they now author the productions,
  and dual-keyword `abstract variation` is an explicit grammar exclusion. Ports, connections,
  interfaces, and actions have dedicated accept/reject snapshots: SysML `connect`/`bind` parse,
  KerML `connector â€¦ from` / `binding â€¦ of` in a SysML fence recover, and the keyword-less n-ary
  `connect (e1, e2, e3)` alternative recovers in a part definition body while named
  `connection â€¦ connect (â€¦)` parses. States, requirements, items, and flows have accept/reject
  snapshots: `entry`/`do`/`exit`, `parallel`, `satisfy`, `flow`/`message`, and `item def` parse;
  missing terminators recover; `state s initial` is not a StateDefBody production and is
  `unsupported_state_definition_member`.

- **Workspace dependency hygiene and incremental-vs-full publication parity (#43).** `walkdir`,
  `sha2`, `toml`, and `zip` are declared once in `[workspace.dependencies]` and inherited by
  member crates. A deterministic edit-sequence harness in `sysml_resolution` proves a warm
  (incremental memo) publication is the cold (full) one for identity, model digest, and
  diagnostics after each edit, and snapshots that sequence with `insta`.

- Individual definitions now publish their implicit multiplicity and specialization to
  `Base::zeroOrOne`, including the `individual def` shorthand and specialized definition kinds.

- **Semantic tokens use parser name spans and can be traced from the editor (#35).** Definition
  names come from `Identification` rather than a first-line text search; transition /
  satisfy / dependency members keep source, accept, and target spans instead of painting the
  whole statement; and `spec42.semanticTokens.debug` opts into AST-merge logging. The
  text-search refine pass and `span_len > 2 * token` merge guard are gone: collectors emit
  parser name spans or nothing.

- Inherited expression queries can now return effective bodies and redefined feature targets in
  a specified type or usage context. Connector endpoints retain every resolved path segment,
  with explicit missing and ambiguous hops (#84).

- **`spec42 model-summary` is renamed `spec42 model-export`, and now emits a typed structural
  projection of the publication (#157). BREAKING: the CLI subcommand, the VS Code Language
  Model Tool id (`spec42_model_summary` -> `spec42_model_export`), and the MCP-era `#spec42Model*`
  chat reference all move to the new name; nothing accepts the old name.** The command's
  `nodes_total: 0` placeholder is gone: it now carries a read-only, deterministic,
  `schema_version`-stamped `projection` of the workspace's resolved structure. New `sysml_query`
  query group `PublishedModel::projection().model(max_nodes)` returns a
  `PublishedModelProjection` that composes the existing per-element query groups --
  `element_details`, the `#84` resolved-expression / metadata-annotation / connection families
  -- into one whole-model answer: every workspace-authored element in canonical order with its
  relationship families, resolved expression tree and metadata annotations; every `connect` /
  `interface` connector; and a publication envelope (phase, completeness, evaluation state,
  admitted standard-library / library / external counts, source and model digests). It adds no
  analysis and holds no new state. Admitted libraries are reported as counts, not enumerated.
  The facade contract is an in-process `SymbolId` value; `crates/server` owns the JSON
  materialisation (a `SymbolToken` per identity, interned text per `TextId` handle).
  `--max-nodes` bounds the element list and the per-element composition work and now defaults to
  **unbounded** (was 500); the response's only truncation record is `projection.truncation`
  (the former duplicate top-level `truncation` field is gone), which also reports
  `elements_incomplete` -- elements dropped because a non-converged publication left their
  details unsettled, which `--max-nodes` cannot fix and does not count as truncation. This is the
  serialisation format the read-only Python SDK (#52) will bind; it is not the OMG Systems
  Modeling API JSON and carries no element-mutation surface.

## [0.52.0] - 2026-09-10

- **The standard-library ratchet no longer reports 21 Spec42 false positives (#135).** SysML
  definition-family compatibility now follows the normative general-family hierarchy (for
  example, connections are parts, flows and calculations are actions, and views are parts),
  eliminating 17 invalid specialization/subsetting warnings. State-definition lowering now
  preserves its authored `abstract`/`variation` prefix so abstract state templates are not
  diagnosed as incomplete machines. The standard-view check accepts the normative base `View`
  definition, and the empty-view authoring hint no longer treats a view nested in a rendering as
  a top-level view that renders nothing. The artifact ratchet consequently moves from 43 to 22
  diagnostics; its two `SI.sysml` ambiguities remain upstream library issues.

- **The shipped standard-library bundle has an artifact-level ratchet again (#135).** The
  "Standard-library publication ratchet" Mini CI step only exercised the curated corpus under
  `tests/snapshots/sysml.library/`, not the pinned KPAR archives the binary embeds -- so a
  bundle, parser, lowering, resolution or diagnostic change could regress the real standard
  library silently (the retired `planning/STDLIB_SELF_CHECK.md` contract had no replacement).
  New `crates/server` integration test `stdlib_bundle_ratchet` materializes the embedded
  bundle, admits every document with `StandardLibrary` provenance into one canonical
  publication, requests diagnostics for every library document, and asserts the bundle unpacks
  to its full inventory (10 KPARs, 94 documents for `2026-04`) and matches the reviewed
  diagnostic inventory (currently 43 diagnostics). Wired into `scripts/minici.sh` alongside the
  curated snapshot check.

- **`inspection().connections(root)` publishes the `connect` / `interface` topology reachable
  from an element.** Sibling of `binding_connectors()`: a `PublishedConnectionGraph` of every
  connector `root` owns (directly or transitively), each with its `:` type and its resolved
  ends. A bare end (`connect a to b`) is a single resolved feature; a dotted end
  (`connect a.b.port to ...`) carries the resolved *terminal* feature plus the path as authored
  (the intermediate hops are a later refinement -- the resolver keeps no per-hop state); a
  named end (`connect x references a.b`) carries its own identity and multiplicity. It adds no
  analysis -- every end is an authored reference resolution already settled. Third and final
  slice of #84.

- **`inspection().metadata_annotations(symbol)` publishes each metadata annotation bound to an
  element.** `ElementDetails::metadata` only answered "which metadata definitions annotate this
  element", collapsing every authored annotation into a deduplicated set of definition
  identities -- enough to detect a tag, not to act on one. The new query returns, per authored
  annotation, its form (`#Tag` prefix vs `@Tag` / `metadata Tag` annotating member vs `metadata
  m : Tag;` usage), the resolved annotating definition, the resolved `about` targets, and the
  resolved values its body redefines (`@Risk { probability = 0.3; }`) -- a body value that is
  itself an expression is the same `PublishedExpression` tree `structure().expression()`
  publishes. It adds no analysis: the annotation-to-definition reference, the body's redefining
  `AttributeUsage` members, and their value expressions were all lowered and resolved already.
  The `about` clause (`@Tag ... about X, Y;` / `metadata m : Tag about X;`) is now lowered and
  resolved through a new `MetadataAnnotationAbout` reference (`DeclarationDomain::Any` lexical
  lookup), so its targets also resolve for hover and go-to-definition. Second slice of #84.

- **A workspace package named like a standard-library anchor package can be namespace-imported
  again.** `import Requirements::*` (or `Parts`, `Views`, `Actions`, `Items`, ... -- any of the
  resolver's ~20 library anchor packages) over a workspace package of that name reported
  `ambiguous_import_target`, and every reference that depended on the import then failed to
  resolve. The library closure already declines to admit a library package a workspace package
  shadows -- except anchor packages, which stay admitted so the generated library-specialization
  rules can resolve `Requirements::RequirementCheck` and the like. Anchor resolution filters by
  `SourceRole::StandardLibrary` and never consults the bare-name index, so the admitted anchor
  root's bare name was pure downside. `build_direct_name_index` now excludes a standard-library
  root a workspace root of the same name shadows; the shadowed root stays in storage for
  role-filtered anchor resolution. Non-anchor library names (`ScalarValues`, ...) and qualified
  member references were already unaffected. Fixes #159.

## [0.51.0] - 2026-09-06

- **The bundled standard library is never diagnosed as a workspace document.** Opening any
  project in the VS Code extension produced ~150 diagnostics against the server-bundled SysML v2
  standard library itself. Two causes: the debounced workspace sweep did not exclude the
  `standard_library_paths` root (only the KPAR/domain `library_paths` root), and -- the real
  bug -- `ProjectRegistry::admitted_library_paths` built its library-root URLs as
  `file:///C:/...` while every indexed document URI is normalised to a lower-case drive letter
  (`file:///c:/...`), so the lexical "is this path under a library root" check never matched and
  every bundled-stdlib file was treated as an authored workspace file. The sweep now excludes
  both library-root sets, and manifest-admitted library roots are routed through the same URI
  normalisation as document URIs. Fixes #136.

- **`first` / `then` / `then done` succession members in a use-case, `analysis`, or
  `verification` body lower.** A `CaseBodyItem` is an `ActionBodyItem`, so these bodies may carry
  the same action-flow successions as an action body. The parser bump below makes them parse into
  the shared `FirstStmt` / `ThenAction` nodes; `lower_case_family_def_body` now lowers them
  through the same `lower_first_stmt` / `lower_then_action` used by action definitions and
  `entry` / `do` / `exit` state bodies, and lowers `then use case <name> { ... }` through
  `lower_use_case_usage`. Previously each one was reported as
  `unsupported_use_case_definition_member` (8 occurrences in the robot-vacuum showcase). Fixes #138.

- **The viewpoint specialization constraints anchor to the names the 2026-04 standard library
  actually publishes.** `checkViewpointDefinitionSpecialization` and
  `checkViewpointUsageSpecialization` referenced `Views::Viewpoint` / `Views::viewpoints`, but
  the library renamed those to `Views::ViewpointCheck` / `Views::viewpointChecks` (OMG erratum
  SYSML21-301), so a model with an authored viewpoint reported `missing_library_anchor`. Added
  the two `[[library_anchor_corrections]]` entries (`sysml21_301`, constraint-manifest schema
  19), and the `build.rs` code path that emits `specializes_from_library` constraints now routes
  its anchor through `executable_library_anchor`. Fixes #139.

- **`verify requirement <feature-chain>;` gets a targeted diagnostic.** This form is invalid
  SysML v2 -- the `requirement` keyword after `verify` needs a full
  `ConstraintUsageDeclaration`, not a bare reference -- but the parser recovered it generically
  as `recovered_requirement_body_element`. The pinned parser revision
  (`0a76cb6` -> `9f00caf`, `elan8/sysml-v2-parser#139`) now emits
  `verify_requirement_expects_declaration` with the fix suggestion `verify <chain>;`; the
  change is diagnostic-only, with no AST shape effect. Fixes #140.

- **The Library view's version badges line up.** Each section header laid the version pill and a
  variable number of action buttons in a single `margin-left: auto` flex trail, so every
  section's badge stopped at a different x. The header is now a two-column grid (title |
  version) so every badge ends at the same right edge, and the per-section action buttons moved
  to their own right-aligned row below the header. Fixes #144.

- **Retired the VitePress documentation site (`docs-site/`, deployed to
  `elan8.github.io/spec42`) in favor of GitHub-native docs.** The hosted site duplicated content
  that already lived (or now lives) in `README.md` and `docs/`, and its second copy of the
  SysML quick reference had drifted from the one built into the extension
  (`Spec42: SysML v2 Quick Reference`). Getting Started, Diagram view, Feature Inspector,
  Libraries, Examples, and Validation guides moved to `docs/user/`; What's Included and the
  domain/method library trees are still generated from product configuration, now by
  `scripts/sync-docs-meta.mjs` writing `docs/reference/WHATS-INCLUDED.md`,
  `docs/reference/DOMAIN-LIBRARIES.md`, and `docs/reference/METHOD-LIBRARIES.md` (checked in
  `scripts/minici.sh`). The generic SysML-v2-tutorial pages that duplicated the OMG specification
  were dropped rather than migrated. The extension's **Help** view now links to a
  `spec42.diagram.open`-backed "Open Diagram view" item and a `spec42Library.focus`-backed
  "Browse or add a library" item instead of only external links. Fixes #122.

- **A named interface/connection usage's connector-endpoint feature chain resolves the sibling
  feature it names, not the interface definition's own same-named `end`.** `interface
  lesConnection : LESInterface connect commandServiceModule.commandModule.lesInterfacePort to
  launchEscapeSystem.cmInterfacePort;` (Apollo 11 `Technical/SystemPackage.sysml` and
  `TechnicalComponentsPackage.sysml`) left `launchEscapeSystem.cmInterfacePort` and three other
  endpoint chains `unresolved_reference`, cascading into four further `unconnected_port`
  diagnostics on the ports those connectors should have counted as connected. `LESInterface`
  names its own abstract `end launchEscapeSystem : ...;` to match the part it is meant to
  connect -- an ordinary interface-authoring idiom -- and that inherited end was shadowing the
  sibling `part launchEscapeSystem` the endpoint actually names, because the dotted connector-end
  resolver started its root-segment lookup at the named usage's own scope instead of its owning
  namespace. Fixed to start there instead, matching the equivalent, already-correct rule for a
  single-segment (non-dotted) connector end (KerML 8.2.3.5.2). Fixes #130.

- **An item usage's `:>` subsetting clause trailing its own brace body attaches to that usage,
  not a new member.** `item concern1 : Concern { doc /* ... */ } :> concerns;` (Apollo 11
  `Purpose/StakeholderPackage.sysml`, 40 occurrences) previously split into two declarations --
  `concern1` and a synthetic anonymous `attribute` member for the trailing `:> concerns` -- so
  `spec42 check` reported a spurious `incompatible_subset_redefine_kind` warning (an
  `Attribute`-family feature "subsetting" an `Item`-family one). Fixed upstream in the parser
  (`elan8/sysml-v2-parser#137`), generalizing the existing `:>>`-trailing-a-body support
  (`exhibit_state`) to `:>` and to item usage. Bumped the pinned parser revision. Fixes #128.

- **A qualified reference to a standard-library symbol resolves inside a value expression, not
  only a typing clause or an import.** `attribute conversionFactor = RationalFunctions::rat(1,
  100);` (Apollo 11 `CoSMA/CoSMAQuantitiesAndUnitsPackage.sysml`) named `RationalFunctions` in
  neither a typing clause nor an import, so the library-closure scan that decides which admitted
  packages a workspace build actually needs never found it, the package was never admitted, and
  the reference was `unresolved_reference` for a function that is, in fact, part of the model. The
  closure scan now walks a value expression's invocation callees, feature references, and member
  accesses the same way it already walks typing clauses. Resolution itself needed no change: a
  fully-qualified reference to an admitted symbol always resolved correctly once the symbol was
  actually in the model. Fixes #129.

- **Interconnection View publishes each port's authored direction and typing conjugation, and
  the renderer no longer guesses a side from a name.** `DiagramElement` gains `direction` (`in` /
  `out` / `inout`, resolved the same way the Feature Inspector already reads it) and `conjugated`
  (whether the port's typing conjugates the definition it names, `port p : ~PD;`) -- settled
  facts, not derived from any element's name. `None` / `false` for every non-port element and for
  a port that authors neither. The renderer's `sideForPort` used to fall back through name and
  owner-label regexes (`sensor`/`camera`/`in`/`out` word lists) once no structural signal was
  available; that fallback is deleted, and an authored direction now decides before connector
  topology is even consulted. A port with no authored direction and no connector-usage skew lands
  by a stable hash of its identity, not a guess. Fixes #126.

- **`npm audit` no longer gates unrelated PRs.** An npm advisory published against an existing
  dependency was turning any open PR red, exactly the case the `cargo audit` split already
  avoids. The `npm audit --omit=dev` steps move out of the per-PR `frontend-unit` job into a
  dedicated `npm-audit` job that runs only when a push or PR touches an npm `package-lock.json`
  (mirroring the `audit` job's lockfile detection), plus an unconditional nightly run over the
  shipped packages. A shared `scripts/npm-audit.sh` retries a transient registry-endpoint error
  a few times so a network blip is not reported as a finding. Fixes #124.

- **`structure().expression(symbol)` publishes the resolved shape of an authored expression.**
  `EvaluationState` is terminal: a constraint or `calc` body with a free variable folds to
  `NonConstant` and there was no way to ask what it is *made of*. The new query returns a
  `PublishedExpression` â€” a flat arena of `ExpressionNode`s (literals, feature references each
  paired with the specific inherited or redefined feature they name, and the arithmetic /
  comparison / boolean / prefix operators) with a `root` index, for a consumer that has to
  interpret a model (assemble equations, emit interface stubs, drive an external solver) rather
  than fold it. It adds no analysis: resolution already builds and resolves these trees to fold
  constants, and the classifier that gates constant folding also gates this. A shape outside the
  published slice (an invocation, a `select` / `collect` body, a constructor, an index expression,
  a meta cast, a type check) is an `Unsupported` node that still lists its resolved subtree rather
  than being dropped, mirroring `EvaluationState::Unsupported`. First slice of #84 (the metadata
  annotation-body and connection-topology queries are follow-ups).

- **Interconnection View projects connector edges and scopes its node list.** A `connect a to b`
  usage now composes one `connection` edge between the projected port or part occurrences,
  including the dotted `connect a.b to c.d` spelling whose ends are published as member-access
  chains. The node list is scoped to parts and ports (SysML 8.2.3.11) -- attributes, expressions,
  actions, and states are no longer peer boxes, and connection usages are edge origins rather than
  boxes. A connector whose end is unresolved, ambiguous, or outside the view records a typed
  `relationship-unresolved` / `-ambiguous` / `-unsupported` reason and draws no line. Fixes #97.

- **General View draws authored subsetting, subclassification, redefinition, and feature typing.**
  When both ends of an authored `:>` / `:>` (specializes) / `:>>` / `:` are elements the view
  projects, the query now composes a graph edge of that kind and the renderer draws the SysML
  8.2.3.6 glyph (subsetting: dashed, open arrowhead â€” not the specialize triangle). Implied
  library subsetting (`Parts::parts`, `Items::items`, the kernel chain) stays a relationship-only
  fact and never sprouts a line; an unresolved, ambiguous, or out-of-view end yields no edge.
  Fixes #98.

- **Hover and the Feature Inspector no longer dump the implied stdlib type closure.** Every `part`
  effectively has `Item`, `Part`, `Anything`, `Object`, `Occurrence` through implied library
  subsetting of `Parts::parts`, `Items::items`, and the rest of the kernel chain. Compact editor
  surfaces now show only the direct type and types reached through an *authored* subsetting or
  redefinition (`part engine :>> vehicle.powerplant` keeps the powerplant's authored type, not the
  kernel types that usage inherited implied); the implied closure is dropped from the hover
  "Inherited type" lines and from the inspector's Effective type section. Effective-type entries
  carry a `provenance` (`authored` / `implied`) so consumers filter on the published fact rather
  than a name or `stdlib`-path heuristic; "Inherited features" and the `effective_types()` query
  are unchanged. Fixes #96.

- **Metadata annotation body references resolve.** In `@EngineeringConcern { concern = purpose; }`
  the redefined feature on the left of `=` and the value on its right were reported as
  `unresolved_reference` even when the `metadata def` resolved and its library was loaded. A
  `@Name { ... }` annotation is the FeatureTyping of its implicit metadata usage in all but
  spelling, so the annotated definition's features are now inherited members of the annotation:
  `concern` binds to `EngineeringConcern::concern` and `purpose` resolves against its type. The
  idiomatic typed-metadata spelling the Elan8 Method libraries rely on no longer emits spurious
  diagnostics. Fixes #106.

- **Directed flow items in a `port def` / `port` no longer trip `port_owned_usage_composite`.**
  `in item rx : Signal;` / `out item tx : Signal;` are flow-feature declarations, not composite
  subparts: a feature direction makes the usage referential (the Pilot's `isReferenceDefault`),
  so `validatePortDefinitionOwnedUsagesNotComposite` (8.3.12.5) and
  `validatePortUsageNestedUsagesNotComposite` (8.3.12.6) now skip them. Only undirected composite
  usages (`part owned : Component;`) inside a port still report. Fixes #105.

- **Metadata-prefixed dependencies lower in definition bodies.** `#refinement dependency X to Y;`
  in a `requirement def`, `action def`, or `part def` body no longer reports the `#refinement`
  prefix as an `unsupported_*_definition_member`. The dependency lowers with resolved
  client/supplier endpoints and the `#tag` prefix (stacked prefixes included) becomes an authored
  metadata annotation on the dependency, the same fact `#Tag` on a usage and `@Tag` already
  publish. A prefix that does not precede a dependency stays an explicit unsupported member.

- **Project manifests now constrain rather than select the standard-library baseline.** Every
  project retains the host-admitted KerML/SysML baseline, including manifests with `usage: []`;
  matching authored stdlib usages act as compatibility pins. A version-incompatible baseline fails
  admission explicitly; a disabled (`--no-stdlib`) or unavailable baseline leaves the pin inert so
  loading still proceeds. Unresolved imports then distinguish an intentionally disabled baseline
  from one that is unavailable and explain how to recover.

- **Recursive imports (`import P::**`, `import P::*::**`) bring nested-namespace members into
  scope.** The suffix parsed and lowered, but name resolution left the reference `Unsupported`, so
  it was reported as `unsupported_filtered_import` and every name that depended on it cascaded to
  `unresolved_*`. A recursive import now re-exports the importable members of the target namespace
  and, transitively, of every publicly-visible namespace nested under it; a private nested package
  and its subtree stay excluded. Filtered recursive imports (`import P::** [ ... ]`) remain
  unsupported. Fixes #102.

- **Bumped the pinned `sysml-v2-parser` revision `f04d51e` -> `a5557ea`.** Picks up all of the
  Apollo 11 normative-form parser fixes (`elan8/sysml-v2-parser#133` + `#135`, for `#132` / `#134`
  / issue #100). All five forms now reach typed lowering in spec42:
  - A keyword-less feature usage with an explicit typing/redefinition/value in a use-case-family
    body (`analysis`/`use case`/`verification` and their `def`s) lowers as a `DefaultReferenceUsage`
    instead of `recovered_use_case_body_element`; a nested `action` usage with a multiplicity
    written before the typing (`action subfunctions[*] : Function :>> subactions;`) and a `def`-less
    `abstract connection` usage of the same shape both parse without recovery or
    `unsupported_grammar_form`.
  - A calc-body `return :>>` now lowers its `::`-qualified redefinition target as an authored
    `Redefinition` reference and `return :> <Feature>` (named or anonymous) as a `Subsetting`
    reference against a feature rather than a failing `FeatureTyping` against a classifier -- both
    matching the case-family `return`. So `return deltaV :> ISQ::speed = â€¦;` (Apollo 11
    `Analysis/CalculationsPackage.sysml`, and the official SysML v2 spec Annex A vehicle model) no
    longer reports `unresolved_type_reference`, and a leading `return :>> <target>` no longer
    silently drops the authored intent. The anonymous `return :> <Feature> = <expr>->select { â€¦ }
    ->collect { â€¦ }->sum()` value (Apollo `rollupPowerGeneration`) is retained by the parser
    instead of recovering the whole calc body; its collection-operator value stays typed-but-
    unevaluated.
  - `do`/`entry`/`exit` `action <name> { <body> }` -- a body-carrying nested action declared, not
    referenced -- now lowers as the named `{Entry,Do,Exit}ActionBinding` declaration (keeping its
    `StateSubaction` membership role) with its `: Type` / `:>>` clause and its `first` / `then
    action` body walked against the action's own scope. Previously the name was parsed as an
    action reference, so `spec42 check` emitted a spurious `unresolved_reference` and every feature
    chain through `.<name>.` cascaded (Apollo 11 `Purpose/MissionPhasesPackage.sysml` and the
    `satisfy â€¦ by â€¦operations.<action>` chains in `MissionSpecificationPackage.sysml`). The same
    fix models the Gap-43 `entry action entryAction :>> 'entry';` forms in the Systems Library,
    which were silently dropped before.
  - `first`/`then` action-flow statements are accepted in the `StateDefBodyElement::FirstStmt` /
    `ThenAction` members.

  Fixes #100.

- **Bumped the pinned `sysml-v2-parser` revision `4b65812` -> `f04d51e`.** Picks up keyword-less
  `first ... then ...` succession usages in occurrence and item definition bodies (authored
  `succession` spelling preserved, malformed attribute-body recovery no longer swallows a following
  valid succession), directed `ref` declarations in port bodies, feature-chain targets on `verify`,
  and hardened serde prefix-tampering checks.

- **Interconnection views render as nested parts with ports on the node boundary.** Schema-5
  products were being drawn as a generic graph, so `PortUsage` nodes became a vertical stack of
  boxes. The renderer now adapts the published `parts` / `ports` / `connectors` metadata into the
  SysML 8.2.3.11 interconnection notation (the same IBD layout the pre-schema-5 scene used).

- **Diagram node labels show authored types only.** Compact `typing` on a projected element is
  the FeatureTyping the author wrote (`part root : Assembly` â†’ `: Assembly`), not the effective
  type closure that every `part` inherits from `Parts::parts`, `Items::items`, and the rest of
  the kernel chain. Untyped usages render with no `: Type` line. Hover and the Feature Inspector
  still list the full effective-type set.

- **The VS Code diagram viewer is a persistent, project-scoped view in the secondary side bar.**
  It lists every authored diagram view in the model (grouped by file) and keeps a live render of
  the selected one: a toolbar dropdown switches views and re-generates in place, `Home` /
  `JSON` / `SVG` / `PNG` sit next to it, and the view regenerates on its own whenever the model
  changes. The server emits a `spec42/publicationChanged` notification after each workspace
  publication rebuild; the view reconciles against it. A backoff reconcile loop runs whenever the
  view is visible and its render does not match the current publication, so a slow index, a
  missed notification, a language-server restart, or a stalled webview all recover with no user
  action and no manual refresh control. `Spec42: Open Diagram` focuses the view. PNG /
  standalone-SVG export re-renders with a literal colour scheme so the file stands alone outside
  the webview.

- **`SequenceView` projects message edges and their order.** A `message` on an `occurrence def`
  lifeline already lowered with resolved `flowSource` / `flowTarget` and `succession` order, but
  the projection dropped it: `ElementKind::FlowConnectionUsage` did not bridge to
  `Metaclass::FlowUsage` (so message nodes never reached `metadata.messages`), and nothing was
  required of a `SequenceView` (so an unresolved message end reported `complete`). The generator
  ABI now also carries `DiagramEdge.origin_occurrence` -- the element a composed edge was
  declared by -- and the VS Code sequence renderer builds its lifelines and ordered messages
  from the schema-5 projection instead of a legacy DTO it was never handed. Wire schema
  fingerprint and compatibility token move; generator guests must be rebuilt. The `examples`
  submodule is bumped so `examples/webshop` uses the normative `occurrence def` + `message`
  form.

- **Bumped the pinned `sysml-v2-parser` revision `c81e0b6` -> `695b2b4`.** The parser now
  preserves ordered and repeated flow-payload and feature-specialization clauses, binding body
  ends, directed action parameter kinds, action-body transitions, and invalid-owner
  requirement/view memberships. `sysml_resolution` consumes the new exhaustive AST shapes;
  obsolete parser blockers are retired or narrowed, while remaining semantic work is tracked by
  typed lowering/semantic blockers in the snapshot corpus.

- **Bumped the pinned `sysml-v2-parser` revision `c1677e7` -> `34fd6c4`.** The 12-commit upstream
  speculation-removal performance series preserves the existing parser-gap inventory; snapshot
  regeneration now reports the retained `#Safety feature z1 : T;` extended usage explicitly as an
  unsupported package member.

- **Bumped the pinned `sysml-v2-parser` revision `f52100f` -> `c1677e7`.** The 40-commit bump
  (upstream "gaps wave 2", "corpus snapshot wave 3", the parser performance pass and the
  span-backed authored-text migration) closes gaps
  59, 64, 65, 67, 70, 72, 73, 75, 80 and 81 in `planning/UPSTREAM_PARSER_GAPS.md` and narrows 62,
  66, 74 and 76, each re-probed at the new revision one spelling per document through `spec42
  check`. It opens one gap, 82: a directed `in action body { ... }` parameter reaches the AST as
  a plain `InOutDecl` with its `action` keyword consumed, so `validatePerformActionUsageReference`
  deliberately does not report a `perform` of a parameter. Across the snapshot corpus 74 fixtures
  reach `complete` (48 from `unsupported-syntax`, 26 from `parse-recovery`) and no fixture
  regresses from `complete`. The standard library's last parse recoveries are gone, which is what
  makes the next entry visible.

- **The semantic boundary consumes parser AST v240 without recreating source facts.** Declaration
  names, short names, string literals, comment bodies, opaque declaration text and fallback
  operators are resolved through their owning `ParsedDocument` spans. Semantic names and literal
  values are decoded once at lowering; authored comment bytes remain authored. The grammar-owned
  implicit `objective` role is derived by objective-membership lowering rather than fabricated in
  the syntax tree. Integer literals outside `i64` now remain explicit parser recovery instead of
  silently becoming zero.

- **The 94-document standard library publishes `unsupported-syntax` honestly, and 1,963 of its
  unsupported members now lower.** Parser recovery in `Flows.sysml`/`Interfaces.sysml`/
  `Items.sysml` had masked the library's unsupported syntax behind `parse-recovery`; with the bump
  the completeness is the true one, and 94 library-admitting fixtures record it. The members that
  lower: `:>> x = value;` in an attribute body (1,885, the ISQ quantity definitions), dotted
  feature-chain targets of `subsets`/`references`/`crosses`/`redefines`/`chains`/`inverse of`
  (resolved hop by hop through the member-access resolver, keeping their relationship kind),
  `inverse of` (`featureInverting`), the declaration-led `flow f : T ... from a to b;` form in every
  body that admits a flow, SysML `succession` usages in connection, occurrence, state, requirement
  and part-usage bodies, and a usage's `intersects` clause. Seven library members remain
  unsupported (`subclassifier` relationship declarations, `{true}` expression bodies, `return ref`,
  a constraint's `return result = ...`, `satisfy requirement ... by that`, a transition with an
  accept payload in a state body); each is named in the gaps document.

- **The generator API treats an unsupported-syntax publication the way it already treated parser
  recovery.** `satisfy_relationships` and `requirement_verifications` returned an error for a
  publication whose only defect was unsupported syntax in an admitted library, while every other
  query and the crate's own `outcome` helper handed the settled values over with the incomplete
  flag set; a requirement's typing likewise collapsed to `Unsupported` instead of the wire's
  `Recovered*` family. All three now follow the same policy, `SatisfyRelationship::recovered` and
  `RequirementVerification::recovered` are documented as "the publication is not complete", and
  the generation fixtures are byte-identical to before the bump. No wire schema change.

- **Nine constructs the bump unblocked now lower, and five validation rules fire on them.**
  `end` on every occurrence-usage family (`end part`, `end [1] part bead : TireBead;`, `end
  theCauses [*] occurrence theCause :> causes;`) publishes the `end` modifier and the owned cross
  feature as a `ReferenceUsage`; `#Tag` extension keywords on any usage, `ref` declaration or
  enumerated value lower as `metadataAnnotation` references, and the keyword-less `#Tag <name>`
  `ExtendedUsage` is its own `DeclarationKind::ExtendedUsage` (`ElementKind::Usage`); a
  `MetadataBody`'s nested definition, alias and import members lower; `include use case v : V;`
  declares a nested use case; `require constraint c : C;` keeps its typing; a `perform <path>;`
  target is a `referenceSubsetting` reference; a named connector end (`connect bead references
  t.bead to ...`) is a positional end declaration; `end derived x : T;` / `end in x : T;` carry
  their `RefPrefix`; a state definition's or usage's `parallel` body modifier is the `parallel`
  modifier fact; and a classifier's `conjugates A` / `~ A` clause is a `conjugation` reference,
  which `deriveTypeOwnedConjugator` now answers. `::>`/`references`, `crosses`, `inverse of` and
  a usage's `intersects` clause resolve through the subsetting pass instead of settling as
  `unsupported_reference`.

  New diagnostics: `end_feature_has_direction` (KerML `validateFeatureEndNoDirection`),
  `metadata_body_feature_invalid` (`validateMetadataFeatureBody`), `port_owned_usage_composite`
  and `port_nested_usage_composite` (SysML `validatePortDefinitionOwnedUsagesNotComposite` /
  `validatePortUsageNestedUsagesNotComposite`, over a canonical `usage_is_composite` fact that
  follows the Pilot: a usage is composite unless `ref`, `end`, attribute-like or a reference
  usage) and `parallel_state_substate_transition` (`validateStateDefinitionParallelSubactions` /
  `validateStateUsageParallelSubactions`); `end_feature_invalid_restrictions` also covers
  `portion`. The KerML end-feature fixtures author their violating side in SysML's
  `DefaultReferenceUsage` spelling, the one production in either language that puts a `RefPrefix`
  beside `end`. Fourteen validation fixtures came off `blocked_by`; the two whose violating side has
  no concrete-syntax spelling at all (a second `conjugates` clause, a `var` end feature) are now
  `by_construction` fixtures blocked on `abstract_syntax_coverage_gap` issues, and the fixtures
  whose remaining blocker is semantic rather than syntactic name it (`lowering-gap-kerml-relationship-declarations`,
  `lowering-gap-state-usage-specialization-facts`, `semantic-trigger-invocation-argument-typing`,
  `semantic-feature-chaining-rules`, `parser-gap-66-subsetting-clause-count`).

- **The snapshot tool builds each fixture once.** The per-fixture sequential/parallel
  construction lanes are gone; that invariant is proven once by the authority's own
  `construction_schedule_parity` test over the examples corpus. `cargo snapshot check` runs the
  tool in release over the cached library stratum: a full check is now ~2 seconds. The workspace
  test suite runs in ~18 seconds (from ~56), with integration tests as one binary per crate and
  the resolver and parser compiled at opt-level 1 in dev.

- **A symbol entry names its element by handle; the qualified name is read from the
  publication.** `SymbolEntry::qualified_name` is gone. Document and workspace symbols are
  produced in bulk -- one entry per declaration in a document, every one carrying a `Box<str>`
  copy of the `::`-joined path the publication already stores. Consumers read it through the
  borrowed `PublishedModel::qualified_name`, `display_label` takes the name it should fall back
  to, and the LSP, generator and report edges materialise text only where a protocol demands
  it. Rendering is unchanged, so snapshot output is byte-identical. Enforcement: the owned-string
  inventory's product list in `architecture.rs` shrank by one entry; the three entries that
  remain are synthesised text with nothing to borrow from, and the guard's comment says why.

- **Authored text is a handle too: `sysml_contract::TextId`.** A published fact that quoted text
  the publication had already interned was allocating a second copy of it per result.
  `TextId` is the publication-scoped slot of one interned run, with the same validity story as
  `SymbolId`, and `PublishedModel::text` / `PublishedResolution::text` borrows the run back.
  `AuthoredUnit::authored` -- the unit token as written between the brackets -- is the first fact
  to carry the handle instead of a `Box<str>`; the hover edge reads the text through the
  publication. Rendering is unchanged, so snapshot output is byte-identical. Enforcement: the
  owned-string inventory's *product* list in `architecture.rs` shrank by one entry.

- **A qualified-reference candidate names its element by handle.**
  `QualifiedReferenceTarget::qualified_name` is gone. The caller supplied that name in the
  `QualifiedElementReference` it asked with, so handing a `Box<str>` copy back -- once per
  candidate of an ambiguous or wrong-kind outcome -- duplicated both the request and the
  publication's own storage. Consumers read it through the borrowed
  `PublishedResolution::qualified_name`. Rendering is unchanged, so snapshot output is
  byte-identical. Enforcement: the owned-string inventory's *product* list in `architecture.rs`
  shrank by one entry.

- **An element inspection names its element by handle; the qualified name is read from the
  publication.** `ElementInspection::qualified_name` is gone. It was a `Box<str>` copy of the
  `::`-joined display path the publication already stores, allocated once per inspection -- and
  inspections are produced in bulk by details, hover and the feature inspector. Consumers now read
  it through the borrowed `PublishedModel::qualified_name` / `PublishedResolution::qualified_name`,
  which slices the settled blob, and the LSP and generator edges materialise an owned string only
  where their protocols demand one. Rendering is unchanged, so snapshot output is byte-identical.
  Enforcement: the owned-string inventory's *product* list in `architecture.rs` shrank by one entry.
- **Diagram scene ids are typed; relationships, edges and transitions carry no synthesised
  string.** `DiagramRelationship::semantic_id`, `DiagramEdge::semantic_id` and
  `DiagramStateTransition::semantic_id` were `Box<str>`s composed from an occurrence key and a
  suffix, allocated per scene item and used only to order the scene and to pair a transition with
  its origin. A relationship now carries its `ordinal`; an edge and a transition carry the `origin`
  index into the projection's elements, and a transition its `DiagramTransitionRole`. Ordering is
  unchanged (the same key is compared, once, at construction), and the generator boundary renders
  the transition id through `DiagramViewProjection::transition_scene_id`, so protocol output is
  byte-identical. Enforcement: the owned-string inventory's product list in `architecture.rs`
  shrank by three entries.

- **A projected diagram relationship states its kind as an enum, not as text.**
  `DiagramRelationship::kind` was a `Box<str>` of the canonical reference name, so every consumer
  that dispatched on it -- the edge composer, the transition-feature lookup, the generator
  boundary -- was a string comparison no compiler checks, where a typo silently produces a
  missing edge instead of an error. `sysml_contract::DiagramRelationshipKind` has one variant per
  reference kind the resolution authority publishes (58 of them), and `name()` returns the same
  canonical text, so the published product and the scene keys derived from it are byte-identical.
  `DiagramIncompleteReason`'s three relationship arms carry the enum too.

  Making the set exhaustive surfaced two comparisons that could never match: the state-transition
  scene looked up a `transitionGuard` relationship and the completeness rule required
  `messageSource`/`messageTarget` for a sequence view, none of which any reference kind emits.
  Both are now written as what they always evaluated to -- an absent guard, and nothing required
  of a sequence view -- rather than as a lookup that quietly fails. Enforcement: the owned-string
  inventory's product list in `architecture.rs` shrank by one entry.

- **A diagram catalog entry names its view by handle; the display name is read at the edge.**
  `DiagramViewCatalogEntry` no longer carries a `Box<str>` of the view usage's name. The catalog
  lists every authored standard view in a workspace, so it was allocating one copy per entry --
  and a second for the entry the projection echoes back -- for text only a view picker renders.
  The authored-name-else-qualified-name fallback stays the authority's rule rather than moving to
  each consumer: `PublishedResolution::diagram_view_name` (facade: `diagrams().view_name`)
  applies it and borrows the result. Catalog order was already the handle's canonical identity
  order, so nothing about ordering or output changes. Enforcement: the owned-string inventory's
  product list in `architecture.rs` shrank by one entry.

- **A state-transition vertex names its element by handle; the label is read at the edge.**
  `DiagramStateVertex` is now `Copy` -- a `SymbolId`, a vertex kind and a `SourceLocation`. The
  label it used to carry was a copy of the element's authored name, which the publication already
  stores, allocated once per vertex for text only a renderer needs. A consumer reads it with
  `symbol_name`, which borrows from the settled symbol blob. Output is byte-identical: the
  generator boundary materialises the same `unwrap_or_default` empty label for an anonymous state.
  Enforcement: the owned-string inventory's product list in `architecture.rs` shrank by one entry.

- **A navigation result names its element by handle; the name is read at the editor edge.**
  `NavigationTarget` is now `Copy` -- a `SymbolId` and a `SourceLocation` -- and
  `RenameOutcome::Ready` no longer carries a `Box<str>` of the name either. A definition or
  reference query that returns several candidates was allocating a copy of a name the publication
  already stores, once per candidate, for text most consumers never render. `PublishedModel`
  (and `PublishedResolution`) grew a borrowed `symbol_name`, which slices the settled symbol blob;
  the LSP edge materialises there, where the protocol demands an owned string anyway. Candidate
  ordering still breaks ties on the authored name, read through the publication, so output is
  byte-identical. Enforcement: the owned-string inventory's *product* list in `architecture.rs`
  shrank by one entry.

- **The owned-string inventory says which owned strings are debt.** `FACADE_OWNED_STRING_FIELDS`
  split into `FACADE_OWNED_STRING_INPUT_FIELDS` -- names a consumer hands in to ask a question,
  which no publication storage backs and which are correctly owned -- and
  `FACADE_OWNED_STRING_PRODUCT_FIELDS`, the copies a query hands back, which is the list meant to
  shrink. Both sets are asserted exactly and are checked for overlap, so a product cannot be
  reclassified as an input to escape the rule.

- **A published location names its document by handle, not by a copy of the URI.**
  `sysml_contract::DocumentId` is a `Copy`, publication-scoped ordinal with the same validity
  story as `SymbolId`: valid for exactly the publication that minted it, and
  `DocumentToken`/`PublishedModel::resolve_document_token` is what survives a rebuild or crosses a
  process boundary. `SourceLocation::document` is now that handle, so `SourceLocation` is `Copy`
  and every reference, rename occurrence, symbol entry and inspection stops carrying a per-result
  `Box<str>` of a string the publication already holds once. Hosts materialise the identity where
  they need text, through the borrowed `PublishedModel::document_identity`; `document_of` is the
  inverse a host uses when an editor request names a document by URI. Contractually ordered
  results still sort by identity, not by ordinal, so output is byte-identical. Enforcement: the
  `FACADE_OWNED_STRING_FIELDS` inventory in `architecture.rs` shrank by one entry.

- **The keystroke-path facade products are borrowed views over the publication, not owned copies
  of it.** `visible_members` answers with `VisibleMembers<'m>`/`VisibleMemberRef<'m>`: handles plus
  `&'m str` accessors that slice the publication's settled symbol, qualified-name and document
  blobs, so a completion request over the standard library allocates 4 times instead of 487. The
  qualified name comes from the barrier-settled `QualifiedNameIndex` that every other query reads,
  retiring a second owner-chain derivation. `PublishedDiagnostics<'m>` borrows the settled
  diagnostic sequence rather than cloning it per query, and `Diagnostic`, `DiagnosticLocation` and
  `RelatedLocation` publish their storage through `&str` accessors. Enforcement: the
  `FACADE_OWNED_STRING_FIELDS` inventory in `architecture.rs` shrank from 29 entries to 23.

- **The editor host and the batch host are siblings again: `lsp_server` no longer depends on
  `workspace`.** Batch validation â€” walk a directory, publish once, collect the diagnostics the
  publication settled â€” moved from `lsp_server::validation` to `workspace::validation`, where the
  rest of the batch path already lived. There is now one validation report type
  (`HostValidationReport`, grown an `advice` field and shared with the snapshot's own eager
  validation), one summariser, one target-discovery helper, and one entry point whose reporting
  policy the caller chooses. `server` reaches validation through `workspace` and keeps
  `lsp_server` only to launch the editor host; it no longer re-derives library advice by
  re-scanning the workspace's `.sysml` text and grepping the report it was handed. The report
  crosses the graph as neutral `SemanticDiagnostic` values, and `spec42 check --format json` keeps
  publishing the LSP diagnostic shape as a CLI projection, so existing baselines still apply.
  Enforcement: `architecture.rs` pins the exact dependency sets of both hosts, fails if
  `lsp_server/src/validation` reappears, and adds two AST guards â€” no host function takes SysML
  text as a parameter, and no host field keys derived data by document â€” each against an
  allow-list that only ever shrinks.

- **Spec42 now has a sole-authority pipeline: the parser is depended on only by `sysml_resolution`,
  `sysml_resolution` only by `sysml_query`, and `sysml_source` only by `sysml_resolution`; every
  consumer works with the facade's services and nothing else.** `design.md` at the repository root
  states the architecture: a source authority (`sysml_source`: admission, URI and line-ending
  policy, providers, digests), a semantic authority (`sysml_resolution`: the one parser call and
  its memo, lowering, resolution, library closure, publication and its session lifecycle), and the
  `sysml_query` facade with `source`, `syntax`, `library` and `publication` services obtained from
  one `Services` per host. A source revision is now parsed once â€” the editor's syntax queries and
  the semantic build share one memoised tree â€” and the editor host's index holds reference-counted
  documents and trees, so its actor's copy-on-write clone on every mutation no longer copies every
  file's text and tree. `semantic_publication` and `workspace_session` are retired
  (`session_actor` is the generic actor that remains); `workspace` is split into the
  `library_catalog` provisioning crate and a batch host. The on-disk parse cache and the unwired
  content-addressed cache substrate are deleted: the bundled standard library parses in
  milliseconds in parallel, and a disk tier may return only with a benchmark showing it beats
  recomputation. Enforcement: three `cargo deny` bans, std-only manifest and lockfile guards in
  `source_identity`, exact dependency pins in `architecture.rs`, and a new
  `syntax_authority.rs` guard that rejects retired helpers, shadowed service queries, caches and
  SysML file reads outside the authorities, and string probes for SysML syntax; the heuristics it
  still exempts are recorded with their retiring queries in `planning/SYNTAX_FOLLOW_UPS.md`.
- **Editor answers about declarations, imports and the cursor now come from the syntax service,
  with visible differences.** The outline publishes a typed `SyntaxOutlineKind` with the authored
  keyword as an accessor, each declaration's short name, its typing, and â€” new â€” its true
  multi-line extent, its header range and its body range; `ParsedSource` answers
  `declaration_at`/`enclosing_declarations`, `imports`, `type_references`,
  `referenced_namespace_roots`, `token_at`, `unit_literal_at` and `occurrences_of`. Consequences a
  user sees: folding regions now cover multi-line declarations (outline ranges used to end on the
  declaration's opening line, so almost nothing was foldable); workspace symbols and library
  search are classified by their element kind instead of arriving uniformly as "variable"; linked
  editing and the feature inspector no longer trigger from a keyword written in a comment or a
  string, and renaming through linked editing no longer rewrites a name inside a comment or a
  string literal; document links anchor to each import's own range rather than to any line
  containing the word `import`; and whether a workspace uses the standard library is decided from
  the namespaces its sources name rather than from a substring of its bytes. Signature help reads
  the declaration the cursor is in rather than the leading keyword of its line.
- **Library closure is resolved from parsed facts rather than text, with visible differences.**
  A `SysML::` mention in a comment no longer admits the `SysML` package (authored imports and
  typing references do); `import sysml::*` admits every package under a standard-library root by
  provenance rather than by a `sysml.library` path suffix; a unit catalogue is recognised by an
  attribute with a short name typed by a `â€¦Unit` anywhere in the file, including at package level;
  a malformed library file still contributes the packages and imports it did declare.
- **Semantic-token highlighting no longer paints `provides`, `requires` or `value` as keywords.**
  The lexer's keyword table was a second copy that included three words OMG 8.2.2.1.2 does not
  reserve; both tables are now the facade's single 128-word vocabulary.
- **Every publication now admits the standard-library packages its implied specializations
  anchor into.** The library closure seeds the root packages of the resolver's generated library
  rules (`Parts`, `Items`, `States`, `Views`, `Requirements`, â€¦) from standard-library roots, so
  `missing_library_anchor` no longer appears for models that never import them â€” including a
  workspace that declares its own `package Views`, since anchors resolve by standard-library
  role, not by bare name. `crates/server/tests/examples_are_clean.rs` now asserts every
  `examples/` workspace validates with no errors, warnings or infos.
- **Line endings are normalised to LF before a document is digested, on every path.** The
  editor already sent LF text; batch snapshots of CRLF files now carry the same digests the
  editor would, so `document_digests` in persisted artifact metadata change for CRLF files.

- **`spec42 check` and the workspace comparison harness agree on severity labels.** Both surfaces
  now render a severity through `sysml_diagnostics::severity_label`, the single owner. The
  comparison harness previously emitted `"information"` where the CLI emitted `"info"` for the same
  published diagnostic; the CLI's spelling wins, so comparison snapshots that recorded
  `"information"` now record `"info"`. The CLI text, JUnit, JSON, and SARIF outputs are unchanged.

- **`Definition::usage`/`directedUsage` and `Usage::usage`/`directedUsage` derive from the same
  effective feature membership.** The four SysML collections read the specialization closure that
  `Type::inheritedMembership` now publishes, selecting the usages a definition or usage owns *and*
  inherits, rather than returning a typed unavailable-fact outcome. One snapshot fixture came off
  `blocked_by` and the `lowering-gap-definition-usage-effective-feature-membership-closure` issue
  is retired.

- **KerML `Type` inherited-membership and feature collections derive from the canonical
  specialization closure.** `deriveTypeInheritedMembership`, `deriveTypeFeatureMembership`,
  `deriveTypeFeature`, `deriveTypeEndFeature`, `deriveTypeDirectedFeature`,
  `deriveTypeInheritedFeature`, `deriveTypeInput` and `deriveTypeOutput` now publish values instead
  of a typed unavailable-fact outcome. The inherited closure reuses the specialization ancestor
  index the resolver already owns, and a member a nearer feature redefines -- authored `:>>` or
  implied alike -- is not inherited. `deriveTypeOwnedFeatureMembership`,
  `deriveTypeMultiplicity` and `deriveTypeOwnedConjugator` stay explicitly unsupported: their
  normative result is a relationship or multiplicity identity the publication still does not own.
  Two snapshot fixtures came off `blocked_by` and the
  `lowering-gap-type-inherited-membership-closure` issue is retired.

- **Bumped the pinned `sysml-v2-parser` revision `49bdf3f` -> `f52100f`.** The 24-commit "corpus
  coverage wave 1" bump closes gap 68 in `planning/UPSTREAM_PARSER_GAPS.md` outright and narrows
  eleven more (61, 62, 66, 69, 72, 73, 74, 76, 77, 78, 79), each re-probed at the new revision
  through the blocked fixture's own source. Visible behavior changes: a metadata body
  is its own `MetadataBody` production whose members are reference redefinitions rather than nested
  attribute declarations, so `@Risk { totalRisk = 0.3; }` now publishes an anonymous feature with a
  real `redefinition` relationship and its evaluated value instead of a fabricated declaration
  named after the overridden feature; `flow`'s endpoints, `perform`'s target and `interface`'s
  connect ends are grammar-owned productions rather than expressions, so their endpoints, action
  references and endpoint labels are source-backed; and the newly typed `GuardedSuccession`,
  `then if`, and KerML type-body `package`/`library package` members lower rather than falling
  through. Across the snapshot corpus 24 fixtures leave `parse-recovery` -- 16 of them reaching
  `complete` -- and no fixture regresses from `complete`.

  One upstream regression came with it, recorded as gap 81 and pinned by two `sysml_resolution`
  tests: a directed KerML-kinded parameter (`in expr p : T;`, `in bool redefines a { ... }`) in a
  `calc`- or `constraint`-shaped body is now dropped to parse recovery. KerML `function`/`behavior`
  bodies, where the standard libraries author that spelling, are unaffected.

- **Two members the parser bump unblocked now lower.** A KerML `flow of T from a to b;` in a
  calc-shaped body carries its payload feature and both connector ends through
  `lower_flow_usage` instead of `unsupported_calc_definition_member`, and the declared
  `verify requirement <name> : <Type>;` form lowers as a named `VerifyRequirement` usage, so the
  generated requirement-verification library specialization applies to it. Five snapshot fixtures
  came off `blocked_by` and the `lowering-requirement-members` issue is retired.

- **The normative KerML and SysML validation constraints are now a traceable snapshot corpus.**
  `tests/snapshots/validation` covers all 180 constraints the two specifications name `validate*`
  -- 88 in KerML 1.0 and 92 in SysML 2.0 -- across 179 fixtures, each carrying its specification,
  OMG document identifier, exact clause, constraint name, a conforming and a violating example, and
  an authored `EXPECTED DIAGNOSTICS`. Rules the compiler does not enforce yet stay visible as
  `BLOCKED` by a typed issue that names the owning layer and concrete gap.
  The snapshot report now reconciles fixture evidence against the generated constraint manifest;
  `derive*` and `check*` are represented alongside `validate*` constraints rather than hidden by
  a separate planning inventory.

- **Bumped the pinned `sysml-v2-parser` revision `ec47463` -> `49bdf3f`.** Control nodes are the
  visible behavior change: `ControlNodeDeclaration` makes `merge continue;` a *declaration* rather
  than a reference to an existing element, so a named control node publishes as a named
  declaration instead of an anonymous node with an unresolved `joinInput`-style input reference.
  `Expression` folds `Parenthesized` and `Tuple` into one `Sequence` production and replaces
  `LiteralWithUnit` with `Bracket`, whose unit operand is a source-backed qualified reference
  rather than copied text, so unit identity is now read from the arena. `KermlFeature` moves its
  `chains`/`inverse of`/`featured by` clauses into `relationship_parts`, and `VariantUsage` gains
  an explicit `Reference`/`Typed` form discriminant. Sixteen new body-element variants across the
  usage families are reported as unsupported members rather than dropped.


- **The diagram and model-navigation surfaces are rebuilt on the immutable publication.** The
  legacy in-process semantic graph (`sysml_model`) and its `sysml/model` graph query are retired,
  and the built-in **Model Explorer** view is removed with them -- model navigation is served by
  the Feature Inspector, document symbols, and hierarchy queries over typed facts. Diagram viewing
  is now a repository-owned Rust WASM plugin that emits a versioned JSON render product from the
  model query API, drawn by the bundled `diagram-renderer` (see the persistent VS Code **Diagram**
  view below). The General, Interconnection, Action Flow, State Transition, Sequence, Browser, and
  Grid view kinds consume typed projections; Geometry stays partial. The obsolete Rust `diagram`
  crate is removed and `generator-plugins` is the home for production WASM plugins.

- **Every diagnostic Spec42 reports is settled by the immutable publication.** `sysml_resolution`
  now owns the conformance families the graph engine ran -- namespace identity, connection,
  behavior, requirement/case, view and inherited-value conformance -- and the two authoring hints,
  deciding each from a fact an earlier phase settled rather than from text. The typed contract
  gains an owner-produced message, the identity of the element a diagnostic is about, a note per
  related site, and `information` severity; `diagnostics().for_document()` answers one document
  from a prebuilt index. Workspace validation, the LSP, and `spec42 check` read that one result:
  the graph-backed engine, its check modules, helpers and entry points are deleted, and
  `sysml_diagnostics` is now the neutral diagnostic shape plus the one reporting policy a host has
  -- report only what the parser rejected for a document that does not parse.

  Diagnostic codes change with it. Every unresolved endpoint reports `unresolved_reference` or
  `unresolved_type_reference` at the same range instead of a per-relationship spelling
  (`unresolved_satisfy_source`, `unresolved_allocate_target`, `unresolved_ref_type_reference` and
  their siblings), because the publication settles every authored reference the same way;
  `ambiguous_name_reference` becomes `ambiguous_reference`; port compatibility reports
  `port_type_mismatch` or `flow_direction_incompatible` from the settled conjugation and feature
  directions rather than from the spelling of a type reference. `unresolved_pending_relationship`
  and its expression sibling described the graph's own pending queues and have no counterpart.
  **This is a knowingly partial cutover.** Deleting the graph engine dropped the families whose
  owning fact the publication does not hold -- metadata `about` and body bindings, user-defined
  keywords, case objective and verdict shape, initial-transition cardinality, allocation-usage
  typing, import kind conformance, and view expose filtering. Models that used to receive those
  checks no longer do. View `expose` members are now lowered, so `view_expose_unresolved` and
  `view_expose_empty` are owned and reported, and a view's expose members are no longer an
  unsupported construct.
  Three answers improve: a `connect a.fill to b.fill` is checked rather than skipped, two ports are
  compatible when they offer each other the features they expect rather than when one definition
  specializes the other, and a fan-out to distinct usages is no longer one connection repeated.

- **The feature inspector reads the immutable publication.** `sysml_resolution` publishes
  `element_details`: one cohesive answer per element carrying its inspection, what each authored
  relationship family settled to, the types it has once inheritance is taken into account, the
  features it inherits and the type that declares each, its metadata bindings, both directions of
  its relationships with authored/implied provenance, and both evaluation channels -- the value and
  a new `AnalysisEvaluation` verdict channel for analysis cases, verification cases, requirements
  and constraints. `sysml/featureInspector` is now a projection of that and nothing else: the
  qualified-name and simple-name target searches, the subsetting-chain and specialization-chain
  walks, and the "found a target, call it resolved" status inference are deleted, as is the
  unreachable inherited-attribute code lens that read evaluation facts by graph node. LSP type
  hierarchy moves to `PublishedModel::types()`, where a subsetting or redefinition is a hierarchy
  step as the specification says it is.

  The `sysml/featureInspector` response changes with it. The generic `attributes` map is gone --
  every key it carried is a typed field, and reading `evaluatedValue` out of a map is how
  presentation became a second truth store. `evaluation` has one variant per published state so a
  missing value cannot read as success, `analysis` is its own channel, relationship families report
  `partial`, `ambiguous` and `unsupported` beside `resolved` and keep ambiguous candidates out of
  `targets`, `referencedElement` becomes the tagged `referenced` outcome, relationships carry their
  provenance, and element kinds are the published OMG metaclass names. Three answers change because
  the publication owns them now: a KerML `feature`'s typing is authored-but-unresolved rather than
  not applicable, an unqualified name does not cross two documents that both declare `package P`,
  and an anonymously redefined feature is attributed to the type that declares it under a name.

- **Expression, value and unit conformance moved to the immutable publication.** `sysml_resolution`
  now lowers authored unit tokens, `filter` conditions and invocation arities as typed facts, settles
  them at the publication barrier, and answers them through `PublishedModel::evaluation()` alongside
  the evaluated value and the measurement reference a feature's type requires. A unit token resolves
  to the unit declaration it names -- `[kg]` is `SI::kilogram` -- and its dimension is that unit's
  measurement-reference type, so dimension compatibility is the ordinary specialization question
  rather than a string comparison against a hand-maintained alias table. "No catalog admitted",
  "unknown symbol", "ambiguous symbol" and "not a single unit symbol" are each their own outcome.
  `sysml_diagnostics::checks::expression_conformance` and the graph-derived unit catalog it read
  (`UnitRegistry::from_graph`, `graph_ingest`, `type_resolver`) are deleted. `invalid_enumeration_value`
  is retired: a string literal is not an enumeration literal whether or not the enum declares a member
  of that name, so `attribute_value_type_mismatch` reports it, and reports any value whose type is
  unrelated to its feature's. Hover reads the published evaluation for both the evaluated value and
  the unit literal.

- **Bumped the pinned `sysml-v2-parser` revision `b6291cc` â†’ `ec47463`.** One upstream commit,
  closing the two gaps the previous bump left open. A keyword-less block comment ahead of a typed
  feature carrying a KerML type-relationship clause (`/* c */ feature f : T unions x;`) parses
  again in every calc-shaped body, for all four of `unions`, `intersects`, `differences` and
  `disjoint from`; that removes the recovery diagnostics and the keyword-named expression operands
  the previous pin published across seven fixtures. And a `requirement def` body now admits the
  usage families it inherits from the general member grammar -- `action`, `succession`, `perform`,
  `state`, `item`, `part`, `connect` and connection usages -- each dispatched here to the lowering
  its package- or part-level spelling already uses, except `SuccessionUsage`, which has no lowering
  in any scope and reports unsupported exactly as it does in part-usage and state-def bodies.
  `FirstMergeBody` became the shared `Body<E>` container, so its brace arm is destructured by field.

  Corpus-wide against the pre-bump baseline, parser recovery diagnostics fall 106 â†’ 82 and
  `unsupported_*` diagnostics 489 â†’ 462.

  **One pre-existing upstream defect is newly visible**, filed as gap 61 in
  `planning/UPSTREAM_PARSER_GAPS.md`: a calc-shaped body shreds `flow a.y to b.x1;`,
  `message m of T;` and the anonymous `redefines predecessors [0];` into bare expression members,
  with each keyword arriving as an ordinary feature reference and no diagnostic raised.
  `classifier`, `struct` and `behavior` bodies did this at `204ca48` already; `class` bodies joined
  them when `b6291cc` routed `class` through the shared KerML classifier declaration, moving it off
  the attribute-shaped body that parsed these members correctly. Keyword-shaped expression operands
  rise 23 â†’ 38 across eight fixtures, concentrated in `tests/snapshots/kerml/moments.md`, whose
  `class` bodies author eleven `redefines <target> [mult];` members. The snapshots pin it.

- **Bumped the pinned `sysml-v2-parser` revision `204ca48` â†’ `b6291cc`.** Upstream replaced the
  loose modifier booleans with the prefix components the grammar actually spells, and
  `sysml_resolution` reads them through three new splitters. `OccurrenceUsagePrefix` (SysML BNF 564)
  now carries `abstract`/`variation`, `derived`, `constant`, `ref`, `individual`, the portion kind
  and the direction for `part`/`item`/`port`/`occurrence` usages, each as the authored keyword's own
  span; `FeaturePrefix` (KerML BNF 584) does the same for KerML features, where `end`-ness is the
  alternative taken rather than a flag beside it; and `MultiplicityPart`'s ordering and uniqueness
  slots are two `Option`s over their authored spellings, so an authored `unique` is finally
  distinguishable from omission. Every definition kind gained the `definition_prefix` slot, so
  `variation` is recorded alongside `abstract` on requirement, case, analysis-case,
  verification-case, use-case, view, rendering and occurrence definitions.

  Three parser nodes were folded into the productions that spell them, and the model follows.
  `ClassDef` is gone: `class` routes through the shared KerML classifier declaration, so
  `DeclarationKind::ClassDefinition` is now the single kind every `class` spelling reaches and
  `KermlClass` is deleted. `TypedParameterMember` merged into `KermlFeature`, so `in expr p :
  Boolean = a;` lowers under the kind its keyword names (`kerml-expression`) instead of the generic
  `parameter`, keeping its direction on both the declaration and its typing reference.
  `KermlEndMember` merged into `FeaturePrefix`'s owned cross feature, which **inverts an ownership**:
  in `end happensDuring subsets ... feature thatOccurrence : ...;` the end-prefixed feature now owns
  the cross feature rather than the reverse.

  Newly typed members are lowered rather than reported unsupported: `calc` usages at package level,
  `ref` declarations in port bodies, `part` usages in constraint-def bodies, and nested
  `requirement def`s, `port` usages and `allocate` members in requirement bodies. Across the
  snapshot corpus that removes 31 `unsupported_*` diagnostics and adds 4.

  Two follow-on effects of that refactor were resolved by the `ec47463` bump below.

- **Bumped the pinned `sysml-v2-parser-next` revision `7eb7869` â†’ `7d4fd85`.** The shared
  `RefPrefix` modifier chain (`abstract`/`variation`, `derived`, `constant`, `ref`, and the
  `in`/`out`/`inout` direction) is now accepted on every usage rather than a hand-picked few, and
  nine body-element sets gained the members the spec always allowed them: `ref` declarations in
  requirement, port, view, view-def, rendering and occurrence bodies; `end` and in/out parameter
  declarations in part-usage bodies; connection usages in occurrence bodies; concern and calc
  usages in requirement bodies; use-case, case and verification-case usages in use-case bodies;
  viewpoint usages and `satisfy` members in view-def bodies; and `require` constraints in
  constraint-def bodies. `sysml_resolution` lowers all of them through the owners that already
  existed for each node kind, and `item` usages now carry their `variation`, `derived` and
  `constant` modifier facts (`ItemUsage`'s bare `is_abstract` flag became the two-valued
  `usage_prefix`, so `variation item` is representable for the first time). Across the snapshot
  corpus `unsupported_parser_construct` falls 230 â†’ 6 and `unsupported_grammar_form` 270 â†’ 46,
  parser recovery diagnostics fall 114 â†’ 104, and resolved references rise 16839 â†’ 17497 with no
  fixture losing a resolution.
- **Bumped the pinned `sysml-v2-parser-next` revision `cb026cd` â†’ `7eb7869`.** The parser's opaque
  `Other(String)` body member is gone from eleven scopes: content a scope cannot parse is now a
  recovery node with its authored span and a diagnostic, and a spec-valid member the scope does not
  model is an explicit `Unsupported` node. Body delimiters are retained (`Body<E>` is one container
  for all 27 declaration bodies), the four annotating members are one `AnnotatingMember` production,
  a `ref` body is the general usage-member set, an `if` branch keeps its authored braced/brace-less
  spelling, and an action usage's absent body is distinct from `;`. Across the snapshot corpus,
  parser recovery errors fall 224 â†’ 81 and 49 fixtures reach `complete`; members that used to be
  swallowed opaquely now lower for real (KerML classifier/connector/feature/invariant members in
  part, attribute, package and relationship bodies; `bind`, `calc`, `connection` and constraint
  members in attribute bodies; `attribute`/`calc`/nested `action def` in action bodies; `ref` and
  in/out parameters in use-case bodies; `then send ...;` continuations; typed `flow` ends). A `:>`
  clause on a parameter is now lowered as the subsetting it is rather than as a typing, an untyped
  `actor x;` no longer invents a type reference, and `type X ...` gains its own `Type` element kind.
  `subclassifier X specializes Y;` is the one construct whose coverage narrows: it is a
  relationship declaration upstream now, not a classifier declaration, and is reported as an
  unsupported package member until it is lowered.
- Moved active plans under `planning/` and adopted a remove-on-completion policy.

## [0.50.0] - 2026-08-07

- **Bumped `sysml-v2-parser` 0.53.0 â†’ 0.54.0** ([#18](https://github.com/elan8/spec42/issues/18)) â€”
  pulls in #70 (`parse()`/`parse_for_editor()` equivalence), the #78 follow-up (full-library
  strict-diagnostics gaps: `in`/`ref`/`calc` redefinition forms, nested `calc def`, `abstract
  calc`), and #85 (connector-end/interface/flow shorthand gaps). `PARSE_AST_VERSION` moved 70 â†’ 71
  for this release's AST-shape changes, which broke exhaustive matches across `sysml_model` and
  `sysml_tokens`: new `InOutDecl.is_redefinition`, `CalcDefBodyElement::{CalcUsage,CalcDef,
  PartUsage}`, `ConstraintDefBodyElement::{Constraint,AttributeUsage}`,
  `RequirementDefBodyElement::{SubjectRef,VariantUsage,Constraint}`,
  `StateDefBodyElement::InOutDecl`, `OccurrenceBodyElement::EndDecl`,
  `InterfaceDefBodyElement::FlowUsage`, `InterfaceUsageBodyElement::EndDecl`,
  `InterfaceUsage::TypedConnect.name`, `EndDecl.crosses`, `UseCaseDefBodyElement::{ActionUsage,
  AnalysisCaseUsage,CalcUsage,AttributeUsage,RequirementUsage,PartUsage,Expression}`, and
  `Expression::{Conditional,Extent}`. Each new variant got real graph-builder/semantic-token
  handling (not stub catch-alls) by mirroring the closest existing sibling variant's
  materialization, reusing shared helpers where one already existed (`materialize_part_usage`,
  `materialize_attribute_usage`, `materialize_requirement_usage`,
  `materialize_top_level_action_usage`, `materialize_analysis_case_usage`, `collect_semantic_
  ranges_ref_decl`) and factoring two new ones where duplication would otherwise have tripled
  (`calc_constraint_def::{build_calc_def_body_elements,materialize_calc_usage}`, now shared by
  `part_def.rs`'s top-level `calc` usage arm, this module's own nested-calc-in-calc rollups, and
  analysis/verification case bodies' nested `calc` usages). Also fixed two independent breaking
  changes from the same bump: `RefBody::Brace`'s `elements` are now `RefBodyElement`-wrapped
  (`action.rs`'s `add_ref_decl` now filters to the `Action(..)` variant before recursing), and
  `CaseReturnDecl.value_expression` was renamed/retyped to `value: Option<Node<FeatureValue>>`
  (`analysis_case.rs` now unwraps `.value.expression`). A few genuinely new constructs
  (`RequirementDefBodyElement::Expression`'s bare analysis-case result expression,
  `AssertConstraint` in the newly-reachable body contexts) were left as documented no-ops rather
  than guessed at, matching this codebase's existing "not yet modeled" precedent for the same
  constructs elsewhere. Full workspace (`cargo test --workspace`, 130 suites) green; `cargo fmt`,
  `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo doc --no-deps --workspace`
  all clean. This is a partial step on #18, not a 1.0 pin confirmation -- the OMG-library-baseline
  and roadmap-documentation acceptance criteria are still open.

- **Removed the MCP server and read-only HTTP API** ([#51](https://github.com/elan8/spec42/issues/51)) â€”
  `spec42-mcp` (stdio MCP server) and `spec42 api serve` (read-only HTTP API, `docs/api/`) are gone.
  Investigation found no AI host actually depended on either surface: VS Code Language Model Tools
  and Cursor already call the `spec42` CLI directly, and no external/partner consumer of the HTTP
  API was found. CLI JSON output (`check`, `model-summary`, `explain-diagnostic`, `doctor`) plus a
  documented per-host skill/instructions pattern (see `docs/user/AI-ASSISTANTS.md`) is now the sole
  AI-integration surface for 1.0. `diagnostic_catalog` (shared by the CLI and the removed MCP tools)
  moved from `crates/server/src/mcp/` to `crates/server/src/diagnostic_catalog.rs`.

- **Fixed interconnection-view layout non-determinism** (O-6, tracked since 0.35.0's Known Issues below and [#22](https://github.com/elan8/spec42/issues/22)) â€” repeated `spec42 diagrams export` for the same unchanged model could produce different node coordinates each run. Root cause: `merge_ibd_payloads_inner` and `normalize_ibd_to_instance_paths` (`crates/sysml_model/src/semantic/ibd/{merge,instance_paths}.rs`) deduplicate parts/ports/connectors through a `HashMap`, then collect the deduped values straight into the output `Vec` via `.into_values()` â€” `HashMap`'s default hasher is randomly seeded per process, so that order (stable within one run) differed across separate CLI invocations, silently propagating into `finalize_merged_ibd_connectors`'s instance/def remap and from there into which of several structurally-equal-but-differently-worded connector representations survived dedup, and ultimately into ELK's node/edge order. Fixed by sorting every `HashMap`-derived collection by its DTO's own natural key right after collection, and switching `IbdDataDto.root_views` from `HashMap` to `BTreeMap` (it serializes directly to a JSON object, so its hash-randomized key order was a second, independent source of byte-level non-determinism). Verified byte-identical SVG output across repeated exports of both `examples/webshop` and the larger `sysml-robot-vacuum-cleaner` fixture; action-flow-view was independently re-verified deterministic on both fixtures too (the underlying `activity_graph.rs` extraction doesn't use the `HashMap`-to-`Vec` pattern that caused the interconnection-view bug). Remaining known non-determinism: `stats.modelBuildTimeMs` in the JSON payload is a real wall-clock measurement and legitimately varies run to run â€” structural (not byte) comparison is still required for that one field.

- **Supports typed numeric analysis results and objective evaluation.** Analysis `return attribute`
  declarations are materialized with their type and expression, inherited by typed analysis usages,
  evaluated as numeric values rather than Boolean verdicts, and checked against typed objective
  requirement constraints. Existing `return ref` and verification verdict behavior is preserved.

- **Fixed a high-severity DNS rebinding vulnerability in the bundled MCP server** ([RUSTSEC-2026-0189](https://rustsec.org/advisories/RUSTSEC-2026-0189)) â€” `rmcp` (the crate backing `spec42-mcp`'s Streamable HTTP server transport) was pinned to 0.9.1; upgraded to 1.4+ (resolved to 1.8.0), which also drops the unmaintained `paste` dependency (replaced upstream by `pastey`). The upgrade's API changes (tool/result construction moved to non-exhaustive structs with builder methods) are internal to `crates/server/src/mcp/server.rs`; MCP tool behavior is unchanged (confirmed via the existing `mcp_tools`/`mcp_protocol`/`mcp_binary` integration suites).
- **Removed the unused `adm-zip` VS Code extension dependency**, which carried a high-severity vulnerability ([GHSA-xcpc-8h2w-3j85](https://github.com/advisories/GHSA-xcpc-8h2w-3j85)). Neither `adm-zip` nor `@types/adm-zip` were referenced anywhere in the extension's source; the scripts that do handle VSIX/zip files already use `@vscode/test-electron`'s downloader and the shell `unzip` command. Also picked up a `brace-expansion` fix via `npm audit fix` (no source changes needed).
- **Hardened CI**: added a `cargo audit` job (dependency vulnerability scanning), `npm audit --omit=dev` steps for both `shared/diagram-renderer` and `vscode`, and a `cargo doc --no-deps --workspace` step with `RUSTDOCFLAGS=-D warnings` to `ci.yml`'s `rust-core` job (fixed the 14 pre-existing broken/private intra-doc links this surfaced, across `sysml_model`, `workspace`, and `server`). Also pinned `rust-toolchain.toml` and every CI/release Rust-install step to an exact version (`1.97.1`) instead of the floating `stable` channel, so a new stable Rust release adding a default-warn lint can no longer break CI on an unrelated day.

## [0.49.0] - 2026-07-29

- **Aligns standard-view projection with SysML v2.** `GeneralView`, `BrowserView`, `GridView`,
  and `GeometryView` now respect their specified exposed scope and relationship-filter
  semantics. Browser and Grid presentations are no longer marked provisional; Geometry remains
  explicitly partial while authored spatial geometry and 3D rendering are deferred.
- **Keeps focused architecture views focused.** Product decomposition retains the explicitly
  exposed part usages and definitions with their membership and typing relationships, avoiding
  unrelated firmware and requirement-subject expansion.
- **Updates the bundled Elan8 libraries.** Domain libraries now use `0.3.0` and method
  libraries use `0.2.0`, including the new root-level `Elan8` package organization and the
  expanded electronics, mechanical, sensing, actuation, assembly, and real-time vocabulary.

## [0.48.0] - 2026-07-28

- **Lets you move the Visualizer between the secondary sidebar and an editor tab.** Commands
  `sysml.moveVisualizerToEditor` and `sysml.moveVisualizerToSidebar` keep the same webview
  session; closing the editor tab returns the view to the sidebar. From the editor tab you can
  use VS Code's "Move into New Window" for a separate window.
- **Simplifies the Visualizer toolbar.** Home, Legend, Export, and layout direction are
  icon-only actions with hover labels; the view dropdown still shows the selected view name.
- **Serves Library dashboard status over LSP.** The extension asks the language server for
  bundled, custom, and Sysand library status instead of reconstructing it only from local
  config, so the Library view stays aligned with what the server actually loaded.
- **Refreshes Spec42 user docs and keeps library overviews in sync with product pins.** New
  guides cover Model Explorer and Feature Inspector; What's Included and domain/method library
  pages are generated from `vscode/package.json`, `config/libraries/*.json`, and the bundled
  KPAR artifacts (package/file trees). Help links to those pages, and the broken OMG SysML v2
  language-spec URL is corrected to `https://www.omg.org/spec/SysML/2.0/`.

## [0.47.3] - 2026-07-27

- **Pins Elan8 method libraries to `0.1.1`.** Domain remains `0.2.0`; What's Included / Library
  defaults follow `config/libraries/*.json`.

## [0.47.2] - 2026-07-27

- **Treats domain and method libraries as managed KPAR pins.** Config lives under
  `config/libraries/`, fetch/pack scripts and workspace embedding load each pinned `.kpar`, and
  the VS Code Library defaults are generated from those pins.
- **Adds golden parity tests between the webview and headless diagram export paths.**
  `shared/diagram-renderer` fixtures now render through both a real jsdom DOM (the same
  path the VS Code webview uses) and the headless virtual DOM (`spec42 diagrams export` /
  `POST /v1/diagrams/export`), and assert identical structural SVG markers (node classes,
  edge classes, marker ids) against a checked-in golden fixture per view. A regression that
  breaks parity between the two paths â€” for example a renderer change relying on a DOM API
  the headless virtual DOM doesn't implement â€” now fails CI instead of silently shipping a
  divergent CLI/API export. See `docs/engineering/DIAGRAM-EXPORT-QUALITY-ANALYSIS.md`.

## [0.47.1] - 2026-07-27

- **Moves interconnection port labels into the ELK layout graph itself, with a dedicated overlay
  layer.** ELK now reserves node space for each port label, positions it inside the port boundary,
  and returns the coordinates the renderer uses, instead of the label being placed heuristically
  after connector routing. A new overlay layer draws port labels above connector lines so crossing
  routes no longer obscure them.

## [0.47.0] - 2026-07-27

- **Completes the Feature Inspector's resolved-semantics view.** Protocol v2 now exposes
  declared and effective typing separately, specialization, subsetting and redefinition targets,
  inherited features with their declaring definitions, multiplicity, direction, feature
  modifiers, documentation and applied metadata. The VS Code inspector renders each semantic
  concept as a navigable section while remaining compatible with 0.46 server responses.
- **Keeps interconnection labels legible in dense routing areas.** Connector paths are painted
  before a dedicated top label layer, labels prefer the longest horizontal route segment instead
  of crowded bend points, and a canvas-colored halo prevents crossing lines from obscuring text.
- **Expands deterministic SysML v2 code actions.** Unresolved and ambiguous references can now
  import or qualify matching symbols and create missing definitions; untyped part usages can
  create and apply a matching `part def`; implicit redefinitions can be made explicit with `:>>`;
  and requirement declarations can generate a verification-case skeleton. Verification and
  analysis cases that trigger `case_subject_missing` offer a preferred subject fix, while
  definition declarations offer a refactor that creates a correctly typed usage with a derived
  lower-camel name. Contextual library actions help when a symbol requires standard or custom
  library configuration. The source edits preserve indentation and avoid duplicate declarations.

## [0.46.1] - 2026-07-26

- **Accepts canonical item flows between action parameters without a false
  `succession_endpoint_invalid` warning.** Plain `flow producer.signal to
  consumer.signal` relationships carry items; they are not action-succession
  relationships. Succession validation now skips parameter-to-parameter item
  flows while retaining the existing diagnostic for flows from action usages
  to invalid non-action targets.

- **Keeps ignored model copies out of host/CLI workspaces and deduplicates view
  candidates by semantic ID.** The graph-first filesystem provider now honors
  `.gitignore`/`.ignore` with the same rules as the LSP scanner, preventing
  generated `target/` fixtures from re-entering validation when
  `--workspace-root` points at a repository root. Public view catalogs no longer
  repeat a view when duplicated inputs reach candidate projection.

- **Adds the VS Code Feature Inspector.** The Spec42 view container groups the
  Visualizer and Feature Inspector. The inspector accepts standard and legacy
  request shapes, and the extension sends both URI representations during the
  0.46.1 transition so packaged clients also interoperate with older server
  binaries. Optional cancellation tokens are omitted correctly instead of becoming
  a spurious positional JSON-RPC parameter; the server also tolerates that legacy
  `[params, null]` transport artifact. Its selection-driven protocol now
  distinguishes exact keywords, element names, resolved references, values, and
  units. Keywords show only structured language help shared with hover;
  references make the resolved target primary; values and units use a compact
  value context; and model elements use one canonical declaration/identity/type/
  value/relationship/source layout with server-supplied semantic roles. It
  follows editor selection, buffers lazy-webview updates, and opens from diagram
  navigation. VS Code 1.106 is now the minimum because that release made the
  secondary-sidebar view containers generally available.

- **Improves diagram export reliability for large graphs.** Headless rendering
  now handles layout failures and oversized ELK graphs with a deterministic
  fallback instead of producing an empty or failed export.

- **Materializes standard dependency endpoints semantically.** A
  `dependency name from client to supplier` now contributes a typed
  client-to-supplier `dependency` edge, including across imported documents,
  instead of projecting only an isolated relationship node. Dependencies owned
  by a `part def` are accepted as standard definition members and retain their
  nested qualified identity.

- **Improves hover and source navigation fidelity.** Hover documentation for all
  128 reserved words is audited against the OMG SysML 2.0 textual grammar and
  protected by a normative keyword-set regression test. Enum/reserved-keyword
  token classification is more precise, and diagram navigation can jump to the
  corresponding model element.

## [0.46.0] - 2026-07-24

- **Fixes the stack-overflow crash on startup** originally reported against this workspace
  (`thread 'main' has overflowed its stack`, exit code `STATUS_STACK_OVERFLOW`, during the initial
  workspace scan/parse/relink). Root cause and fix:

  - **Parser dependency `sysml-v2-parser` 0.47.0.** Expression parsing (parenthesized groups,
    argument lists, postfix/feature chains) was recursive-descent with no depth limit; deeply
    nested or pathological expressions could overflow the parser's native stack before the fix in
    0.46.1, and 0.47.0 additionally fixes real, previously-silent misparses this surfaced while
    hardening it: `notEmpty(x)` (Kernel Semantic Library, used ~16 times) was parsed as
    `not Empty(x)`, and `newSeq` (Kernel Function Library) as `new Seq()` â€” both `Unsupported`
    keyword-boundary bugs, not crashes, so nothing previously caught them. See that crate's own
    changelog for full detail. `PARSE_AST_VERSION` moved `43` â†’ `44`; both the parse cache and the
    library graph cache (see below) invalidate automatically.

  - **Spec42's own expression-tree code made stack-safe too.** The parser fix alone only moved the
    risk downstream: this workspace has its own family of functions that walk the parsed
    expression tree (semantic-fact normalization, attribute/diagnostic text rendering, the
    quantity- and analysis-expression evaluators, host/API snapshot projection) using native
    recursion with no depth limit of their own, previously safe only because the old parser
    rejected pathologically deep input before any of this code ever saw it. All of them â€”
    `sysml_model::semantic::ast_util::declared_expression`, `graph_builder::expressions::{
    expression_to_debug_string, expr_node_to_qualified_string, classify_expression}`,
    `extracted_model::expr_to_string`, the `QuantityParser` and `AnalysisExprParser` evaluators,
    and `workspace::snapshot::facts::project_expression` â€” are now iterative (explicit heap-`Vec`
    work stacks instead of call-stack recursion), verified output-identical against the full test
    suite plus new 200,000-deep regression tests for each. `DeclaredExpression` and the analysis
    evaluator's own `AnalysisExpr` also picked up custom iterative `Drop` impls, since Rust's
    default derive walks a deeply nested recursive value's teardown the same unsafe way.

  - **`library_graph_cache`'s version check now also covers the parser's AST schema
    (`PARSE_AST_VERSION`)**, not just spec42's own version â€” previously a parser-only dependency
    bump like this one could leave a stale, pre-fix library graph cached on disk until spec42's
    own version next changed.

  - Two directory walkers (`workspace::library::bundle::directory_contains_models`,
    `server::environment::workspace_references_standard_library`) that recursed via
    `fs::read_dir` with no symlink-cycle guard now use `walkdir` with `follow_links(false)`,
    matching the existing safe pattern in `workspace::scan`.

- **Fixes duplicated views and slow startup when a workspace has a gitignored `target/` (or
  similar) directory containing stray `.sysml`/`.kerml` files** â€” e.g. leftover manual negative-test
  fixtures or exported diagram artifacts. `lsp_server::workspace::scan::scan_sysml_files` previously
  walked every file under a workspace root unconditionally (`walkdir::WalkDir`, no exclusions), so
  such directories were scanned and merged into the live workspace model right alongside the real
  source files, producing duplicate/triplicate entries for anything named the same across copies and
  needlessly bloating startup time. Now uses `ignore::WalkBuilder` (`follow_links(false)`,
  `require_git(false)` so `.gitignore` is honored even outside an actual git working tree) â€” the
  same ignore-rule engine ripgrep and rust-analyzer use â€” so gitignored directories are skipped like
  everywhere else in the project. Verified against the real `sysml-robot-vacuum-cleaner` project:
  candidate files dropped from 84 to the real 28, with 0 remaining under `target/`.

- **Fixes a stack-overflow crash on ordinary, valid edits** (e.g. opening/relinking
  `PhysicalArchitecture.sysml` after the fixes above) that is unrelated to either of them: on
  Windows, the OS gives a process's initial thread a 1 MiB stack by default (vs. 8 MiB typical on
  Linux/macOS), while every other thread Rust spawns â€” including tokio's own worker and
  blocking-pool threads â€” defaults to a larger stack. Debug builds don't inline nom's heavily-generic
  combinator chains, so ordinary, only-a-few-levels-deep SysML constructs (a `part` nested inside a
  `part def`, with a `port` inside that) can genuinely need more than 1 MiB of native stack to parse,
  with no pathological nesting or unbounded recursion involved â€” confirmed by reproducing the crash
  in complete isolation with a ~10-line file, and confirming it disappears entirely either in a
  release build or by simply moving the same parse call onto any Rust-spawned thread. `spec42`'s
  `main()` now spawns the actual server/CLI logic onto a dedicated thread with a 64 MiB stack instead
  of running it on the OS-provided main thread, matching what every other thread in the process
  already gets.

## [0.45.0] - 2026-07-24

- **Parser dependency `sysml-v2-parser` 0.46.0.** Part-body `ref action` / `ref state` /
  nested `action`Â·`state` (Systems Library `Parts.sysml` `performedActions` shape) materialize
  as real `action`/`state` nodes with reference ownership facts, typed headers, and
  `subsetsFeature` â€” not `"opaque member"`. Plain `ref` visibility is projected. Token ranges
  cover the new `PartDefBodyElement` / `PartUsageBodyElement` variants. Full P5+ unified
  definition/usage rewrite remains deferred.

- **R9 robot-vacuum zero-warning gate.** Showcase pin advanced to
  `2a08e9007319a45ef5a4c65c78423eab18e4fe5e` (project `Ah` / `mAh` / `ms` units via
  `VacuumCleanerQuantitiesAndUnits`). CI fetches the pin and runs `spec42 check` via
  `robot_vacuum_check` (zero errors / zero warnings) plus the host view smoke
  (`robot_vacuum_snapshot`).

## [0.44.19] - 2026-07-23

- **One release version across Cargo, VS Code, and Zed.** The VS Code package manifest and lock,
  Zed extension manifest, and Zed crate manifest/lock now match the Cargo workspace version.
  `scripts/sync-workspace-version.mjs` derives these values from `[workspace.package]`, and the
  release preflight rejects version drift.

- **Bounded parser stack consumption.** Parser-heavy library-closure loading and batch
  diagnostics now run on named workers with a known 2 MiB stack instead of inheriting an
  arbitrary caller's remaining stack. The temporary 32 MiB stack around the entire CLI has
  been removed. Together with `sysml-v2-parser` 0.45.1, deeply nested input now produces a
  `nesting_too_deep` diagnostic before recursive descent, while wide models remain unrestricted.
  Regression coverage exercises both entry points from a 256 KiB caller stack and parses a
  10,000-member flat package.

- **General View renderer also drops documentation/comment boxes.** Server-side
  folding already excludes them from `generalViewGraph`, but cached projections
  and any fallback to raw `graph` still showed `<documentation> Unnamed` nodes.
  `isNonDiagramSemanticElementType` now treats `documentation`/`comment` like
  imports (not diagram nodes), so Babel42 Explorer Views hide them immediately.
  Coverage: `omits documentation and comment nodes from general-view diagrams`.

- **General View no longer draws documentation/comment as standalone boxes.** SysML Â§7.4
  Documentation annotates its owning element; Spec42's notation inventory already marks
  `documentation-node` as not shipped and expects compartment text instead. Anonymous
  `documentation` children (empty name â†’ renderer "Unnamed") plus membership + Annotation
  edges were appearing as dual-arrow boxes under action defs in General View. They are now
  filtered like parameters/require-constraints in `is_general_view_inline_detail`, while the
  owner's `doc` attribute remains. Coverage:
  `canonical_general_view_graph_filters_documentation_nodes`.

- **Owned metadata / parameter qualified names now nest under the owning element.** Body
  `@annotations` already recorded membership/`parent_id` on the annotated owner, but
  `add_metadata_annotation_node` built the usage QN from the caller's type-resolution
  prefix. Requirement (and concern/view) bodies deliberately keep that prefix as the
  enclosing package so typing of `subject`/`actor`/etc. resolves siblings â€” which made
  `@RequirementRole` appear as `Pkg::RequirementRole` instead of `Pkg::Req::RequirementRole`.
  The same helper mismatch also affected nested owners when the body walker passed an
  outer container (e.g. metadata inside a `calc def`). Fixed by always nesting the usage QN
  under `parent_id` while keeping the separate prefix only for typing edges (same split
  `#keyword` metadata already used). Applied the same ownership/typing split to
  `add_in_out_decl` and calc `return` parameters so Outline/tree UIs that nest by QN
  ancestry match graph ownership. Coverage:
  `requirement_body_metadata_annotation_materializes_on_graph`,
  `calc_def_metadata_annotation_qn_nests_under_calc`, and a QN assert on the existing
  part-body metadata test.

## [0.44.18] - 2026-07-20

- **S42-004 slice: `PartUsage`/`RefDecl` multi-target typing now wired, plus the
  `Actions.sysml` redefines-then-typing data-loss bug closed.** `sysml-v2-parser` 0.45.0 stopped
  collapsing a comma-separated `:` typing clause on `PartUsage`/`RefDecl` to a single joined
  display string (`typing: Option<Node<TypingRelationship>>` now carries every target, and
  `RefDecl.redefines` carries the `:>>` target that previously vanished entirely once
  `action_ref_decl` saw `:>>` -- see Systems Library `Actions.sysml`'s `SendAction.sentMessage`/
  `AcceptMessageAction.acceptedMessage`). Both graph-builder consumers only ever read the old
  flattened `type_name: String` for edge resolution -- `usage_builders::materialize_part_usage`
  and the shared `ref_decl::materialize_ref_decl` (used by every `ref`-declaration context:
  action bodies, connection/interface def bodies, part def/usage bodies) -- so a workspace
  element's typing edge to the second (or later) comma-separated target, and the `Actions.sysml`
  redefines target, were never real graph edges even though the parser now retains them
  losslessly. Fixed by looping over `typing_targets(n.typing.as_deref())` (the same helper
  `AttributeDef`/`AttributeUsage`/every `xxxDef` specializes clause already use) instead of
  passing the joined string as a single target, and setting the existing generic `"redefines"`
  node attribute from `n.redefines` so the already-generic `link_subsetting_family_edges_for_node`
  pass wires it, same as `PartUsage.redefines` already does -- no new edge-wiring mechanism
  needed either way. No `PROJECTION_SCHEMA_VERSION` bump: this corrects which edges/attributes
  the existing open-ended `HashMap<String, Value>` attribute system produces, not
  `HostSemanticProjection`'s typed shape. Regression coverage:
  `crates/sysml_model/tests/part_def_body_semantics.rs`'s
  `part_usage_multi_target_typing_emits_an_edge_per_target`, and
  `crates/sysml_model/tests/ref_relationship_semantics.rs`'s
  `multi_target_ref_typing_emits_an_edge_per_target` /
  `action_ref_redefines_then_multi_target_typing_wires_both` (the latter mirrors the exact
  `Actions.sysml` shape). Babel42-side DTO consumption not yet done -- see
  `babel42-v2/docs/spec42-systems-modeling-api-gaps.md` S42-004.

## [0.44.17] - 2026-07-19

- **S42-005 slice: workspace elements that reference a library type now
  resolve to a real, addressable node instead of an empty `target_id`.**
  `project_host_semantic_model` only ever projected nodes whose URI was in
  `target_files` (workspace documents), even though `library_urls` was
  already threaded in for the (correctly implemented, but previously
  dead-in-practice) `is_library_element` marking. A workspace element's
  `Typing`/`Specializes`/`Subsetting`/etc. edge to a library target was a
  real graph edge, but since the library node was never projected, the
  relationship-building loop's `semantic_ids.get(&tgt_id.qualified_name)
  .unwrap_or_default()` silently produced an empty `target_id` -- worse
  than a dangling reference, since there was no ID at all to report as
  unresolved. Fixed with a deliberately narrow, one-hop policy: after
  projecting workspace nodes, a second pass walks each workspace document's
  outgoing edges and projects the specific target node only if it falls
  under one of the caller's `library_urls` (via the existing
  `uri_under_any_library` check), marking it `is_library_element: true`.
  Not a full library-closure projection -- the referenced element's own
  further outgoing edges (its supertype chain) and containing
  package/parent chain are not pulled in this round, so `owner`/
  `owningNamespace` stay unresolved for these nodes, matching the class of
  limitation other "additive, not complete" fixes this session have
  shipped. Node construction factored into `build_host_semantic_model_node`
  so both passes share the same ~70-line conversion. `project_semantic_model`
  (`crates/workspace/src/incremental.rs`) now takes `library_urls: &[Url]`
  and forwards it instead of hardcoding `&[]`; its two non-babel42 callers
  (its own test, `lsp_server`'s `built_workspace.rs`) pass `&[]` to
  preserve today's LSP validation behavior exactly -- confirmed via a
  regression test (`validate_paths_with_semantics_excludes_non_target_library_nodes`)
  that a workspace element referencing something outside `target_files`
  stays excluded when `library_urls` is empty, i.e. the new pass is gated
  on genuine library membership, not merely "outside the workspace." New
  test `projection_includes_library_element_referenced_by_workspace_typing`
  uses a genuine two-document (library + workspace) fixture to exercise the
  fix end-to-end. No `PROJECTION_SCHEMA_VERSION` bump: existing fields only,
  more nodes and correctly-resolved `target_id`s. Deliberately out of scope
  this round: whole-closure/`excludeUsed` query-parameter support,
  recursive inclusion of a referenced library element's own further typing
  chain, and projecting its containing package/parent chain.

## [0.44.16] - 2026-07-19

- **S42-002 slice: `references`/`crosses` now materialize as real
  `ReferenceSubsetting`/`CrossSubsetting` edges, not discarded text.** The
  parser already fully parses `::>`/`references` and `=>`/`crosses` into
  `references`/`crosses: Option<Node<SubsettingRelationship>>` AST fields,
  and spec42 already read them -- but only into write-only display attributes
  `referencesFeature`/`crossesFeature` that nothing ever read again, unlike
  `subsetsFeature`/`redefines`. Same shape of bug as the S42-004 typing fix
  earlier this session: data already parsed and present, just discarded
  before becoming a real edge. Fixed: new `RelationshipKind::
  ReferenceSubsetting`/`CrossSubsetting` (KerML 8.3.4.4/8.3.4.5, both
  `Subsetting` specializations); `link_subsetting_and_redefinition_edges_for_node`
  renamed to `link_subsetting_family_edges_for_node` and generalized to a
  loop over all four subsetting-family attribute keys instead of two
  hand-duplicated blocks, now also resolving `referencesFeature`/
  `crossesFeature` to real targets via the same `resolve_subsets_or_redefines_target`
  helper `subsetsFeature`/`redefines` already used. New
  `HostRelationshipMetaclass::ReferenceSubsetting`/`CrossSubsetting`, mapped
  in `relationship_metaclass` (`facts.rs`). No `PROJECTION_SCHEMA_VERSION`
  bump: new enum variants only, matching this session's established
  precedent. Everything else in S42-002's original backlog (`TypeFeaturing`,
  `FeatureInverting`, `Unioning`, `Disjoining`, `Intersecting`,
  `Differencing`, general non-port `Conjugation`) remains a genuine parser
  gap -- confirmed via direct grep of `sysml-v2-parser`: no AST, no parser
  functions for any of them (`Intersecting` is tokenized and explicitly
  discarded by `skip_intersects_clause`). Also confirmed during this
  investigation and worth recording: plain `Subsetting`/`Redefinition` and
  imports/aliases (`NamespaceImport`/`MembershipImport`/`AliasMembership`,
  shipped under S42-003) were *already* real addressable relationships --
  the S42-002 doc prose predates that work and had gone stale. Regression
  coverage: extended `crates/workspace/src/snapshot/facts.rs`'s
  `projection_relationship_family_subset_redefine_specialize_annotation`
  test with `references`/`crosses` fixtures.

## [0.44.15] - 2026-07-19

- **S42-001 slice: `semanticId` no longer breaks on a position-shifting, non-renaming edit.**
  `semantic_element_id` (`crates/workspace/src/snapshot/facts.rs`) hashed
  `(uri, kind, declaration_range.start.line, declaration_range.start.character)` -- not
  `qualified_name` at all -- so *any* edit that shifted a declaration's line/column (an unrelated
  sibling inserted above it, reordering, reformatting) silently reassigned its ID, even though the
  element and its qualified name were completely untouched. This was strictly worse than "renames
  break identity": almost any edit anywhere in a file could reshuffle every downstream element's
  ID. Fixed by hashing `qualified_name` instead of position: `NodeId`
  (`crates/sysml_model/src/semantic/model.rs`), the graph's own primary key, is already
  `(uri, qualified_name)`, and `qualified_name_for_node`'s `#kind`/`#kind2` disambiguation loop
  already guarantees that pair is collision-free within a document -- `semantic_element_id` just
  wasn't using it. `semantic_relationship_id` inherits the fix automatically for every
  relationship kind except `Connection` (the only kind whose discriminator carried position, to
  distinguish multiple connectors between the same endpoint pair); `edge_identity_discriminator`
  now uses only `declaring_uri` + the endpoint expression text for that, dropping the position
  component. Internal hash version tags bumped v2 -> v3 on both functions (hash-domain hygiene,
  not a schema change). No `PROJECTION_SCHEMA_VERSION` bump: same opaque `s42e:`/`s42r:`-prefixed
  string field, same shape, only the value-computation recipe changed. **Deliberately still
  deferred** (S42-001's larger, harder remainder): true cross-commit rename tracking (needs a
  real cross-snapshot matching heuristic or a persisted identity ledger -- `compare_elements` in
  `crates/workspace/src/comparison/elements.rs` already matches by `(uri, qualified_name)` for
  diffing, but isn't reachable from any babel42 HTTP endpoint); the narrow "same-name sibling
  swap" case (two same-named-colliding siblings can still swap which one gets the `#kind`/
  `#kind2` suffix, and therefore which ID, if their relative order changes); the separate
  IBD/interconnection diagram ID scheme (already qualified-name/dot-path keyed, untouched here).
  Regression coverage: new `crates/workspace/tests/semantic_id_stability.rs` (node ID stable
  across a position shift; typing relationship ID stable likewise; a `Connection` edge stable when
  its `connect` statement moves but endpoints don't change; an actual rename still changes the ID,
  as expected; two distinct `Connection` edges between the same endpoint pair still get two
  distinct IDs).

## [0.44.14] - 2026-07-19

- **S42-004 slice: every explicit comma-separated typing/specialization target is now
  materialized, not just the first.** SysML v2 allows a feature or definition to be typed/
  specialized by multiple comma-separated targets (`attribute reading : Weight, Height;` is
  equivalent to `attribute reading defined by Weight defined by Height;`; `part def Combined
  specializes BaseA, BaseB;` is two independent `Subclassification` relationships). The parser
  already retained this losslessly in `TypingRelationship.target: Vec<Node<RelationshipTarget>>`
  (used by `AttributeDef`/`AttributeUsage.typing` and by `specializes` on every `xxxDef` struct),
  but every spec42 consumer discarded everything after the first target -- `ast_util::typing_target`/
  `typing_target_display` called `.first()`, and `TypeReferenceTarget for TypingRelationship`/
  `for Node<TypingRelationship>` did the same when a builder passed the whole relationship struct
  directly into `add_typing_edge_if_exists`/`add_specializes_edge_if_exists`. New
  `ast_util::typing_targets` returns every target; `graph_builder::mod::insert_def_specialization_attr`/
  `wire_def_specialization_edge` (the shared choke point for ~13 `xxxDef` materializers routed
  through `package_body/materialize.rs`, `calc_constraint_def.rs`, `view_def.rs`) and every direct
  `AttributeDef`/`AttributeUsage` typing consumer (`attribute_body.rs`, `usage_builders.rs`,
  `part_def.rs`, `package_body/materialize.rs`, `occurrence_body.rs`, `port_def.rs`,
  `requirement_body.rs`, `verification.rs`, `analysis_case.rs`) now loop over every target instead
  of resolving one. Deliberately out of scope (unchanged from S42-004's existing deferral, now
  documented explicitly): multi-target typing for usage kinds other than `AttributeDef`/
  `AttributeUsage` (their AST only ever retained a flattened `type_name: Option<String>`, so
  recovering multiple targets needs a parser AST change -- the actual "large, multi-release" part
  of S42-004); implied/standard-library default typing; the `is_implied` flag (exists on both the
  parser AST and the projection layer already, but nothing ever sets it `true`, so wiring it
  through today would be a no-op); end-owning-type/cross-feature/feature-chain collections. No
  `PROJECTION_SCHEMA_VERSION` bump: more edges of the already-existing `RelationshipKind::Typing`/
  `Specializes` kinds, no new fields. Regression coverage:
  `crates/workspace/tests/snapshot_single_build.rs`'s new
  `snapshot_materializes_every_target_of_a_multi_typed_attribute_and_specializes_clause`.

## [0.44.13] - 2026-07-19

- **`of X` payload feature on named flows now materializes as a real child node (SysML v2
  8.2.2.16 `PayloadFeature`).** An audit of this session's work against the OMG spec text found
  that `of qty : Payload[1..3]` (a *named* payload feature) was a hard parser failure -- the
  whole flow statement dropped into error recovery -- because `FlowUsage::payload` was parsed as
  a bare `Expression` (`optional_payload`, `sysml-v2-parser/src/parser/flow.rs`), which only
  happened to work for the bare-type-reference form (`of Payload`). Per spec, `of X` is a real
  owned `FeatureMembership` (`PayloadFeature : Feature = Identification? PayloadFeatureSpecializationPart
  ValuePart?`), not a value reference. Fixed upstream in `sysml-v2-parser` 0.43.0: `FlowUsage::payload`
  is now `Option<Node<PayloadFeature>>` (`name`/`type_name`/`multiplicity`), parsed by a new
  `payload_feature` combinator accepting typing and multiplicity in either order (mirroring
  `feature_usage_header`'s existing either-order handling, but retaining the multiplicity instead
  of discarding it). New `ElementKind::FlowPayload` (kind-string `"flow payload"`).
  `materialize_flow_usage` (`graph_builder/flow_usage.rs`) now materializes the payload as a real
  child node of the flow for every *named* flow with a payload -- unconditionally on
  `flow.payload.is_some()`, not gated on whether a name/multiplicity was actually written, since
  `Identification?` only makes the *name* optional, not the feature itself; a bare `of Payload`
  gets a synthetic `"_payload"` name, matching the existing `"_assign"`/`"_terminate"` convention
  for unnamed control-flow children. Unnamed flows (`flow of Payload from a to b;`) have no node
  to own the feature and keep only the existing edge-level `payload_type_id` scalar (deliberate
  scope limit, not a regression -- avoids a second synthetic-containment precedent in the same
  session). The new child node is additive: `add_flow_edge_if_both_exist`'s existing
  `payload_type_id` resolution is unchanged (simplified to read the now-plain `type_name` field
  instead of extracting it from an expression), so `FlowStatementDetail.payload_type_id` still
  resolves for both named and unnamed flows. No `PROJECTION_SCHEMA_VERSION` bump: new enum
  variant + additive node only, same class as the `Else`/`ConjugatedPortDefinition` additions.
  Also fixed in the same audit: `TextualRepresentation` was missing its
  `representedElement`/`documentedElement`-style back-reference (KerML `AnnotatingElement`) --
  see `babel42-v2`'s changelog for that fix, which lives entirely on that side (DTO +
  `openapi.json` only, no spec42 change needed). Regression coverage:
  `crates/workspace/tests/snapshot_single_build.rs`'s extended
  `snapshot_projects_flow_detail_with_payload_and_succession_kind` (bare `of Payload` still gets
  a synthetic-name child node) and new
  `snapshot_materializes_named_flow_payload_feature_with_multiplicity` (name/type/multiplicity
  all correct, `payload_type_id` regression guard, real `Typing` edge to the resolved type).

## [0.44.12] - 2026-07-19

- **S42-009: conjugated port definitions synthesized (KerML 8.3.12.2-8.3.12.4, SysML v2
  8.2.2.12/8.4.8.1-8.4.8.2).** `port p : ~P;` previously discarded the `~` during type
  resolution -- `p`'s typing edge pointed straight at `P`. Per spec, `~P` denotes an implicit
  `ConjugatedPortDefinition`, nested as a real `ownedMember` of `P` (not a sibling, not
  ownerless -- confirmed directly against the OMG spec text, correcting an earlier draft of
  this work), linked back via a `PortConjugation` relationship (a `Conjugation`, not a
  `Typing`/`Specializes` edge). `materialize_port_def`
  (`graph_builder/package_body/materialize.rs`) now eagerly materializes this conjugate
  alongside every non-conjugated port def -- matching the spec's own eager-parsing semantics,
  not lazily on first `~`-typed usage -- so usage-time resolution
  (`add_typing_edge_for_node`, `relationships.rs`) is a pure lookup (resolve `P`, then find its
  already-materialized conjugate child), never node creation, eliminating an entire class of
  find-or-create raciness. New `ElementKind::ConjugatedPortDefinition` and
  `RelationshipKind::PortConjugation`; both added to the relevant typing-target allowlists
  (`kinds.rs`) to avoid a spurious `incompatible_type_kind` diagnostic regression.
  `effective_port_features`/`port_definition_qualified_name` (`diagnostics/helpers.rs`) now
  follow the conjugate's `PortConjugation` edge to find the real `PortDef` for feature/name
  lookups, fixing a silent regression the conjugate redirect would otherwise have introduced in
  `connection_conformance.rs`'s `port_compatibility_mismatch` check (previously untested for
  conjugated ports). Two independent typing-resolution engines needed the same conjugation-aware
  fix -- `add_typing_edge_for_node` (`relationships.rs`, the immediate per-document and deferred
  `link_workspace_relationships` paths) and `resolve_typing_edge_cross_document_inner`
  (`relationships/cross_document.rs`, the parallel full-build and scoped-incremental paths) --
  discovered by a test failure showing both a correct and an incorrect typing edge coexisting
  from the same usage; fixing only one silently left the other producing the pre-fix (direct-to-
  `P`) edge. No `PROJECTION_SCHEMA_VERSION` bump: new enum variants only, same class as the
  `Else`/`Terminate`/`While`/`If` additions. Deliberately out of scope this round: the
  conjugate's own features (the in/out-reversed mirror of `P`'s owned features) are not
  independently materialized as child nodes -- comparable in size to the already-deferred S42-004
  implied-typing work. Regression coverage:
  `crates/workspace/tests/snapshot_single_build.rs`'s
  `snapshot_materializes_conjugated_port_definition_eagerly` and
  `snapshot_conjugated_port_structural_mismatch_uses_feature_check_not_fallback`.

## [0.44.11] - 2026-07-18

- **Flow payload resolves to a real type; `TextualRepresentation` is addressable.**
  `FlowStatementDetail` (the `Flow`/`SuccessionFlow` edge detail attached to a resolved
  `succession flow dataFlow of Payload from a to b;`) gains `payload_type_id: Option<String>`:
  `of Payload` previously stayed raw debug text (`payload_expression`) with no resolved
  reference, unlike `source`/`target`, whose edge endpoints were already resolved to real
  feature IDs. `add_flow_edge_if_both_exist` (`graph_builder/flow_usage.rs`) now resolves the
  payload the same way `add_typing_edge_if_exists` resolves any type reference (it names a
  type, not a feature path, so it goes through `resolve_type_target_in_workspace` +
  `TYPING_TARGET_KINDS`, not the feature-path resolver used for `from`/`to`). The
  graph-builder layer stores the resolved qualified name; `workspace`'s `project_host_semantic_model`
  translates it into the same semantic-ID space as `source_id`/`target_id` before exposing it,
  mirroring the existing two-step handoff. New `ElementKind::TextualRepresentation`
  (kind-string `"textualRep"`, unchanged) gives `rep <name>? language "..." { ... }` nodes â€”
  already fully materialized by `materialize_textual_rep`/`requirement_body.rs` with
  `language`/`text` attributes, just previously falling into `Unknown("textualRep")` â€” a
  distinct, addressable classification instead. `PROJECTION_SCHEMA_VERSION` bumped `12` â†’ `13`:
  new `FlowStatementDetail` field, same class as the 0.44.9 `isPortion`/`portionKind` addition.
  Regression coverage: `crates/workspace/tests/snapshot_single_build.rs`'s
  `snapshot_projects_flow_detail_with_payload_and_succession_kind` (extended) and new
  `snapshot_materializes_textual_representation_as_addressable_node`.
- **S42-009 (conjugated ports) status clarified.** `isConjugated` was already fully wired and
  tested (a `port p : ~P` usage already reports `isConjugated: true` via `HostFeatureProperties`).
  The remaining gap â€” synthesizing implicit `ConjugatedPortDefinition`/`ConjugatedPortTyping`
  elements per the KerML metamodel, so `p`'s typing points at the conjugated definition rather
  than directly at `P` â€” is deliberately deferred: it would be the first "implicit node not
  present in source text" pattern in this codebase, a genuine architectural decision on the
  same footing as S42-004/S42-005, not a small fix. See
  spec42-systems-modeling-api-gaps.md S42-009 for the updated status.

## [0.44.10] - 2026-07-18

- **`if`'s `else` branch materialized; `add_for_loop` nesting bug fixed.** `add_if_stmt`
  (`crates/sysml_model/src/semantic/graph_builder/action.rs`) previously flagged `hasElse` but
  never walked the else body (deferred in 0.44.5). It now materializes a nested `"else"`-kind
  child node under the `if` node when an else branch is present, whose own children are the else
  body's elements -- mirroring the existing `for`/`while` body-wrapper pattern rather than
  flattening then/else children into one list. New `ElementKind::Else` (kind-string `"else"`). No
  `PROJECTION_SCHEMA_VERSION` bump: new `ElementKind` value plus the existing generic node/attrs
  shape, same class as the 0.44.5 `Terminate`/`While`/`If` additions. Separately, `add_for_loop`
  was passing the outer `container_prefix` instead of the loop's own qualified name as the
  `container_prefix` for its body recursion -- the only control-flow body materializer with this
  bug (`while`/`if` already passed their own qualified name correctly) -- so nested actions inside
  a `for` loop did not have qualified names reflecting the loop's nesting. Fixed to pass
  `Some(qualified.as_str())`. Regression coverage: `crates/workspace/tests/snapshot_single_build.rs`'s
  `snapshot_materializes_terminate_while_and_if_control_nodes`, extended with a `for` loop fixture
  asserting nested qualified-name scoping and an `else` branch fixture asserting the new `"else"`
  node, its `parent`, and its child.

## [0.44.9] - 2026-07-18

- **`isPortion`/`portionKind` added to declared feature properties (S42-008).** `DeclaredFeatureProperties`
  and `HostFeatureProperties` gain `is_portion: bool` and `portion_kind: Option<String>`.
  `occurrence_usage_feature_properties` (`ast_util.rs`) now populates both from
  `OccurrenceUsage::portion_kind` (already set by the `snapshot`/`timeslice`/`then timeslice`
  parser forms, unchanged this round) â€” previously only the raw `"portionKind"` debug attribute
  existed, with no slot in the typed feature-properties system Babel42's `isPortion`/`portionKind`
  DTO fields actually read. All other `*_feature_properties` builders (`part`/`attribute`/`port`/
  `item`/`definition`) explicitly set `is_portion: false, portion_kind: None`, since only
  occurrences have portion semantics. `PROJECTION_SCHEMA_VERSION` bumped `11` â†’ `12`: new
  `HostFeatureProperties` fields, same class as the 0.44.0 `content_expression_id` addition.
  Regression coverage: `crates/workspace/tests/snapshot_single_build.rs`'s
  `snapshot_populates_occurrence_def_and_usage_facts`, extended with `is_portion`/`portion_kind`
  assertions for `snapshot`/`timeslice`/plain `occurrence` usages.
- **`isReadOnly`/`isSufficient`/`isVariable`/`mayTimeVary` confirmed out of scope.** Exhaustive
  search of `sysml-v2-parser`'s grammar found no `readonly`, `variable`, `sufficient`, or
  time-varying keyword production anywhere â€” `readonly`/`variable` were already documented as
  deliberately out of scope (not SysML textual keywords, "Modifier completeness audit"); this
  extends the same finding to `sufficient` and time-varying, none of which have a textual BNF
  production either. Babel42's hardcoded `null` for these four properties is therefore not a gap
  to close via keyword wiring â€” see spec42-systems-modeling-api-gaps.md S42-008 for the
  reclassification.

## [0.44.8] - 2026-07-18

- **`expose` materializes as a real Import.** `annotate_view_usage_body`
  (`crates/sysml_model/src/semantic/graph_builder/view_def.rs`) previously only recorded
  `hasExpose`/`exposeTargets` text attributes on the owning view node -- no addressable element
  or relationship existed for an `expose` member at all. `expose` is normatively an Import per
  `ExposeMember`'s own BNF doc comment; new `materialize_expose_member` (using
  `sysml-v2-parser` 0.42.0's `ExposeMember::is_import_all`/`::is_recursive`) creates a real
  `"import"`-kind child node with the exact same attribute shape `materialize_import` already
  uses for ordinary `import` statements (`importTarget`/`importAll`/`recursive`). This reuses
  the existing `membership_kind`/`membership_relationship_metaclass` pipeline entirely --
  `HostMembershipKind::Import` already classifies further into
  `HostRelationshipMetaclass::NamespaceImport`/`::MembershipImport` based on the `importAll`
  attribute -- so `expose` publishes as a concrete `NamespaceImport`/`MembershipImport`
  relationship with zero new classification logic. The old `hasExpose`/`exposeTargets` summary
  attributes are left in place alongside the new node.
- **`filter`'s condition is now a real addressable `Expression`.** Both `add_view_filter_node`
  and `build_filter_member` (`view_def.rs`) previously only stored a debug-text `"condition"`
  attribute. Both now also set `declared_facts.own_expression` (mirroring
  `TransitionGuard`'s 0.44.0 `content_expression_id` fix, S42-003), so `filter`'s condition is
  the real parsed `Expression`, not rendered text.
- No `PROJECTION_SCHEMA_VERSION` bump: both changes reuse existing `HostSemanticProjection`
  shape (generic node/attrs, and the pre-existing `content_expression_id` mechanism). Regression
  coverage: `crates/workspace/tests/snapshot_single_build.rs`'s
  `snapshot_classifies_expose_as_namespace_or_membership_import` and
  `snapshot_projects_filter_condition_as_an_addressable_expression`.
- **Deliberately still open:** `filter`'s own node kind (`ElementKind::Filter`) and a `view
  rendering` member (`ElementKind::ViewRendering`) remain without their own confirmed Systems
  Modeling API concrete resource shape at the Babel42 layer (tracked as a Babel42-side follow-up,
  not a Spec42 gap); `expose`'s optional bracket-filter form (`expose X [ expr ];`) still skips
  its filter expression's content entirely, same as before this round.

## [0.44.7] - 2026-07-18

- **`OccurrenceDef.isAbstract` fix.** 0.44.6 set a raw `"isAbstract"` attribute on `occurrence
  def` nodes, but Babel42's `isAbstract` DTO field only reads
  `node.facts.feature_properties.is_abstract` or a `"definitionPrefix"` string attribute (the
  `PartDef`-only convention) â€” a raw attribute alone was silently dropped.
  `materialize_occurrence_def` now builds `DeclaredFeatureProperties` directly (`OccurrenceDef`
  has a plain `is_abstract: bool`, not the `DefinitionPrefix` enum
  `definition_feature_properties` expects) and attaches it the same way `PartDef` does. Caught
  by the downstream Babel42 contract test before this shipped anywhere.

## [0.44.6] - 2026-07-18

- **Occurrence definition/usage facts enriched.** `materialize_occurrence_def`
  (`crates/sysml_model/src/semantic/graph_builder/package_body/materialize.rs`)
  never set `isAbstract`, unlike its `requirement def`/`case def` siblings.
  `materialize_occurrence_usage`
  (`crates/sysml_model/src/semantic/graph_builder/usage_builders.rs`) never
  called `attach_feature_properties` at all (so `is_individual` was silently
  discarded) and never surfaced `portionKind`/`isThen`/the `subsets`/
  `redefines`/`references`/`crosses` subsetting-clause targets already
  parsed onto `OccurrenceUsage` â€” all four AST fields existed, unlike
  `AttributeUsage`'s identical shape, which already projects them. Both
  gaps closed: `occurrence def` now sets `isAbstract`; `occurrence`/
  `individual`/`snapshot`/`timeslice`/`then timeslice` usages now attach
  `occurrence_usage_feature_properties` (new `ast_util.rs` helper, mirroring
  `item_usage_feature_properties`, populating `is_individual` from
  `OccurrenceUsage::is_individual`) and the same four subsetting-clause
  attributes `AttributeUsage` already sets. No `PROJECTION_SCHEMA_VERSION`
  bump: existing `HostFeatureProperties`/attribute shape, no new fields.
  Regression coverage: `crates/workspace/tests/snapshot_single_build.rs`'s
  `snapshot_populates_occurrence_def_and_usage_facts`.

## [0.44.5] - 2026-07-18

- **`terminate`/`while`/`if` control nodes materialized.** `ActionDefBodyElement::TerminateStmt`/
  `::WhileStmt`/`::IfStmt` and their `ActionUsageBodyElement` counterparts previously matched a
  silent no-op arm in both `build_from_action_def_body` and `build_from_action_usage_body`
  (`crates/sysml_model/src/semantic/graph_builder/action.rs`) and were dropped from the graph
  entirely, unlike their sibling control statements (`perform`/`merge`/`decide`/`join`/`fork`/
  `for`/`assign`, all already materialized). New `ElementKind::Terminate`/`::While`/`::If`
  (kind-strings `"terminate"`/`"while"`/`"if"`) plus `add_terminate_stmt`/`add_while_stmt`/
  `add_if_stmt` close the gap: `terminate` records an optional `terminateTarget` debug-text
  attribute (mirroring `merge`/`decide`/`join`/`fork`'s existing text-only target pattern);
  `while` records a `whileCondition` debug-text attribute and walks its body as children via the
  existing `build_from_action_def_body`; `if` records an `ifCondition` attribute plus a
  `hasElse: bool` flag and walks only its `then` branch as children this round. The `else` branch
  body, when present, is flagged by `hasElse` but not yet walked -- materializing it needs a
  design decision on how to scope a second child branch, deferred as a follow-up. No
  `PROJECTION_SCHEMA_VERSION` bump: new `ElementKind` values plus the existing generic node/attrs
  shape, same class as the pre-existing `merge`/`decide`/`join`/`fork` additions. Regression
  coverage: `crates/workspace/tests/snapshot_single_build.rs`'s
  `snapshot_materializes_terminate_while_and_if_control_nodes`.

## [0.44.4] - 2026-07-18

- **`ConcernDefinition`/`ConcernUsage` classification.** `sysml-v2-parser` 0.41.0 added
  `ConcernUsage::is_definition` (previously the parser matched the optional `concern def` keyword
  but discarded whether it was present, since `concern_usage` handles both textual forms via one
  AST struct -- no separate `ConcernDef` node exists, unlike `case`/`case def`).
  `materialize_concern_usage` (`crates/sysml_model/src/semantic/graph_builder/package_body/materialize.rs`)
  now branches on that flag to materialize kind-string `"concern def"` (`ElementKind::ConcernDef`)
  or `"concern"` (`ElementKind::Concern`) instead of always tagging `"concern"`. `ElementKind::ConcernDef`
  was already in `is_definition()` and the typing/specializes allowlists (`kinds.rs`), so
  `membership_kind()`'s generic `kind.is_definition() => OwningMembership` rule and the existing
  `ElementKind::Concern => FeatureMembership` arm now classify both forms correctly with no
  further change. `concern` usages are only legal at package level (no `PartDefBodyElement`
  variant exists), so there is no nested-in-`part def` dispatch gap to fix here, unlike the
  `case`/`use case`/`analysis`/`verification` family. No `PROJECTION_SCHEMA_VERSION` bump: pure
  classification, same class as the 0.44.1 `CaseUsage` fix. Regression coverage:
  `crates/workspace/tests/snapshot_single_build.rs`'s
  `snapshot_classifies_concern_def_separately_from_concern_usage`.

## [0.44.3] - 2026-07-17

- **Nested `use case`/`analysis`/`verification` def and usage support in `part def` bodies.**
  `PartDefBodyElement::UseCaseDef`/`::UseCaseUsage`, `::AnalysisCaseDef`/`::AnalysisCaseUsage`,
  and `::VerificationCaseDef`/`::VerificationCaseUsage` were already parsed correctly
  (`sysml-v2-parser`'s `part_def_body_element`), and the package-level
  `PackageBodyElement` counterparts already dispatched to the same materializers with full
  body-walking and typing-edge resolution -- but `graph_builder/part_def.rs`'s `PDBE` match had
  no arm at all for any of these six variants, unlike the sibling `PDBE::CalcUsage`/`PDBE::CaseDef`
  arms. All six fell to the `_ => {}` catch-all and were silently dropped from the graph when
  nested inside a `part def { ... }` body -- the exact same bug class already fixed once for
  `case`/`case def` in 0.44.1. Fixed by adding the six missing dispatch arms, reusing the existing
  `materialize_use_case_def`/`_usage`, `materialize_analysis_case_def`/`_usage`, and
  `materialize_verification_case_def`/`_usage` builders the package-level dispatch already calls
  (widened from `pub(super)` to `pub(crate)`, same as the `case` builders were in 0.44.1). No
  `PROJECTION_SCHEMA_VERSION` bump: this is dispatch-coverage only, not a `HostSemanticProjection`
  shape change. Regression coverage: `crates/workspace/tests/snapshot_single_build.rs`'s
  `snapshot_materializes_use_case_analysis_and_verification_nested_in_part_def`.

## [0.44.2] - 2026-07-17

- **`ConstraintUsage` classification, package-level.** `sysml-v2-parser` 0.40.0 added a distinct
  `ConstraintUsage` AST node (previously bare `constraint c : X;` folded into `ConstraintDef` at
  parse time, since no usage-side node existed to classify it separately). `ElementKind` already
  had a `"constraint"` string arm (`ElementKind::Constraint`) from an earlier round, but nothing
  ever constructed it -- `graph_builder/calc_constraint_def.rs` gains `build_constraint_usage`
  (materializing kind-string `"constraint"`, mirroring `build_constraint_def`'s metadata
  extraction over the shared `ConstraintDefBody` type, plus a typing edge when `type_name` is
  present), dispatched from `PackageBodyElement::ConstraintUsage` in
  `graph_builder/package_body/mod.rs`. No `PROJECTION_SCHEMA_VERSION` bump: this adds
  graph-builder dispatch coverage and consumes a new (but backward-compatible) parser AST node,
  not a `HostSemanticProjection` shape change. Regression coverage:
  `crates/workspace/tests/snapshot_single_build.rs`'s
  `snapshot_materializes_bare_constraint_usage_and_resolves_its_typing`, covering both the simple
  typed form and the real `Systems Library/Constraints.sysml` `constraintChecks` shape (`abstract`
  + typing + trailing multiplicity + `nonunique` + subsetting, all `def`-less).
  Nested-in-another-body `constraint` members (e.g. `Requirements.sysml`'s
  `RequirementConstraintCheck::assumptions`) remain out of scope -- the parser change only covers
  package-level dispatch; see `sysml-v2-parser` CHANGELOG 0.40.0 for the parser-side detail and
  `babel42-v2`'s `spec42-systems-modeling-api-gaps.md` for the API-level tracking.

## [0.44.1] - 2026-07-17

- **`CaseUsage` classification and nested `case`/`case def` support (S42-003 follow-up).**
  `ElementKind` had a `"case def"` string arm but no `"case"` arm, so a bare `case c : X;`
  usage â€” even at package level, where it already materialized â€” fell to
  `ElementKind::Unknown("case")` and could never become a concrete API resource. Added
  `ElementKind::Case` plus its `Display`/`FromStr` arms
  (`crates/sysml_model/src/semantic/model.rs`). Separately, `case`/`case def` nested inside a
  `part def { ... }` body had no dispatch arm at all in
  `crates/sysml_model/src/semantic/graph_builder/part_def.rs` (unlike the sibling
  `PartDefBodyElement::CalcUsage` arm), so it was silently dropped from the graph entirely at
  both the definition and usage level â€” not merely misclassified. Fixed by adding
  `PartDefBodyElement::CaseDef`/`::CaseUsage` dispatch arms that reuse the existing
  `materialize_case_def`/`materialize_case_usage` builders package-level dispatch already
  calls, widening those two functions from `pub(super)` to `pub(crate)` so the sibling
  `graph_builder::part_def` module can reach them through `package_body`'s existing
  `pub(crate) use materialize::*` re-export instead of duplicating the body-walking logic.
  No `PROJECTION_SCHEMA_VERSION` bump: this changes graph-builder dispatch coverage and
  `ElementKind` classification, not `HostSemanticProjection`'s shape. Regression coverage:
  `crates/workspace/tests/snapshot_single_build.rs`'s
  `snapshot_materializes_case_def_and_case_usage_nested_in_part_def`.

## [0.44.0] - 2026-07-17

- **`TransitionFeatureMembership` baseline (S42-003)** â€” a `transition` statement's `accept`
  trigger, `if` guard, and `do` effect now materialize as real, addressable child graph nodes
  (`ElementKind::TransitionTrigger`/`TransitionGuard`/`TransitionEffect`) owned via a new
  `HostMembershipKind::TransitionFeatureMembership`, mirroring how every other owned node gets a
  `Membership` automatically via `membership_kind()` (`crates/workspace/src/snapshot/facts.rs`).
  Trigger and effect use a simplified/uniform attribute representation this round (reusing the
  same rendering already used on the parent `transition` node), not full
  `AcceptActionUsage`/`ActionUsage` typing (deferred). Guard is different: its content is the
  real `Node<Expression>` from the parser AST, so it's projected losslessly via the existing
  `ast_util::declared_expression()` converter (unmodified) into a genuine addressable
  `Expression`, referenced from the new `HostElementFacts::content_expression_id` field
  (`crates/sysml_model/src/semantic/graph_builder/state.rs`,
  `crates/workspace/src/snapshot/facts.rs`).
  **Design note â€” a `FeatureValue`-reuse approach was considered and rejected:** an earlier draft
  planned to attach guard/trigger/effect content by reusing `HostFeatureValue`
  (`DeclaredFeatureValueKind`) to avoid a schema bump, but `HostFeatureValue` normatively means
  "this feature's value is X" (a KerML value-assignment) â€” none of guard/trigger/effect are
  value-assignments, so that would have shipped an incorrect `@type: FeatureValue` label on the
  consuming API. `content_expression_id` instead represents "this element's substance is X",
  a distinct, correctly-scoped concept.
- **Fix: the `transition` node's own membership was `OwningMembership`, should be
  `FeatureMembership`** â€” `ElementKind::Transition` was missing from `membership_kind()`'s
  `FeatureMembership` arm (documented as a known gap in 0.43.2). Fixed alongside the above since
  both required touching the same function.
- All existing flattened string attributes on the `transition` node (`source`, `target`,
  `guardExpression`, `conditionIsBoolean`, `exprClass`, `effectExpression`, `actionKind`,
  `payloadType`, `acceptType`, `acceptName`, â€¦) are unchanged â€” purely additive; zero changes
  required in `behavior_conformance.rs` or `state_views/graph_extractor.rs`.
- **`PROJECTION_SCHEMA_VERSION` bump: 10 â†’ 11.** Unlike 0.43.1/0.43.2's pure enum widening (no
  bump needed, since `Option<HostMembershipKind>` and `HostFeatureValue.kind: String` were
  already open wire fields), this release adds a genuinely new field
  (`HostElementFacts::content_expression_id`) to a core wire struct â€” closer in kind to the
  `feature_properties: Option<HostFeatureProperties>` addition that bumped v5â†’v6, so bumped for
  consistency and to force reprojection of cached artifacts.
  **Deferred, not in scope:** `transitionLinkSource`/`payload` `ParameterMembership`s, `Succession`
  as an addressable owned `Feature`, `BindingConnector`s, and full `AcceptActionUsage`/
  `ActionUsage` typing of trigger/effect remain open â€” see spec42-systems-modeling-api-gaps.md
  (babel42-v2) S42-003.

## [0.43.2] - 2026-07-17

- **Specialized memberships: Parameter/ViewRendering (S42-003)** â€” `HostMembershipKind` gains
  `ParameterMembership` and `ViewRenderingMembership` variants. `view rendering` member nodes
  previously fell into the generic `FeatureMembership` bucket. `membership_kind()`
  (`crates/workspace/src/snapshot/facts.rs`) now also takes the owner's `ElementKind`:
  `InOutDecl` (`in`/`out`/`inout`) is shared grammar between genuine Behavior parameters
  (Action/Calc definition and usage bodies â€” KerML 8.3.19.2 `ParameterMembership`) and Port/
  PortDef directed features, which reuse the same production but are ordinary
  `FeatureMembership`, not parameters. Both previously defaulted to `OwningMembership` since
  `InOutParameter` wasn't dispatched at all. No `PROJECTION_SCHEMA_VERSION` bump: this only
  changes which value some node kinds receive, not the wire shape.
  **Known remaining gap:** `TransitionFeatureMembership` (trigger/guard/effect of a
  `TransitionUsage`) is not yet implementable â€” Spec42 flattens a transition's guard/effect into
  string attributes (`guardExpression`/`effectExpression`) on the `transition` node rather than
  materializing them as addressable child features, so there is no node to classify as
  `TransitionFeatureMembership` yet. The `transition` node's own membership within its owning
  state is also still unclassified (falls to `OwningMembership`, should be `FeatureMembership`)
  and is deliberately left alone in this release rather than mixed in with the correct fix.

## [0.43.1] - 2026-07-16

- **Specialized memberships: Subject/Stakeholder/Objective (S42-003)** â€” `HostMembershipKind`
  gains `SubjectMembership`, `StakeholderMembership`, and `ObjectiveMembership` variants,
  alongside the existing `ActorMembership`/`VariantMembership`. `subject`/`stakeholder` member
  nodes previously fell into the generic `FeatureMembership` bucket in `membership_kind()`
  (`crates/workspace/src/snapshot/facts.rs`); `objective` member nodes weren't handled at all and
  silently defaulted to `OwningMembership` â€” a real misclassification, not a deliberate choice.
  No `PROJECTION_SCHEMA_VERSION` bump: `membership_kind: Option<HostMembershipKind>` already
  exists on the wire shape, this only changes which value three node kinds receive.

## [0.43.0] - 2026-07-16

- **Enumeration vertical slice** â€” requires `sysml-v2-parser` **0.39.0**, which gives each
  enumerated value inside `enum def { ... }` a real spanned AST node (`EnumeratedValue`) instead
  of a bare `String`.
  - New `ElementKind::EnumeratedValue` (`"enumerated value"`) â€” `materialize_enum_def` now walks
    `EnumerationBody::Brace { values }` and materializes each enumerated value as its own
    addressable child node, owned by the enclosing `EnumDef`. Initializer expressions (`= expr`)
    and inline bodies (`active { ... }`) remain discarded; only name + span are retained, matching
    the parser's own scope for this construct.
  - New `ElementKind::Enumeration` (`"enumeration"`) â€” the kind-string an `enum status : Status;`
    usage node was already materialized with by `graph_builder/part_def.rs`'s nested-in-`part def`
    handler, but which had no `ElementKind::parse` mapping (fell to `Unknown("enumeration")`) and
    no package-level dispatch at all (`PackageBodyElement::EnumerationUsage` was a no-op).
    Package-level `enum status : Status;` now materializes and resolves its typing edge the same
    way the nested form already did (`EnumDef` was already a valid typing target).
  - No `PROJECTION_SCHEMA_VERSION` bump: `ElementKind` serializes as a plain string
    (`#[serde(into = "String", from = "String")]`), so new kind variants are additive at the wire
    level, same as the Requirements/Behavior slice's new definition/usage kinds in 0.42.0.

## [0.42.1] - 2026-07-16

- **Fix: `ConstraintDef`/`CalcDef`/`CaseDef` typing resolution** â€” added the three to
  `TYPING_TARGET_KINDS` (`crates/sysml_model/src/semantic/kinds.rs`), matching what
  `SPECIALIZES_TARGET_KINDS` already allowed. A nested `calc`/`case` usage's Typing edge to its
  definition previously never resolved.
- **Fix: `materialize_case_usage` never wired a typing edge** â€” unlike its sibling
  analysis/verification/use-case usage builders, it never called `add_typing_edge_if_exists` even
  though `CaseUsage.type_name` is captured by the parser. Fixed alongside the allowlist change
  above, since the allowlist fix alone wasn't sufficient to make `case` usage typing resolve.
- No `PROJECTION_SCHEMA_VERSION` bump â€” both fixes only improve resolution fidelity of an
  already-projected fact; `HostSemanticProjection`'s shape is unchanged.

## [0.42.0] - 2026-07-16

- **Host projection schema v10** â€” `Satisfy` and `Subject` relationships classify as
  their own `HostRelationshipMetaclass` instead of the generic `Relationship` fallback.
  Both were already real, resolved graph edges; only the metaclass classification was
  missing.
- **Bug fix: `case`/`case def` bodies were silently dropped** â€” `materialize_case_def`/
  `materialize_case_usage` created the case node but never walked its body, unlike the
  sibling `use_case`/`analysis_case`/`verification_case` builders. `subject`/`actor`/
  `objective`/`include` members inside a `case`/`case def` are now materialized the same
  way they already were for `use case`/`analysis`/`verification case`.

## [0.41.0] - 2026-07-16

- **Host projection schema v9** â€” Addressable `HostConnectorEnd` facts for resolved
  `Connection`/`Interface` connect statements, and a `FlowStatementDetail` (payload,
  source/target expression text) plus a distinct `SuccessionFlow` relationship kind for
  `flow`/`succession flow` usages. Requires `sysml-v2-parser` **0.38.0**, which fixes a
  parser bug (PAR-007) where a package-level `connection`/`interface` usage typed with an
  inline `connect ... to ...` clause was misclassified as a definition with the clause
  silently discarded.
- **Connector ends** â€” `HostSemanticProjection.connector_ends` projects the binary
  `from`/`to` ends of a resolved `connect` statement as addressable, explicitly-ordered
  facts (`end_index` 0/1), derived from the relationship's already-resolved
  `source_id`/`target_id`. N-ary `connect (a, b, c, ...)` ends beyond the binary pair are
  parsed (`ConnectStmt::extra_ends`) but not yet resolved to feature IDs anywhere in the
  graph builder, so they are not projected yet â€” tracked as a follow-up.
- **Flow detail** â€” `HostSemanticModelRelationship.flow` carries payload and source/target
  expression text for `Flow`/`SuccessionFlow` edges, mirroring `Connection`'s existing
  `connect` field. `RelationshipKind::SuccessionFlow` distinguishes `succession flow` from
  plain `flow`/`message` (previously all three collapsed into one generic `Flow` edge kind).

## [0.40.0] - 2026-07-16

- **Host projection schema v8** â€” Addressable Documentation elements with Annotation
  edges, Import/Alias as NamespaceImport / MembershipImport / AliasMembership
  relationships (with visibility), first-class `element_type` for ReferenceUsage,
  and AttributeUsage multiplicity projection. Requires `sysml-v2-parser` **0.37.0**.
- **Documentation** â€” `doc /* â€¦ */` materializes as `ElementKind::Documentation`
  children while keeping `HostElementFacts.documentation` text on the annotated element.
- **Import / Alias relationships** â€” Containment memberships for import/alias nodes
  use dedicated metaclasses instead of generic Membership.
- **ReferenceUsage** â€” `ElementKind::Ref` projects `facts.element_type = "ReferenceUsage"`.
- **AttributeUsage multiplicity** â€” Structured multiplicity ranges from parser 0.37
  project as addressable `HostMultiplicity` facts.

## [0.39.0] - 2026-07-16

- **Host projection schema v7** â€” Extends v6 feature properties with composite/reference
  ownership and conjugation, adds documentation/short-name facts, library-element flagging,
  richer membership kinds, and relationship metaclasses for Subsetting, Redefinition,
  Subclassification, and Annotation.
- **RefDecl ownership** â€” Package-level and nested `ref` declarations materialize as
  `ElementKind::Ref` with `is_reference=true` / `is_composite=false` and retain typed
  feature values when present. Ordinary part/item/port/attribute usages default to
  composite ownership.
- **Membership taxonomy** â€” Containment memberships distinguish FeatureMembership (usages),
  OwningMembership (definitions/packages), plus Import, Alias, VariantMembership, and
  ActorMembership.
- **Relationship family** â€” Graph edges for `subsets`/`redefines` resolve to Subsetting /
  Redefinition; def `specializes` projects as Subclassification; Annotation edges keep an
  Annotation metaclass.
- **Library / conjugation / names** â€” `is_library_element` uses the library URI set;
  conjugated port typing (`~Type`) sets `is_conjugated`; `doc` and `shortName` attributes
  lift into typed `HostElementFacts` fields.

## [0.38.0] - 2026-07-16

- **Host projection schema v6** â€” Projected elements now carry typed
  `feature_properties` on `HostElementFacts` for explicitly declared modifiers:
  direction, abstract/variation, individual, derived, constant, end, ordered,
  and unique. These facts come from the parser AST via `DeclaredFeatureProperties`
  and are separate from the legacy display attribute map.
- **Feature property materialization** â€” Part, attribute, port, and item usages,
  part definitions, attribute definitions, and directed port parameters retain
  declaration modifiers as semantic facts instead of dropping them after parse.

## [0.37.0] - 2026-07-16

- **Typed host projection v5** â€” Added API-oriented element facts for declared
  and effective names, ownership, owning membership, and library status. These
  facts are separate from the legacy display-oriented attribute map.
- **Addressable ownership** â€” Parent containment now records an explicit
  membership form (`OwningMembership` or `FeatureMembership`) and gives both
  the child and relationship the same stable membership identity.
- **Deterministic relationship identities** â€” Relationship IDs no longer depend
  on graph enumeration order. Explicit connection facts use their source range
  and endpoint expressions as an identity discriminator.

## [0.36.0] - 2026-07-16

- **Parser dependency** â€” Bumped `sysml-v2-parser` to **0.36.0** and aligned
  Spec42 with typed relationship targets, `Membership`, import visibility, and
  typed `FeatureValue` AST nodes.
- **Host projection** â€” Projects declared feature values and their structural
  expression trees as addressable `HostFeatureValue` and `HostExpression`
  facts, preserving bind/default/initial semantics without parser debug text.

## [0.35.0] - 2026-07-08

### Added

- **`sysml-v2-parser` upgraded 0.28.0 â†’ 0.32.0**, unlocking new SysML v2 syntax and fixing several evaluation/diagnostic gaps along the way:
  - **0.29.0**: state `do`/`exit` actions, `decide`/`join`/`fork` control nodes, negated `assert`, structured `Transition.effect` (enum, not raw string), structured `AssignStmt.lhs`/`ForLoop.range`. `ElementKind::Decide`/`Join`/`Fork` added; `graph_builder::action` materializes them like `merge` already was; `graph_builder::state` now handles `StateDefBodyElement::Do`/`::Exit` (previously only `Entry`); `AssertConstraintMember.is_negated` captured as an `isNegated` attribute. Deliberately not wired up: `Satisfy.is_negated` and `ConnectStmt.extra_ends` (n-ary connect) â€” both additive fields that default safely, so existing behavior is unaffected.
  - **0.31.0**: connection ends redefined via `::>` pointing at a nested feature path (not a type name) no longer false-flag an unresolved-type-reference diagnostic (`ElementKind::InterfaceEnd` with a dotted `type_ref` is now recognized and skipped). Reusable requirement/analysis/verification/use-case templates (`is_parametric_definition`) no longer incorrectly report "incomplete" for unassigned values while still surfacing real `failed_constraint` violations. Boolean-equality expressions (`s.flag == true`) inside `require constraint` bodies now evaluate correctly instead of falling through to the numeric/quantity comparison path.
  - **0.32.0**: `variant` members inside a `variation part def` body (`variant part manual : ManualTransmission;`, and the `attribute`/`item`/`port` equivalents) now materialize with their full declared-type node shape (attributes, typing edge, body recursion) via new `materialize_item_usage`/`materialize_variant_usage`, instead of always collapsing to an untyped stub. Requirement usages now carry an `isAbstract` attribute. Expanded reserved-keyword hover coverage.
- **VS Code: `sysml.showVisualizer`/`sysml.showVisualizerActive` editor-title commands** â€” an icon button in the editor tab toolbar (for `.sysml`/`.kerml` files) that reveals the SysML Visualizer panel, addressing low discoverability since the visualizer moved to the secondary sidebar in 0.34.0. The icon dims to signal the panel is already open, tracked via a `webviewView.onDidChangeVisibility` listener (previously the `sysml.visualizerOpen` context key only updated on first-resolve/dispose, so it went stale after switching tabs without closing the panel).
- **`workspace_session` crate** â€” actor-model concurrency wrapper (`SessionActor` + lock-free `SnapshotHandle` reads) for embedder-owned session state, enabling non-blocking reads while background work runs.
- **Incremental Workspace Engine** (`crates/workspace/src/incremental.rs`) â€” standalone engine supporting full-load and incremental-patch graph operations, with `WorkspaceUpdateMetrics` for perf visibility; `build_view_catalog`/`render_view` render a single view without building a full snapshot; `validate_workspace` computes diagnostics directly without one either.

### Changed

- **LSP responsiveness** â€” hover/completion requests no longer block on in-flight background relink or startup indexing, via the new `workspace_session` actor and a synchronous `WorkspaceSession` state machine (`SessionLifecycle`/`RelinkToken`) in the `workspace` crate. `SemanticCoordinator` (`lsp_server`) has been removed entirely, its responsibilities folded into `WorkspaceSession` (~657 lines removed).
- **Parallel semantic graph building** â€” workspace and library documents are now parsed/linked in parallel via `rayon` (`build_and_link_graph_parallel`); `lsp_server`'s worker dispatch also moved off hand-rolled `std::thread::spawn` onto rayon, which additionally fixes worker-thread panics that were previously silently swallowed.
- **Semantic graph builder consistency audit** â€” centralized `part`/`attribute`/`occurrence`/`requirement` usage materialization (previously reimplemented independently per containing context, causing attribute/subtree drift depending on where a usage appeared); specialization edges now wired before body recursion (fixes inherited-member resolution ordering); spec-correct effective-name resolution for unnamed redefining usages (SysML v2 Â§7.6.5); `package_body.rs`'s dispatcher split into 34 named functions.
- **`ElementKind` type-safety migration** â€” string-based element-kind/type checks replaced with the `ElementKind` enum across `sysml_model` and `language_service` (completion, import resolution, diagnostics, hover, references); `ElementKind::is_definition()` added as the canonical, compiler-checked replacement for scattered `.ends_with(" def")`/`.contains("_def")` string-suffix heuristics.
- **General-view layout** â€” ELK graph now nests members under real per-package containers (`elk.hierarchyHandling: INCLUDE_CHILDREN`) instead of laying out every node in one flat tree, and spacing constants were tightened; diagrams with real package structure are meaningfully narrower and less tangled. A single package with many same-depth siblings can still lay out as one very wide row (tracked as a known issue, see below).
- **ELK layout engine version pinned** across the CLI/headless renderer and the VS Code webview build â€” the webview's `node_modules` had silently drifted to elkjs 0.8.2 while the CLI used the intended 0.11.1; both now resolve the same pinned version with a build-time assertion that fails loudly on drift.
- **Internal view-pipeline refactor (8 phases)** â€” general-view/interconnection-view/behavior-view rendering code reorganized (ELK option unification, DTO builder dedup, duplicate Rust "prepared view" preparers deleted for 6 of 7 view kinds, exposed-id filter dedup, dead-code deletion); no intended behavior change, verified via before/after CLI export diffing across all 8 baseline view kinds.
- **VS Code settings cleanup** â€” Removed eight display-only / legacy configuration properties (`spec42.standardLibrary.*`, `spec42.domainLibraries.*`) that were not user-configurable; removed `spec42.codeLens.enabled` (code lens disabled for now) and `spec42.startup.workspaceIndexing` (only `background` mode is tested); fixed encoding corruption in `spec42.debug` description. Sync scripts updated accordingly.

### Fixed

- **Interconnection View: several real connector/rendering bugs found and fixed against a real-world workspace** (`sysml-robot-vacuum-cleaner`):
  - Bare own-port connector endpoints (e.g. `connect leftMotor.phaseIn to phaseLeftIn;`) were silently dropped â€” a 2-segment relative member chain was indistinguishable from an already-qualified reference and went unprefixed, so the whole connector failed to match.
  - A view exposing a definition-nested member (declared directly inside a `part def` body) resolved **zero connectors** whenever the definition and instance paths used independently-named top-level packages â€” the defâ†’instance path translation only recognized a narrow `Architecture`/`architecture` naming convention.
  - Sibling subtypes sharing a common ancestor could cross-contaminate defâ†’instance path mappings when a `part def` (not a usage) leaked into the mapping seed, producing orphan nodes and empty parent containers.
  - A package that only ever contains other packages/definitions (e.g. a top-level `PhysicalArchitecture` wrapping a `part def`) rendered as an empty, disconnected box â€” two independent container-building mechanisms never linked a root-level definition container to its real owning package container.
  - Click-to-source did nothing â€” scene/prepared-view DTOs weren't carrying `uri`/`range` through to the final payload the renderer consumes, despite the upstream data having them.
  - Node bodies weren't showing multiplicity, port direction, or `redefines`/`subsets` annotations even though the data existed.
- **General-view node bodies rendered completely empty** (header-only, no Attributes/Parts/Ports compartments) whenever the view had a kind-narrowing `filter` clause (e.g. `filter @SysML::PartUsage;`) â€” the filter ran before compartment-folding needed its input nodes.
- **Duplicate edges during graph linking** â€” `add_semantic_edge_once` now deduplicates edges that could previously be added more than once via `rebuild_all_document_links`/`rebuild_semantic_graph_staged`.
- **Stale analysis evaluation context after a full workspace load** â€” inherited context wasn't being reapplied before expression evaluation on some code paths; fixed via `prepare_analysis_evaluation_context`.
- **Evaluated attributes not computed on some incremental-update paths** â€” fixed via new `finalize_and_evaluate`/`patch_graph_for_document`, replacing `finalize_workspace_graph`.
- **Windows drive-letter normalization** â€” `workspace::snapshot::discovery::path_to_file_url` now lowercases the drive letter in `file://` URIs (`file:///C:/â€¦` â†’ `file:///c:/â€¦`), matching the normalization applied by `FileSystemDocumentProvider`; previously target URIs and document URIs could differ in case, causing `project_host_semantic_model` to return an empty projection on Windows.
- **`HostSemanticProjection` excludes diagnostic pseudo-nodes** â€” `ElementKind::Diagnostic` nodes (internal builder markers for unresolvable connect/allocate endpoints) are now filtered out of `HostSemanticProjection`; they are already emitted as first-class `SemanticDiagnostic` entries via `HostValidationReport`.
- **Serde defaults for `HostSemanticModelNode.attributes` and `HostSemanticModelRelationship.connect`** â€” Added `#[serde(default)]` so older persisted projection artifacts without these fields deserialize correctly instead of failing with a missing-field error.
- **Backward-compatible deserialization for renamed element and relationship kinds** â€” `ElementKind::parse` now accepts `"requirement usage"` (â†’ `Requirement`) and `"verification case"` (â†’ `Verification`); `RelationshipKind::Subject` accepts `"verification"` via `#[serde(alias)]` and `from_persisted_type`; canonical serialization is unchanged.
- **Document URI normalization at ingestion** â€” `workspace::snapshot::build::enrich_document_hashes` now normalizes each document's URI (drive-letter case) via `language_service::uri::normalize_uri` before the semantic graph is built, complementing the existing `path_to_file_url` canonicalization. Previously the graph itself could be indexed under a differently-cased URI than the canonicalized `target_urls`, causing `project_host_semantic_model` and `collect_host_validation_report` (parse-error diagnostics) to silently return empty results.
- **`interface def` no longer collapses into the same kind as `interface` usage** â€” added `ElementKind::InterfaceDef`; `interface def Foo { ... }` now produces `ElementKind::InterfaceDef` nodes instead of being mislabeled as the bare `interface` usage kind, matching the part/port/action def-vs-usage pattern. Typing/specializes/subject allowlists in `kinds.rs` updated accordingly.
- **`entry` actions in state bodies no longer become `ElementKind::Unknown`** â€” `graph_builder::state` now builds entry-action nodes as `ElementKind::Action` (with a `compartment: "entry"` attribute) instead of the unrecognized literal `"entry"`; `state_views::graph_extractor::compartment_action` updated to match on the new attribute.
- **`ElementKind::ActorDef` removed (was never valid SysML v2 syntax)** â€” the official grammar only defines a bare `actor Foo;` usage (`ActorUsage : PartUsage`), no `actor def` definition form exists. `graph_builder::package_body`'s `PBE::Actor` handler was mislabeling this usage as `"actor def"`; it now builds `ElementKind::Actor` like the equivalent handling elsewhere (`use_case.rs`, `requirement_body.rs`).
- **Flaky diagnostics test removed** â€” `did_change_republishs_peer_diagnostics_after_debounce` deleted; peer-file diagnostic republish timing is non-deterministic under CI load and the behavior is covered by workspace integration tests.

### Known Issues

- ~~**Interconnection-view and action-flow-view layout is non-deterministic run-to-run**~~ â€” fixed in `[Unreleased]`, see the O-6 entry above.
- **Scoped/incremental IBD builds can resolve a different (but still valid) root than a full-workspace build** for some views in workspaces that use SysML variant-selection â€” a parity gap, not a correctness bug, but scoped and full-workspace exports of the same view can disagree.

## [0.34.0] - 2026-06-30

### Added

- **SysML v2 Quick Reference panel** â€” New Help section in the Spec42 sidebar with a "SysML v2 Quick Reference" entry that opens a rich editor tab covering definitions, usages, relationship symbols, annotations, and views â€” verified against the OMG SysML v2 Language Specification.
- **Spec42 documentation site** â€” VitePress site published at `https://elan8.github.io/spec42/` via GitHub Pages, with getting-started guide, example walkthroughs, visualizer reference, library guide, and SysML v2 quick reference. Automated deployment via `.github/workflows/docs.yml`.
- **Help sidebar panel** â€” Sidebar section with quick actions: open visualizer, open recommended example, open quick reference, link to Spec42 docs, link to OMG SysML v2 spec.
- **Drone interconnection performance smoke report** â€” Nightly CI enforces latency budgets against the in-repo drone example (`drone_interconnection_performance_smoke_report`).

### Changed

- **Visualizer moved to secondary sidebar** â€” SysML Visualizer is now a persistent sidebar panel (`WebviewViewProvider`) in the secondary sidebar instead of a transient editor panel; removed the editor-title toolbar button.
- **Semantic token accuracy** â€” Improved token classification for state definitions, flow definitions, port definitions, action definitions, and part definitions; new golden-token regression suite; better declaration-range resolution in `ast_util.rs`.
- **LSP document processing** â€” New `workspace/coordinator.rs`; cleaner semantic lifecycle management with explicit `SemanticLifecycle` states; improved relink scheduling and reduced redundant re-processing.
- **Library graph handling** â€” Enhanced caching and concurrency in LSP server library graph loading.
- **Diagram legend accuracy** â€” Specialization edge now shows a correct hollow triangle; containment shows a proper diamond; removed the incorrect "Hierarchy" entry.
- **Nightly CI cleanup** â€” `large-workspace-performance` job (tiny fixture, no budget signal) replaced by `performance` (drone interconnection, blocking); `interconnection-visualization-performance` job (always skipped without external fixture) removed; stdlib bundle caching added to `sysml-release-validation` job.
- **Library sidebar** â€” Simplified styling and layout of the library panel.
- **Release surface alignment** â€” Rust workspace, `spec42` server, VS Code extension, Zed extension, and GitHub Action examples aligned at `0.34.0`.

### Fixed

- **Visualizer open state tracking** â€” `visualizerOpen` in the extension debug state now correctly reflects whether the visualizer view has been resolved, rather than always returning `true` after activation.
- **`BaseVisualizationPanelController.dispose()`** â€” Restore state is now cleared on dispose in all code paths (previously only cleared when going through `VisualizationPanel.dispose()`).
- **Flaky diagnostics test** â€” `did_change_republishs_peer_diagnostics_after_debounce` now uses barrier-based polling with a 5-second deadline instead of a fixed `sleep(250ms)`, eliminating race conditions on loaded CI runners.

## [0.33.0] - 2026-06-29

### Added

- **`workspace` crate** â€” Protocol-neutral embedding for workspace build, snapshot loading, semantic comparison, incremental updates, cancellation, and resource limits (ADR 0003).
- **Semantic comparison** â€” `compare_snapshots` returns a versioned `SemanticComparisonReport` for element, relationship, diagnostic, and view catalog diffs with identity-preservation assessment.
- **Artifact metadata** â€” `HostArtifactMetadata` records schema versions, engine version, library catalog hash, and per-document source hashes.
- **TypeScript bindings (`sysml_model`)** â€” `ts-rs` integration exports shared DTOs (including unified `Position` and `Range`) for the diagram renderer and extension surfaces.
- **Component view module** â€” Part and port expansion for semantic graph queries.
- **Library parse caching** â€” LSP server caches library graph parses across workspace sessions.
- **`WorkspaceRenderCache`** â€” LSP visualization warm-cache integration for `sysml/visualization` requests.
- **Incremental snapshot updates** â€” Experimental incremental workspace updates with parity, fallback, and benchmark tests.
- **Robot vacuum showcase** â€” Integration tests and performance analysis documentation for the release-gating fixture.
- **Performance guardrails** â€” Nightly budget enforcement via `scripts/check-perf-budgets.mjs` on large-workspace and drone-interconnection fixtures.
- **`edges_for_uri`** â€” Semantic graph query method for URI-scoped edge lookup with improved serialization.
- **Parent-child relationship handling** â€” Semantic graph evaluation now models parent-child relationships explicitly.

### Changed

- **Crate restructuring** â€” `semantic_core` renamed to `sysml_model`, `kernel` renamed to `lsp_server`, and embedding concerns extracted into the new `workspace` crate.
- **Parser dependency** â€” Bumped `sysml-v2-parser` to **0.28.0** on [crates.io](https://crates.io/crates/sysml-v2-parser); graph builders updated for new AST body/member enums.
- **DTO unification** â€” Neutral `TextPosition`/`TextRange` span types and unified `Position`/`Range` DTOs across `sysml_model`.
- **LSP server** â€” Refactored document handling for improved concurrency; library graph caching; streamlined diagnostics and visualization data paths.
- **Semantic graph** â€” `Arc`-based memory management, query performance improvements, and stale-cache invalidation fixes.
- **IBD payload merging** â€” Refactored merge path with enhanced workspace instance mapping.
- **Element kind handling** â€” Refactored predicates for improved type safety and consistency.
- **CI workflows** â€” Updated for crate renaming; diagram renderer performance tracking in CI.
- **Documentation** â€” Engineering docs, Sequence View notes, and architecture references updated for current crate names.
- **Release surface alignment** â€” Rust workspace, `spec42` server, VS Code extension, Zed extension, and GitHub Action examples aligned at `0.33.0`.

### Fixed

- **Stale semantic graph cache** â€” Cache invalidation after graph mutations restores correct query results.
- **LSP integration test** â€” Diagnostic handling for loose-file workspaces.
- **MCP tools test** â€” Additional error-message assertion for tool failure paths.

## [0.32.0] - 2026-06-22

### Added

- **`language_service` crate** â€” Shared language-service layer extracted from the kernel; integrated into LSP runtime and core tests.
- **`preparedView` pipeline** â€” Rust builds render-ready `preparedView` DTOs for interconnection and standard views; LSP can emit slim interconnection payloads that omit duplicate `ibd`, `graph`, and `interconnectionScene` fields when `preparedView` is present.
- **Headless SVG export** â€” Shared `@spec42/diagram-renderer` headless path for CLI/API diagram export and VS Code export smoke tests, aligned with the webview renderer.
- **Standard views** â€” Browser, grid, and geometry view preparers in `semantic_core` and the shared diagram renderer.
- **Projection hints** â€” View projection hints and rendering resolution for defined SysML views; standard-view defaults and swim-lane handling in activity diagrams.
- **IBD build scoping** â€” `ViewExposedPackages` scope for interconnection builds reduces work on large workspaces; scoped-vs-full parity and performance smoke tests.
- **Legacy ELK SVG (test-only)** â€” Rust `legacy_elk_svg` module retains `interconnectionScene` ELK parity probes; production export uses headless `preparedView`.
- **Diagram export quality analysis** â€” Engineering notes and integration coverage for export/readability invariants.

### Changed

- **Interconnection scene schema version 2** â€” Canonical interconnection scenes and prepared views use schema version 2; integration tests poll `preparedView` instead of legacy `interconnectionScene`/`ibd` counts.
- **Visualization workspace cache** â€” Model Explorer and visualizer share workspace render snapshots; slim `preparedView` interconnection responses are cached on warm `sysml/visualization` requests.
- **Parser dependency** â€” Bumped `sysml-v2-parser` to **0.25.6** on [crates.io](https://crates.io/crates/sysml-v2-parser).
- **Library closure resolution** â€” Further hardening of import-scoped library loading and workspace-wins merge behavior.
- **CI and agent surfaces** â€” Core vs agent/API/MCP test split in CI; ignored integration tests documented for MCP/API workflows.
- **Release surface alignment** â€” Rust workspace, `spec42` server, VS Code extension, Zed extension, and GitHub Action examples aligned at `0.32.0`.

### Fixed

- **Slim interconnection cache** â€” Visualization response cache accepts `preparedView`-only interconnection payloads (restores warm-cache behavior after slim-payload refactor).
- **IBD unit tests** â€” Correct `extract_impl` test imports for `merge_ibd_payloads` and related IBD helpers after module layout changes.
- **Diagram renderer types** â€” TypeScript `PreparedView` passthrough casts in shared prepare/headless export paths.

## [0.31.0] - 2026-06-15

### Added

- **KPAR crate (`crates/kpar`)** â€” Read, validate, and materialize KerML Project Archives (`.project.json`, `.meta.json`, SHA-256 checksums, textual `.sysml`/`.kerml` sources). The top-level `spec42 bundle` command creates local archives, while `extract_archive_subset` lives in `legacy.rs` for zip subset helpers used in tests.
- **Domain libraries via KPAR** â€” Bundled domain libraries ship as `elan8-domain-libraries-{version}.kpar`. `config/domain-libraries.json` pins `format`, `version`, and release `artifact`. Runtime materializes the embedded KPAR on first use; managed install path no longer uses a `tree/` subdirectory when `contentPath` is empty.
- **Standard library via OMG KPAR** â€” Bundled stdlib embeds the OMG `sysml.library.kpar` archives from the pinned SysML v2 Release tag. Multiple KPAR subroots are materialized and mounted for semantic indexing (`stdlib_roots` in environment resolution).
- **Domain library release automation** â€” GitHub Action on [elan8/sysml-domain-libraries](https://github.com/elan8/sysml-domain-libraries) (`release-kpar.yml`) builds and publishes the KPAR asset plus `SHA256SUMS.txt` on `v*` tags.
- **KPAR embed smoke test** â€” `crates/server/tests/kpar_stdlib_embed_smoke.rs` verifies embedded OMG KPAR stdlib materialization and `ScalarValues::Real` import resolution via `spec42 check`.

### Changed

- **Library distribution format** â€” Standard and domain libraries use KPAR only. Tree-format zip extraction and repack fallbacks removed from `build.rs`, `stdlib.rs`, `domain_libraries.rs`, and fetch scripts.
- **Stdlib fetch (KPAR-only)** â€” `scripts/fetch-stdlib-bundle.sh` sparse-checkouts only `sysml.library.kpar/` from the pinned OMG release tag (not the full release zip and not `master`). All embed KPAR inputs live under repo-root `.cache/` (stdlib subdirectory + domain `.kpar` file).
- **Domain library fetch** â€” `scripts/fetch-domain-libraries-bundle.sh` downloads the release `.kpar` asset or packs locally from `SPEC42_DOMAIN_LIBRARIES_SOURCE_DIR` / sibling `../sysml-domain-libraries`.
- **Build embed pipeline** â€” `build.rs` embeds `bundled-sysml-kpar/*.kpar` for the OMG standard library and raw `.kpar` bytes for domain libraries. Maintainer override: `SPEC42_STDLIB_KPAR_DIR` (replaces `SPEC42_STDLIB_BUNDLE_ZIP`).
- **Library path resolution** â€” `spec42 doctor` and environment resolution expose multiple stdlib roots when using the KPAR distribution; VS Code library settings sync `format: kpar` from `config/*.json`.
- **CI and release workflows** â€” `ci.yml`, `release.yml`, and `nightly.yml` cache embed KPAR inputs under `.cache/` (`SPEC42_STDLIB_KPAR_DIR` and `SPEC42_DOMAIN_LIBRARIES_BUNDLE_ZIP`). OMG ratchet jobs in `nightly.yml` still clone the full `SysML-v2-Release` checkout separately.
- **Local build cache** â€” `.cache/` at the repository root is gitignored; KPAR build inputs are never committed.

### Removed

- **Tree-format library bundles** â€” No support for textual `sysml.library/` trees or git-archive zip repack as embed input. Installation from bytes requires KPAR archives.
- **`SPEC42_STDLIB_BUNDLE_ZIP`** â€” Replaced by `SPEC42_STDLIB_KPAR_DIR` pointing at a directory of OMG `.kpar` files.

### Added

- **Library import closure tests** â€” Kernel `validate_paths` integration test for webshop-like workspaces with duplicate domain-library packages; semantic_core tests for import-scoped closure, conditional unit catalogs, and workspace-wins graph merge.
- **Semantic resolution contract** â€” New [resolution-contract.md](crates/semantic_core/docs/resolution-contract.md) documenting name-resolution pipeline stages and resolver entry points; `kinds.rs` canonical element-kind predicates; refactored graph pipeline for materialization, merging, linking, and pending resolution.
- **Flow usage projection** â€” Dedicated `flow_usage` module for consistent flow edge emission across body elements.
- **Metadata OMG 14c compliance** â€” Shorthand metadata redefine features, `subsetsFeature` projection for redefine shorthand, and nightly OMG 14c metadata compliance check.
- **Import namespace resolution** â€” `import_namespace_target_candidates` for accurate all/membership import target generation.
- **Requirement satisfaction diagnostics** â€” Checks for requirement satisfaction by parts per SysML specifications.
- **Robot vacuum showcase test** â€” Integration test validating diagnostics on the showcase model.

### Changed

- **Parser dependency** â€” Bumped `sysml-v2-parser` to **0.25.4** on [crates.io](https://crates.io/crates/sysml-v2-parser); removed local patch configuration. Flow handling refactored through the new `flow_usage` module.
- **Verification case diagnostics** â€” Then-action return semantics aligned with SysML v2 (verification cases with then-actions and no explicit return are valid); removed outdated then-action count checks in requirement case conformance.
- **Semantic metadata graph building** â€” Improved parent ID handling for semantic metadata definitions in the graph builder.
- **Release surface alignment** â€” Rust workspace, `spec42` server, VS Code extension, Zed extension, and GitHub Action examples aligned at `0.31.0`.

### Fixed

- **Library import closure** â€” Library files enter the semantic graph only through transitive `import` closure; workspace-declared packages satisfy imports without loading same-named library copies (fixes ambiguous `view_expose_unresolved` and empty views when domain libraries include examples such as webshop). Unit catalogs (`ScalarValues`, `ISQ`, `QUDV`, etc.) load only when the closure needs them. Graph merge prefers workspace declarations when duplicate package names slip through (`spec42 check`, LSP, and filesystem provider).
- **Import resolution** â€” Enhanced namespace import target resolution for all and membership imports.
- **Cyclic state definitions** â€” Diagnostic checks for cyclic state definition graphs.
- **Verdict evaluations** â€” Improved verdict evaluation diagnostics.
- **Monetary units** â€” Correct resolution of monetary units from indexed catalogs during evaluation.

## [0.30.0] - 2026-06-12

### Added

- **Canonical interconnection pipeline** â€” Language server emits `interconnectionScene` (schema version 1) for Interconnection views; shared `@spec42/diagram-renderer` prepares and lays out scenes with ELK; VS Code and export paths consume the same pipeline.
- **IBD and interconnection scope** â€” Merged workspace IBD, scoped interconnection filtering, package container groups, and diagram export improvements for internal block diagrams.
- **Visualization performance** â€” Lazy single-view projection, workspace visualization artifact cache (shared by Model Explorer and visualizer), per-diagram response cache, and slimmer interconnection LSP payloads. Documented in [docs/engineering/POWER-SYSTEMS-PERFORMANCE-ANALYSIS.md](docs/engineering/POWER-SYSTEMS-PERFORMANCE-ANALYSIS.md) with `powersystems_system_context_performance_report` integration test.
- **Domain libraries bundled like stdlib** â€” Removed the `domain-libraries` git submodule. Elan8 domain libraries are embedded in the Spec42 server binary, materialized under the data directory on first use, and shown in the VS Code Library dashboard next to the standard library. Local dev auto-detects a sibling `../sysml-domain-libraries` checkout or uses `SPEC42_DOMAIN_LIBRARIES_SOURCE_DIR`.
- **Workspace lifecycle feedback** â€” Clear indexing/ready states for semantic queries; visualizer and Model Explorer respect lifecycle before building diagrams.
- **Analysis typing and evaluation** â€” Richer analysis usage typing, inherited analysis results, and conformance-matrix updates for metadata and quantities.
- **Diagnostics** â€” Engineering-units validation, SysML kind-compatibility checks, and improved reference resolution messaging.

### Changed

- **Parser dependency** â€” Bumped `sysml-v2-parser` to **0.25.2** on [crates.io](https://crates.io/crates/sysml-v2-parser): metadata in constraint bodies, structured recovery for state `ref` and part-usage bind/ref bodies, case-body `ref :>>` and verdict spans, expression classification, and related graph/diagnostic follow-through since 0.29.1.
- **Interconnection visualization** â€” Legacy interconnection webview paths removed; layout, routing, and drawing consolidated in the shared renderer.
- **LSP perf logging** â€” `backend:sysmlVisualizationRequest` includes `cacheHit`, `ibdMs`, `viewEvalMs`, and `sceneMs`.
- **Release surface alignment** â€” Rust workspace, `spec42` server, VS Code extension, Zed extension, and GitHub Action examples aligned at `0.30.0`.

### Fixed

- **Visualization response cache** â€” Do not cache or serve incomplete `interconnection-view` responses (avoids stale empty scenes in integration tests and after fast view switches).
- **Extension build** â€” Resolve `elkjs` when bundling `diagram-renderer` into the VS Code extension host.
- **Interconnection integration tests** â€” Poll until `interconnectionScene` is ready before asserting drone/grid diagram invariants.

## [0.29.1] - 2026-06-09

### Added

- **Graph depth P4bâ€“P8 (semantic depth)** â€” RenderingDef and OccurrenceUsage body walks; shared case-body wiring (`SubjectRef`, `FirstSuccession`, `ThenUseCaseUsage`, `RefRedefinition`); `MetadataAnnotation` in action/requirement bodies; typed graph facts (`valueIsBoolean`, `rhsIsBoolean`); state/interface/payload semantic tokens; hover signatures for view rendering, ref redefinition, filters, and verdicts.
- **Graph depth P1** â€” Action/interface/requirement body projection: `ActionDefBody` and `ActionUsageBody` walked (`then action`, nested actions, assign/ref/state/for); interface ends expose `portType` with end-typing `Connection` wiring; requirement `verify` and `subject` members emit graph nodes and `Subject` edges. Integration tests: `action_body_semantics`, `interface_body_semantics`, `requirement_body_semantics`.
- **Graph depth P2** â€” Action-flow graph enrichment for activity diagrams; semantic token recursion for action/requirement bodies; `item def`/`individual def` `AttributeBody` projection; `require constraint` child graph nodes. Integration tests: `activity_graph_semantics`, `item_def_body_semantics`, `action_definitions`.
- **Graph depth P3** â€” `definition_body`/`occurrence_body` walkers for occurrence and flow definitions; `PartDefBody` completion (`enum`/`item` usages, opaque members, occurrence brace bodies); semantic token expansion for part/item/metadata inner identifiers and requirement body gaps; hover and symbol kinds for P3 node kinds. Integration tests: `definition_body_semantics`, `part_def_body_semantics`, `part_def_tokens`.
- **Graph depth P4a** â€” Flow/allocation `DefinitionBody` semantics and semantic tokens; General View filters `require constraint` child nodes while preserving inline constraint text. Integration tests: `definition_body_semantics`, `flow_def_tokens`, `model_projection`.

### Changed

- **Parser dependency** â€” Bumped `sysml-v2-parser` to **0.20.1** on [crates.io](https://crates.io/crates/sysml-v2-parser/0.20.1) (flow/allocation definition bodies, `MetadataAnnotation` in action bodies, `AttributeDef.value_span`, literal-with-unit spans).
- **Release surface alignment** â€” Rust workspace, `spec42` server, VS Code extension, Zed extension, and GitHub Action examples aligned at `0.29.1`.

## [0.29.0] - 2026-06-08

### Added

- **Parser 0.19.0 graph projection** - `PayloadClause` on actions/transitions, `FinalState`, `MetadataKeywordUsage`, viewpoint `stakeholder`/`purpose`/`TextualRep`; parser-wave fixtures and extended `p2_diagnostics_semantics` coverage.
- **`missing_final_state`** - Information diagnostic when a state definition has state usages but no `final` state.
- **AST-based Boolean classification** - Transition guards and view/import filters set `conditionIsBoolean` at graph-build time (replaces string heuristics when available).
- **Verification case `attribute def`** - Local attribute definitions in verification bodies are projected on the semantic graph.

### Changed

- **Parser dependency** - Bumped `sysml-v2-parser` to **0.19.0** on [crates.io](https://crates.io/crates/sysml-v2-parser) (`PayloadClause`, `TransitionAccept`, `FinalState`, metadata keywords, viewpoint members).
- **`viewpoint_rep_language_unresolved`** - Diagnostic range prefers parser `language_span` on `textualRep` nodes when present.
- **Release surface alignment** - Rust workspace, `spec42` server, VS Code extension, Zed extension, and GitHub Action examples aligned at `0.29.0`.

## [0.28.0] - 2026-06-08

### Added

- **Read-only HTTP API** - `spec42 api serve` exposes workspace validation, doctor, model summary, and diagram export over loopback HTTP; documented in [docs/api/README.md](docs/api/README.md) and [docs/adr/0001-read-only-systems-modeling-http-api.md](docs/adr/0001-read-only-systems-modeling-http-api.md).
- **P2 semantic diagnostics** - Behavior, expression, requirement/case, and view/metadata conformance checks (for example `transition_guard_non_boolean`, `accept_payload_incompatible`, `assignment_value_incompatible`, `view_filter_non_boolean`, `verification_case_invalid_shape`, `viewpoint_reference_unresolved`, `metadata_keyword_collision`); catalog entries and integration tests in `p2_diagnostics_semantics`.
- **Diagnostic pipeline modularization** - Dedicated collectors for behavior, requirement/case, and view/metadata conformance; shared Boolean filter helpers; graph-builder facts for transition guards, view filters, viewpoint bodies, send/accept payloads, and case shape counters.
- **Unit suffix handling** - Quantity/unit suffix validation and richer hover for attributed values with units.
- **Inherited analysis results** - Analysis-case objectives can inherit `analysis result` bindings from specializing definitions.
- **Documentation index** - [docs/README.md](docs/README.md) with user, engineering, architecture, reference, and archive folders; legacy top-level doc paths updated.
- **CodeQL** - `.github/workflows/codeql.yml` for security analysis of the Rust codebase.

### Changed

- **Parser dependency** - Bumped `sysml-v2-parser` to **0.18.0** (metadata definition bodies, `expose` feature chains, port body depth, and related graph-builder follow-through).
- **GitHub Action Marketplace name** - Renamed action listing to `Spec42 SysML Check` so the Marketplace `name` does not collide with the GitHub user `spec42`.
- **CI workflows** - Refactored standard-library bundle handling, integration-test timeouts, performance metrics logging, and Tool42-driven Rust test orchestration.
- **Release surface alignment** - Rust workspace, `spec42` server, VS Code extension, and Zed extension versions aligned at `0.28.0`.

### Fixed

- **Standard library test configuration** - Corrected stdlib path resolution and error handling in integration tests.
- **Model Explorer selection sync** - Retry path for editor-to-explorer selection under concurrent refresh (carried forward from post-0.27.1 work).

## [0.27.1] - 2026-06-05

### Added

- **Diagnostic roadmap** - Added [docs/engineering/DIAGNOSTIC-CHECKS-ROADMAP.md](docs/engineering/DIAGNOSTIC-CHECKS-ROADMAP.md) to document status and rollout sequencing for diagnostic quality checks.
- **Regression coverage** - Expanded integration and unit tests for unresolved-reference diagnostics, rename/reference behavior, and startup/update flow gating.

### Changed

- **Semantic diagnostics** - Refined unresolved relationship and reference diagnostics, including clearer endpoint messaging and post-processing behavior.
- **Reference and rename resilience** - Improved reference resolution and rename flows to handle broader document/editing scenarios with better stability.
- **Model Explorer sync reliability** - Added a retry path for debug source-to-explorer selection sync to reduce CI flakiness under concurrent refresh activity.
- **Release surface alignment** - Rust workspace, `spec42` server, VS Code extension, and Zed extension versions aligned at `0.27.1`.

## [0.27.0] - 2026-06-04

### Added

- **AI assistant integration** - [docs/AI-ASSISTANTS.md](docs/AI-ASSISTANTS.md), [`.github/copilot-instructions.md`](.github/copilot-instructions.md), and [docs/examples/mcp-vscode.json](docs/examples/mcp-vscode.json) for Copilot/Cursor MCP setup.
- **MCP tools** - `spec42_doctor`, `spec42_model_summary`, and `spec42_explain_diagnostic` on `spec42-mcp`; `spec42_check` gains optional `include_semantic_model`.
- **MCP test coverage** - Handler error-path tests, in-process `rmcp` protocol smoke (`mcp_protocol`), subprocess `spec42-mcp` smoke (`mcp_binary`), and unit tests for the diagnostic code catalog; CI builds `spec42-mcp` explicitly.
- **VS Code Language Model Tools** - Four Copilot Agent tools (`spec42_check`, `spec42_doctor`, `spec42_model_summary`, `spec42_explain_diagnostic`) via bundled `spec42` CLI; extension `engines.vscode` ^1.99.0.
- **CLI agent commands** - `spec42 explain-diagnostic` and `spec42 model-summary` (JSON parity with MCP); integration tests in `cli_ai_tools`.
- **Semantic relink** - LSP/code-action path to relink symbols when the semantic graph has moved ahead of editor state.
- **Unresolved type quick fix** - Quick fix to create a matching type definition for unresolved type references.
- **Library view quick fixes** - Quick fixes and clearer library status handling in the library webview.
- **Model Explorer selection sync** - Editor selection and Model Explorer tree stay aligned when navigating structure from either side.
- **Visualization commands** - Additional palette commands for opening and refreshing visualizer views.

### Changed

- **Parser dependency** - Bumped `sysml-v2-parser` to **0.17.0** on [crates.io](https://crates.io/crates/sysml-v2-parser). Structured view/part bodies, `implies` in expressions, and usage-header `:>` / `::>` / `=>` on attribute and port usages (see parser `CHANGELOG.md`).
- **Graph builder for parser 0.17.0** - Maps `AttributeUsage` and `PortUsage` `subsets` / `references` / `crosses` into semantic node attributes.
- **Definition insertion** - Snippet/insertion logic and indentation handling for new definitions in SysML bodies.
- **Hover documentation** - Richer hover text for semantic elements.
- **README and extension metadata** - Onboarding and marketplace-facing description updates for AI assistant and workspace workflows.
- **Release surface alignment** - Rust workspace, `spec42` server, VS Code extension, and Zed extension versions aligned at `0.27.0`.

### Fixed

- **Action smoke CI** - Corrected actionlint invocation in `.github/workflows/action-smoke.yml`.

## [0.26.3] - 2026-06-04

### Fixed

- **GitHub Action version resolution** - Install step now uses `github.action_ref` when `inputs.version` is omitted. Composite actions do not expose `GITHUB_ACTION_REF` to `run` scripts, which caused `No Spec42 version was provided and GITHUB_ACTION_REF is empty` in downstream workflows such as [sysml-examples](https://github.com/elan8/sysml-examples).
- **GitHub Action release ref validation** - Reject branch-style refs (for example `main` â†’ `vmain`) with a clear error; only semver tags like `v0.26.3` download release archives.
- **GitHub Action SARIF upload on forks** - SARIF upload runs with `continue-on-error` so fork PRs still fail only on validation results, not Code Scanning upload restrictions.

### Added

- **Action smoke CI** - `.github/workflows/action-smoke.yml` runs actionlint and exercises the composite Action against a published release binary.

### Changed

- **Release surface alignment** - Rust workspace, `spec42` server, VS Code extension, and Zed extension versions aligned at `0.26.3`.

## [0.26.2] - 2026-06-04

### Fixed

- **GitHub Action manifest** - Quoted the `format` input description in `action.yml` so YAML parsers accept the colon in `spec42 check: text, ...` (fixes `Mapping values are not allowed in this context` when loading `elan8/spec42@v0.26.1`).

### Changed

- **Release surface alignment** - Rust workspace, `spec42` server, VS Code extension, and Zed extension versions aligned at `0.26.2`.

## [0.26.1] - 2026-06-04

### Added

- **GitHub Action** - Composite Action (`action.yml`) that downloads the matching Spec42 release binary for the runner OS, runs `spec42 doctor`, validates models with `spec42 check`, and uploads SARIF to GitHub Code Scanning by default. Documented in [docs/GITHUB-ACTION.md](docs/GITHUB-ACTION.md).

### Changed

- **Release surface alignment** - Rust workspace, `spec42` server, VS Code extension, and Zed extension versions aligned at `0.26.1`.

## [0.26.0] - 2026-06-03

### Removed

- **Software Architecture add-on** - Removed the experimental Rust workspace analyzer (`software-architecture` crate), `software/*` LSP RPCs, dedicated software visualizer views (`software-module-view`, `software-dependency-view`), legacy `generalView.ts` / `graphBuilders.ts` extension renderer path, and the Spec42 Add-ons sidebar UI with related settings and commands.

### Added

- **Workspace import graph** - [`workspace/import_graph.rs`](crates/kernel/src/workspace/import_graph.rs) detects workspace files that import a changed package so `didChange` can republish importer diagnostics immediately (debounced full-workspace republish remains as a backstop).
- **Import/namespace regression coverage** - Added semantic-core tests for recursive namespace import (`::**`) so nested members remain resolvable in cross-document typing and ref scenarios.
- **Import and ref test matrix** - Extended tests for membership imports (`import Pkg::*`), qualified package declarations, part-def/part-usage ref parity, and multi-file `perform_check` workspaces.
- **Nested port semantics tests** - Integration tests for nested port bodies in port definitions and part usages.
- **CLI check workspace-root smoke coverage** - Added server smoke coverage that validates `perform_check` behavior with an explicit `workspace_root`, matching common `spec42 check` workspace invocations.
- **Semantic index ready notification** - LSP clients receive `spec42/semanticIndexReady` after workspace indexing so startup diagnostics filtering and Model Explorer can align with graph readiness.
- **Docs** - [AST-SEMANTIC-COVERAGE.md](docs/engineering/AST-SEMANTIC-COVERAGE.md) prioritization matrix and [LEGACY-RENDERER-SUNSET.md](docs/archive/LEGACY-RENDERER-SUNSET.md) removal plan for legacy webview renderers.

### Changed

- **Parser dependency** - Bumped `sysml-v2-parser` to **0.16.0** on [crates.io](https://crates.io/crates/sysml-v2-parser) (no local path / git pin required for CI). Brings requirement-body `actor` declarations, `enum` usages in part bodies, diagnostic taxonomy and cascade suppression, and fewer false positives on spec-aligned models (see parser `CHANGELOG.md`).
- **Graph builder for parser 0.16.0** - Handles `RequirementActorDecl` in requirement bodies and `EnumerationUsage` in part def/usage bodies; drops kernel priority for removed `missing_statement_separator_between_members` parse code.
- **Examples sidebar** - Lists example workspaces from a single canonical `examples/` root (repository submodule) instead of scanning both `vscode/examples` and `../examples`; hides dot-prefixed folders such as `.github`.
- **Workspace-first extension behavior** - Default workspace indexing is `background`; Model Explorer shows indexing status until the workspace model is ready and no longer falls back to the active file tree when a workspace folder is open. Status bar and **Validate Model** summarize diagnostics across workspace SysML/KerML files. `sysml/model` graph requests from the extension use `workspaceVisualization` when a workspace is open.
- **Cross-file diagnostic refresh** - After `didChange`, importer files are republished in the same handler once the semantic graph is updated; a debounced workspace pass still runs after idle typing.
- **Untyped part usage severity** - `untyped_part_usage` is **Information** (was Warning) to match SysML typing optionalities on usages.
- **Analysis diagnostics on requirements** - Requirement definitions are no longer skipped for analysis status collection (only `constraint def` / `calc def` remain excluded).
- **Nested port bodies in semantic graph** - Port usage bodies (`PortBody::Brace`) are now walked in the graph builder (port def, part def, and part usage paths) so nested ports appear in the workspace graph and views.
- **Semantic tokens for ports** - Token range collection recurses nested port bodies and includes `InOutDecl` members in port definitions.
- **Shared renderer default alignment** - Webview `htmlBuilder` fallback for `useSharedRenderer` matches `package.json` default (`true`).
- **Ref assignment graph parity** - `ref` assignments inside `part def` bodies now emit `reference` edges the same way as `part usage` bodies, reducing reliance on identifier-only fallbacks in downstream models.
- **Type disambiguation for view symbols** - Import/type resolution now includes view/viewpoint suffix disambiguation paths, improving nested namespace resolution for viewpoint conformance and view typing.
- **Release surface alignment** - Rust workspace, `spec42` server, VS Code extension, and Zed extension versions aligned at `0.26.0`.

### Fixed

- **Flaky cross-file diagnostic integration test** - `did_change_republishs_peer_diagnostics_after_debounce` now waits for the latest peer `publishDiagnostics` instead of racing debounce timing against `hover`.
- **Standard SysML view types in examples** - Spec42 standard view types (`InterconnectionView`, `SequenceView`, `StateTransitionView`, `ActionFlowView`, and related) are recognized for type diagnostics like `GeneralView`, so `examples/webshop/Views.sysml` no longer reports spurious `unresolved_type_reference` warnings.
- **Cross-file allocate/satisfy endpoints** - Imported simple names such as `CheckoutService` in `allocate CheckoutService to CommerceCluster` resolve workspace-wide, so `unresolved_allocate_source` is no longer reported when the target exists in another file.
- **Model Explorer diagnostic nodes** - Internal builder diagnostic nodes (for example `unresolved_allocate_source`) are excluded from workspace/document graph payloads and tree building, so they no longer appear as spurious children in Model Explorer.
- **Allocate/satisfy diagnostic clarity** - Relationship endpoint diagnostics now explain when a name resolves to a type definition instead of a usage (`allocate_endpoint_prefers_usage`, `satisfy_endpoint_prefers_usage`), suggest concrete usage paths, and hint at case-mismatched part usages when applicable.
- **Part connection and port compatibility diagnostics** - Clearer semantic messages for allocation typing and homonymous port definitions.

## [0.25.0] - 2026-06-02

### Added

- **`diagram_core` crate** - Added a shared Rust diagram-core layer for reusable view/model shaping and renderer-facing contracts used by visualization pipelines.
- **`sysml_semantic_tokens` crate** - Introduced a dedicated semantic-token crate with parser-aware range extraction, keyword classification, and focused token tests.
- **Shared diagram renderer package** - Added `shared/diagram-renderer` with normalized graph preparation, node-notation handling, theme support, and view-specific renderer modules (general/IBD/action/state/sequence).
- **Pending-relationship diagnostics** - Added explicit semantic diagnostics for unresolved pending relationships to improve cross-document and late-resolution feedback.
- **Viewpoint conformance coverage** - Added viewpoint conformance fixtures and semantic tests to validate conformance graph and diagnostic behavior.
- **General/interconnection notation audit artifacts** - Added BNF/sign-off and notation-inventory docs plus generation tooling to track renderer/spec parity.

### Changed

- **Parser dependency upgrade** - Bumped `sysml-v2-parser` to git tag `v0.14.0` (`https://github.com/elan8/sysml-v2-parser`) and switched back from local path wiring to the tagged GitHub source. This brings qualified package identification support and `ref part` assignment parsing improvements.
- **Semantic graph/evaluation architecture** - Expanded semantic graph construction, relationship resolution, and analysis evaluation paths (including unit-aware handling) for stronger cross-file behavior and more consistent graph-first outputs.
- **Visualization/webview pipeline** - Refactored webview orchestration with render scheduling, quiescence/gating, shared-renderer adapters, and updated UI control/state flows for more predictable refresh behavior.
- **Workspace/library closure handling** - Improved document/workspace services and library-closure flows to better preserve cross-document linkage and indexing consistency.
- **Release surface alignment** - Updated Rust workspace/server, VS Code extension, and Zed extension versions in lockstep for `0.25.0`.

### Fixed

- **Reference and endpoint resolution edge cases** - Improved handling for typed/member-chain and pending-expression endpoint resolution so semantic links and diagnostics are less sensitive to declaration order and container context.
- **IBD/interconnection rendering consistency** - Fixed multiple interconnection/IBD shaping and endpoint-mirroring issues that could lead to missing or unstable rendered structure.
- **Verification/subject relationship propagation** - Corrected subject and verified-requirement relationship wiring so verification semantics are represented consistently in the semantic graph.

## [0.24.0] - 2026-05-15

### Added

- **`semantic_core` crate** - Extracted reusable semantic engine (graph building, resolution, evaluation, diagnostics, and graph-first visualization) for use by `kernel`, future hosts, and services without LSP coupling.
- **MCP server** - Added `spec42-mcp` stdio server with `spec42_check` tool exposing the same validation pipeline as the CLI for AI assistant workflows.
- **`software-architecture` crate** - Promoted software-architecture support from an in-tree plugin to a dedicated crate with custom RPC provider wiring.
- **Graph-first diagnostics engine** - Added neutral diagnostics collection in `semantic_core` with kernel/LSP adapter integration.
- **Semantic core architecture guide** - Added `docs/architecture/SEMANTIC_CORE_ARCHITECTURE.md` documenting module layout and graph-first visualization/diagnostics flows.
- **Content submodule helper** - Added `scripts/update-content-submodules.ps1` for updating `domain-libraries` and `examples` submodules.

### Changed

- **Parser dependency upgrade** - Updated `sysml-v2-parser` integration to `v0.10.0` and aligned graph-builder paths.
- **Visualization and DTO architecture** - Moved graph-first visualization, sequence extraction, IBD/interconnection projection, and shared DTOs into `semantic_core`; slimmed `kernel` to host/runtime concerns.
- **Sequence view extraction** - Reworked sequence-diagram extraction to operate on the semantic graph rather than legacy view-layer paths.
- **Release and CI packaging** - Extended release workflow and validation pipelines for `spec42-mcp`, recursive submodule checkout, and updated binary staging.
- **Default logging** - Reduced default runtime logging noise for quieter editor sessions.

### Fixed

- **IBD composite scope** - Pruned IBD payloads to retain unconnected parts that belong under the same composite structure.
- **Build and duplication guardrails** - Removed duplicate semantic implementations and added dependency/debt guardrail tests to keep crate boundaries stable.

## [0.23.0] - 2026-05-05

### Added

- **Domain libraries as submodules** - Added `domain-libraries` and `examples` as tracked submodules to keep large model content versioned independently while preserving repository reproducibility.
- **Brace-based folding fallback** - Added LSP folding support that can derive foldable regions from brace structure when AST-driven folding ranges are unavailable.
- **Incomplete analysis diagnostics** - Added semantic-diagnostic support for incomplete analysis expressions so partially authored models surface clearer feedback during edit loops.

### Changed

- **SysML release alignment** - Updated bundled SysML release references from `2026-02` to `2026-03`.
- **Parser dependency upgrade** - Updated `sysml-v2-parser` integration to `v0.9.0` and aligned dependent surfaces.
- **Environment resolution behavior** - Enhanced environment/config/data-directory resolution to better support custom installation layouts.
- **Submodule/content tracking** - Replaced committed in-repo domain-library/example snapshots with submodule pointers to current upstream content.

### Fixed

- **Semantic evaluation status accuracy** - Corrected semantic evaluation status reporting so type errors are reflected accurately in analysis results.

## [0.22.0] - 2026-04-30

### Added

- **Semantic validation expansion** - Added deeper analysis diagnostics for verification semantics, allocation conformance, objective bindings, invalid verdict values, and analysis-constraint expressions.
- **Expression evaluation improvements** - Expanded semantic expression evaluation for qualified references, local attributes, unit-aware values, requirement bodies, and analysis cases.

### Changed

- **Kernel crate and validation architecture** - Reorganized the former core package into the `crates/kernel` workspace layout, split validation and visualization internals into smaller modules, and removed the deprecated `semantic_model` compatibility layer.
- **Parser/dependency alignment** - Updated the SysML v2 parser integration and dependency setup to track the newer parser surface used by current semantic and visualization paths.
- **Release/package staging** - Added VS Code package staging support and strengthened package-layout verification for release artifacts.
- **Documentation and onboarding** - Refreshed the root, VS Code, Zed, example, and domain-library READMEs to better explain `spec42`, guide first-time users, and promote example-driven evaluation.

### Fixed

- **Analysis diagnostic accuracy** - Improved semantic graph construction around verification, package bodies, requirement bodies, analysis cases, and expression references so diagnostics are more precise and less dependent on incidental graph shape.
- **Visualization model shaping** - Hardened visualization extraction/projection behavior for semantic analysis data and current view rendering paths.

## [0.21.0] - 2026-04-24

### Added

- **Sequence View rendering pipeline** - Added end-to-end sequence-diagram extraction/projection/rendering support in the backend and VS Code visualizer, including lifelines, messages, activations, and fragment handling.
- **Software Architecture add-on workflows** - Added software workspace analysis/project-view APIs plus VS Code add-on UX for running analysis and opening dedicated software architecture visualizations.
- **Expanded domain library coverage** - Added broad new domain-library content across software, electronics, communication, and robotics layers with structured rule sets and updated documentation.
- **Webshop end-to-end examples** - Added a richer webshop sample set (`architecture`, `behavior`, `requirements`, `views`) to validate explicit-view projections and cross-file visualization behavior.

### Changed

- **Parser/runtime alignment to `sysml-v2-parser` 0.7.0** - Updated parser dependency and adapted semantic-model/view extraction paths to newer AST behavior.
- **Visualizer panel/update lifecycle hardening** - Refined panel restore/update timing, content hashing, and refresh flow across startup, restore, and workspace contexts.
- **Workspace visualization model shaping** - Improved explicit-view projection, model parameter parsing, and package/container grouping behavior for more consistent rendered diagrams.

### Fixed

- **Webshop visualization regressions** - Fixed empty/missing structure/interconnection/state/action results in cross-file explicit-view scenarios (including projection and IBD scope fallback behavior).
- **`satisfy` diagnostic false positives** - Fixed typed-member-chain resolution and diagnostic suppression for references like `instance.member` across documents.
- **Action Flow UX issues** - Fixed edge-label behavior for structural flow markers and improved click-to-source reliability/disambiguation.
- **Startup empty visualizer race** - Fixed restore/startup timing cases where the visualizer pane could stay empty with no listed views until manual reopen.

## [0.20.0] - 2026-04-21

### Added

- **Expression evaluation in semantic model** - Added a new evaluation module with unit-aware expression handling and integration coverage for referenced attributes and unit expression behavior.
- **Inlay hints support** - Added inlay-hint capability wiring in the language server surface and related test coverage.
- **Expanded visualization data surface** - Added a dedicated SysML visualization endpoint and richer DTO/model payload support for container groups and connector endpoint relationships.

### Changed

- **Parser and semantic alignment** - Upgraded `sysml-v2-parser` (through `0.6.0`) and updated semantic projection paths for part definitions/usages, activity flows, and state-machine extraction.
- **Visualizer rendering/UX architecture** - Refined view state handling, text measurement/truncation, rendering flow, and loading behavior to improve responsiveness and diagram readability.
- **Action/State view release defaults** - Promoted Action Flow and State Transition views to default-enabled visualizer views and removed experimental labeling/toggle configuration from the extension surface.
- **Workspace and explorer interaction cleanup** - Simplified model-explorer/selection synchronization paths and tightened visualizer payload handling across workspace scenarios.

### Fixed

- **Hover/type resolution robustness** - Improved type resolution behavior in hover and related semantic lookup paths for more reliable editor feedback.

## [0.19.0] - 2026-04-16

### Changed

- **`sysml-v2-parser` upgrade and host alignment** - Updated Spec42 to the newer `sysml-v2-parser` releases through `0.4.0`, aligned semantic/expression handling with the newer AST shapes, and added a shared `spec42_core::sysml_v2` re-export so hosts can use the pinned parser surface consistently.
- **Semantic graph and endpoint resolution** - Expanded semantic graph construction and member resolution around package bodies, interface definitions, part usages, and connection endpoint lookup so port-like members and local references resolve more reliably.

### Fixed

- **Port compatibility diagnostics** - Replaced raw port type-name comparison with SysML v2 style feature-compatibility checks, reducing false `port_type_mismatch` warnings when differently named ports are directionally and structurally compatible.
- **Semantic diagnostic false positives** - Reduced noisy diagnostics around `redefines`, forward-resolvable `satisfy` references, delegated/redefined ports, and syntax-only missing-semicolon guesses so valid models are less likely to receive misleading warnings.

## [0.18.1] - 2026-04-10

### Fixed

- **General View workspace loading hang** - Fixed an infinite traversal in General View scene construction that could leave the visualizer stuck on "Parsing SysML model" for larger workspace visualizations such as `apollo-11-sysml-v2`.
- **Workspace package visibility in VS Code visualizer** - Fixed workspace General View package selection so the visualizer uses workspace-scoped model metadata instead of collapsing back to the currently open file, restoring visibility of packages outside the active document.

## [0.18.0] - 2026-04-10

### Added

- **Bundled SysML standard library** - The official `sysml.library` tree from the SysML v2 Release is repacked at build time, embedded in the `spec42` binary, and materialized into the spec42 data directory when needed (metadata records `repo: "embedded"`).
- **Default library paths in LSP** - `Spec42Config` carries default library search paths from the resolved environment; the server merges host defaults with paths from `initialize` / `didChangeConfiguration` so clients can extend discovery without replacing host layout.
- **`spec42 stdlib` CLI** - Subcommands to show status, print the resolved path, and `clear-cache` to remove materialized standard-library files (re-created from the embedded copy on next use). Legacy `stdlib install` / remove flows were removed in favor of the bundled workflow.
- **Import scope checks** - The semantic model applies import-scope rules so diagnostics and analysis respect SysML v2 import visibility beyond earlier membership/import resolution.

### Changed

- **Standard library resolution order** - After explicit flags, env, config, and a valid managed install under the data directory, resolution prefers **materializing the embedded archive** before falling back to the legacy VS Code `globalStorage` path, so upgrades pick the bundled release without manual cleanup.
- **VS Code Library view** - The extension no longer downloads or manages the standard library from the UI; the Library view shows the bundled release inline and defers materialization to the server.
- **`sysml-v2-parser` upgrade** - Bumped the parser dependency and adjusted semantic graph, token range, and graph-builder paths (including state machines, part definitions/usages, requirement bodies, package bodies) for compatibility with newer AST shapes and Apollo-oriented parsing behavior.
- **Document symbols** - Normalized document symbol extraction in the semantic layer for more consistent outlines and navigation.
- **Semantic graph and import resolution** - Expanded import-resolution and relationship handling (including cross-document typing tests) and refreshed validation/diagnostics integration.

## [0.17.0] - 2026-04-09

### Added

- **Visible parser declaration support** - Added first-class support for `FeatureDecl` and `ClassifierDecl` so these package-level declarations now appear in document symbols, named-element extraction, semantic graph output, feature inspector responses, and General View diagrams.

### Changed

- **Published parser dependency** - Switched Spec42 from the old git-pinned parser dependency to the published `sysml-v2-parser` crate `0.1.0`.
- **Parser compatibility handling** - Updated semantic graph, symbol, and diagnostic/token code paths to tolerate newly introduced parser AST variants without breaking existing behavior.

## [0.16.0] - 2026-04-08

### Added

- **SysML v2 import semantics in semantic resolution** - Added shared import-membership resolution for membership imports, namespace imports, `public` re-export chains, and recursive `::**` imports across semantic linking.

### Changed

- **Import-aware editor navigation** - Updated hover and go-to-definition to resolve symbols through spec-valid import chains instead of relying only on direct local typing edges or symbol-table heuristics.
- **Import-aware semantic diagnostics** - Updated unresolved-type diagnostics to respect SysML v2 import visibility rules so valid `public import` chains resolve cleanly while private-only chains continue to warn.
- **Semantic-model backend architecture** - Introduced a reusable import-resolution layer with semantic-graph caching so future import-aware features can share one standards-aligned backend path.

## [0.15.1] - 2026-04-07

### Fixed

- **Imported library type resolution** - Resolved cross-document typing for unqualified type references introduced via `import` declarations, including KerML modeled declarations from library sources.
- **Loose-file diagnostics after library refresh** - Rebuilt semantic links for non-library documents after initialization/configuration library scans so files outside workspace roots stop reporting stale unresolved-type diagnostics.

## [0.15.0] - 2026-04-07

### Added

- **Initial Zed extension** - Added a Zed extension for SysML v2 with Tree-sitter-based language support, LSP wiring to `spec42`, and automatic download of the matching `spec42` release binary when no configured or `PATH` binary is available.
- **Zed CI and release packaging** - Added CI coverage for building the Zed extension and release packaging that publishes a Zed extension source bundle alongside the existing server archives and VS Code extension artifact.

### Changed

- **Explorer-first sidebar UX** - Upgraded the Model Explorer with richer semantic summaries/tooltips and retired the separate Feature Inspector view from the VS Code extension surface.

## [0.14.0] - 2026-04-02

### Added

- **Visualizer canvas interactions** - Added richer visualizer canvas handling, including zoom/pan improvements for diagram exploration.

### Changed

- **Frontend visualization architecture cleanup** - Removed legacy sequence view/debug-label paths, tightened enabled-view handling, and refined visualizer initialization/render flow.
- **Documentation alignment** - Updated root/development/extension docs to reflect frontend-rendered diagrams and current Spec42 feature/configuration status.
- **Configuration surface reduction** - Removed unused visualization settings and semantic-token dump setting from the VS Code extension contribution surface.
- **Model Explorer navigation UX** - Updated tree selection navigation to better reuse existing editors when opening source locations.

## [0.13.0] - 2026-04-01

### Added

- **State transition visualization** - Added a new state-transition view for visualizing state machines with states and transitions, including SVG export and dedicated test fixtures.
- **Parsing performance benchmarking** - Added Criterion benchmarks (including a `parse_scan` benchmark) and documented how to run them.

### Changed

- **SysML parser + semantic model enhancements** - Updated the `sysml-v2-parser` dependency and expanded action-definition handling in the semantic model (including parameters, perform steps, and richer connection extraction for activity diagrams).
- **Indexing performance** - Improved startup and workspace indexing performance, including graph lookup caching and additional indexing/stdlib parsing optimizations.
- **Repository hygiene** - Removed outdated output/reference files that no longer reflect the current project structure.

### Fixed

- **Visualizer UI** - Disabled the layout-direction button for the state-transition view to avoid presenting a non-applicable control.

## [0.12.0] - 2026-03-31

### Changed

- **CI reliability** - Removed integration tests that depended on an external `C:\Git\sysml-examples\office\office.sysml` fixture path.
- **VS Code extension tests** - Removed a brittle interconnection SVG route-analysis test that depended on webview render/export timing and exact SVG geometry.

## [0.11.0] - 2026-03-30

### Added

- **Requirements relationship visibility controls** - Added `subject` relationship support in the semantic graph and General View, plus a General View toggle to show/hide requirement-related nodes and edges (`subject`, `satisfy`, `verify`) with default ON behavior.
- **Workspace visualization coverage** - Added/expanded integration coverage for multi-file workspace visualization flows and all-package graph expectations.
- **Production troubleshooting switch** - Added `spec42.logging.verbose` so production installs stay quieter by default while enabling deeper runtime logs on demand.

### Changed

- **spec42-core modularization (technical debt reduction)** - Split large hotspot modules into smaller focused units without changing external behavior:
  - `semantic_model/mod.rs` extracted hover/signature and symbol-entry logic.
  - `sysml_model.rs` extracted request-param parsing and graph projection helpers.
  - `semantic_checks.rs` extracted rule helper functions.
  - `lsp_server.rs` began service/helper extraction for qualified symbol lookup flows.
  - `semantic_model/graph_builder.rs` extracted requirement-subject edge helper logic.
- **General + Interconnection visualization data shaping** - Improved workspace/model graph handling (including synthetic-node stripping and root/selection behavior) to better align rendered views with real package/model structure.
- **Startup and indexing performance** - Improved startup traceability and introduced parallel parsing for scanned entries to reduce indexing bottlenecks in larger workspaces.
- **Library UX updates** - Refined standard/custom library management UX and model-explorer package statistics behavior.

### Fixed

- **Click-to-source regression in General View** - Restored reliable node click behavior and source navigation in workspace visualization scenarios.
- **Diagnostic quality improvements** - Reduced invalid semantic diagnostics around declared type references and built-in type handling (for example `String`), with better diagnostic anchoring.
- **Visualizer command icon consistency** - Updated the visualizer entry icon to `open-preview` for clearer VS Code affordance.

## [0.10.0] - 2026-03-27

### Changed

- **macOS Apple Silicon startup compatibility** - Added `darwin-arm64` server artifact build and VSIX packaging so the language server starts natively on Apple Silicon without architecture mismatch spawn failures.
- **Release packaging validation** - Updated package layout verification to require bundled `darwin-arm64` server binaries in both staged layout checks and VSIX content checks.

## [0.9.1] - 2026-03-27

### Added

- **Untyped part quick fix** - Added a Quick Fix for untyped part usage (for example `part display;`) that can create a matching `part def Display { }` and rewrite usage to `part display : Display;`.
- **Quick-fix diagnostics coverage** - Added unit and integration tests for the new untyped-part diagnostics and code-action flow.

### Changed

- **Parser update** - Updated `sysml-v2-parser` and aligned parser references across `spec42-core` and `server`.
- **Model Explorer auto-refresh** - Added debounced Model Explorer refresh/reload on SysML/KerML save and file-system changes, including workspace-aware re-scan on create/delete.
- **Diagnostic clarity** - Suppressed cryptic empty-type unresolved warnings by ignoring empty declared type references in semantic typing checks.

## [0.9.0] - 2026-03-27

### Added

- **Semantic diagnostics hardening** - Added new semantic diagnostics for invalid multiplicity intervals (`invalid_multiplicity`) and unresolved declared type references (`unresolved_type_reference`), plus guardrails for invalid/self-referential `redefines` metadata (`invalid_redefines_reference`) when available in the semantic graph.
- **Requirements slice hardening** - Added requirement usage typing resolution to requirement definitions (including cross-file linking) and added explicit satisfy-resolution diagnostics (`unresolved_satisfy_source`, `unresolved_satisfy_target`).
- **Edit-loop diagnostics coverage** - Added integration tests covering invalid intermediate edits that later become valid, and semantic diagnostics for unresolved type references.
- **Tiered CI validation workflow** - Added an informational `.github/workflows/full-validation.yml` workflow that runs SysML release workspace validation on PR/schedule/manual dispatch.
- **Requirements slice fixtures/tests** - Added focused requirement fixtures and deterministic integration tests for same-file/cross-file requirement typing and unresolved satisfy diagnostics.

### Changed

- **Required CI fast path** - Updated `.github/workflows/ci.yml` to explicitly run required fast Rust checks (`cargo test --workspace`, `cargo clippy --workspace --all-targets`).
- **CI requirements visibility** - Added explicit requirements-slice integration test invocations to the fast CI workflow for clearer release gating signal.
- **Developer guidance** - Expanded `DEVELOPMENT.md` with semantic diagnostics pipeline/codes and clarified fast-vs-full CI validation strategy.
- **Technical debt hardening** - Added release preflight checks and SHA256 release asset checksums in `.github/workflows/release.yml`, and expanded required extension CI to include the interconnection test suite.
- **Docs and metadata alignment** - Updated `DEVELOPMENT.md` local validation steps to match current repo workflows and aligned extension experimental-view wording in `vscode/package.json`.
- **Parser reproducibility** - Pinned `sysml-v2-parser` in `spec42-core/Cargo.toml` and documented parser update policy in `DEVELOPMENT.md`.
- **VS Code extension packaging** - Updated extension packaging to include runtime dependencies required at activation time and tightened packaging excludes to avoid shipping unnecessary development/test artifacts in the VSIX.

## [0.8.0] - 2026-03-27

### Added

- **Library experience and discoverability** - Added richer library search DTOs and surfaced stronger library status/search flows in the VS Code extension, with improved support for workspace + managed library usage.
- **LSP feature coverage** - Added type hierarchy support and completed additional remaining LSP capabilities, with integration-test coverage updates to keep behavior stable.

### Changed

- **Server architecture and diagnostics** - Refactored key parts of the LSP server and model-explorer context handling, improved code lens generation, and integrated tracing-based logging to make troubleshooting and diagnostics clearer.
- **Parser and dependency updates** - Updated parser/dependency stack and related tests to improve reliability and maintainability.
- **Documentation and marketplace metadata** - Refreshed README badges/screenshots/instructions and corrected the VS Code Marketplace badge link.

## [0.7.0] - 2026-03-25

### Changed

- **Diagram quality and UX** - Improved diagram behavior across General View and Interconnection View, including stronger connector handling for typed/interface-based connections, backend-root-driven interconnection filtering, fit-to-window defaults, and related visualizer usability updates.

## [0.6.0] - 2026-03-23

### Changed

- **Interconnection visualizer layout and routing** - Improved IBD layout quality and connector routing reliability for denser models, including clearer root selection behavior and more readable exported diagrams.
- **Diagnostics quality** - Improved diagnostics stability and clarity in the VS Code workflow, with better behavior during active edit/update cycles.

## [0.5.0] - 2026-03-13

### Added

- **Interconnection View release enablement** - Promoted `interconnection-view` from experimental opt-in to a release-enabled default view with CI-backed export coverage.
- **Multi-workspace VS Code test fixtures** - Added stronger fixture coverage for single-file, multi-file, large-workspace, and timer-based visualization scenarios.

### Changed

- **Visualization UX** - Improved interconnection root selection, root summaries, port direction legend support, and clearer no-connector guidance in the visualizer.
- **Source-to-diagram behavior** - Editor-driven diagram selection now reveals and centers matching elements more reliably when available.
- **VS Code test infrastructure** - Standardized cross-platform test workspace `serverPath` configuration so Windows and Linux test hosts boot the language server consistently.

### Fixed

- **Crash and edit-loop robustness** - Hardened incremental edit handling, malformed range handling, repeated open/edit/close lifecycles, and semantic token refresh after edits.
- **VS Code integration stability** - Fixed startup and restart issues in test and CI environments, and made extension-host tests deterministic again.
- **Definition and visualization regressions** - Stabilized go-to-definition test coverage and visualizer export checks across representative fixtures.

## [0.4.0] - 2026-03-12

### Changed

- **New sysml-v2-parser** - Switched to a new sysml-v2-parser dependency for improved parsing and alignment with SysML v2.

## [0.3.0] - 2026-03-10

### Added

- **General View diagram** - New diagram view showing the model structure with element hierarchy, attributes, ports, and parts. Nodes use standard SysML-style compartments.

## [0.2.2] - 2026-03-06

### Changed

- VS Code extension display name updated to "SysML v2 Language Support" to meet marketplace requirements and reduce name confusion with other language server extensions.

## [0.2.1] - 2026-03-06

### Fixed

- **UTF-8 / multi-byte handling:** `position_to_byte_offset` now correctly converts LSP character indices to byte offsets (e.g. for "cafe"). `completion_prefix` iterates by character to avoid panics on multi-byte content. Error masking in `parse_sysml_collect_errors` uses character boundaries so multi-byte lines no longer produce invalid UTF-8.
- **Parse error messages:** Low-level Pest messages are mapped to clearer user-facing text (e.g. "expected metadata_annotation" -> "unexpected token; perhaps missing an attribute or expression"); original message is appended for debugging. Additional mappings for package, member, name, identifier, import, expressions, literals, parentheses, etc.

### Changed

- Removed unused `line_char_to_byte_offset` from kerml-parser (server already has equivalent logic). Extended `improve_pest_error_message` with more grammar-rule mappings.

### Added

- Unit tests for multi-byte edge cases: `position_to_byte_offset`, `word_at_position`, `completion_prefix`, and `parse_sysml_collect_errors` with UTF-8 in the error region.

## [0.2.0] - 2025-03-06

### Added

- Calc def result expressions: parser now supports bare result expressions (e.g. `capacity / currentDraw`) without a final semicolon, per SysML v2 7.19.2.
- Full validation suite test: parses all `.sysml` files in SysML-v2-Release `sysml/src/validation`; test is `#[ignore]`d (run with `cargo test -p kerml-parser -- --ignored`); CI runs it with `--include-ignored`. Per-file summary (pkgs, members, lines) logged when running the suite.

### Fixed

- "position" no longer incorrectly marked as keyword in semantic tokens; it is a contextual keyword only and valid as an identifier (e.g. `out position : String`).
- Shared reserved keyword list: single source of truth in `language::RESERVED_KEYWORDS` for semantic token fallback and goto-definition/rename suppression; eliminates discrepancies between keyword lists.

## [0.1.0] - 2026-03-05

### Added

- LSP over stdio: text sync, diagnostics, hover, completion, go to definition, find references, rename, document symbols, workspace symbol search, code actions, formatting.
- Workspace-aware indexing for `.sysml` and `.kerml` files (workspace folders and root URI).
- VS Code extension with SysML/KerML syntax highlighting and language configuration.
- Parser aligned with the [SysML v2 Release](https://github.com/Systems-Modeling/SysML-v2-Release) validation suite.

### Known limitations

- Parser is aligned with the SysML v2 Release validation suite; it does not claim full OMG spec compliance.
- Some constructs may have incomplete semantic token or outline coverage.

[0.49.0]: https://github.com/elan8/spec42/releases/tag/v0.49.0
[0.48.0]: https://github.com/elan8/spec42/releases/tag/v0.48.0
[0.47.3]: https://github.com/elan8/spec42/releases/tag/v0.47.3
[0.47.2]: https://github.com/elan8/spec42/releases/tag/v0.47.2
[0.47.1]: https://github.com/elan8/spec42/releases/tag/v0.47.1
[0.47.0]: https://github.com/elan8/spec42/releases/tag/v0.47.0
[0.46.1]: https://github.com/elan8/spec42/releases/tag/v0.46.1
[0.46.0]: https://github.com/elan8/spec42/releases/tag/v0.46.0
[0.33.0]: https://github.com/elan8/spec42/releases/tag/v0.33.0
[0.32.0]: https://github.com/elan8/spec42/releases/tag/v0.32.0
[0.31.0]: https://github.com/elan8/spec42/releases/tag/v0.31.0
[0.30.0]: https://github.com/elan8/spec42/releases/tag/v0.30.0
[0.29.1]: https://github.com/elan8/spec42/releases/tag/v0.29.1
[0.29.0]: https://github.com/elan8/spec42/releases/tag/v0.29.0
[0.28.0]: https://github.com/elan8/spec42/releases/tag/v0.28.0
[0.27.1]: https://github.com/elan8/spec42/releases/tag/v0.27.1
[0.27.0]: https://github.com/elan8/spec42/releases/tag/v0.27.0
[0.26.3]: https://github.com/elan8/spec42/releases/tag/v0.26.3
[0.26.2]: https://github.com/elan8/spec42/releases/tag/v0.26.2
[0.26.1]: https://github.com/elan8/spec42/releases/tag/v0.26.1
[0.26.0]: https://github.com/elan8/spec42/releases/tag/v0.26.0
[0.25.0]: https://github.com/elan8/spec42/releases/tag/v0.25.0
[0.24.0]: https://github.com/elan8/spec42/releases/tag/v0.24.0
[0.23.0]: https://github.com/elan8/spec42/releases/tag/v0.23.0
[0.22.0]: https://github.com/elan8/spec42/releases/tag/v0.22.0
[0.21.0]: https://github.com/elan8/spec42/releases/tag/v0.21.0
[0.20.0]: https://github.com/elan8/spec42/releases/tag/v0.20.0
[0.19.0]: https://github.com/elan8/spec42/releases/tag/v0.19.0
[0.18.1]: https://github.com/elan8/spec42/releases/tag/v0.18.1
[0.18.0]: https://github.com/elan8/spec42/releases/tag/v0.18.0
[0.17.0]: https://github.com/elan8/spec42/releases/tag/v0.17.0
[0.15.1]: https://github.com/elan8/spec42/releases/tag/v0.15.1
[0.11.0]: https://github.com/elan8/spec42/releases/tag/v0.11.0
[0.15.0]: https://github.com/elan8/spec42/releases/tag/v0.15.0
[0.14.0]: https://github.com/elan8/spec42/releases/tag/v0.14.0
[0.13.0]: https://github.com/elan8/spec42/releases/tag/v0.13.0
[0.12.0]: https://github.com/elan8/spec42/releases/tag/v0.12.0
[0.10.0]: https://github.com/elan8/spec42/releases/tag/v0.10.0
[0.9.1]: https://github.com/elan8/spec42/releases/tag/v0.9.1
[0.9.0]: https://github.com/elan8/spec42/releases/tag/v0.9.0
[0.8.0]: https://github.com/elan8/spec42/releases/tag/v0.8.0
[0.7.0]: https://github.com/elan8/spec42/releases/tag/v0.7.0
[0.6.0]: https://github.com/elan8/spec42/releases/tag/v0.6.0
[0.5.0]: https://github.com/elan8/spec42/releases/tag/v0.5.0
[0.4.0]: https://github.com/elan8/spec42/releases/tag/v0.4.0
[0.3.0]: https://github.com/elan8/spec42/releases/tag/v0.3.0
[0.2.2]: https://github.com/elan8/spec42/releases/tag/v0.2.2
[0.2.1]: https://github.com/elan8/spec42/releases/tag/v0.2.1
[0.2.0]: https://github.com/elan8/spec42/releases/tag/v0.2.0
[0.1.0]: https://github.com/elan8/spec42/releases/tag/v0.1.0
