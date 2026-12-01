# Diagram views

The **Views** panel renders views authored in your model as SVG. It lives in the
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
Pick one and the view regenerates in place. If the model authors no views, the panel shows an
empty state with a hint.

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
| **General View** | Exposed elements with containment and the authored subclassification, subsetting, redefinition and typing between them. Anonymous required constraints display their authored expression. |
| **Interconnection View** | Nested parts, their ports on the node boundary, and connections as edges. Port tooltips show declared multiplicities. |
| **Action Flow View** | Actions and control nodes joined by ordered flows. Action inputs and outputs appear as small squares on the action boundary: inputs on the left, outputs on the right. |
| **State Transition View** | States and control nodes, with transitions labelled by their trigger, guard and effect. |
| **Sequence View** | Lifelines and the messages sent between them. |
| **Browser View** | The ownership tree of the exposed scope, collapsible. |
| **Grid View** | Rows, columns and cells built from exposed elements and their relationships. |
| **Geometry View** | Partial: only 2D shapes with authored coordinates. Other exposed elements are reported as incomplete. |

Where a view cannot be drawn completely, the panel reports the reason instead of guessing. Coverage
per release is tracked in the [conformance matrix](../reference/CONFORMANCE-MATRIX.md), and how
each drawn symbol compares with the specification's notation in the
[diagram notation assessment](../reference/DIAGRAM-NOTATION-ASSESSMENT.md).

## Editing requirements in an element table

In an element table with a Documentation column, use **Edit documentation** to revise an
existing documentation block on a workspace requirement. The edit applies in VS Code as a
normal text change, so the file can be reviewed and saved from the editor. If the requirement
has multiple documentation blocks, choose the intended block directly in the source.

Use **Edit attribute value** when a custom column selects a single attribute owned by that
requirement and its value is written as `= true`, `= false`, or `=` followed by a nonnegative
integer. The edit replaces the literal in the source and the table refreshes after analysis.

## Requirement traceability matrices

Add the repository's `libraries/diagram-renderings` directory as a custom library path.
In a Grid view, expose the requirements and the related elements, then select a rendering
from `Spec42ViewRenderings`.

| Rendering | Rows | Columns |
| --- | --- | --- |
| `asSatisfactionMatrix` | Requirements | Satisfying features |
| `asVerificationMatrix` | Requirements | Verification cases |
| `asDerivationMatrix` | Original requirements | Derived requirements |

You can define a custom rendering by specializing `asRelationshipMatrix`, one of
`satisfactionLinks`, `verificationLinks`, or `derivationLinks`, and either `sourceRows`
or `targetRows`. See [custom library paths](LIBRARIES.md#custom-libraries).
