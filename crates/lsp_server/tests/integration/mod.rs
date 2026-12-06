//! Integration tests for the LSP server: spawn the binary and drive it over stdio with JSON-RPC.
//!
//! Run with: `cargo test -p spec42 --test lsp_integration`
//!
//! Workspace awareness: `lsp_workspace_scan_goto_definition` uses a temp dir and proves the
//! server loads files from disk (scan). When `SYSML_V2_RELEASE_DIR` is set,
//! `lsp_workspace_scan_sysml_release` runs and validates indexing of the OMG SysML v2 repo.

mod completion;
mod concurrency_regressions;
mod definition;
mod diagnostics;
mod diagram_views;
mod draw;
mod editor_versions;
mod experimental_capabilities;
mod experimental_requests;
mod feature_inspector;
mod generation;
mod harness;
mod hover;
mod inlay_hints;
mod layout;
mod library_identity;
mod lifecycle;
mod performance;
mod project_diagnostics;
mod project_workspaces;
mod publication_parity;
mod quality_gates;
mod references;
mod rename;
mod semantic_tokens;
mod view_creation;
mod view_edit_performance;
mod workspace;

mod workflow_safety;

mod import_actions;
