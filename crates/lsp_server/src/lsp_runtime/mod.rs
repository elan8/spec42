mod capabilities;
pub(crate) mod custom;
mod diagnostics;
mod documents;
mod draw;
mod features;
mod generation;
mod hierarchy;
mod layout;
mod lifecycle;
mod model_editing;
mod navigation;
mod presentation;
mod project_library_watch;
mod project_registry;
mod references_resolver;
mod symbols;
mod view_layout;

use std::sync::Arc;
use std::time::Instant;
use std::{future::Future, pin::Pin};

use tower_lsp::jsonrpc::Result;
use tower_lsp::lsp_types::*;
use tower_lsp::{Client, LanguageServer, LspService, Server};

use crate::host::config::Spec42Config;
use crate::session::state::ServerState;
use crate::session::{RuntimeConfig, WorkspaceHandle};
use crate::views::dto;
use custom::{
    sysml_feature_inspector_result, sysml_library_search_result, sysml_server_stats_result,
};
use draw::{canvas_size, DrawEngine, DrawParams, DrawResult};
use generation::{
    DiagramParams, DiagramResult, DiagramViewsParams, DiagramViewsResult, GenerateParams,
    GenerateResult, GeneratorService, StateTransitionViewsParams, StateTransitionViewsResult,
};
use layout::{legacy_engine_requested, LayoutEngine, LayoutParams, LayoutResult};
use project_registry::ProjectRegistry;

pub(crate) fn diagram_presentation_typescript() -> String {
    generation::diagram_presentation_typescript()
}

fn require_current_analysis(state: &ServerState) -> Result<()> {
    use sysml_query::publication::AnalysisStatus;
    match state.session.analysis_status() {
        AnalysisStatus::Current => Ok(()),
        AnalysisStatus::Updating | AnalysisStatus::CancelledRetained => {
            Err(tower_lsp::jsonrpc::Error::content_modified())
        }
        AnalysisStatus::FailedRetained => Err(tower_lsp::jsonrpc::Error {
            code: tower_lsp::jsonrpc::ErrorCode::InternalError,
            message: "Analysis of the current source failed; the previous publication is retained"
                .into(),
            data: None,
        }),
    }
}

struct Backend {
    client: Client,
    projects: ProjectRegistry,
    config: Arc<Spec42Config>,
    start_time: Instant,
    server_name: String,
    /// Write-once startup configuration, set during `initialize` and read
    /// everywhere else without touching the actor. LSP guarantees
    /// `initialize` precedes every other request.
    runtime_config: Arc<std::sync::OnceLock<RuntimeConfig>>,
    generator_service: Arc<GeneratorService>,
    project_library_watch: tokio::sync::Mutex<project_library_watch::ProjectLibraryWatch>,
}

#[tower_lsp::async_trait]
impl LanguageServer for Backend {
    async fn initialize(&self, params: InitializeParams) -> Result<InitializeResult> {
        self.project_library_watch.lock().await.supported = params
            .capabilities
            .workspace
            .as_ref()
            .and_then(|workspace| workspace.did_change_watched_files.as_ref())
            .is_some_and(|watch| {
                watch.dynamic_registration == Some(true)
                    && watch.relative_pattern_support == Some(true)
            });
        documents::initialize(
            &self.projects,
            &self.config,
            &self.server_name,
            &self.runtime_config,
            params,
        )
        .await
    }

    async fn initialized(&self, _: InitializedParams) {
        self.refresh_project_library_watch().await;
        documents::initialized(
            &self.client,
            &self.projects,
            &self.server_name,
            &self.runtime_config,
        )
        .await;
    }

    async fn shutdown(&self) -> Result<()> {
        for handle in self.projects.all_handles() {
            handle.close_session().await.map_err(|error| {
                let mut failure = tower_lsp::jsonrpc::Error::internal_error();
                failure.message = error.to_string().into();
                failure
            })?;
        }
        Ok(())
    }

    async fn did_open(&self, params: DidOpenTextDocumentParams) {
        let uri = params.text_document.uri.clone();
        let handles = self.projects.mutation_handles_for_uri(&uri, true).await;
        if let Some(handle) = self.unadmitted_authoring_handle(&uri) {
            let _ = handle
                .store_document_text_fast(
                    crate::common::util::normalize_file_uri(&uri),
                    params.text_document.text.clone(),
                    Some(params.text_document.version),
                )
                .await;
        }
        if handles.is_empty() {
            if let Some(error) = self.projects.admission_error_for_uri(&uri) {
                self.client.log_message(MessageType::ERROR, error).await;
            }
            return;
        }
        for handle in handles {
            documents::did_open(
                &self.client,
                &handle,
                &self.config,
                &self.runtime_config,
                params.clone(),
                self.projects.has_workspace_roots(),
            )
            .await;
        }
    }

    async fn did_change(&self, params: DidChangeTextDocumentParams) {
        if let Some(handle) = self.unadmitted_authoring_handle(&params.text_document.uri) {
            let _ = handle
                .apply_document_content_edit(
                    crate::common::util::normalize_file_uri(&params.text_document.uri),
                    params.text_document.version,
                    params.content_changes.clone(),
                )
                .await;
        }
        let handles = self
            .projects
            .mutation_handles_for_uri(&params.text_document.uri, true)
            .await;
        for handle in handles {
            documents::did_change(
                &self.client,
                &handle,
                &self.config,
                &self.runtime_config,
                params.clone(),
            )
            .await;
        }
    }

    async fn did_close(&self, params: DidCloseTextDocumentParams) {
        if let Some(handle) = self.unadmitted_authoring_handle(&params.text_document.uri) {
            let _ = handle
                .set_document_open(
                    crate::common::util::normalize_file_uri(&params.text_document.uri),
                    false,
                )
                .await;
        }
        let handles = self
            .projects
            .mutation_handles_for_uri(&params.text_document.uri, false)
            .await;
        for handle in handles {
            documents::did_close(
                &self.client,
                &handle,
                &self.config,
                &self.runtime_config,
                params.clone(),
            )
            .await;
        }
    }

