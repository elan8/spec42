<p align="center">
  <img src="https://raw.githubusercontent.com/elan8/spec42/HEAD/vscode/media/screenshot.png" alt="Spec42 in VS Code: a SysML v2 model, its interconnection view and the Feature Inspector" />
</p>

# Spec42 – SysML v2 Editor & Diagrams

Write [SysML v2](https://www.omg.org/sysml/sysmlv2/) and KerML models as text, see them as standard
diagrams, and check them with the same engine in the editor, the command line and CI. Free, open
source (MIT) and fully local.

## Why Spec42

- **Follows the OMG standard.** Spec42 implements the SysML v2 and KerML textual notation and the
  eight standard view kinds. The official OMG standard library (2026-04) is bundled, and Spec42 is
  tested on the release's example models.
- **One engine everywhere.** The `spec42` command line tool and the GitHub Action run the same analysis as the
  editor, so a model that is clean in VS Code is clean in CI.
- **Fast and local.** A native language server: no Java, no cloud service and no account. Your
  models never leave your machine.
- **Explains what it finds.** Diagnostics carry stable codes you can look up, and the Feature
  Inspector shows the resolved type, inheritance, relationships and values of any element.

## Diagrams

The **Views** panel draws the views declared in your model, with the standard SysML v2 notation.
A file without views opens on a default General View of its packages and definitions, and
**Add View to Model** turns it into a `view` declaration you can refine. Export any view as SVG
or PNG.

| Interconnection View | State Transition View |
| --- | --- |
| [![Interconnection view of a drone: parts, ports and typed connections](https://raw.githubusercontent.com/elan8/spec42/HEAD/vscode/media/marketplace/interconnection-view.png)](https://raw.githubusercontent.com/elan8/spec42/HEAD/vscode/media/marketplace/interconnection-view.png) | [![State transition view of a traffic-light controller with a composite state](https://raw.githubusercontent.com/elan8/spec42/HEAD/vscode/media/marketplace/state-transition-view.png)](https://raw.githubusercontent.com/elan8/spec42/HEAD/vscode/media/marketplace/state-transition-view.png) |
| **Sequence View** | **Action Flow View** |
| [![Sequence view of a web shop checkout](https://raw.githubusercontent.com/elan8/spec42/HEAD/vscode/media/marketplace/sequence-view.png)](https://raw.githubusercontent.com/elan8/spec42/HEAD/vscode/media/marketplace/sequence-view.png) | [![Action flow view of a checkout pipeline with parameters](https://raw.githubusercontent.com/elan8/spec42/HEAD/vscode/media/marketplace/action-flow-view.png)](https://raw.githubusercontent.com/elan8/spec42/HEAD/vscode/media/marketplace/action-flow-view.png) |

| View | Shows |
| --- | --- |
| General View | Definitions, usages and their relationships, with expandable compartments. |
| Interconnection View | Parts, ports and connectors, coloured by port type. |
| Action Flow View | Actions, successions, control nodes and parameters. |
| State Transition View | States, nested states and transitions with triggers, guards and effects. |
| Sequence View | Lifelines and messages in authored order. |
| Browser View | The membership tree of the exposed elements. |
| Grid View | Relationships between exposed elements as a matrix. |
| Geometry View | Spatial items (partial while authored geometry and 3D catch up). |

To add a view, declare it in the model, for example
`view structure : GeneralView { expose MyPackage::**; }`. The bundled examples already declare
several views each.

## Editing

| Feature | What it does |
| --- | --- |
| Live diagnostics | Syntax and semantic errors as you type, across all files in the workspace. |
| Completion and import fixes | Names from your model and the libraries. Accepting one adds the missing import; **Add all unambiguous missing imports** fixes a whole file. |
| Navigation | Go to definition, find references, rename, document symbols and hierarchy. |
| Hover and Feature Inspector | Documentation, resolved types, inherited features, relationships and values. |
| Formatting and highlighting | A formatter for SysML v2 and KerML, and semantic highlighting. |
| Snippets | Templates for common definitions and usages, offered in completion. |
| Libraries | The OMG standard library plus searchable Elan8 domain libraries, browsable in the Spec42 sidebar. |

## Beyond the editor

- **CLI and CI.** `spec42 check` validates a workspace and `spec42 diagram` renders any view to SVG.
  A GitHub Action runs the same checks on pull requests.
- **AI assistants.** Built-in Copilot tools let an assistant check the model, export its structure
  and explain diagnostics, using the same engine.
- **ModelApps.** The **ModelApps** section of the Spec42 sidebar installs Doc42, which generates PDFs
  from document definitions in your model. Doc42 is a paid Elan8 app with a free trial; everything
  else in Spec42 is free.

## Get started

1. Install **Spec42 – SysML v2 Editor & Diagrams**.
2. Open a `.sysml` or `.kerml` file, or open the starred **timer** example from the Spec42 sidebar.
3. Run **Spec42: Open Views** to see its diagrams, and click an element to inspect it.

Full walkthrough: [Getting Started](https://github.com/elan8/spec42/blob/HEAD/docs/user/GETTING-STARTED.md).

## Learn more

- [User documentation](https://github.com/elan8/spec42/blob/HEAD/docs/README.md)
- [Diagram views](https://github.com/elan8/spec42/blob/HEAD/docs/user/DIAGRAM-VIEW.md)
- [Feature Inspector](https://github.com/elan8/spec42/blob/HEAD/docs/user/FEATURE-INSPECTOR.md)
- [Libraries](https://github.com/elan8/spec42/blob/HEAD/docs/user/LIBRARIES.md)
- [CLI reference](https://github.com/elan8/spec42/blob/HEAD/docs/user/CLI-REFERENCE.md) and [GitHub Action](https://github.com/elan8/spec42/blob/HEAD/docs/user/GITHUB-ACTION.md)
- [AI assistants](https://github.com/elan8/spec42/blob/HEAD/docs/user/AI-ASSISTANTS.md)
- [Troubleshooting](https://github.com/elan8/spec42/blob/HEAD/docs/user/TROUBLESHOOTING.md)
- [Source, releases](https://github.com/elan8/spec42) and [issues](https://github.com/elan8/spec42/issues)
