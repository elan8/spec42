use super::features::{ADD_DEFAULT_VIEW_KIND, CREATE_VIEW_KIND};
use crate::host::config::Spec42Config;
use tower_lsp::lsp_types::*;

pub(crate) fn server_capabilities(
    config: &Spec42Config,
    _code_lens_enabled: bool,
) -> ServerCapabilities {
    let mut capabilities = ServerCapabilities {
        text_document_sync: Some(TextDocumentSyncCapability::Kind(
            TextDocumentSyncKind::INCREMENTAL,
        )),
        hover_provider: Some(HoverProviderCapability::Simple(true)),
        completion_provider: Some(CompletionOptions {
            resolve_provider: Some(true),
            trigger_characters: Some(vec![".".to_string(), ":".to_string()]),
            all_commit_characters: None,
            work_done_progress_options: WorkDoneProgressOptions::default(),
            completion_item: None,
        }),
        signature_help_provider: None,
        definition_provider: Some(OneOf::Left(true)),
        references_provider: Some(OneOf::Left(true)),
        rename_provider: Some(OneOf::Right(RenameOptions {
            prepare_provider: Some(true),
            work_done_progress_options: WorkDoneProgressOptions::default(),
        })),
        document_symbol_provider: Some(OneOf::Left(true)),
        document_highlight_provider: Some(OneOf::Left(true)),
        folding_range_provider: Some(FoldingRangeProviderCapability::Simple(true)),
        selection_range_provider: Some(SelectionRangeProviderCapability::Simple(true)),
        document_link_provider: Some(DocumentLinkOptions {
            resolve_provider: Some(false),
            work_done_progress_options: WorkDoneProgressOptions::default(),
        }),
        workspace_symbol_provider: Some(OneOf::Left(true)),
        code_action_provider: Some(CodeActionProviderCapability::Options(CodeActionOptions {
            code_action_kinds: Some(vec![
                CodeActionKind::QUICKFIX,
                CodeActionKind::new("source.fixAll.spec42.imports"),
                CodeActionKind::new(ADD_DEFAULT_VIEW_KIND),
                CodeActionKind::new(CREATE_VIEW_KIND),
            ]),
            resolve_provider: None,
            work_done_progress_options: WorkDoneProgressOptions::default(),
        })),
        code_lens_provider: None,
        inlay_hint_provider: Some(OneOf::Left(true)),
        linked_editing_range_provider: None,
        document_formatting_provider: Some(OneOf::Left(true)),
        // TODO(follow-up): Reintroduce monikers and call hierarchy only after their stable
        // identities and perform relationships are owned by typed immutable-model queries.
        // Do not advertise these until those typed relationships exist.
        moniker_provider: None,
        call_hierarchy_provider: None,
        experimental: Some(serde_json::json!({
            "typeHierarchyProvider": true
        })),
        semantic_tokens_provider: Some(SemanticTokensServerCapabilities::SemanticTokensOptions(
            SemanticTokensOptions {
                work_done_progress_options: WorkDoneProgressOptions::default(),
                legend: crate::semantic_tokens::legend(),
                range: Some(true),
                full: Some(SemanticTokensFullOptions::Bool(true)),
            },
        )),
        // A single-file rename in the Explorer is otherwise only visible as a delete/create pair
        // from the filesystem watcher, which is not atomic: a dependent's diagnostics can observe
        // the gap between the two events. `didRenameFiles` reports both halves of one user action
        // together, so the rebuild happens as one batch with no such window. Folder renames are
        // deliberately excluded (`matches: File`): the protocol reports only the folder URI, not
        // its contents, and the watcher's per-file delete/create pairs already rebuild correctly.
        workspace: Some(WorkspaceServerCapabilities {
            file_operations: Some(WorkspaceFileOperationsServerCapabilities {
                did_rename: Some(FileOperationRegistrationOptions {
                    filters: vec![FileOperationFilter {
                        scheme: Some("file".to_string()),
                        pattern: FileOperationPattern {
                            glob: "**/*.{sysml,kerml}".to_string(),
                            matches: Some(FileOperationPatternKind::File),
                            options: None,
                        },
                    }],
                }),
                ..WorkspaceFileOperationsServerCapabilities::default()
            }),
            ..WorkspaceServerCapabilities::default()
        }),
        ..ServerCapabilities::default()
    };

    if let Some(existing) = capabilities.experimental.take() {
        let extra_methods = config.extra_custom_method_names();
        capabilities.experimental = Some(serde_json::json!({
            "typeHierarchyProvider": existing.get("typeHierarchyProvider").and_then(|v| v.as_bool()).unwrap_or(false),
            "host": {
                "extraCustomMethods": extra_methods
            }
        }));
    }

    for augmenter in &config.capability_augmenters {
        augmenter.augment_capabilities(&mut capabilities);
    }

    capabilities
}