    async fn did_change_watched_files(&self, params: DidChangeWatchedFilesParams) {
        let mut ordinary_changes = Vec::new();
        let mut project_inputs_changed = false;
        let declared_libraries = if params
            .changes
            .iter()
            .any(|change| change.typ != FileChangeType::CHANGED)
        {
            self.projects.declared_library_paths()
        } else {
            Default::default()
        };
        for change in params.changes {
            if change.typ != FileChangeType::CHANGED
                && ProjectRegistry::declared_library_topology_changed(
                    &declared_libraries,
                    &change.uri,
                )
            {
                project_inputs_changed = true;
                continue;
            }
            if change
                .uri
                .to_file_path()
                .ok()
                .and_then(|path| {
                    path.file_name().map(|name| {
                        name == sysml_query::source::PROJECT_MANIFEST_FILE
                            || name == sysml_query::source::PROJECT_CONFIG_FILE
                            || name == library_catalog::sysand::SYSAND_LOCK_FILE
                            || name == library_catalog::sysand::SYSAND_ENV_FILE
                    })
                })
                .unwrap_or(false)
            {
                project_inputs_changed |= self.projects.is_project_watch_uri(&change.uri);
                continue;
            }
            // Directory-parent watches also produce events for unrelated entries. Only source
            // files enter semantic file-change routing; project inputs were handled above.
            if change
                .uri
                .to_file_path()
                .ok()
                .is_some_and(|path| sysml_query::source::is_sysml_like(&path))
                && (self.projects.is_project_watch_uri(&change.uri)
                    || !self
                        .projects
                        .handles_admitting_library_uri(&change.uri)
                        .is_empty())
            {
                ordinary_changes.push(change);
            }
        }
        if project_inputs_changed {
            let previous_workspace_uris = self
                .projects
                .handles()
                .iter()
                .flat_map(|handle| {
                    handle
                        .snapshot()
                        .index
                        .iter()
                        .filter(|(_, entry)| !entry.document.kind().is_library())
                        .map(|(uri, _)| uri.clone())
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>();
            self.projects.rediscover().await;
            self.refresh_project_library_watch().await;
            for uri in previous_workspace_uris {
                if self.projects.existing_handle_for_uri(&uri).is_none() {
                    self.client.publish_diagnostics(uri, Vec::new(), None).await;
                }
            }
            documents::initialized(
                &self.client,
                &self.projects,
                &self.server_name,
                &self.runtime_config,
            )
            .await;
        }
        self.publish_grouped_file_events(ordinary_changes).await;
    }

    /// A rename reported this way is one user action, not two independent filesystem events: the
    /// old and new halves rebuild in the same batch this dispatches, so a dependant's diagnostics
    /// never observe the gap between a delete and a create the way two separate watched-file
    /// notifications could. The declared capability filter admits only file-pattern matches, so a
    /// folder rename (reported as one URI covering unlisted children) never reaches this handler;
    /// the filesystem watcher's per-file delete/create pairs remain the path for those.
    async fn did_rename_files(&self, params: RenameFilesParams) {
        let mut events = Vec::new();
        for rename in params.files {
            let (Ok(old_uri), Ok(new_uri)) =
                (Url::parse(&rename.old_uri), Url::parse(&rename.new_uri))
            else {
                continue;
            };
            events.push(FileEvent {
                uri: old_uri,
                typ: FileChangeType::DELETED,
            });
            events.push(FileEvent {
                uri: new_uri,
                typ: FileChangeType::CREATED,
            });
        }
        self.publish_grouped_file_events(events).await;
    }

    async fn did_change_configuration(&self, params: DidChangeConfigurationParams) {
        let settings = params.settings.get("spec42").unwrap_or(&params.settings);
        if let Some(hints) = settings.get("inlayHints") {
            if let (Some(runtime), Ok(hints)) = (
                self.runtime_config.get(),
                serde_json::from_value(hints.clone()),
            ) {
                let changed = {
                    let mut current = runtime.inlay_hints.lock().expect("inlay hint settings");
                    std::mem::replace(&mut *current, hints) != hints
                };
                if changed {
                    documents::refresh_inlay_hints(&self.client, &self.runtime_config).await;
                }
            }
            // VS Code pushes the `spec42.inlayHints` section alone; that payload says nothing
            // about libraries. A client that pushes more is reconfigured as before.
            if settings
                .as_object()
                .is_some_and(|section| section.keys().all(|key| key == "inlayHints"))
            {
                return;
            }
        }
        self.projects
            .set_library_defaults(documents::configured_library_paths(
                &self.config,
                &self.runtime_config,
                &params,
            ));
        for handle in self.projects.handles() {
            documents::did_change_configuration(
                &self.client,
                &handle,
                &self.config,
                &self.runtime_config,
                params.clone(),
            )
            .await;
        }
    }

    async fn hover(&self, params: HoverParams) -> Result<Option<Hover>> {
        let hover_uri = params
            .text_document_position_params
            .text_document
            .uri
            .clone();
        let state = self.state_for_uri(&hover_uri)?;
        let perf_logging_enabled = self
            .runtime_config
            .get()
            .expect("initialize precedes all other LSP requests")
            .perf_logging_enabled;
        features::hover(
            &state,
            hover_uri,
            params.text_document_position_params.position,
            perf_logging_enabled,
        )
    }

    async fn completion(&self, params: CompletionParams) -> Result<Option<CompletionResponse>> {
        // Completion is asked while the user types, which is exactly when analysis is pending.
        // It answers from the current editor text and the retained publication, and reports
        // the gap as an incomplete list instead of refusing.
        let state = self.source_state_for_uri(&params.text_document_position.text_document.uri)?;
        let perf_logging_enabled = self
            .runtime_config
            .get()
            .expect("initialize precedes all other LSP requests")
            .perf_logging_enabled;
        let uri = params.text_document_position.text_document.uri.clone();
        let captured = Arc::clone(&state);
        let supported = self
            .runtime_config
            .get()
            .expect("initialized")
            .completion_import_resolve;
        let result = tokio::task::spawn_blocking(move || {
            features::completion(
                &state,
                params.text_document_position.text_document.uri,
                params.text_document_position.position,
                perf_logging_enabled,
                supported,
            )
        })
        .await
        .map_err(|_| tower_lsp::jsonrpc::Error::internal_error())??;
        let has_imports = result.as_ref().is_some_and(|response| match response {
            CompletionResponse::List(list) => list
                .items
                .iter()
                .any(|item| item.additional_text_edits.is_some()),
            CompletionResponse::Array(items) => items
                .iter()
                .any(|item| item.additional_text_edits.is_some()),
        });
        let current = if has_imports {
            // A change in another document can invalidate candidates before its replacement
            // publication is ready, even if this editor revision is unchanged.
            self.state_for_uri(&uri)?
        } else {
            self.source_state_for_uri(&uri)?
        };
        // Ordinary completions may use the retained publication while analysis advances.
        // Imports also require the exact semantic identity that validated their transaction.
        if !features::same_editor_revision(&captured, &current, &uri)
            || (has_imports && !features::same_edit_context(&captured, &current, &uri))
        {
            return Err(tower_lsp::jsonrpc::Error::content_modified());
        }
        Ok(result)
    }

    async fn completion_resolve(&self, params: CompletionItem) -> Result<CompletionItem> {
        let Some(uri) = features::completion_import_uri(&params)? else {
            return features::completion_resolve(params);
        };
        let captured = self.state_for_uri(&uri)?;
        let state = Arc::clone(&captured);
        let resolved = tokio::task::spawn_blocking(move || {
            features::completion_resolve_import(&state, params)
        })
        .await
        .map_err(|_| tower_lsp::jsonrpc::Error::internal_error())??;
        let current = self.state_for_uri(&uri)?;
        if !features::same_edit_context(&captured, &current, &uri) {
            return Err(tower_lsp::jsonrpc::Error::content_modified());
        }
        Ok(resolved)
    }

    async fn signature_help(&self, params: SignatureHelpParams) -> Result<Option<SignatureHelp>> {
        let state =
            self.source_state_for_uri(&params.text_document_position_params.text_document.uri)?;
        features::signature_help(
            &state,
            params.text_document_position_params.text_document.uri,
            params.text_document_position_params.position,
        )
    }

    async fn goto_definition(
        &self,
        params: GotoDefinitionParams,
    ) -> Result<Option<GotoDefinitionResponse>> {
        let state = self.state_for_uri(&params.text_document_position_params.text_document.uri)?;
        let perf_logging_enabled = self
            .runtime_config
            .get()
            .expect("initialize precedes all other LSP requests")
            .perf_logging_enabled;
        features::goto_definition(
            &state,
            params.text_document_position_params.text_document.uri,
            params.text_document_position_params.position,
            perf_logging_enabled,
        )
    }

    async fn references(&self, params: ReferenceParams) -> Result<Option<Vec<Location>>> {
        let state = self.state_for_uri(&params.text_document_position.text_document.uri)?;
        let perf_logging_enabled = self
            .runtime_config
            .get()
            .expect("initialize precedes all other LSP requests")
            .perf_logging_enabled;
        features::references(
            &state,
            params.text_document_position.text_document.uri,
            params.text_document_position.position,
            params.context.include_declaration,
            perf_logging_enabled,
        )
    }

    async fn document_link(&self, params: DocumentLinkParams) -> Result<Option<Vec<DocumentLink>>> {
        let state = self.state_for_uri(&params.text_document.uri)?;
        features::document_link(&state, params.text_document.uri)
    }

    async fn document_highlight(
        &self,
        params: DocumentHighlightParams,
    ) -> Result<Option<Vec<DocumentHighlight>>> {
        let state = self.state_for_uri(&params.text_document_position_params.text_document.uri)?;
        let perf_logging_enabled = self
            .runtime_config
            .get()
            .expect("initialize precedes all other LSP requests")
            .perf_logging_enabled;
        features::document_highlight(
            &state,
            params.text_document_position_params.text_document.uri,
            params.text_document_position_params.position,
            perf_logging_enabled,
        )
    }

    async fn selection_range(
        &self,
        params: SelectionRangeParams,
    ) -> Result<Option<Vec<SelectionRange>>> {
        let state = self.source_state_for_uri(&params.text_document.uri)?;
        features::selection_range(&state, params.text_document.uri, params.positions)
    }

    async fn prepare_rename(
        &self,
        params: TextDocumentPositionParams,
    ) -> Result<Option<PrepareRenameResponse>> {
        let state = self.state_for_uri(&params.text_document.uri)?;
        let perf_logging_enabled = self
            .runtime_config
            .get()
            .expect("initialize precedes all other LSP requests")
            .perf_logging_enabled;
        features::prepare_rename(
            &state,
            params.text_document.uri,
            params.position,
            perf_logging_enabled,
        )
    }

    async fn rename(&self, params: RenameParams) -> Result<Option<WorkspaceEdit>> {
        let state = self.state_for_uri(&params.text_document_position.text_document.uri)?;
        let perf_logging_enabled = self
            .runtime_config
            .get()
            .expect("initialize precedes all other LSP requests")
            .perf_logging_enabled;
        features::rename(
            &state,
            params.text_document_position.text_document.uri,
            params.text_document_position.position,
            params.new_name,
            perf_logging_enabled,
            self.runtime_config
                .get()
                .expect("initialized")
                .versioned_document_changes,
        )
    }

    async fn document_symbol(
        &self,
        params: DocumentSymbolParams,
    ) -> Result<Option<DocumentSymbolResponse>> {
        let state = self.source_state_for_uri(&params.text_document.uri)?;
        features::document_symbol(&state, params.text_document.uri)
    }

    async fn folding_range(&self, params: FoldingRangeParams) -> Result<Option<Vec<FoldingRange>>> {
        let state = self.source_state_for_uri(&params.text_document.uri)?;
        features::folding_range(&state, params.text_document.uri)
    }

    #[allow(deprecated)]
    async fn symbol(
        &self,
        params: WorkspaceSymbolParams,
    ) -> Result<Option<Vec<SymbolInformation>>> {
        let perf_logging_enabled = self
            .runtime_config
            .get()
            .expect("initialize precedes all other LSP requests")
            .perf_logging_enabled;
        let mut symbols = Vec::new();
        for handle in self.projects.handles() {
            let state = handle.snapshot();
            require_current_analysis(&state)?;
            if let Some(mut project_symbols) =
                features::workspace_symbol(&state, params.query.clone(), perf_logging_enabled)?
            {
                symbols.append(&mut project_symbols);
            }
        }
        symbols.sort_by(|left, right| {
            (
                left.location.uri.as_str(),
                left.location.range.start.line,
                left.location.range.start.character,
                left.name.as_str(),
            )
                .cmp(&(
                    right.location.uri.as_str(),
                    right.location.range.start.line,
                    right.location.range.start.character,
                    right.name.as_str(),
                ))
        });
        Ok(Some(symbols))
    }

    async fn code_action(&self, params: CodeActionParams) -> Result<Option<CodeActionResponse>> {
        let state = self.state_for_uri(&params.text_document.uri)?;
        let perf_logging_enabled = self
            .runtime_config
            .get()
            .expect("initialize precedes all other LSP requests")
            .perf_logging_enabled;
        let uri = params.text_document.uri.clone();
        let captured = Arc::clone(&state);
        let versioned = self
            .runtime_config
            .get()
            .expect("initialized")
            .versioned_document_changes;
        let result = tokio::task::spawn_blocking(move || {
            features::code_action(
                &state,
                params.text_document.uri,
                params.range,
                &params.context.diagnostics,
                perf_logging_enabled,
                versioned,
                params.context.only.as_deref(),
            )
        })
        .await
        .map_err(|_| tower_lsp::jsonrpc::Error::internal_error())??;
        let current = self.state_for_uri(&uri)?;
        if !features::same_edit_context(&captured, &current, &uri) {
            return Err(tower_lsp::jsonrpc::Error::content_modified());
        }
        Ok(result)
    }

    async fn code_lens(&self, params: CodeLensParams) -> Result<Option<Vec<CodeLens>>> {
        let state = self.state_for_uri(&params.text_document.uri)?;
        let runtime_config = self
            .runtime_config
            .get()
            .expect("initialize precedes all other LSP requests");
        features::code_lens(
            &state,
            params.text_document.uri,
            runtime_config.code_lens_enabled,
            runtime_config.perf_logging_enabled,
        )
    }

    async fn inlay_hint(&self, params: InlayHintParams) -> Result<Option<Vec<InlayHint>>> {
        let state = self.source_state_for_uri(&params.text_document.uri)?;
        require_current_analysis(&state)?;
        let settings = *self
            .runtime_config
            .get()
            .expect("initialize precedes all other LSP requests")
            .inlay_hints
            .lock()
            .expect("inlay hint settings");
        Ok(Some(features::inlay_hint(
            &state,
            params.text_document.uri,
            params.range,
            settings,
        )))
    }

    async fn formatting(&self, params: DocumentFormattingParams) -> Result<Option<Vec<TextEdit>>> {
        let state = self.source_state_for_uri(&params.text_document.uri)?;
        features::formatting(&state, params.text_document.uri, params.options)
    }

    async fn semantic_tokens_full(
        &self,
        params: SemanticTokensParams,
    ) -> Result<Option<SemanticTokensResult>> {
        // Highlighting reads only the editor text and its parse, so it must keep answering while
        // a rebuild is pending; refusing would leave newly scrolled-in text unhighlighted.
        let state = self.source_state_for_uri(&params.text_document.uri)?;
        let cfg = self
            .runtime_config
            .get()
            .expect("initialize precedes all other LSP requests");
        let Some((tokens, log_lines)) = features::semantic_tokens_full_request(
            &state,
            params.text_document.uri,
            cfg.perf_logging_enabled,
            cfg.semantic_tokens_debug,
        )?
        else {
            return Ok(None);
        };
        drop(state);
        if cfg.semantic_tokens_debug {
            for line in &log_lines {
                self.client.log_message(MessageType::LOG, line).await;
            }
        }
        Ok(Some(SemanticTokensResult::Tokens(tokens)))
    }

    async fn semantic_tokens_range(
        &self,
        params: SemanticTokensRangeParams,
    ) -> Result<Option<SemanticTokensRangeResult>> {
        let state = self.source_state_for_uri(&params.text_document.uri)?;
        let cfg = self
            .runtime_config
            .get()
            .expect("initialize precedes all other LSP requests");
        let Some((tokens, log_lines)) = features::semantic_tokens_range_request(
            &state,
            params.text_document.uri,
            params.range,
            cfg.perf_logging_enabled,
            cfg.semantic_tokens_debug,
        )?
        else {
            return Ok(None);
        };
        drop(state);
        if cfg.semantic_tokens_debug {
            for line in &log_lines {
                self.client.log_message(MessageType::LOG, line).await;
            }
        }
        Ok(Some(SemanticTokensRangeResult::Tokens(tokens)))
    }

    async fn linked_editing_range(
        &self,
        params: LinkedEditingRangeParams,
    ) -> Result<Option<LinkedEditingRanges>> {
        let state =
            self.source_state_for_uri(&params.text_document_position_params.text_document.uri)?;
        features::linked_editing_range(
            &state,
            params.text_document_position_params.text_document.uri,
            params.text_document_position_params.position,
        )
    }

    async fn prepare_type_hierarchy(
        &self,
        params: TypeHierarchyPrepareParams,
    ) -> Result<Option<Vec<TypeHierarchyItem>>> {
        let state = self.state_for_uri(&params.text_document_position_params.text_document.uri)?;
        features::prepare_type_hierarchy(
            &state,
            params.text_document_position_params.text_document.uri,
            params.text_document_position_params.position,
        )
    }

    async fn supertypes(
        &self,
        params: TypeHierarchySupertypesParams,
    ) -> Result<Option<Vec<TypeHierarchyItem>>> {
        let state = self.state_for_uri(&params.item.uri)?;
        features::supertypes(&state, params.item)
    }

    async fn subtypes(
        &self,
        params: TypeHierarchySubtypesParams,
    ) -> Result<Option<Vec<TypeHierarchyItem>>> {
        let state = self.state_for_uri(&params.item.uri)?;
        features::subtypes(&state, params.item)
    }
}

impl Backend {
    async fn refresh_project_library_watch(&self) {
        self.project_library_watch
            .lock()
            .await
            .update(&self.client, &self.projects)
            .await;
    }

    // Failed admission disables semantic queries and analysis, but the authoring owner must keep
    // accepting editor revisions so recovery cannot replace unsaved text with an on-disk version.
    fn unadmitted_authoring_handle(&self, uri: &Url) -> Option<WorkspaceHandle> {
        self.projects.admission_error_for_uri(uri)?;
        self.projects.existing_handle_for_uri(uri)
    }

    /// Groups file-change events by the project they resolve to and applies each project's group
    /// as one batch, so one file operation on many URIs becomes one semantic publication per
    /// project rather than one per event. Shared by `did_change_watched_files` and
    /// `did_rename_files`, which differ only in how they derive their `FileEvent`s.
    async fn publish_grouped_file_events(&self, changes: Vec<FileEvent>) {
        let mut grouped: Vec<(WorkspaceHandle, Vec<FileEvent>)> = Vec::new();
        for change in changes {
            let handles = self
                .projects
                .mutation_handles_for_uri(&change.uri, true)
                .await;
            for handle in handles {
                if let Some((_, events)) = grouped
                    .iter_mut()
                    .find(|(candidate, _)| candidate.same_session(&handle))
                {
                    events.push(change.clone());
                } else {
                    grouped.push((handle, vec![change.clone()]));
                }
            }
        }
        for (handle, changes) in grouped {
            documents::did_change_watched_files(
                &self.client,
                &handle,
                &self.config,
                &self.runtime_config,
                DidChangeWatchedFilesParams { changes },
            )
            .await;
        }
    }

    fn source_state_for_uri(&self, uri: &Url) -> Result<Arc<ServerState>> {
        self.projects
            .query_handle_for_uri(uri, None)
            .map(|handle| handle.snapshot())
            .map_err(tower_lsp::jsonrpc::Error::invalid_params)
    }

    fn state_for_uri(&self, uri: &Url) -> Result<Arc<ServerState>> {
        let state = self.source_state_for_uri(uri)?;
        require_current_analysis(&state)?;
        Ok(state)
    }
    async fn sysml_feature_inspector(
        &self,
        params: serde_json::Value,
    ) -> Result<dto::SysmlFeatureInspectorResultDto> {
        let (uri, _, project_uri) =
            crate::views::feature_inspector::parse_sysml_feature_inspector_context(&params)?;
        let state = self
            .projects
            .query_handle_for_uri(&uri, project_uri.as_ref())
            .map_err(tower_lsp::jsonrpc::Error::invalid_params)?
            .snapshot();
        require_current_analysis(&state)?;
        sysml_feature_inspector_result(&state, params)
    }

    async fn sysml_server_stats(&self) -> Result<dto::SysmlServerStatsDto> {
        let mut result = dto::SysmlServerStatsDto {
            analysis: dto::SysmlAnalysisSummaryDto {
                state: dto::SysmlAnalysisStateDto::Current,
                active_jobs: 0,
                pending_jobs: 0,
                failure: None,
            },
            uptime: self.start_time.elapsed().as_secs(),
            memory: dto::SysmlServerMemoryDto { rss: 0 },
            caches: dto::SysmlServerCachesDto {
                documents: 0,
                symbol_tables: 0,
                semantic_tokens: 0,
            },
        };
        for handle in self.projects.handles() {
            let project = sysml_server_stats_result(
                &handle.snapshot(),
                self.start_time,
                handle.analysis_occupancy(),
            );
            result.analysis.state = result.analysis.state.merge(project.analysis.state);
            result.analysis.active_jobs += project.analysis.active_jobs;
            result.analysis.pending_jobs += project.analysis.pending_jobs;
            if result.analysis.failure.is_none() {
                result.analysis.failure = project.analysis.failure;
            }
            result.caches.documents += project.caches.documents;
            result.caches.symbol_tables += project.caches.symbol_tables;
            result.caches.semantic_tokens += project.caches.semantic_tokens;
        }
        Ok(result)
    }

    async fn sysml_clear_cache(&self) -> Result<dto::SysmlClearCacheResultDto> {
        let mut documents = 0;
        let mut symbol_tables = 0;
        for handle in self.projects.handles() {
            let (handle_documents, handle_symbols) =
                handle.clear_cache_state().await.unwrap_or((0, 0));
            documents += handle_documents;
            symbol_tables += handle_symbols;
        }
        Ok(dto::SysmlClearCacheResultDto {
            documents,
            symbol_tables,
            semantic_tokens: 0,
        })
    }

    async fn spec42_generate(&self, params: GenerateParams) -> Result<GenerateResult> {
        let model_uri = Url::parse(&params.model_uri).map_err(|error| {
            tower_lsp::jsonrpc::Error::invalid_params(format!("invalid model URI: {error}"))
        })?;
        let state = self.state_for_uri(&model_uri)?;
        if !state
            .index
            .contains_key(&crate::common::util::normalize_file_uri(&model_uri))
        {
            return Err(tower_lsp::jsonrpc::Error::invalid_params(
                "model URI is not part of the current workspace publication",
            ));
        }
        let publication = Arc::clone(state.session.current());
        let module_bytes = params
            .module_bytes()
            .map_err(tower_lsp::jsonrpc::Error::invalid_params)?;
        let service = Arc::clone(&self.generator_service);
        tokio::task::spawn_blocking(move || {
            service.generate(
                &module_bytes,
                publication,
                &params.args,
                params.expected_model_digest.as_deref(),
            )
        })
        .await
        .map_err(|error| {
            tower_lsp::jsonrpc::Error::invalid_params(format!(
                "generator worker did not complete: {error}"
            ))
        })?
        .map_err(tower_lsp::jsonrpc::Error::invalid_params)
    }

    async fn spec42_state_transition_views(
        &self,
        params: StateTransitionViewsParams,
    ) -> Result<StateTransitionViewsResult> {
        let model_uri = Url::parse(&params.model_uri).map_err(|error| {
            tower_lsp::jsonrpc::Error::invalid_params(format!("invalid model URI: {error}"))
        })?;
        let state = self.state_for_uri(&model_uri)?;
        if !state
            .index
            .contains_key(&crate::common::util::normalize_file_uri(&model_uri))
        {
            return Err(tower_lsp::jsonrpc::Error::invalid_params(
                "model URI is not part of the current workspace publication",
            ));
        }
        let publication = Arc::clone(state.session.current());
        let service = Arc::clone(&self.generator_service);
        tokio::task::spawn_blocking(move || service.state_transition_views(publication))
            .await
            .map_err(|error| {
                tower_lsp::jsonrpc::Error::invalid_params(format!(
                    "state-transition catalog worker did not complete: {error}"
                ))
            })?
            .map_err(tower_lsp::jsonrpc::Error::invalid_params)
    }

    async fn spec42_diagram_views(&self, params: DiagramViewsParams) -> Result<DiagramViewsResult> {
        let model_uri = Url::parse(&params.model_uri).map_err(|error| {
            tower_lsp::jsonrpc::Error::invalid_params(format!("invalid model URI: {error}"))
        })?;
        let state = self.state_for_uri(&model_uri)?;
        if !state
            .index
            .contains_key(&crate::common::util::normalize_file_uri(&model_uri))
        {
            return Err(tower_lsp::jsonrpc::Error::invalid_params(
                "model URI is not part of the current workspace publication",
            ));
        }
        let publication = Arc::clone(state.session.current());
        let service = Arc::clone(&self.generator_service);
        tokio::task::spawn_blocking(move || service.diagram_views(publication))
            .await
            .map_err(|error| {
                tower_lsp::jsonrpc::Error::invalid_params(format!(
                    "diagram catalog worker did not complete: {error}"
                ))
            })?
            .map_err(tower_lsp::jsonrpc::Error::invalid_params)
    }

    async fn spec42_diagram_presentation(
        &self,
        params: generation::DiagramPresentationParams,
    ) -> Result<generation::DiagramPresentationResult> {
        self.diagram_presentation(params).await
    }

    async fn spec42_diagram(&self, params: DiagramParams) -> Result<DiagramResult> {
        let model_uri = Url::parse(&params.model_uri).map_err(|error| {
            tower_lsp::jsonrpc::Error::invalid_params(format!("invalid model URI: {error}"))
        })?;
        let state = self.state_for_uri(&model_uri)?;
        if !state
            .index
            .contains_key(&crate::common::util::normalize_file_uri(&model_uri))
        {
            return Err(tower_lsp::jsonrpc::Error::invalid_params(
                "model URI is not part of the current workspace publication",
            ));
        }
        let publication = Arc::clone(state.session.current());
        let service = Arc::clone(&self.generator_service);
        tokio::task::spawn_blocking(move || {
            service.diagram(
                publication,
                &params.handle,
                params.expected_model_digest.as_deref(),
                &params.expanded,
            )
        })
        .await
        .map_err(|error| {
            tower_lsp::jsonrpc::Error::invalid_params(format!(
                "diagram worker did not complete: {error}"
            ))
        })?
        .map_err(tower_lsp::jsonrpc::Error::invalid_params)
    }

    async fn spec42_layout(&self, params: LayoutParams) -> Result<LayoutResult> {
        if legacy_engine_requested() {
            return Err(tower_lsp::jsonrpc::Error::invalid_params(
                "SPEC42_LAYOUT_ENGINE=legacy: native layout is disabled on this server",
            ));
        }
        let LayoutParams {
            model_digest,
            view_handle,
            presentation_revision,
            graph,
        } = params;
        let layout = tokio::task::spawn_blocking(move || diagram_layout::layout_value(&graph))
            .await
            .map_err(|error| {
                tower_lsp::jsonrpc::Error::invalid_params(format!(
                    "layout worker did not complete: {error}"
                ))
            })?
            .map_err(|error| tower_lsp::jsonrpc::Error::invalid_params(error.to_string()))?;
        Ok(LayoutResult {
            model_digest,
            view_handle,
            presentation_revision,
            layout,
            engine: LayoutEngine::Native,
        })
    }

    async fn spec42_draw(&self, params: DrawParams) -> Result<DrawResult> {
        if legacy_engine_requested() {
            return Err(tower_lsp::jsonrpc::Error::invalid_params(
                "SPEC42_LAYOUT_ENGINE=legacy: native drawing is disabled on this server; there \
                 is no client drawing fallback",
            ));
        }
        let DrawParams {
            model_digest,
            view_handle,
            presentation_revision,
            product,
            width,
            height,
            color_scheme,
            disclosure,
            positions,
            depth,
            direction,
        } = params;
        let width = canvas_size(width, 960.0);
        let height = canvas_size(height, 640.0);
        let scheme = color_scheme.unwrap_or_else(|| "light".into());
        // Without either choice, a view with expand controls starts closed.
        let disclosure = disclosure.or_else(|| depth.is_none().then(Default::default));
        let positions = positions.unwrap_or_default();
        let drawing = tokio::task::spawn_blocking(move || {
            let theme = diagram_draw::theme::theme_for_scheme(&scheme);
            diagram_draw::pipeline::render_svg_with_manual_layout(
                &product,
                theme,
                width,
                height,
                &diagram_draw::Presentation {
                    disclosure: disclosure.as_ref(),
                    nesting: depth
                        .map_or(diagram_draw::Nesting::All, diagram_draw::Nesting::Levels),
                    direction,
                },
                &positions,
            )
        })
        .await
        .map_err(|error| {
            tower_lsp::jsonrpc::Error::invalid_params(format!(
                "draw worker did not complete: {error}"
            ))
        })?
        .map_err(|error| tower_lsp::jsonrpc::Error::invalid_params(error.to_string()))?;
        Ok(DrawResult {
            model_digest,
            view_handle,
            presentation_revision,
            svg: drawing.svg,
            frames: drawing.frames,
            overlaps: drawing.overlaps,
            engine: DrawEngine::Native,
        })
    }

    async fn sysml_library_search(
        &self,
        params: serde_json::Value,
    ) -> Result<dto::SysmlLibrarySearchResultDto> {
        let request: dto::SysmlLibrarySearchParamsDto = serde_json::from_value(params.clone())
            .map_err(|error| tower_lsp::jsonrpc::Error::invalid_params(error.to_string()))?;
        if let Some(project_uri) = request.project_uri {
            let uri = Url::parse(&project_uri).map_err(|error| {
                tower_lsp::jsonrpc::Error::invalid_params(format!(
                    "invalid library-search project URI: {error}"
                ))
            })?;
            let state = self.state_for_uri(&uri)?;
            return sysml_library_search_result(&state, params);
        }
        let handles = self.projects.handles();
        if handles.len() != 1 {
            return Err(tower_lsp::jsonrpc::Error::invalid_params(
                "sysml/librarySearch requires project provenance in a multi-project workspace",
            ));
        }
        let state = handles[0].snapshot();
        require_current_analysis(&state)?;
        sysml_library_search_result(&state, params)
    }

    async fn custom_rpc_method(
        &self,
        method: &'static str,
        params: serde_json::Value,
    ) -> Result<serde_json::Value> {
        let context = crate::CustomRpcContext {
            config: self.config.as_ref(),
            server_name: &self.server_name,
            server_start_time: self.start_time,
        };
        for provider in &self.config.custom_rpc_providers {
            if let Some(result) = provider.try_handle(method, params.clone(), context)? {
                return Ok(result);
            }
        }
        Err(tower_lsp::jsonrpc::Error::method_not_found())
    }
}

fn make_custom_rpc_handler(
    method_name: &'static str,
) -> impl for<'a> Fn(
    &'a Backend,
    serde_json::Value,
) -> Pin<Box<dyn Future<Output = Result<serde_json::Value>> + Send + 'a>>
       + Clone
       + Send
       + Sync
       + 'static {
    move |backend: &Backend, params| Box::pin(backend.custom_rpc_method(method_name, params))
}

