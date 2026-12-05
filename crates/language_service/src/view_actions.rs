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

/// The view actions for the element declared at `position`: nothing unless the cursor is on a
/// declaration's name, in a document the publication was built from.
pub fn view_actions(
    workspace: &impl WorkspaceSnapshot,
    document_path: &str,
    position: TextPosition,
) -> Vec<ViewAction> {
    let Some(uri) = workspace.resolve_uri_for_path(document_path) else {
        return Vec::new();
    };
    let Some(model) = workspace.published_model() else {
        return Vec::new();
    };
    let QueryAnswer::Resolved(target) = model.navigation().target_at(uri.as_str(), position).answer
    else {
        return Vec::new();
    };
    let on_declaration = model.document_identity(target.location.document) == Some(uri.as_str())
        && target.location.range.start <= position
        && position <= target.location.range.end;
    if !on_declaration {
        return Vec::new();
    }
    subject_view_actions(workspace, target.symbol)
}

/// The view actions for `subject`, as a diagram node's menu offers them.
pub fn subject_view_actions(
    workspace: &impl WorkspaceSnapshot,
    subject: SymbolId,
) -> Vec<ViewAction> {
    let Some(model) = workspace.published_model() else {
        return Vec::new();
    };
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
                    title: format!("Create View: {}", suggestion.view.label()),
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
