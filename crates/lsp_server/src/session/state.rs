use crate::language::SymbolEntry;
use session_actor::TracksRelink;
use std::sync::Arc;
use sysml_query::publication::{
    PublicationBuildFailure, PublicationSession, PublicationToken, SessionLifecycle,
};
use sysml_query::source::SourceDocument;
use sysml_query::syntax::ParsedSource;
use sysml_query::Services;
use sysml_query::StandardLibraryAvailability;
use tower_lsp::lsp_types::Url;

/// Desired source plus an optional matching syntax lease. `None` means parsing is pending.
///
/// Both are reference-counted handles, so the actor's copy-on-write clone of the whole index
/// on every mutation costs a refcount bump per entry, not a copy of every file's text and tree.
#[derive(Debug, Clone)]
pub(crate) struct IndexEntry {
    pub(crate) document: SourceDocument,
    pub(crate) parsed: Option<ParsedSource>,
    /// When `false`, the file is indexed for `sysml/librarySearch` only and is not admitted.
    pub(crate) admitted_to_publication: bool,
    /// Selected by the workspace source provider, independently of a configured library role.
    /// Such authored sources remain closure seeds even when their editor is closed.
    pub(crate) workspace_source: bool,
    /// Editor membership, version and open-interval identity travel with their source entry.
    /// Opening a library makes it an authoring surface without changing its provenance.
    pub(crate) editor_revision: Option<super::editor_documents::EditorRevision>,
}

impl IndexEntry {
    pub(crate) fn content(&self) -> &str {
        self.document.content()
    }

    pub(crate) fn syntax(&self) -> tower_lsp::jsonrpc::Result<&ParsedSource> {
        self.parsed
            .as_ref()
            .ok_or_else(|| tower_lsp::jsonrpc::Error {
                code: tower_lsp::jsonrpc::ErrorCode::ContentModified,
                message: "Source syntax is being updated".into(),
                data: None,
            })
    }

    pub(crate) fn is_editor_open(&self) -> bool {
        self.editor_revision.is_some()
    }

    pub(crate) fn editor_version(&self) -> Option<i32> {
        self.editor_revision
            .as_ref()
            .and_then(|revision| revision.version())
    }

    pub(crate) fn open_editor(&mut self, version: Option<i32>) -> bool {
        let changed = !self.is_editor_open();
        if changed || version.is_some() {
            self.editor_revision = Some(super::editor_documents::EditorRevision::new(version));
        }
        changed
    }

    pub(crate) fn close_editor(&mut self) -> bool {
        self.editor_revision.take().is_some()
    }

    pub(crate) fn rekey_editor_owner(&mut self) {
        if let Some(revision) = &mut self.editor_revision {
            revision.rekey_for_owner();
        }
    }

