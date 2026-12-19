# Projects and libraries

Spec42 bundles the SysML v2 standard library, the Elan8 domain libraries, and its own view
renderings for relationship matrices. For exact release pins, see [What's included](../reference/WHATS-INCLUDED.md).

## Standard library

The SysML v2 standard library is bundled with Spec42 — no separate installation needed. It provides base definitions like `Part`, `AttributeValue`, `ScalarValue`, SI units, and more.

The **Library** view in the Spec42 sidebar shows a dashboard for bundled libraries, configured custom paths, and Sysand dependency status.

You can:

- Search for symbols by name, package, or type.
- Browse indexed library content when you do not know the exact name yet.
- Open a symbol definition directly in the editor.
- Copy a qualified name or import statement from a result.
- Open details for the standard library and the bundled domain libraries.

## Domain libraries

Elan8 domain libraries extend the standard library with reusable vocabulary for domain and technical modeling (for example robotics, software, electronics, and communication). They are bundled and available automatically.

See the [Domain libraries](../reference/DOMAIN-LIBRARIES.md) reference for the bundled version and the KPAR package/file tree.

## View renderings

`Spec42ViewRenderings` holds the renderings Spec42 draws as relationship matrices, such as
`asSatisfactionMatrix`. Standard SysML has no matrix rendering, so these are a Spec42 extension:
they are bundled with Spec42, versioned with it, and always available, like
`StandardViewDefinitions`. See [requirement traceability matrices](DIAGRAM-VIEW.md#requirement-traceability-matrices).

## Custom libraries

You can add your own library paths in the **Library** section:

1. Click the **Manage custom library paths** button (gear icon) in the **Library** view.
2. Add the folder path containing your `.sysml` or `.kerml` library files.
3. The language server restarts and indexes the new library.

If a configured path is missing, the Library dashboard shows it as a warning so you can fix the path quickly.

## Project scope and Sysand dependencies

A `.project.json` identifies a model project and declares its dependencies through `usage`
resource identities and optional `versionConstraint` values. Nested manifest projects are separate
analysis scopes. The configured KerML/SysML standard-library baseline is always preserved; an
explicit standard-library usage constrains that baseline instead of selecting another copy.

A bare `versionConstraint` such as `2.0.0` is an exact version for a project dependency. For the
bundled standard library it is satisfied by a library of the same major version that is at least
as new, because a project cannot choose the bundled library and the OMG releases number it with
pre-release versions (the `2026-05` SysML libraries are `2.1.0-dev.20260501`). A pin on a newer
minor version or another major version, and any comparator such as `>=1.0.0, <2.0.0`, keeps its
strict meaning and reports a dependency mismatch.

Put project settings in `spec42.toml` at the project root (the editor workspace folder for a
manifestless project). Spec42 does not read `syside.toml`.

```toml
include = ["model/**", "library/**"]
exclude = ["**/scratch/**", "**/draft.sysml"]
# Optional: the installed environment, relative to this directory.
# sysand-dir = ".sysand"
# Extra library roots. Relative paths are resolved from this file, and may point outside
# the project. These are library roots, not an include whitelist.
library_paths = ["../shared-library/model"]
```

`include` and `exclude` use `/` separators and are relative to that directory. `*` matches within
one path component; `**` can cross directories. A pattern that leaves the project (`..`, or an
absolute path) is a configuration error. Exclusions win. An omitted `include` admits all model
files allowed by the existing filesystem ignore policy; `include = []` admits none. Only `.sysml`
and `.kerml` files are model sources. The installed environment is excluded from workspace sources.

`library_paths` entries must be existing directories. The CLI and the language server both admit
them as library roots, in addition to `--library-path` and `spec42.libraryPaths`. A root already
admitted is not loaded twice. Files under a library root keep library provenance when that root
also sits inside the workspace.

Source selection is shared by the CLI and VS Code; opening or changing an excluded file does not
add it to the editor's project publication. A check or export whose requested sources were all
excluded does not report a successful empty model. VS Code watches these project inputs and
rebuilds the project when they change, retaining included unsaved buffers and clearing excluded
diagnostics.

`sysand.toml` is not a source-scope manifest and arbitrary strings in it are never treated as
library paths.

[Sysand](https://github.com/sensmetry/sysand) can install the dependencies declared by a project.
Run dependency installation explicitly (for example, `sysand sync`) before analysis. Spec42 reads
`sysand-lock.toml` and the installed environment's `env.toml`; it never downloads packages or
invokes installation during analysis. No Sysand executable is required to read an existing install.

- Only dependencies requested by the owning manifest and their locked transitive closure are
  admitted. Unrelated installed projects are ignored.
- Exact resource identities and installed paths come from Sysand metadata, rather than directory
  names or project display names. Lock-selected versions must still satisfy the authored version
  constraints and override higher generic catalog candidates.
- Missing or ambiguous installations, changed project identities/usages, invalid paths, malformed
  metadata, and unsupported format versions are explicit project-admission errors.
- Editable paths are resolved relative to the environment's parent (the Sysand workspace root).
  Non-editable paths are relative to the
  environment and must remain inside it, including after symlink resolution.

The reader supports resource-form `.project.json` usages, Sysand lock versions `0.5`/`0.6`, and
installed-environment versions `0.1`/`0.2`. Other usage forms, including Sysand-specific typed index
and directory usages, are not yet supported by the KPAR project decoder and fail explicitly.

The **Library** panel shows Sysand availability and detected dependencies. **Refresh** restarts the
language server after dependencies are installed or updated. Manifest, lock, source configuration,
and environment metadata changes inside workspace folders are also watched automatically.
Use **Refresh** for an environment configured outside the editor workspace.
