# Model edits from views

Tables, matrices and diagrams edit the model by changing its SysML text. The text stays the only
source of truth: a view edit is a typed request against one publication, answered by one planner,
materialized as source edits against that publication's syntax tree, and applied by the editor as
an ordinary versioned workspace edit with its own undo and redo.

This contract covers element tables and relationship matrices (#554) and the General and
Interconnection views (#555): renaming, deleting, adding typed usages and connecting from a node's
context menu; persisted layout follows. Behaviour views are out of scope.

## Layers

| Layer | Owner | Answers |
|---|---|---|
| Plan | `sysml_resolution` (`edits().plan` on `PublishedModel`) | an `EditPlan` of authored anchors for an `EditTarget`, or a typed `EditRefusal` |
| Syntax checks | `sysml_resolution::syntax` (`SyntaxService`) | whether a value is exactly one expression; whether edited text parses cleanly |
| Materialization | `language_service::model_editing` | the current authored text and the `TextEditDto`s that apply a new value |
| View addressing | `generator_api` (`diagram_table_rows`) | the identities a table row or cell shows |
| Host | `lsp_server` (`spec42/modelEdit`, `spec42/modelEditAffordances`) | staleness, read-only files, document versions, `workspace/applyEdit` |
| Client | `vscode` | gestures to requests; refusal and refresh presentation |

Each decision has one owner. Whether an edit is possible, and why not, is decided only by the
planner. The view projection, the generator product, the materializer and the host never repeat that
rule. They add only refusals of their own kind: the projection is stale, the file is read-only, the
editor text has moved, or the typed text is not valid SysML.

### Targets

An `EditTarget` names what the modeller changes, by semantic identity. It never carries a source
range, display text or a row index.

| Target | Plan | Notes |
|---|---|---|
| `Name(element)` | `Rename { declaration, occurrences }` | the editor's rename: same name check, same collisions, every reference; the declaration anchors the edit |
| `ShortName(element)` | `ShortName { declaration, name, authored, references }` | changes, inserts or removes `<id>`; references whose identifier spells the old short name, qualified or not, follow it |
| `Documentation(element)` | `DocumentationBody { body }` | the element's single authored `doc` |
| `AddRequirement { view }` | `InsertMember { owner, member }` | a requirement usage named by the value, last in the one namespace the view exposes by wildcard (`ViewExposedElements::namespaces`); none or several is refused |
| `Delete(element)` | `DeleteDeclaration { declaration }` | refused (`referenced`) while anything outside the declaration refers to it or its members |
| `AddUsage { owner, kind, typed_by }` | `InsertMember { owner, member: Usage { kind, typed_by } }` | a `part`, `port` or `attribute` usage named by the value, last in the owner, typed by the chosen definition; refused as `not-ownable` where the owner's kind cannot own it and `wrong-type` where the definition cannot type it; a `;` owner gains a body |
| `Connect { from, to, interface }` | `InsertMember { owner, member: Connect }` | `connect a.p to b.q;`, or `interface : I connect a.p to b.q;` when typed by an interface definition (`UsageKind::Interface`; else `wrong-type`), between two port or part usages given as occurrence paths, in the last element the paths share, each end a feature chain from it; with no shared element, in the nearest namespace owning both roots. Refused as `not-connectable` for other ends, when one end contains the other, or for an interface between ends that are not both ports |
| `AddExpose { view, element }` | `InsertMember { owner: view, member: Expose }` | `expose X;` in the view's body, `X` spelled from the nearest namespace owning both; refused as `filtered` when the view's filters exclude the element, `already-exposed`, or (host) `absent` for a default view |
| `AddSatisfy { requirement, by }` | `InsertMember { owner, member: Satisfy }` | `satisfy R by X;`, last in the nearest namespace that owns both ends, each spelled by its qualified name relative to that namespace; refused (`wrong-end`) unless `R` is a requirement and `X` a feature |
| `FeatureValue { owner, feature }` | `Expression { expression }` | a value written on `owner` itself; an inherited value is refused |
| `AddView { subject, view }` | `InsertAfter { sibling, member: View }` | a `view` of one `SuggestedView` right after the subject, in its namespace, named by the value or `<subject><Suffix>` (numbered when taken); refused as `not-suggested` when the view does not fit the subject's kind or has nothing to show, and `view-exists` when an equivalent view exists |

Further relationship edits (`verify`, `connect`, specialization) are added as further targets and
plans, in the same layers.

`plan(target, None)` answers whether the target can be edited at all. `plan(target, Some(value))`
also checks the value where the model owns the rule, such as a new name.

### Spelling references

A plan that writes a reference (a type, a `satisfy` end, an exposed element) spells it the way a
reference written in the insertion owner's body resolves to it: relative to the innermost namespace
enclosing the owner that also owns the target, unless a member of a namespace in between has the
same first name and would capture the reference, else in full. The model owns this, since it is
name resolution.

`UsageKind::typed_by` is the one rule for which definitions type a usage of a kind; the candidate
list (`usage_types`, served as `spec42/modelEditTypes`) and the planner's check both use it. A
specialized definition with its own usage keyword (a `view def` is a `part def`) is not offered.

### Refusals

The planner returns at most one refusal, with a stable `code()` and a `message()` for the modeller:

| Code | When |
|---|---|
| `incomplete` | the publication is partial (parse recovery, unsupported syntax, non-convergence) |
| `unresolved` | the identity names nothing in this publication |
| `library` | the element is declared in a library document |
| `not-ownable` | the owner's kind cannot own a usage of the requested kind |
| `not-authored` | the value is inherited or implied, not written on this element |
| `ambiguous` | more than one authored site could carry the change, such as two `doc` blocks |
| `absent` | the element has no authored site of this kind, such as no `doc` |
| `referenced` | references outside the element would be left dangling by a delete |
| `invalid-name`, `collision` | as for rename; a short name is checked like a name |
| `wrong-end` | an end of a new relationship is not of the kind that end relates |
| `not-suggested`, `view-exists` | a view that does not fit its subject, or one that already exists |

The materializer adds `referenced` (removing a short name that references still spell),
`invalid-value` (a value that is not one expression, or documentation that
would close its comment) and `invalid-text` (the edited document would not parse). The host adds
`read-only` and `editor-refused`. A stale view or editor text is `ContentModified`, never a refusal.

### Materialization

`language_service::model_editing` spells a plan in the source the publication was built from,
through the same `WorkspaceSnapshot` as quick fixes. It refuses as stale if the editor's text of any
touched document differs from that source.

- A replacement changes only the anchored span. Comments and formatting around it are kept.
- A documentation body keeps its layout: a one-line body stays on its line, and a multi-line body
  keeps its comment margin. The prepared text drops that margin.
- A value must be exactly one expression. The syntax service parses it in a fixed probe
  declaration and accepts it only if the declaration holds one attribute whose value covers the
  whole text, so a value can never close the declaration or add a member.
- Every edited document is reparsed and must parse cleanly.

- An insertion goes last in the owner's braced body, found in the syntax outline
  (`ParsedSource::declaration_starting_at`). An owner written in the `;` form gets a braced body
  in place of its `;`, holding the new member. It takes the
  indentation of the body's members, through the same `source_edit` helper as the
  create-definition quick fix.
- An insertion after a sibling goes on the line after the sibling's declaration, at the
  indentation of the line the sibling starts on. A statement of several lines, such as a view,
  is indented line by line.
- A deletion removes the declaration's whole lines when nothing else is written on them, else the
  declaration and the blanks after it.

### Creating views

`edits().view_suggestions(subject)` names the standard views that fit an element, each with the
authored view that already shows it that way:

| Subject | `SuggestedView` | View |
|---|---|---|
| Package holding requirements | `RequirementsTable` | General View, `expose P::*`, `render Views::asElementTable` |
| Package holding requirements (`Spec42ViewRenderings` is bundled and admitted by default) | `SatisfactionMatrix` | Grid View, `expose P::**`, `render Spec42ViewRenderings::asSatisfactionMatrix` |
| Package | `PackageContents` | General View, `expose P::*` |
| Use case definition or usage | `UseCase` | General View, `expose U::**` |
| Part definition or usage | `PartInterconnection`, `PartStructure` | Interconnection View, `expose X`; General View, `expose X::**` |
| State definition or usage | `StateMachine` | State Transition View, `expose S` |
| Action definition or usage | `ActionFlow` | Action Flow View, `expose A` |

A view is equivalent when it is typed by the same standard view definition, renders the same
rendering (or none), and has an `expose` of the subject in the same form. Only standard SysML is
written; a definition or rendering the libraries do not declare is not suggested. A view of a
package goes beside the package, not into it: inside, `expose P::*` would make the view one of the
members it shows.

The editor offers each view as a `refactor.spec42.createView` code action on the subject's
declared name: **Create View** applies the `AddView` edit, then runs `spec42.diagram.showView` with
the new view's qualified name; **Open View** runs only that command. A diagram node's affordances
include `{ "kind": "createView", "node" }` where views fit its element, and the client requests the
same code action at the node's source. `spec42/viewSuggestions` (`{ projectUri }`) lists up to six
top-level elements, and members of top-level packages, that a view fits and none shows yet, with
the range of each one's name, for the Views panel of a model without authored views.

### View addressing and staleness

A request names the view handle and model digest of the product the modeller sees, and a view
address: `{ "kind": "name" | "shortName" | "documentation" | "delete", "row" }`,
`{ "kind": "featureValue", "row", "column" }`, `{ "kind": "addRow" }`, or
`{ "kind": "renameNode" | "deleteNode", "node" }` and
`{ "kind": "addUsage", "node", "usage": "part" | "port" | "attribute", "typedBy"? }` and
`{ "kind": "connect", "from", "to" }` for diagram nodes, where
`node` is the node's presentation key (`generator_api::diagram_nodes` maps it to the element), or
`{ "kind": "matrixCell", "row", "column" }` for a relationship matrix, whose rows and columns
index the rendered grid's. `generator_api::diagram_matrix` gives a matrix's rows, columns and
cells in semantic terms. The host maps a satisfaction matrix cell to `AddSatisfy` when the cell
shows nothing, and to `Delete` of the declaration when it shows one authored `satisfy`. Any other
cell, and any other matrix kind, is refused: toggling it has no single meaning.

A matrix that selects a relationship lists, on each axis, every exposed element that can take that
end: requirements at the requirement end, verification cases at a verification's source, and any
other exposed usage at a satisfaction's source, except the declarations of drawn relationships. An empty cell is then a relationship that could
be added. `generator_api` resolves it against the projection
of that publication. A table row carries the element it shows and, per custom cell, the one feature
the cell shows (`cell_features`). A digest that is not current gives `ContentModified`, and the
client refreshes the view. The workspace edit carries each document's editor version, so the editor
rejects an edit planned against text it no longer holds. A document no open editor holds gets no
version, as for rename.

A node's occurrence path (`generator_api::diagram_nodes`) is how a connection end is addressed:
the same port in two contexts is two ends. Affordances include `{ "kind": "connectFrom", "node" }`
for every node whose path ends at a connectable feature (`edits().connectable`); it is not an edit
itself, but tells the client which nodes the menu offers as ends.

### Editability

The view product is a read-only projection and does not say what is editable.
`spec42/modelEditAffordances` returns the view addresses the planner accepts, by running the same
planner without a value. The client offers only those.

### Protocol

`spec42/modelEdit` has two phases:

- **prepare** (no `value`): `{ "state": "ready", "text", "documentUri" }`, or a refusal.
- **apply** (with `value`): `{ "state": "applied" }` after the editor applied the workspace edit, or
  a refusal. An insertion that declares a named element adds
  `"created": { "qualifiedName", "location" }`, with the qualified name in the form view products
  carry.

### Feedback after an edit

Whether a new element appears in a view depends on the view's exposures and filters, which only
a publication containing the element can answer, so nothing predicts it. The client reports the
`created` element's place at once. When the refreshed product draws no node and no table row with
that qualified name, the client prepares `{ "kind": "exposeElement", "qualifiedName" }` and says
why: the view does not expose it (and **Expose in View** applies that target), the filters exclude
it, or a default view does not show it. **Show in Source** opens the `created` location.

A refusal is an LSP error with `data: { code, message }`.

## Rules carried from the milestone

- No edit is applied anywhere other than the place the plan names. An ambiguous target is refused.
- Rename from a view is the editor's rename: same validation, same collisions, same occurrences.
- Inserted and changed text is formatted. Comments around an edit are preserved.
- Undo is the editor's undo. The server keeps no edit history.
