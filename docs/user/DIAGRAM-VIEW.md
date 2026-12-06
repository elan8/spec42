# Diagram views

The **Views** panel renders the views of your model as SVG: the views it authors, and a
default view of every file. It lives in the
**secondary side bar** (right side of VS Code), in the **Spec42** container next to the
[Feature Inspector](FEATURE-INSPECTOR.md).

Views are projected from the same immutable analysis publication the editor and CI use,
then laid out and drawn by the native renderer. The diagram is a
presentation of the resolved model — never a second place to define semantics.

## Opening the view

- Run **Spec42: Open Views** from the Command Palette, or
- Open the secondary side bar (**View → Secondary Side Bar**) and select **Views**.

If the secondary side bar is not visible, `Spec42: Open Views` reveals it and focuses the view.

## Choosing a view to render

Authored diagram views come from `view def` / `view` usages typed by a standard view definition
(for example `GeneralView`, `InterconnectionView`) with `expose` clauses that name the model
elements to include.

The toolbar dropdown lists every authored view in the model, grouped by their owning namespace, with namespace groups and view names sorted alphabetically.
The selected view kind appears separately; duplicate names include a kind suffix.
Pick one and the view regenerates in place.

### Default views

Every file also has a **default view**, listed under **Default views** after the authored
views as `General View · <file>`. It is a General View of the file's named top-level
elements, such as its packages and top-level definitions, drawn closed so you can open them
one at a time. It shows exactly what this authored view would:

```sysml
view overview : StandardViewDefinitions::GeneralView {
    expose Vehicle;
    expose Trailer;
}
```

A file that authors no view opens on its default view, so a model can be drawn before you
write a view. A file with authored views opens on one of them.

To keep and refine a default view, select it and choose **Add View to Model**. Spec42 appends
the equivalent `view` declaration to the end of the file, named `overview` (or `overview2`,
and so on, if that name is taken). It is then an authored view like any other: the text stays
the only place a view is defined.

The panel shows an empty state only when the model declares no view and has no named
top-level element to draw.

### Creating a view of an element

Put the cursor on the name of a package, part, state, action or use case and choose
**Create View...** from the editor's context menu, or from the light bulb. Right-click an element
in a diagram for the same menu. Spec42 offers the views that fit the element:

| Element | Views |
| --- | --- |
| Package that holds requirements | Requirements table; a satisfaction matrix when `Spec42ViewRenderings` is one of your libraries |
| Package | General View of its contents |
| Part definition or usage | Interconnection View; General View of its structure |
| State definition or usage | State Transition View |
| Action definition or usage | Action Flow View |
| Use case | General View of the use case with its actors and subject |

The new view is declared right after the element, named after it (`carConnections`,
`requirementsTable`), and opens in the Views panel. It is plain SysML that you can edit like any
other view. Where a view already shows the element that way, **Open View** opens it instead.

A model that declares no view yet lists a few of its main elements above the drawing. Choose one
to create a view of it.

### Views that cannot be drawn

A view is drawn as the standard view definition that types it, directly or through
specialization. A view typed only by a view definition of your own that specializes none of
them, such as `view def TreeView;`, has no view kind to draw it. The dropdown lists it, disabled,
under **Views that cannot be drawn**; its tooltip names the definition that types it. Type it by
a standard view definition, or make your definition specialize one
(`view def PartsTreeView :> GeneralView;`), to draw it. `spec42 diagram` lists such views as
`not-drawable` with the same reason.

## Staying in sync

The view re-generates on its own whenever the model changes — there is no manual refresh button.
The language server emits a notification after each workspace publication rebuild and the view
reconciles against it. A backoff reconcile loop runs whenever the view is visible and its render
does not match the current publication, so a slow index, a missed notification, a language-server
restart, or a stalled webview all recover with no user action.

## Toolbar

| Button | Action |
| --- | --- |
| **Add View to Model** | Shown for a default view: append its `view` declaration to the file. |
| **Go to definition** | Open the selected view declaration in the editor. |
| **Home** | Fit and center the whole diagram. |
| **JSON** | Copy the diagram product to the clipboard. |
| **SVG** | Export the current diagram as a standalone SVG file. |
| **PNG** | Export the current view as a PNG. |
| **Transparent export** | Export SVG/PNG without a canvas background; keep element fills. |