pub async fn run(config: Arc<Spec42Config>, server_name: &str) {
    crate::host::logging::init_tracing();
    let (stdin, stdout) = (tokio::io::stdin(), tokio::io::stdout());
    let projects = ProjectRegistry::new(
        config.services.clone(),
        config.project_library_catalog.clone(),
        config.standard_library_availability,
    );
    let start_time = Instant::now();
    let server_name = server_name.to_string();
    let custom_rpc_methods = config.custom_rpc_method_names();
    let service_config = Arc::clone(&config);
    let runtime_config = Arc::new(std::sync::OnceLock::<RuntimeConfig>::new());
    let generator_service = Arc::new(GeneratorService::new());

    let mut builder = LspService::build(move |client| Backend {
        client,
        projects: projects.clone(),
        config: Arc::clone(&service_config),
        start_time,
        server_name: server_name.clone(),
        runtime_config: Arc::clone(&runtime_config),
        generator_service: Arc::clone(&generator_service),
        project_library_watch: Default::default(),
    })
    // TODO(follow-up): Model projections and diagrams return as generator plugins consuming
    // typed immutable-model queries. Do not restore the legacy graph DTO custom methods.
    .custom_method("sysml/featureInspector", Backend::sysml_feature_inspector)
    .custom_method("sysml/serverStats", Backend::sysml_server_stats)
    .custom_method("sysml/clearCache", Backend::sysml_clear_cache)
    .custom_method("sysml/librarySearch", Backend::sysml_library_search)
    .custom_method("spec42/generate", Backend::spec42_generate)
    .custom_method("spec42/diagramViews", Backend::spec42_diagram_views)
    .custom_method(
        generation::DIAGRAM_PRESENTATION_METHOD,
        Backend::spec42_diagram_presentation,
    )
    .custom_method("spec42/diagram", Backend::spec42_diagram)
    .custom_method("spec42/modelEdit", Backend::spec42_model_edit)
    .custom_method(
        "spec42/modelEditAffordances",
        Backend::spec42_model_edit_affordances,
    )
    .custom_method("spec42/modelEditTypes", Backend::spec42_model_edit_types)
    .custom_method("spec42/viewSuggestions", Backend::spec42_view_suggestions)
    .custom_method("spec42/viewLayout", Backend::spec42_view_layout)
    .custom_method("spec42/layout", Backend::spec42_layout)
    .custom_method("spec42/draw", Backend::spec42_draw)
    .custom_method(
        "spec42/stateTransitionViews",
        Backend::spec42_state_transition_views,
    );

    for method in custom_rpc_methods {
        let method_name: &'static str = Box::leak(method.into_boxed_str());
        builder = builder.custom_method(method_name, make_custom_rpc_handler(method_name));
    }

    let (service, socket) = builder.finish();

    // Serialize top-level LSP message handling (one message's handler body runs to
    // completion before the next starts). This restores the ordering guarantee the
    // integration test suite's `lsp_barrier` helper relies on (a request right after a
    // notification observes that notification's effects) — the old `RwLock`-based code
    // provided this "by accident" since its mutations never yielded across a task
    // boundary, so tower-lsp's default 4-way concurrent dispatch never got a chance to
    // interleave them. The actor-based `WorkspaceHandle` legitimately yields at its
    // mailbox round trip, exposing that tower-lsp does not otherwise guarantee ordering
    // between concurrently-dispatched messages (`buffer_unordered`, see
    // `tower_lsp::Server::concurrency_level`'s default of 4). This does NOT reintroduce
    // the original blocking-on-slow-work bug: the actual heavy lifting (async relink,
    // render rebuild) already runs in a detached `tokio::spawn` task outside of any
    // handler's own body, so it is not counted against this concurrency limit — only the
    // fast, actor-mediated handler bodies themselves are serialized.
    Server::new(stdin, stdout, socket)
        .concurrency_level(1)
        .serve(service)
        .await;
}

