//! The views an editor offers for the element declared at the cursor: create one that fits, or
//! open the one that already shows the element that way.
//!
//! Which views fit, and whether one exists, is the model's answer
//! (`edits().view_suggestions`); creating one is an `AddView` model edit, so it is placed,
//! named and refused exactly as from a diagram.

use sysml_query::resolved_slice::{EditTarget, QueryAnswer, SymbolId, TextPosition};
use url::Url;

use crate::model_editing::{model_edit, ModelEdit};
use crate::workspace::WorkspaceSnapshot;

/// One view action for an element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewAction {
    /// Declare a view that fits the element; `edit.created` names it.
    Create { title: String, edit: Box<ModelEdit> },
    /// Open the authored view that already shows the element that way.
    Open {
        title: String,
        /// The view's qualified name, as the view catalog carries it.
        view: String,
    },
}

/// Where Create View looks for its subject around the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewSubjectAt {
    /// The element declared on the cursor's line: its keyword, name or type. The light bulb asks
    /// on every cursor move, so it stays quiet inside bodies.
    DeclarationLine,
    /// The innermost element around the cursor that a view fits, as **Create View...** asks.
    Inside,
}

/// The view actions for the element at `position`, in a document the publication was built from:
/// the element whose name is under the cursor, else the innermost element `at` reaches that some
/// view fits.
pub fn view_actions(
    workspace: &impl WorkspaceSnapshot,
    document_path: &str,
    position: TextPosition,
    at: ViewSubjectAt,
) -> Vec<ViewAction> {
    let Some(uri) = workspace.resolve_uri_for_path(document_path) else {
        return Vec::new();
    };
    let Some(model) = workspace.published_model() else {
        return Vec::new();
    };
    let fits = |subject: SymbolId| !model.edits().view_suggestions(subject).is_empty();
    if let QueryAnswer::Resolved(target) =
        model.navigation().target_at(uri.as_str(), position).answer
    {
        let on_name = model.document_identity(target.location.document) == Some(uri.as_str())
            && target.location.range.start <= position
            && position <= target.location.range.end;
        if on_name && fits(target.symbol) {
            return subject_view_actions(workspace, target.symbol);
        }
    }
    let QueryAnswer::Resolved(symbols) = model.inspection().document_symbols(uri.as_str()).answer
    else {
        return Vec::new();
    };
    let mut around = symbols
        .iter()
        .filter(|symbol| {
            let range = symbol.declaration_range;
            range.start <= position
                && position <= range.end
                && (at == ViewSubjectAt::Inside || range.start.line == position.line)
        })
        .collect::<Vec<_>>();
    // Innermost first: the one that starts last; of two starting together, the one ending first.
    around.sort_by(|a, b| {
        b.declaration_range
            .start
            .cmp(&a.declaration_range.start)
            .then(a.declaration_range.end.cmp(&b.declaration_range.end))
    });
    around
        .into_iter()
        .map(|symbol| symbol.identity)
        .find(|subject| fits(*subject))
        .map(|subject| subject_view_actions(workspace, subject))
        .unwrap_or_default()
}

/// The view actions for `subject`, as a diagram node's menu offers them.
pub fn subject_view_actions(
    workspace: &impl WorkspaceSnapshot,
    subject: SymbolId,
) -> Vec<ViewAction> {
    let Some(model) = workspace.published_model() else {
        return Vec::new();
    };
    let name = model.symbol_name(subject).unwrap_or("the element");
    model
        .edits()
        .view_suggestions(subject)
        .iter()
        .filter_map(|suggestion| match suggestion.existing {
            Some(existing) => Some(ViewAction::Open {
                title: format!("Open View: {}", model.qualified_name(existing)?),
                view: model.qualified_name(existing)?.to_owned(),
            }),
            None => {
                let edit = model_edit(
                    workspace,
                    EditTarget::AddView {
                        subject,
                        view: suggestion.view,
                    },
                    Some(""),
                )
                .ok()?;
                Some(ViewAction::Create {
                    title: format!("Create View of {name}: {}", suggestion.view.label()),
                    edit: Box::new(edit),
                })
            }
        })
        .collect()
}

/// An element to suggest views of, where a model has none yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuggestedSubject {
    pub name: String,
    /// The document and range of the element's declared name: where Create View is offered.
    pub uri: Url,
    pub range: sysml_query::resolved_slice::TextRange,
    /// The views that fit it and none shows yet, as Create View names them.
    pub views: Vec<&'static str>,
}

/// Up to `limit` top-level elements, and members of top-level packages, to suggest views of.
pub fn suggested_subjects(
    workspace: &impl WorkspaceSnapshot,
    limit: usize,
) -> Vec<SuggestedSubject> {
    let Some(model) = workspace.published_model() else {
        return Vec::new();
    };
    model
        .edits()
        .suggested_view_subjects(limit)
        .iter()
        .filter_map(|(subject, location)| {
            let identity = model.document_identity(location.document)?;
            let uri = workspace
                .resolve_uri_for_path(identity)
                .or_else(|| Url::parse(identity).ok())?;
            Some(SuggestedSubject {
                name: model.symbol_name(*subject)?.to_owned(),
                uri: workspace.normalize_uri(&uri),
                range: location.range,
                views: model
                    .edits()
                    .view_suggestions(*subject)
                    .iter()
                    .filter(|suggestion| suggestion.existing.is_none())
                    .map(|suggestion| suggestion.view.label())
                    .collect(),
            })
        })
        .collect()
}
