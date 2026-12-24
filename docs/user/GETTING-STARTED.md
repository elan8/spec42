# Getting started

Spec42 is a language server, VS Code extension and command-line tool for SysML v2 and KerML. The
editor and the command line run the same analysis engine.

## Install the VS Code extension

Install the **Spec42** extension from the VS Code Marketplace.

Once installed, open a folder containing `.sysml` or `.kerml` files and the language server starts automatically.

## Install the command-line tool

The extension includes its own copy of the tool. To use `spec42` in a terminal or in CI:

1. Open [GitHub Releases](https://github.com/elan8/spec42/releases) and download the archive for
   your platform from the release you want: `spec42-<version>-linux-x64.tar.gz`,
   `spec42-<version>-darwin-x64.tar.gz`, `spec42-<version>-darwin-arm64.tar.gz` or
   `spec42-<version>-win32-x64.zip`.
   The Linux build runs on systems with glibc 2.35 or newer, such as Ubuntu 22.04 and Debian 12.
2. Extract it and put the `spec42` executable (`spec42.exe` on Windows) on your `PATH`.
3. Check the installation with `spec42 --version`. It should match the documentation version you
   are reading.

The [CLI reference](CLI-REFERENCE.md) describes every command.

For GitHub Actions, use the [Spec42 GitHub Action](GITHUB-ACTION.md) instead; it installs the
matching release for you.

## Your first model

The fastest way to get started is to open one of the built-in examples:

1. Open the **Spec42** tab in the left sidebar.
2. Under **Examples**, click **timer** (marked with a star — this is the recommended starting point).
3. The workspace opens with a complete SysML v2 model.

You can also create a new file with a `.sysml` extension and start writing:

```sysml
package MyFirstModel {

    part def Sensor {
        attribute name : String;
        port dataOut;
    }

    part def Controller {
        port dataIn;
    }

    part def System {
        part sensor : Sensor;
        part controller : Controller;
        connect sensor.dataOut to controller.dataIn;
    }
}
```

### Start a multi-file workspace from the CLI

If you use the Spec42 CLI, create a validated starter workspace with:

```bash
spec42 init my-model
```

`my-model` must be a new or empty directory. Spec42 never overwrites files during initialization and runs its normal semantic check before reporting success. The starter includes definitions, a baseline configuration, requirements, and a small domain-type library.

## Exploring your model

After opening a SysML workspace, the **Spec42** sidebar includes these sections.

- **Examples** for opening bundled sample workspaces.
- **Help** for quick reference links and the quick-reference panel.
- **Library** for searching the bundled standard/domain libraries and any custom libraries you add.
- **ModelApps** for installing and running apps such as Doc42. **Plans and trials**
  opens Elan8’s current offers and availability.

## Doc42

**ModelApps** installs and starts Doc42, which generates PDF documents from your model. Doc42 has
its own documentation, at <https://elan8.github.io/doc42-release/>, for installing it, licensing,
writing documents and previewing them. This guide covers only what Spec42 itself does.

Under **ModelApps → Elan8 API token**, choose **Check token…** to check the workstation's token
online, or **Enter token…** to verify and save a token for Elan8 tools on this workstation. Both
actions work before you install any Elan8 tool. Get a token from
[your Elan8 account](https://www.elan8.com/account?section=tokens).

## Opening the Views panel

The **Views** panel lives in the **secondary side bar** (right side of VS Code).

- Run **Spec42: Open Views** from the Command Palette, or
- Open **View → Secondary Side Bar** and select **Views**.

Once open, pick an authored view from the toolbar dropdown to render your model as a diagram. It
regenerates on its own as the model changes. See the [Views panel guide](DIAGRAM-VIEW.md) for the
toolbar and export options.

## Inspecting elements

The **Feature Inspector** also lives in the secondary side bar alongside the Views panel.

- Place the cursor on a SysML/KerML keyword, element, reference, value, or unit.
- The inspector follows the current selection and shows resolved semantics, relationships, source location, and language help.
- Clicking a node in the Views panel pins the inspector to that element until you resume following the cursor.

## Next steps

- [Browse the examples](EXAMPLES.md) to see what Spec42 can do.
- [Learn about diagram views](DIAGRAM-VIEW.md) for rendering authored views.
- [Learn the Feature Inspector](FEATURE-INSPECTOR.md) for resolved semantic details.
- [Set up projects and libraries](LIBRARIES.md) for standard, domain, custom, and Sysand-backed content.
- Learn SysML v2 language patterns from the [OMG SysML v2 specification](https://www.omg.org/spec/SysML/2.0/) or the in-editor **SysML v2 Quick Reference** (Spec42 sidebar → Help).
- [What's included](../reference/WHATS-INCLUDED.md) for Spec42 and bundled library versions.