#[cfg(test)]
mod analysis_policy_tests {
    use super::*;

    #[test]
    fn pending_cancelled_and_failed_analysis_are_never_successful_positional_queries() {
        let mut state = ServerState::default();
        state.session.complete_startup();
        assert!(require_current_analysis(&state).is_ok());
        state.session.invalidate_inputs();
        assert_eq!(
            require_current_analysis(&state).unwrap_err().code,
            tower_lsp::jsonrpc::ErrorCode::ContentModified
        );
        state.session.finish_preparation_cancelled();
        assert_eq!(
            require_current_analysis(&state).unwrap_err().code,
            tower_lsp::jsonrpc::ErrorCode::ContentModified
        );
        state.session.invalidate_inputs();
        state.session.finish_preparation_failure();
        assert_eq!(
            require_current_analysis(&state).unwrap_err().code,
            tower_lsp::jsonrpc::ErrorCode::InternalError
        );
    }

    #[tokio::test]
    async fn semantic_tokens_answer_while_analysis_is_not_current_and_reject_unparsed_documents() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("model.sysml");
        let text = "package P {\n  part def Motor;\n}\n";
        std::fs::write(&source, text).unwrap();
        let root_url = Url::from_directory_path(temp.path()).unwrap();
        let uri = crate::common::util::normalize_file_uri(&Url::from_file_path(&source).unwrap());