The viewer canvas blends into the VS Code editor theme. `SVG` and `PNG` export use a light
palette and a white canvas by default, so files remain readable outside the webview.
Enable **Transparent export** to omit only the canvas background. SysML view frames and
element fills remain visible.

The selected view and viewport are retained on refresh when the view survives in the catalog.
**Home** resets the viewport to fit. Switching to a different view starts with a fitted viewport.

## Working with the Feature Inspector

The Views panel is paired with the [Feature Inspector](FEATURE-INSPECTOR.md) in the same
container. Clicking a diagram node pins the inspector to that element; it then shows resolved
types, specialization / subsetting / redefinition, inherited features, relationships, values, and
source location. Use **Resume following cursor** in the inspector to go back to live editor
selection.

## View kinds

A view's kind comes from the standard view definition that types it. Spec42 renders all of the
standard SysML view kinds:

| View kind | Shows |
| --- | --- |
| **General View** | Exposed elements with containment and the authored subclassification, subsetting, redefinition and typing between them. Packages and library packages are drawn as folders containing their owned members; a closed package lists its members. Anonymous required constraints display their authored expression. |
| **Interconnection View** | Nested parts, their ports on the node boundary, and connections as edges. Port tooltips show declared multiplicities. |
| **Action Flow View** | Actions and control nodes joined by ordered flows. Action inputs and outputs appear as small squares on the action boundary: inputs on the left, outputs on the right. |
| **State Transition View** | States and control nodes, with transitions labelled by their trigger, guard and effect. |
| **Sequence View** | Lifelines and the messages sent between them. |
| **Browser View** | The ownership tree of the exposed scope, collapsible. |
| **Grid View** | Rows, columns and cells built from exposed elements and their relationships. |
| **Geometry View** | Partial: only 2D shapes with authored coordinates. Other exposed elements are reported as incomplete. |

### Use cases in a General View

Spec42 uses the shorthand notation in SysML v2 Table 23 and §8.2.3.25. Definitions use square-cornered boxes and usages use rounded boxes. An actor appears as a stick figure and a subject appears in a separate box labelled `subject`. Plain lines join the parameters to the case. A solid line with an open arrowhead labelled `«include»` points from the including case to the included case. A case can appear on its own when the view shows neither a subject nor actors.

The view's exposes and filters determine which nodes appear. A parameter line or include arrow appears only when the view shows both ends. The [ticket-machine model](https://github.com/elan8/spec42/blob/main/tests/fixtures/use_case_general_view.sysml) contains two General Views you can compare. [OMG SysML v2, Part 1](https://www.omg.org/spec/SysML/2.0/Language/PDF)

Where a view cannot be drawn completely, the panel reports the reason instead of guessing. Coverage
per release is tracked in the [conformance matrix](../reference/CONFORMANCE-MATRIX.md), and how
each drawn symbol compares with the specification's notation in the
[diagram notation assessment](../reference/DIAGRAM-NOTATION-ASSESSMENT.md).

## Editing from a diagram

Right-click an element in a General or Interconnection view to change the model from the diagram.
The menu shows only the edits the language server accepts for that element:

- **Rename...** renames the element and every reference to it, like **Rename Symbol**.
- **Add Part...**, **Add Port...** and **Add Attribute...** add a usage with the name you enter
  as the last member of the element. Then choose its type from the definitions that fit, in the
  workspace and libraries, or **No type**: `part front : Wheel;`. The type is written the way it
  resolves from that place, with its full qualified name where a shorter one would be ambiguous. An element written as `part def Engine;` gets a body.
  A port can be added only to an element that can own one, such as a part or port definition.
- **Connect to...** on a port or part asks for the other end, from the ports and parts the view
  shows, and adds `connect engine.output to gearbox.input;` to the element both ends are inside,
  as drawn. A `part drive : Drive;` gets a body for it. When the model has interface definitions,
  you choose between a plain connection and an interface usage typed by one of them:
  `interface : ShaftLink connect engine.output to gearbox.input;`.
