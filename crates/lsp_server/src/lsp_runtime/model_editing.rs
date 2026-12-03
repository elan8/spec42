//! `spec42/modelEdit` and `spec42/modelEditAffordances`: edits requested from a rendered view.
//!
//! The host maps a view address to an [`EditTarget`] through the generator model the view was
//! projected from, asks the language service to plan and materialize it, and applies the result
//! as one versioned workspace edit. It decides nothing about what is editable: that is the
//! planner's answer, and the affordances request asks the same planner.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::json;
use sysml_query::resolved_slice::{DiagramTableRow, EditTarget, SymbolId};
use tower_lsp::jsonrpc::{Error, ErrorCode, Result};
use tower_lsp::lsp_types::{
    DocumentChanges, OneOf, OptionalVersionedTextDocumentIdentifier, TextDocumentEdit, TextEdit,
    Url, WorkspaceEdit,
};

use super::{require_current_analysis, Backend};
use crate::common::{text_span::to_lsp_range, util};
use crate::session::snapshot::ServerStateSnapshot;
use crate::session::ServerState;

/// What in a rendered view an edit addresses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(super) enum ViewEditTarget {
    /// The name of the element on a table row.
    Name { row: usize },
    /// The short name (identifier) of the element on a table row.
    ShortName { row: usize },
    /// The documentation of the element on a table row.
    Documentation { row: usize },
    /// A new row: a requirement in the namespace the view exposes.
    AddRow,
    /// The element on a table row, deleted.
    Delete { row: usize },
    /// The value of the feature a table cell shows.
    FeatureValue { row: usize, column: usize },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ViewAddress {
    project_uri: Url,
    model_digest: String,
    view_handle: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ModelEditParams {
    #[serde(flatten)]
    view: ViewAddress,
    target: ViewEditTarget,
    /// Omit to prepare: the current authored text, or a refusal.
    value: Option<String>,
}

#[derive(Serialize)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(super) enum ModelEditResult {
    Ready { text: String, document_uri: Url },
    Applied,
}

#[derive(Serialize)]
pub(super) struct ModelEditAffordances {
    targets: Vec<ViewEditTarget>,
}

impl Backend {
    pub(super) async fn spec42_model_edit(
        &self,
        params: ModelEditParams,
    ) -> Result<ModelEditResult> {
        let (state, view, rows) = self.view_rows(&params.view).await?;
        let target = edit_target(view, &rows, params.target)?;
        let snapshot = ServerStateSnapshot::new(&state, false);
        let edit =
            language_service::model_editing::model_edit(&snapshot, target, params.value.as_deref())
                .map_err(edit_error)?;
        if params.value.is_none() {
            return Ok(ModelEditResult::Ready {
                text: edit.current,
                document_uri: edit.document,
            });
        }
        if edit.edits.is_empty() {
            return Ok(ModelEditResult::Applied);
        }
        if !self
            .runtime_config
            .get()
            .is_some_and(|config| config.versioned_document_changes)
        {
            return Err(Error::invalid_params(
                "The editor does not support versioned document edits.",
            ));
        }
        let mut documents = BTreeMap::<String, (Url, Vec<TextEdit>)>::new();
        for edit in edit.edits {
            let uri =
                language_service::WorkspaceSnapshot::resolve_uri_for_path(&snapshot, &edit.path)
                    .ok_or_else(Error::content_modified)?;
            let entry = state.index.get(&uri).ok_or_else(Error::content_modified)?;
            if uri.scheme() != "file" || util::uri_under_any_library(&uri, &state.library_paths) {
                return Err(refusal(
                    "read-only",
                    "The edit would change a read-only file.",
                ));
            }
            // The plan is spelled against the publication's normalized text; its line breaks take
            // the document's own ending, so an edit to a CRLF file does not mix endings.
            let line_ending = entry.document.line_ending().as_str();
            let new_text = if line_ending == "\n" {
                edit.replacement
            } else {
                edit.replacement.replace('\n', line_ending)
            };
            documents
                .entry(uri.to_string())
                .or_insert_with(|| (uri.clone(), Vec::new()))
                .1
                .push(TextEdit {
                    range: to_lsp_range(edit.range),
                    new_text,
                });
        }
        let document_changes = documents
            .into_values()
            .map(|(uri, edits)| TextDocumentEdit {
                text_document: OptionalVersionedTextDocumentIdentifier {
                    version: state
                        .index
                        .get(&uri)
                        .and_then(|entry| entry.editor_version()),
                    uri,
                },
                edits: edits.into_iter().map(OneOf::Left).collect(),
            })
            .collect();
        let response = self
            .client
            .apply_edit(WorkspaceEdit {
                document_changes: Some(DocumentChanges::Edits(document_changes)),
                ..WorkspaceEdit::default()
            })
            .await?;
        if response.applied {
            Ok(ModelEditResult::Applied)
        } else {
            Err(refusal(
                "editor-refused",
                response.failure_reason.unwrap_or_else(|| {
                    "The editor refused the edit. Refresh the view and try again.".to_owned()
                }),
            ))
        }
    }