        let projects = ProjectRegistry::new(
            sysml_query::Services::default(),
            None,
            sysml_query::StandardLibraryAvailability::Unavailable,
        );
        projects
            .configure(vec![root_url], Vec::new(), Vec::new())
            .await;
        let handle = projects.handles().pop().unwrap();

        let runtime_config = Arc::new(std::sync::OnceLock::new());
        runtime_config.set(RuntimeConfig::default()).unwrap();
        let config = Arc::new(Spec42Config::default());
        let (service, _socket) = LspService::build(move |client| Backend {
            client,
            projects: projects.clone(),
            config: Arc::clone(&config),
            start_time: Instant::now(),
            server_name: "spec42-test".to_string(),
            runtime_config: Arc::clone(&runtime_config),
            generator_service: Arc::new(GeneratorService::new()),
            project_library_watch: Default::default(),
        })
        .finish();
        let backend = service.inner();

        let full_params = SemanticTokensParams {
            work_done_progress_params: WorkDoneProgressParams::default(),
            partial_result_params: PartialResultParams::default(),
            text_document: TextDocumentIdentifier { uri: uri.clone() },
        };
        let range_params = SemanticTokensRangeParams {
            work_done_progress_params: WorkDoneProgressParams::default(),
            partial_result_params: PartialResultParams::default(),
            text_document: TextDocumentIdentifier { uri: uri.clone() },
            range: Range {
                start: Position::new(0, 0),
                end: Position::new(2, 1),
            },
        };