- Right-click a drawn connection, `satisfy` or other relationship that is declared on its own and
  choose **Delete Connection...** to remove that declaration.
- **Delete...** removes the element's declaration after you confirm. It is refused while
  another element still refers to it.

Each edit is a normal text change in the editor, so undo reverts it, and the diagram refreshes
once analysis of the changed text finishes.

The status bar says where a new element was added. A view shows only what it exposes, so a new
element can be missing from it after the refresh. Spec42 then tells you why: the view does not
expose it, its filters exclude it, or the view is a default view. **Expose in View** adds an
`expose` for the element to the view's declaration, and **Show in Source** opens the new element.

## Arranging a diagram

Drag elements of a General, Interconnection, Action Flow or State Transition View to arrange it. A moved element takes the
elements drawn inside it along, and the lines to it are drawn again. In an Interconnection View a
part's ports move with it, and connectors leave each port straight out of its side (into the part
when they connect to something inside it). In an Action Flow View, flows between parameters keep
running from one parameter's box to the other's. Initial and final nodes of a state machine keep
their automatic place. Everything you did not move keeps its automatic place,
so elements added to the model later still find a place. **Reset Layout** in the view's toolbar
menu returns the view to automatic layout.

The layout is saved in `.spec42/layout/` at the root of the project, in a file named after the
model file that declares the view, so it can be committed and reviewed with the model. Without a
`.project.json`, the workspace folder is the root and Spec42 asks once before saving there. For a
file opened outside any folder, the layout lasts until the window is closed.

## Editing from an element table

An element table can change the model it shows. Every edit is a normal text change in VS Code:
undo reverts it, and the file is reviewed and saved from the editor. The table refreshes once
analysis of the changed text finishes. The view shows only the actions the language server
accepts for that table.

- **Rename** renames an element, exactly like **Rename Symbol** in the editor: every reference
  changes too, and a name already used in the same namespace is refused.
- **Edit identifier** changes, adds or removes an element's short name (`<R1>`). References
  written with the old short name change too. Leave the field empty to remove it.
- **Edit documentation** replaces the text of an element's documentation block. An element with
  several documentation blocks is edited in the source.
- **Edit value** replaces the value of the attribute a custom column shows, when that value is
  written on the row's own element (`attribute limit = 21;`). Enter any SysML expression, such as
  `24`, `true` or `2 * span`. A value inherited from a definition is edited where it is declared.

- **Add requirement** adds `requirement <name>;` at the end of the package the table exposes
  with `expose Package::*`. A table that exposes named elements only, or the members of several
  namespaces, offers no add.
- **Delete** removes an element's declaration after you confirm. It is refused while another
  element still refers to it, for example a `satisfy` or an `expose` naming it.

Edits are refused, with a reason, when the model has errors, when the element is in a library,
or when the text would not be valid SysML.

## Requirement traceability matrices

The matrix renderings ship with Spec42 in the `Spec42ViewRenderings` library, so no library
path or import is needed. In a Grid view, expose the requirements and the related elements,
then select a rendering from `Spec42ViewRenderings`, or let **Create View** on a package of
requirements write the satisfaction matrix for you.

| Rendering | Rows | Columns |
| --- | --- | --- |
| `asSatisfactionMatrix` | Requirements | Satisfying features |
| `asVerificationMatrix` | Requirements | Verification cases |
| `asDerivationMatrix` | Original requirements | Derived requirements |

You can define a custom rendering by specializing `asRelationshipMatrix`, one of
`satisfactionLinks`, `verificationLinks`, or `derivationLinks`, and either `sourceRows`
or `targetRows` in a library of your own. See [custom library paths](LIBRARIES.md#custom-libraries).

### Editing a satisfaction matrix

A satisfaction matrix lists every exposed requirement as a row and every other exposed element as
a column, so empty cells show what could be satisfied. Double-click a cell to toggle it:

- An empty cell adds `satisfy <requirement> by <element>;` to the nearest package that contains
  both, as a normal text change you can undo.
- A cell with a `satisfy` written in the model removes that declaration.

A cell whose relationship is inherited or implied, or a `not satisfy`, is edited in the source.
