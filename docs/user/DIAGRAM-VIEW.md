# Diagram views

The **Views** panel renders the views your model declares as SVG. It lives in the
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

### A model without views

A model that declares no view opens on suggestions: **Create a view of:** lists elements that
have no view yet, such as top-level packages and definitions, and a click declares a fitting
standard view of one and opens it. **Create View...** below does the same for any element.

If the model's views are all typed by view definitions Spec42 cannot draw, the panel says so,
and the dropdown lists those views with the reason.

### Creating a view of an element

Put the cursor in a package, part, state, action or use case and choose **Create View...** from
the editor's context menu. The cursor can be on the element's name, keyword or type, or anywhere
inside its body: Spec42 picks the innermost element a view fits, and the menu names it. The light
bulb offers the same on the line that declares the element. Spec42 offers the views that fit:

| Element | Views |
| --- | --- |
| Package that holds requirements | Requirements table; satisfaction matrix |
| Package | General View of its contents |
| Part definition or usage | Interconnection View; General View of its structure |
| State definition or usage, including `exhibit state` | State Transition View |
| Action definition or usage, including `perform action` | Action Flow View |
| Use case | General View of the use case with its actors and subject |

The new view is declared right after the element, named after it (`carConnections`,
`requirementsTable`), and opens in the Views panel. A view is a package member, so the view of an
element nested in a definition, such as `part power : Power;` inside `part def Drone`, is declared
after `Drone` in its package and exposes `Drone::power`. It is plain SysML that you can edit like any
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
| **General View** | Exposed elements with containment and the authored subclassification, subsetting, redefinition and typing between them. Packages and library packages are drawn as folders containing their owned members; a closed package lists its members. Anonymous required constraints display their authored expression. A requirement shows its text, and an action its documentation, in a `doc` compartment. The steps of a use case or action are joined by dashed arrows in the order they run. |
| **Interconnection View** | Nested parts, their ports on the node boundary, and connections as edges. Port tooltips show declared multiplicities. |
| **Action Flow View** | Actions and control nodes joined by ordered flows. Action inputs and outputs appear as small squares on the action boundary: inputs on the left, outputs on the right. A dotted line without an arrow is a binding: the two parameters are equal. An accept, send or assignment action without a name shows what it does (`accept Press`, `assign level := 0`), and a state among the steps is one box. A step's documentation is in its tooltip. |
| **State Transition View** | States and control nodes, with transitions labelled by their trigger, guard and effect. A state lists its entry, do and exit actions by name, or by what they do (`entry assign level := 0`). |
| **Sequence View** | Lifelines and the messages sent between them. A use case has its subject and actors as lifelines; its steps are not messages, so the view reports them as left out. |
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

## Diagrams are read-only

The Views panel draws the model; the SysML text is the one place you change it. Rename an element,
add a part or a `satisfy`, or declare a new view in the editor, and every view, table and matrix
that shows it refreshes once analysis of the changed text finishes. Views are laid out
automatically each time they are drawn.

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

### Reading a satisfaction matrix

A satisfaction matrix lists every exposed requirement as a row and every other exposed element as
a column. A filled cell is a `satisfy` of that requirement by that element; empty cells show what
is not yet claimed. To add or remove one, write or delete the `satisfy` in the text.