        // Updating, CancelledRetained, and FailedRetained all fail require_current_analysis,
        // yet semantic token handlers must keep answering from the parsed source snapshot.
        let uri_for_init = uri.clone();
        handle
            .mutate_for_test(move |state| {
                state.index.insert(
                    uri_for_init.clone(),
                    crate::session::state::IndexEntry::for_test(&uri_for_init, text),
                );
                state.session.complete_startup();
            })
            .await
            .unwrap();
        for phase in ["updating", "cancelled", "failed"] {
            handle
                .mutate_for_test(move |state| {
                    state.session.invalidate_inputs();
                    match phase {
                        "updating" => {}
                        "cancelled" => state.session.finish_preparation_cancelled(),
                        "failed" => state.session.finish_preparation_failure(),
                        _ => unreachable!(),
                    }
                })
                .await
                .unwrap();
            assert!(
                require_current_analysis(&handle.snapshot()).is_err(),
                "{phase} must not satisfy require_current_analysis"
            );

            let full = backend
                .semantic_tokens_full(full_params.clone())
                .await
                .unwrap_or_else(|err| panic!("semantic_tokens_full failed during {phase}: {err:?}"))
                .expect("expected full semantic tokens");
            let SemanticTokensResult::Tokens(full_tokens) = full else {
                panic!("expected full tokens variant");
            };
            assert!(!full_tokens.data.is_empty());

            let range = backend
                .semantic_tokens_range(range_params.clone())
                .await
                .unwrap_or_else(|err| {
                    panic!("semantic_tokens_range failed during {phase}: {err:?}")
                })
                .expect("expected range semantic tokens");
            let SemanticTokensRangeResult::Tokens(range_tokens) = range else {
                panic!("expected range tokens variant");
            };
            assert!(!range_tokens.data.is_empty());
        }

        // When parsing itself has not finished (syntax is None), both handlers still return
        // ContentModified rather than empty or lexer-only tokens.
        let uri_for_mutate = uri.clone();
        handle
            .mutate_for_test(move |state| {
                let mut entry = crate::session::state::IndexEntry::for_test(&uri_for_mutate, text);
                entry.parsed = None;
                state.index.insert(uri_for_mutate, entry);
            })
            .await
            .unwrap();

        let full_err = backend
            .semantic_tokens_full(full_params)
            .await
            .expect_err("unparsed document must reject semantic_tokens_full");
        assert_eq!(
            full_err.code,
            tower_lsp::jsonrpc::ErrorCode::ContentModified
        );
        let range_err = backend
            .semantic_tokens_range(range_params)
            .await
            .expect_err("unparsed document must reject semantic_tokens_range");
        assert_eq!(
            range_err.code,
            tower_lsp::jsonrpc::ErrorCode::ContentModified
        );
    }
}