    #[cfg(test)]
    pub(crate) fn for_test(uri: &Url, content: &str) -> Self {
        let services = Services::default();
        let document = services.source.admit_url(
            uri.clone(),
            content,
            sysml_query::source::SourceKind::Workspace,
        );
        let parsed = services.syntax.parse(&document);
        Self {
            document,
            parsed: Some(parsed),
            admitted_to_publication: true,
            workspace_source: true,
            editor_revision: None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct RuntimeConfig {
    pub(crate) versioned_document_changes: bool,
    pub(crate) completion_import_resolve: bool,
    pub(crate) library_path_base: Option<std::path::PathBuf>,
    pub(crate) startup_trace_id: Option<String>,
    pub(crate) code_lens_enabled: bool,
    pub(crate) perf_logging_enabled: bool,
    /// Opt-in semantic-token merge traces (`spec42.semanticTokens.debug`).
    pub(crate) semantic_tokens_debug: bool,
    pub(crate) semantic_tokens_refresh_supported: bool,
    pub(crate) inlay_hints: Arc<std::sync::Mutex<InlayHintSettings>>,
    pub(crate) inlay_hint_refresh_supported: bool,
    /// Development-only: include library paths in the debounced workspace-wide diagnostics
    /// sweep. See `spec42.development.diagnoseLibraryPaths` and
    /// `publish_workspace_diagnostics`'s comment.
    pub(crate) diagnose_library_paths: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct InlayHintSettings {
    pub(crate) evaluated_values: bool,
    pub(crate) implicit_types: bool,
}

impl Default for InlayHintSettings {
    fn default() -> Self {
        Self {
            evaluated_values: true,
            implicit_types: true,
        }
    }
}

/// The server's live workspace state — managed exclusively by a single
/// `session_actor::SessionActor<ServerState>` (see `crate::session::WorkspaceHandle`).
/// `Clone` is required by the actor's `Arc::make_mut` clone-on-write mutation strategy; readers
/// only ever see an `Arc<ServerState>` snapshot, never a lock guard.
#[derive(Clone)]
pub(crate) struct ServerState {
    pub(crate) workspace_roots: Vec<Url>,
    pub(crate) library_paths: Vec<Url>,
    pub(crate) standard_library_paths: Vec<Url>,
    pub(crate) standard_library_availability: StandardLibraryAvailability,
    /// Immutable inventory owned by the closure authority, admitted at the source barrier.
    pub(crate) library_catalog: Option<sysml_query::library::LibraryCatalog>,
    pub(crate) library_admission: sysml_query::library::LibraryAdmissionPolicy,
    /// Manifest-owned bindings change only through project rediscovery, not editor defaults.
    pub(crate) library_paths_follow_host_defaults: bool,
    /// The one set of services this host publishes through.
    pub(crate) services: Services,
    /// The publication lifecycle and the current immutable publication.
    pub(crate) session: PublicationSession,
    /// Whether the host has sent readiness for this startup/library-reindex epoch.
    pub(crate) diagnostic_readiness: super::readiness::DiagnosticReadiness,
    /// Changes only when admitted semantic inputs/reporting change. Guards model mirroring from
    /// edits that race construction without treating search-only bookkeeping as semantic change.
    pub(crate) semantic_revision: u64,
    /// Ordered desired source state; ingestion can advance ahead of semantic construction.
    pub(crate) index: std::collections::HashMap<Url, IndexEntry>,
    /// Opaque source/syntax handles paired with `session.current()`, replaced only at admission.
    pub(crate) published_index: Arc<std::collections::HashMap<Url, IndexEntry>>,
    pub(crate) published_library_paths: Arc<[Url]>,
    /// Presentation projection derived only from `session.current()` at the admission barrier.
    pub(crate) semantic_symbols: Arc<[SymbolEntry]>,
    /// Parser-recovery search entries for documents deliberately excluded from publication.
    pub(crate) recovery_search_symbols: Arc<Vec<SymbolEntry>>,
    /// Last explicitly observed construction failure. The last good model remains readable.
    pub(crate) publication_failure: Option<Arc<PublicationBuildFailure>>,
}

impl Default for ServerState {
    fn default() -> Self {
        Self::new(Services::new())
    }
}

impl ServerState {
    /// Source discovery failure belongs to its configuration epoch. Editing a buffer cannot
    /// make those missing inputs ready or discard the retained failure.
    pub(crate) fn invalidate_inputs(&mut self) {
        self.session.invalidate_inputs();
        if self.diagnostic_readiness.source_inputs_pending() && self.publication_failure.is_some() {
            self.session.finish_preparation_failure();
        }
    }

    pub(crate) fn new(services: Services) -> Self {
        let session = services.publication.session_empty();
        Self::with_session(services, session)
    }

    fn with_session(services: Services, session: PublicationSession) -> Self {
        Self {
            workspace_roots: Vec::new(),
            library_paths: Vec::new(),
            standard_library_paths: Vec::new(),
            standard_library_availability: StandardLibraryAvailability::Unavailable,
            library_catalog: None,
            library_paths_follow_host_defaults: true,
            library_admission: if crate::common::util::library_full_scan_enabled() {
                sysml_query::library::LibraryAdmissionPolicy::All
            } else {
                sysml_query::library::LibraryAdmissionPolicy::Referenced
            },
            services,
            session,
            diagnostic_readiness: super::readiness::DiagnosticReadiness::default(),
            semantic_revision: 0,
            index: std::collections::HashMap::new(),
            published_index: Arc::default(),
            published_library_paths: Arc::default(),
            semantic_symbols: Arc::from([]),
            recovery_search_symbols: Arc::default(),
            publication_failure: None,
        }
    }

    pub(crate) fn is_editor_open(&self, uri: &Url) -> bool {
        self.index.get(uri).is_some_and(IndexEntry::is_editor_open)
    }

    pub(crate) fn editor_documents(&self) -> impl Iterator<Item = (&Url, &IndexEntry)> {
        self.index
            .iter()
            .filter(|(_, entry)| entry.is_editor_open())
    }

    /// Called in the same actor turn that admits the matching model. These are source inputs,
    /// not cached semantic derivations; failed/superseded work never changes this reader pair.
    pub(crate) fn publish_source_snapshot(&mut self) {
        self.published_index = Arc::new(self.index.clone());
        self.published_library_paths = self.library_paths.clone().into();
    }

    /// The current immutable publication.
    pub(crate) fn published_model(&self) -> &Arc<sysml_query::resolved_slice::PublishedModel> {
        self.session.current()
    }
}

impl TracksRelink for ServerState {
    type Token = PublicationToken;

    fn is_token_current(&self, token: &PublicationToken) -> bool {
        self.session.is_publication_current(token)
    }

    fn rekey_for_actor(&mut self) {
        self.session.rekey_for_owner();
        self.diagnostic_readiness.rekey_for_owner();
        for entry in self.index.values_mut() {
            entry.rekey_editor_owner();
        }
    }
}

/// Shared accessors letting `workspace/services.rs`'s free functions stay agnostic of the
/// concrete state type (kept as a trait rather than inlined directly against `ServerState`
/// since several of those functions are also exercised in isolation by their own unit tests).
pub(crate) trait DocumentStore {
    fn index(&self) -> &std::collections::HashMap<Url, IndexEntry>;
    fn index_mut(&mut self) -> &mut std::collections::HashMap<Url, IndexEntry>;
    fn recovery_search_symbols_mut(&mut self) -> &mut Vec<SymbolEntry>;
    /// The services this store admits and parses through.
    fn services(&self) -> &Services;
    /// Configured library roots: generic libraries first, then the standard library.
    fn library_roots(&self) -> (&[Url], &[Url]);
    fn standard_library_availability(&self) -> StandardLibraryAvailability;
    fn has_library_catalog(&self) -> bool {
        false
    }
    /// Documents the editor has open, whose diagnostics are reported whatever their provenance.
    fn is_editor_open(&self, uri: &Url) -> bool {
        self.index()
            .get(uri)
            .is_some_and(IndexEntry::is_editor_open)
    }
}

impl DocumentStore for ServerState {
    fn has_library_catalog(&self) -> bool {
        self.library_catalog.is_some()
    }
    fn index(&self) -> &std::collections::HashMap<Url, IndexEntry> {
        &self.index
    }
    fn index_mut(&mut self) -> &mut std::collections::HashMap<Url, IndexEntry> {
        &mut self.index
    }
    fn recovery_search_symbols_mut(&mut self) -> &mut Vec<SymbolEntry> {
        Arc::make_mut(&mut self.recovery_search_symbols)
    }
    fn services(&self) -> &Services {
        &self.services
    }
    fn library_roots(&self) -> (&[Url], &[Url]) {
        (&self.library_paths, &self.standard_library_paths)
    }
    fn standard_library_availability(&self) -> StandardLibraryAvailability {
        self.standard_library_availability
    }
}

/// Rebuilds the published model for the current index.
///
/// The configured libraries are admitted so that workspace references resolve against them; a
/// model without them has no `ScalarValues::Real` and no `Base::Anything` to resolve to. They are
/// handed to the workspace-owned publication coordinator, which alone decides whether its settled
/// library stratum can be reused.
pub(crate) fn publication_inputs(
    state: &impl DocumentStore,
) -> (
    Vec<SourceDocument>,
    Vec<Box<str>>,
    StandardLibraryAvailability,
) {
    use sysml_query::source::SourceKind;

    let (library_paths, standard_library_paths) = state.library_roots();
    let mut documents = Vec::new();
    let mut entries = state
        .index()
        .iter()
        .filter(|(_, entry)| {
            entry.admitted_to_publication
                || (state.has_library_catalog()
                    && (entry.workspace_source || entry.is_editor_open()))
        })
        .collect::<Vec<_>>();
    // Sorted so the stratum key is a property of the library's content rather than of hash-map
    // iteration order.
    entries.sort_by(|(left, _), (right, _)| left.as_str().cmp(right.as_str()));
    let mut reported: Vec<Box<str>> = Vec::new();
    for (uri, entry) in entries {
        let standard = entry.document.kind() == SourceKind::StandardLibrary
            || crate::common::util::uri_under_any_library(uri, standard_library_paths);
        let library = standard
            || entry.document.kind().is_library()
            || crate::common::util::uri_under_any_library(uri, library_paths);
        // A library file the editor has open is being authored, so its diagnostics are reported
        // even though its provenance keeps it out of the workspace's own set.
        if library && state.is_editor_open(uri) {
            reported.push(uri.as_str().into());
        }
        let kind = if standard {
            SourceKind::StandardLibrary
        } else if library {
            SourceKind::Library
        } else {
            SourceKind::Workspace
        };
        // Closed library membership is selected afresh by the canonical closure for each
        // publication. Only workspace and explicitly authored library buffers seed that query.
        if state.has_library_catalog()
            && library
            && !entry.workspace_source
            && !state.is_editor_open(uri)
        {
            continue;
        }
        documents.push(entry.document.with_kind(kind));
    }

    // A failed rebuild must not replace the last coherent publication. Readers may continue using
    // the older state until the coordinator can atomically produce a new one.
    (documents, reported, state.standard_library_availability())
}

/// The documents the debounced workspace-wide diagnostics sweep republishes.
///
/// The sweep is O(project files) and runs on a debounce after every edit, so library files are
/// excluded unless `diagnose_library_paths` (the `spec42.development.diagnoseLibraryPaths`
/// opt-in) asks for full coverage. Both root sets have to be checked: `library_paths` holds only
/// the configured KPAR / domain libraries, while the bundled standard library lives in
/// `standard_library_paths`. Checking `library_paths` alone let every bundled-stdlib file the
/// startup closure parsed into the index fall through and get re-diagnosed on every keystroke.
/// Mirrors the library classification in [`publication_inputs`].
pub(crate) fn workspace_sweep_targets(
    state: &impl DocumentStore,
    diagnose_library_paths: bool,
) -> Vec<Url> {
    let (library_paths, standard_library_paths) = state.library_roots();
    state
        .index()
        .keys()
        .filter(|uri| {
            diagnose_library_paths
                || (!crate::common::util::uri_under_any_library(uri, library_paths)
                    && !crate::common::util::uri_under_any_library(uri, standard_library_paths))
        })
        .cloned()
        .collect()
}

/// Replaces the symbol projection from the committed immutable publication.
pub(crate) fn refresh_symbol_table_from_publication(state: &mut ServerState) {
    let model = Arc::clone(state.session.current());
    let mut symbols = Vec::new();
    let mut uris = state.index.keys().cloned().collect::<Vec<_>>();
    uris.sort();
    for uri in uris {
        symbols.extend(crate::language::symbol_entries_for_uri(&model, &uri));
    }
    state.semantic_symbols = Arc::from(symbols);
}

pub(crate) fn supports_semantic_queries(lifecycle: SessionLifecycle) -> bool {
    matches!(
        lifecycle,
        SessionLifecycle::Ready | SessionLifecycle::Reindexing
    )
}

#[derive(Debug, Default)]
pub(crate) struct ScanSummary {
    pub(crate) roots_scanned: usize,
    pub(crate) roots_skipped_non_file: usize,
    pub(crate) candidate_files: usize,
    pub(crate) files_loaded: usize,
    pub(crate) read_failures: usize,
    pub(crate) uri_failures: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authored_seeds_do_not_depend_on_the_previous_library_selection() {
        let mut state = ServerState::default();
        state.library_catalog = Some(state.services.library.catalog_from_documents(Vec::new()));
        let workspace = Url::parse("memory://seeds/workspace.sysml").unwrap();
        let opened = Url::parse("memory://seeds/opened.sysml").unwrap();
        let closed = Url::parse("memory://seeds/closed.sysml").unwrap();
        let mut workspace_entry = IndexEntry::for_test(&workspace, "package Workspace;");
        workspace_entry.admitted_to_publication = false;
        state.index.insert(workspace.clone(), workspace_entry);
        for (uri, open) in [(&opened, true), (&closed, false)] {
            let mut entry = IndexEntry::for_test(uri, "package Library;");
            entry.document = entry
                .document
                .with_kind(sysml_query::source::SourceKind::Library);
            entry.workspace_source = false;
            entry.admitted_to_publication = !open;
            if open {
                entry.open_editor(Some(3));
            }
            state.index.insert(uri.clone(), entry);
        }
        let (documents, reported, _) = publication_inputs(&state);
        assert_eq!(
            documents
                .iter()
                .map(|document| document.uri().clone())
                .collect::<Vec<_>>(),
            vec![opened.clone(), workspace]
        );
        assert_eq!(reported, vec![Box::<str>::from(opened.as_str())]);
    }

    #[test]
    fn server_state_is_clone() {
        fn assert_clone<T: Clone>() {}
        assert_clone::<ServerState>();
    }

    #[test]
    fn workspace_sweep_excludes_both_library_root_sets() {
        // `file:///libs/lib.sysml` sits under `standard_library_paths` (via `state_with`);
        // add a generic KPAR library file under `library_paths` too.
        let mut state = state_with("package Lib {}", "package W {}");
        state
            .library_paths
            .push(Url::parse("file:///kpar/domain/").expect("kpar root"));
        state.index.insert(
            Url::parse("file:///kpar/domain/domain.sysml").expect("kpar uri"),
            IndexEntry::for_test(
                &Url::parse("file:///kpar/domain/domain.sysml").expect("kpar uri"),
                "package Domain {}",
            ),
        );

        // Default sweep: only the workspace document, neither library file.
        let targets = workspace_sweep_targets(&state, false);
        assert_eq!(
            targets,
            vec![Url::parse("file:///model.sysml").expect("workspace uri")],
        );

        // `diagnoseLibraryPaths` opt-in: every indexed document, libraries included.
        let mut all = workspace_sweep_targets(&state, true);
        all.sort();
        assert_eq!(
            all,
            vec![
                Url::parse("file:///kpar/domain/domain.sysml").expect("kpar uri"),
                Url::parse("file:///libs/lib.sysml").expect("library uri"),
                Url::parse("file:///model.sysml").expect("workspace uri"),
            ],
        );
    }

    fn state_with(library: &str, workspace: &str) -> ServerState {
        let library_root = Url::parse("file:///libs/").expect("library root");
        let library_uri = Url::parse("file:///libs/lib.sysml").expect("library uri");
        let workspace_uri = Url::parse("file:///model.sysml").expect("workspace uri");
        let mut state = ServerState {
            standard_library_paths: vec![library_root],
            ..ServerState::default()
        };
        for (uri, content) in [(library_uri, library), (workspace_uri, workspace)] {
            let entry = IndexEntry::for_test(&uri, content);
            state.index.insert(uri, entry);
        }
        state
    }

    async fn publish(state: &mut ServerState) {
        use sysml_query::publication::{PublicationOutcome, SemanticBuild};
        let (documents, reported, availability) = publication_inputs(state);
        let prepared = state
            .services
            .publication
            .prepare_with_standard_library_availability(&documents, availability, reported)
            .unwrap();
        let token = state.session.begin_build(prepared.identity().clone());
        let completion = state
            .services
            .publication
            .construct(SemanticBuild::new(token, prepared));
        assert_eq!(
            completion.admit(&mut state.session),
            PublicationOutcome::Published
        );
        state.publish_source_snapshot();
    }

    /// Without the configured libraries in the publication, every reference into them is
    /// unresolved -- which is what the workspace-only build did.
    #[tokio::test]
    async fn the_published_model_resolves_against_configured_libraries() {
        let mut state = state_with(
            "standard library package Lib { part def Wheel; }",
            "package W { part w : Lib::Wheel; }",
        );
        publish(&mut state).await;

        let model = state.session.current();
        let symbols = match model.inspection().document_symbols("file:///model.sysml") {
            sysml_query::resolved_slice::QueryOutcome {
                answer: sysml_query::resolved_slice::QueryAnswer::Resolved(entries),
                ..
            } => entries,
            other => panic!("expected document symbols, got: {other:?}"),
        };
        let usage = symbols
            .iter()
            .find(|entry| model.qualified_name(entry.identity) == Some("W::w"))
            .expect("the workspace usage");
        let types = match model.types().direct_types(usage.identity) {
            sysml_query::resolved_slice::QueryOutcome {
                answer: sysml_query::resolved_slice::QueryAnswer::Resolved(types),
                ..
            } => types,
            other => panic!("expected settled types, got: {other:?}"),
        };
        assert_eq!(
            types.len(),
            1,
            "the usage must be typed by the library's declaration, got: {types:?}"
        );
    }

    #[tokio::test]
    async fn the_live_authority_resolves_against_a_generic_library() {
        let mut state = state_with(
            "library package Domain { part def Wheel; }",
            "package App { part w : Domain::Wheel; }",
        );
        state.library_paths = std::mem::take(&mut state.standard_library_paths);
        publish(&mut state).await;
        let model = Arc::clone(state.session.current());
        let symbols = match model.inspection().document_symbols("file:///model.sysml") {
            sysml_query::resolved_slice::QueryOutcome {
                answer: sysml_query::resolved_slice::QueryAnswer::Resolved(symbols),
                ..
            } => symbols,
            other => panic!("workspace usage: {other:?}"),
        };
        let symbol = symbols
            .iter()
            .find(|symbol| model.qualified_name(symbol.identity) == Some("App::w"))
            .unwrap();
        assert!(matches!(
            model.types().direct_types(symbol.identity),
            sysml_query::resolved_slice::QueryOutcome {
                answer: sysml_query::resolved_slice::QueryAnswer::Resolved(ref types),
                ..
            } if types.len() == 1
        ));
    }

    /// The configured-library path is the path used by the live editor. It must preserve public
    /// imports settled inside the reused library stratum, not merely direct library declarations.
    #[tokio::test]
    async fn the_published_model_resolves_filters_through_library_public_imports() {
        let mut state = state_with(
            concat!(
                "standard library package StandardViewDefinitions { view def GeneralView; } ",
                "standard library package SysML { public import Systems::*; ",
                "package Systems { metaclass PartUsage; } }"
            ),
            concat!(
                "package W { private import StandardViewDefinitions::*; ",
                "part def Widget; part root : Widget; ",
                "view selected : GeneralView { expose root; filter @SysML::PartUsage; } }"
            ),
        );
        publish(&mut state).await;

        let model = state.session.current();
        let catalog = match model.diagrams().catalog() {
            sysml_query::resolved_slice::QueryOutcome {
                answer: sysml_query::resolved_slice::QueryAnswer::Resolved(catalog),
                ..
            } => catalog,
            other => panic!("expected diagram catalog, got: {other:?}"),
        };
        let view = catalog
            .iter()
            .find(|view| {
                matches!(
                    &view.reference,
                    sysml_query::resolved_slice::DiagramSemanticReference::Qualified {
                        qualified_name,
                        ..
                    } if qualified_name.as_ref() == "W::selected"
                )
            })
            .expect("selected GeneralView");
        let projection = match model.diagrams().view(view.semantic_id) {
            sysml_query::resolved_slice::QueryOutcome {
                answer: sysml_query::resolved_slice::QueryAnswer::Resolved(projection),
                ..
            } => projection,
            other => panic!("expected resolved GeneralView projection, got: {other:?}"),
        };
        assert!(
            projection.incomplete_reasons.is_empty(),
            "settled library imports must not produce an incomplete view: {:?}",
            projection.incomplete_reasons
        );
        assert!(
            !projection.elements.is_empty(),
            "the resolved filter must retain the exposed part"
        );
    }

    #[test]
    fn actor_tokens_follow_the_publication_session() {
        let mut state = ServerState::default();
        state.session.begin_startup();
        state.session.complete_startup();

        let first_token = state.session.publication();
        assert!(
            state.is_token_current(&first_token),
            "fresh publication token must be current"
        );

        state.session.invalidate_inputs();
        let second_token = state.session.publication();
        assert!(
            !state.is_token_current(&first_token),
            "superseded token must no longer be current"
        );
        assert!(
            state.is_token_current(&second_token),
            "the newly scheduled token must be current"
        );
    }
}
