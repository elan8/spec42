import * as vscode from "vscode";

/** The server's refactoring that declares a view of the element at the cursor, or opens one. */
export const CREATE_VIEW_KIND = "refactor.spec42.createView";

/**
 * Offer the views that fit the element declared at `position`, and create or open the one
 * chosen. The server answers with Create View refactorings; creating applies the edit and then
 * runs the action's command, which shows the new view.
 */
export async function createViewAt(uri: vscode.Uri, position: vscode.Position): Promise<void> {
  // The server offers edits for a document an editor holds; a document just opened is offered
  // them once its publication has caught up.
  await vscode.workspace.openTextDocument(uri);
  let actions: vscode.CodeAction[] = [];
  for (let attempt = 0; attempt < 12 && actions.length === 0; attempt++) {
    if (attempt > 0) await new Promise<void>((resolve) => setTimeout(resolve, 250));
    const found = await vscode.commands.executeCommand<vscode.CodeAction[]>(
      "vscode.executeCodeActionProvider", uri, new vscode.Range(position, position), CREATE_VIEW_KIND,
    );
    actions = (found ?? []).filter((action) => action.kind?.value === CREATE_VIEW_KIND);
  }
  if (actions.length === 0) {
    await vscode.window.showInformationMessage(
      "No standard view fits the element at the cursor. Put the cursor in a package, part, state, action or use case.");
    return;
  }
  const choice = actions.length === 1 ? actions[0] : (await vscode.window.showQuickPick(
    actions.map((action) => ({ label: action.title, action })),
    { title: "Create View", placeHolder: "Choose a view of this element" },
  ))?.action;
  if (!choice) return;
  if (choice.edit && !await vscode.workspace.applyEdit(choice.edit)) {
    await vscode.window.showWarningMessage("The view could not be added: the document changed meanwhile.");
    return;
  }
  if (choice.command) {
    await vscode.commands.executeCommand(choice.command.command, ...(choice.command.arguments ?? []));
  }
}

/** Editor context menu: Create View for the element declared at the cursor. */
export async function createViewInEditor(): Promise<void> {
  const editor = vscode.window.activeTextEditor;
  if (!editor) return;
  await createViewAt(editor.document.uri, editor.selection.active);
}
