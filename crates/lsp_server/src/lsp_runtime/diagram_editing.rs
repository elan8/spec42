use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tower_lsp::jsonrpc::{Error, Result};
use tower_lsp::lsp_types::{
    DocumentChanges, OneOf, OptionalVersionedTextDocumentIdentifier, TextDocumentEdit, TextEdit,
    Url, WorkspaceEdit,
};

use super::{require_current_analysis, Backend};
use crate::common::{text_span::to_lsp_range, util};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TableEditParams {
    project_uri: Url,
    model_digest: String,
    view_handle: String,
    row: usize,
    /// Omit to prepare the editor without modifying source.
    replacement: Option<String>,
    document_version: Option<i32>,
}

#[derive(Deserialize)]
pub(super) struct AttributeEditParams {
    #[serde(flatten)]
    edit: TableEditParams,
    column: usize,
}

#[derive(Serialize)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(super) enum TableEditResult {
    Ready { text: String, document_uri: Url },
    Applied,
}

impl Backend {
    pub(super) async fn edit_requirement_documentation(
        &self,
        params: TableEditParams,
    ) -> Result<TableEditResult> {
        self.edit_table_text(params, None).await
    }

    pub(super) async fn edit_table_attribute(
        &self,
        params: AttributeEditParams,
    ) -> Result<TableEditResult> {
        self.edit_table_text(params.edit, Some(params.column)).await
    }

    async fn edit_table_text(
        &self,
        params: TableEditParams,
        column: Option<usize>,
    ) -> Result<TableEditResult> {
        let owner = self
            .projects
            .query_handle_for_uri(&params.project_uri, None)
            .map_err(Error::invalid_params)?;
        let state = owner.snapshot();
        require_current_analysis(&state)?;
        if super::presentation::pending_outcome(&state).is_some() {
            return Err(Error::content_modified());
        }
        let publication = Arc::clone(state.session.current());
        if params.model_digest != publication.publication().model_digest().to_string() {
            return Err(Error::content_modified());
        }
        let token = state.session.publication();
        let service = Arc::clone(&self.generator_service);
        let project_uri = params.project_uri.clone();
        let document_version = params.document_version;
        let plan = tokio::task::spawn_blocking(move || {
            let model = service
                .model_for(Arc::clone(&publication))
                .map_err(Error::invalid_params)?;
            let replacement = params.replacement.as_deref();
            let plan = if let Some(column) = column {
                let literal = model
                    .diagram_table_attribute_literal(&params.view_handle, params.row, column)
                    .map_err(|error| Error::invalid_params(error.to_string()))?;
                language_service::table_editing::attribute_value_edit(
                    &publication,
                    literal,
                    replacement,
                )
            } else {
                let element = model
                    .diagram_table_row(&params.view_handle, params.row)
                    .map_err(|error| Error::invalid_params(error.to_string()))?;
                language_service::table_editing::documentation_edit(
                    &publication,
                    element,
                    replacement,
                )
            }
            .map_err(Error::invalid_params)?;
            let uri = publication
                .document_identity(plan.source.document)
                .and_then(|identity| Url::parse(identity).ok())
                .ok_or_else(|| Error::invalid_params("The selected source file is unavailable."))?;
            Ok::<_, Error>((
                plan,
                util::normalize_file_uri(&uri),
                params.replacement.is_some(),
            ))
        })
        .await
        .map_err(|_| Error::internal_error())??;

        let (plan, uri, applying) = plan;
        let current_owner = self
            .projects
            .query_handle_for_uri(&project_uri, None)
            .map_err(Error::invalid_params)?;
        let current = current_owner.snapshot();
        require_current_analysis(&current)?;
        if !super::presentation::can_deliver(&current, &token, current_owner.same_session(&owner))
            || !super::features::same_edit_context(&state, &current, &uri)
        {
            return Err(Error::content_modified());
        }
        let entry = current
            .index
            .get(&uri)
            .ok_or_else(Error::content_modified)?;
        if uri.scheme() != "file" || util::uri_under_any_library(&uri, &current.library_paths) {
            return Err(Error::invalid_params(
                "The selected source file is read-only.",
            ));
        }
        if !applying {
            return Ok(TableEditResult::Ready {
                text: plan.text,
                document_uri: uri,
            });
        }
        let version = entry
            .editor_version()
            .filter(|version| Some(*version) == document_version)
            .ok_or_else(Error::content_modified)?;
        let Some(new_text) = plan.replacement else {
            return Ok(TableEditResult::Applied);
        };
        // The plan is spelled against the publication's normalized text; its line breaks take
        // the document's own ending, so an edit to a CRLF file does not mix endings.
        let line_ending = entry.document.line_ending().as_str();
        let new_text = if line_ending == "\n" {
            new_text
        } else {
            new_text.replace('\n', line_ending)
        };
        if !self
            .runtime_config
            .get()
            .is_some_and(|config| config.versioned_document_changes)
        {
            return Err(Error::invalid_params(
                "The editor does not support versioned document edits.",
            ));
        }
        let response = self
            .client
            .apply_edit(WorkspaceEdit {
                document_changes: Some(DocumentChanges::Edits(vec![TextDocumentEdit {
                    text_document: OptionalVersionedTextDocumentIdentifier {
                        uri,
                        version: Some(version),
                    },
                    edits: vec![OneOf::Left(TextEdit {
                        range: to_lsp_range(plan.source.range),
                        new_text,
                    })],
                }])),
                ..WorkspaceEdit::default()
            })
            .await?;
        if response.applied {
            Ok(TableEditResult::Applied)
        } else {
            Err(Error::invalid_params(
                response.failure_reason.unwrap_or_else(|| {
                    "The editor refused the table edit. Refresh the view and try again.".to_owned()
                }),
            ))
        }
    }
}