    pub(super) async fn spec42_model_edit_affordances(
        &self,
        params: ViewAddress,
    ) -> Result<ModelEditAffordances> {
        let (state, view, rows) = self.view_rows(&params).await?;
        let snapshot = ServerStateSnapshot::new(&state, false);
        let targets = rows
            .iter()
            .enumerate()
            .flat_map(|(row, entry)| {
                [
                    ViewEditTarget::Name { row },
                    ViewEditTarget::ShortName { row },
                    ViewEditTarget::Documentation { row },
                    ViewEditTarget::Delete { row },
                ]
                .into_iter()
                .chain(
                    entry
                        .cell_features
                        .keys()
                        .map(move |&column| ViewEditTarget::FeatureValue { row, column }),
                )
            })
            .chain([ViewEditTarget::AddRow])
            .filter(|target| {
                edit_target(view, &rows, *target).is_ok_and(|target| {
                    language_service::model_editing::model_edit(&snapshot, target, None).is_ok()
                })
            })
            .collect();
        Ok(ModelEditAffordances { targets })
    }

    /// The current state and the table rows of the view the client rendered, provided that view
    /// was projected from the current publication.
    async fn view_rows(
        &self,
        view: &ViewAddress,
    ) -> Result<(Arc<ServerState>, SymbolId, Box<[DiagramTableRow]>)> {
        let owner = self
            .projects
            .query_handle_for_uri(&view.project_uri, None)
            .map_err(Error::invalid_params)?;
        let state = owner.snapshot();
        require_current_analysis(&state)?;
        if super::presentation::pending_outcome(&state).is_some() {
            return Err(Error::content_modified());
        }
        let publication = Arc::clone(state.session.current());
        if view.model_digest != publication.publication().model_digest().to_string() {
            return Err(Error::content_modified());
        }
        let service = Arc::clone(&self.generator_service);
        let handle = view.view_handle.clone();
        let (view, rows) = tokio::task::spawn_blocking(move || {
            let model = service
                .model_for(publication)
                .map_err(Error::invalid_params)?;
            let error =
                |error: generator_api::ModelQueryError| Error::invalid_params(error.to_string());
            Ok::<_, Error>((
                model.diagram_view_identity(&handle).map_err(error)?,
                model.diagram_table_rows(&handle).map_err(error)?,
            ))
        })
        .await
        .map_err(|_| Error::internal_error())??;
        Ok((state, view, rows))
    }
}

/// The semantic target a view address names.
fn edit_target(
    view: SymbolId,
    rows: &[DiagramTableRow],
    target: ViewEditTarget,
) -> Result<EditTarget> {
    let row = |index: usize| {
        rows.get(index)
            .ok_or_else(|| refusal("unresolved", "The selected table row is unavailable."))
    };
    Ok(match target {
        ViewEditTarget::Name { row: index } => EditTarget::Name(row(index)?.element),
        ViewEditTarget::ShortName { row: index } => EditTarget::ShortName(row(index)?.element),
        ViewEditTarget::AddRow => EditTarget::AddRequirement { view },
        ViewEditTarget::Delete { row: index } => EditTarget::Delete(row(index)?.element),
        ViewEditTarget::Documentation { row: index } => {
            EditTarget::Documentation(row(index)?.element)
        }
        ViewEditTarget::FeatureValue { row: index, column } => {
            let row = row(index)?;
            let feature = row.cell_features.get(&column).copied().ok_or_else(|| {
                refusal(
                    "absent",
                    "The selected cell does not show a single feature.",
                )
            })?;
            EditTarget::FeatureValue {
                owner: row.element,
                feature,
            }
        }
    })
}

fn edit_error(error: language_service::model_editing::ModelEditError) -> Error {
    if error.is_stale() {
        Error::content_modified()
    } else {
        refusal(error.code, error.message)
    }
}

/// A typed refusal: `data.code` is stable, the message is for the modeller.
fn refusal(code: &str, message: impl Into<String>) -> Error {
    let message = message.into();
    Error {
        code: ErrorCode::InvalidParams,
        data: Some(json!({ "code": code, "message": message })),
        message: message.into(),
    }
}
