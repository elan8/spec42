//! `spec42/viewLayout`: where a view's saved layout is filed and the keys it uses.
//!
//! The layout itself is presentation state the client reads and writes. The server answers what
//! only it knows: the project root (`.spec42/layout/` mirrors the model's path under it), the
//! view's key, and each node's readable layout key, which a presentation key cannot be because
//! it hashes machine-specific document identities.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tower_lsp::jsonrpc::{Error, Result};
use tower_lsp::lsp_types::Url;

use super::{require_current_analysis, Backend};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ViewLayoutParams {
    project_uri: Url,
    model_digest: String,
    view_handle: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ViewLayout {
    /// The layout file for the document that declares the view; `None` for a document outside
    /// every project root, whose layout is not saved.
    file: Option<Url>,
    /// Whether the root is a manifest project rather than the editor-root fallback.
    has_manifest: bool,
    /// The view's key inside the file.
    view_key: String,
    /// Each node's layout key, by presentation key.
    keys: BTreeMap<String, String>,
}

/// The folder under a project root that holds Spec42's own files.
pub(crate) const TOOL_FOLDER: &str = ".spec42";

impl Backend {
    pub(super) async fn spec42_view_layout(&self, params: ViewLayoutParams) -> Result<ViewLayout> {
        let owner = self
            .projects
            .query_handle_for_uri(&params.project_uri, None)
            .map_err(Error::invalid_params)?;
        let state = owner.snapshot();
        require_current_analysis(&state)?;
        let publication = Arc::clone(state.session.current());
        if params.model_digest != publication.publication().model_digest().to_string() {
            return Err(Error::content_modified());
        }
        let service = Arc::clone(&self.generator_service);
        let handle = params.view_handle.clone();
        let ((document, view_key), keys) = tokio::task::spawn_blocking(move || {
            let model = service
                .model_for(publication)
                .map_err(Error::invalid_params)?;
            let error =
                |error: generator_api::ModelQueryError| Error::invalid_params(error.to_string());
            Ok::<_, Error>((
                model.diagram_view_layout_source(&handle).map_err(error)?,
                model.diagram_layout_keys(&handle).map_err(error)?,
            ))
        })
        .await
        .map_err(|_| Error::internal_error())??;
        let document = Url::parse(&document)
            .map_err(|_| Error::invalid_params("The view's document has no file location."))?;
        let root = self.projects.tool_root(&document);
        let file = root.as_ref().and_then(|(root, _)| {
            let path = document.to_file_path().ok()?;
            let path = std::fs::canonicalize(&path).unwrap_or(path);
            let relative = path.strip_prefix(root).ok()?.to_owned();
            let mut file = root.join(TOOL_FOLDER).join("layout").join(relative);
            file.as_mut_os_string().push(".json");
            Url::from_file_path(file).ok()
        });
        Ok(ViewLayout {
            file,
            has_manifest: root.is_some_and(|(_, manifest)| manifest),
            view_key,
            keys,
        })
    }
}
