use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use sysml_query::Services;
use sysml_query::StandardLibraryAvailability;
use tower_lsp::lsp_types::Url;

use crate::session::state::ServerState;
use crate::session::WorkspaceHandle;

use super::lifecycle::{project_boundary_for_uri, project_source_selected};

/// Owns the independent semantic publication for every editor-visible SysML project.
///
/// The editor folders are discovery ceilings. They are not combined into one semantic model:
/// the nearest `.project.json` (or the most-specific containing ceiling as a fallback) selects
/// exactly one handle for a document.
#[derive(Clone)]
pub(crate) struct ProjectRegistry {
    inner: Arc<RwLock<RegistryState>>,
    services: Services,
    library_catalog: Option<Arc<library_catalog::LibraryCatalog>>,
    standard_library_availability: StandardLibraryAvailability,
}

struct RegistryState {
    workspace_roots: Vec<Url>,
    library_paths: Vec<Url>,
    standard_library_paths: Vec<Url>,
    handles: BTreeMap<ProjectRoot, WorkspaceHandle>,
    admission_errors: BTreeMap<ProjectRoot, String>,
}

/// Canonical identity of one independently published editor project.
///
/// This is deliberately distinct from a document path: registry maps are keyed by semantic
/// publication owner, not by individual source documents.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct ProjectRoot(PathBuf);

#[derive(PartialEq, Eq)]
enum SourceOwnership {
    WorkspaceAuthor,
    LibraryConsumer,
}

struct DocumentOwner {
    handle: WorkspaceHandle,
    relationship: SourceOwnership,
}

type BufferHandoffs = Vec<(DocumentOwner, Vec<(Url, crate::session::state::IndexEntry)>)>;

impl DocumentOwner {
    async fn handoff(self, documents: Vec<(Url, crate::session::state::IndexEntry)>) {
        match self.relationship {
            SourceOwnership::WorkspaceAuthor => {
                let _ = self.handle.adopt_open_documents(documents).await;
            }
            SourceOwnership::LibraryConsumer => {
                let _ = self.handle.adopt_open_library_documents(documents).await;
            }
        }
    }
}

fn queue_buffer_handoff(
    batches: &mut BufferHandoffs,
    owner: DocumentOwner,
    uri: Url,
    entry: crate::session::state::IndexEntry,
) {
    if let Some((_, documents)) = batches.iter_mut().find(|(existing, _)| {
        existing.relationship == owner.relationship && existing.handle.same_session(&owner.handle)
    }) {
        documents.push((uri, entry));
    } else {
        batches.push((owner, vec![(uri, entry)]));
    }
}

impl ProjectRegistry {
    pub(crate) fn new(
        services: Services,
        library_catalog: Option<Arc<library_catalog::LibraryCatalog>>,
        standard_library_availability: StandardLibraryAvailability,
    ) -> Self {
        Self {
            inner: Arc::new(RwLock::new(RegistryState {
                workspace_roots: Vec::new(),
                library_paths: Vec::new(),
                standard_library_paths: Vec::new(),
                handles: BTreeMap::new(),
                admission_errors: BTreeMap::new(),
            })),
            services,
            library_catalog,
            standard_library_availability,
        }
    }

    pub(crate) async fn configure(
        &self,
        workspace_roots: Vec<Url>,
        library_paths: Vec<Url>,
        standard_library_paths: Vec<Url>,
    ) {
        // Capture editor-owned revisions before replacing project sessions. Manifest creation,
        // deletion, or dependency edits may change the owning boundary, but must never revert an
        // unsaved buffer to the filesystem revision during rediscovery.
        let open_documents = {
            let state = self.inner.read().expect("project registry poisoned");
            let mut documents = BTreeMap::new();
            for (root, handle) in &state.handles {
                let snapshot = handle.snapshot();
                for (uri, entry) in snapshot.editor_documents() {
                    documents
                        .entry(uri.clone())
                        .or_insert_with(Vec::new)
                        .push((root.clone(), entry.clone()));
                }
            }
            documents
        };
        // A replaced owner must stop accepting work before its successor can publish. Keeping
        // an old handle alive for a worker does not authorize it to keep notifying the client.
        for handle in self.all_handles() {
            let _ = handle.close_session().await;
        }
        let fallback_roots = workspace_roots
            .iter()
            .filter_map(|uri| uri.to_file_path().ok())
            .map(|path| canonicalize_or_self(&path))
            .collect::<Vec<_>>();
        let mut roots = fallback_roots.clone();
        roots.extend(sysml_query::source::discover_project_roots(&fallback_roots));
        roots.extend(
            open_documents
                .iter()
                .filter(|(_, owners)| owners.iter().any(|(_, entry)| entry.workspace_source))
                .filter_map(|(uri, _)| boundary_root_for_uri(uri, &workspace_roots)),
        );
        roots.sort();
        roots.dedup();
        let created = roots
            .iter()
            .map(|root| {
                (
                    root.clone(),
                    WorkspaceHandle::spawn(ServerState::new(self.services.clone())),
                )
            })
            .collect::<Vec<_>>();
        let mut admission_errors = BTreeMap::new();
        for (root, handle) in &created {
            if let Ok(uri) = Url::from_directory_path(root) {
                let (project_library_paths, project_standard_library_paths, availability, error) =
                    self.admitted_library_paths(root, &library_paths, &standard_library_paths);
                if let Some(error) = error {
                    admission_errors.insert(ProjectRoot(root.clone()), error);
                }
                let _ = handle
                    .set_startup_config(
                        vec![uri],
                        project_library_paths,
                        project_standard_library_paths,
                        availability,
                        !root
                            .join(sysml_query::source::PROJECT_MANIFEST_FILE)
                            .is_file(),
                    )
                    .await;
            }
        }
        // Stage the replacement privately. Queries retain the explicitly closed old owners
        // until every new owner has received its buffers; no half-migrated registry is exposed.
        let replacement = Self {
            inner: Arc::new(RwLock::new(RegistryState {
                workspace_roots,
                library_paths,
                standard_library_paths,
                handles: created
                    .into_iter()
                    .map(|(root, handle)| (ProjectRoot(root), handle))
                    .collect(),
                admission_errors,
            })),
            ..self.clone()
        };
        let mut retained_buffers = Vec::new();
        for (uri, owners) in &open_documents {
            for (old_root, entry) in owners {
                if entry.workspace_source {
                    if let Some(handle) = replacement.existing_handle_for_uri(uri) {
                        queue_buffer_handoff(
                            &mut retained_buffers,
                            DocumentOwner {
                                handle,
                                relationship: SourceOwnership::WorkspaceAuthor,
                            },
                            uri.clone(),
                            entry.clone(),
                        );
                    }
                } else {
                    let handle = replacement
                        .inner
                        .read()
                        .expect("project registry poisoned")
                        .handles
                        .get(old_root)
                        .cloned();
                    if let Some(handle) = handle {
                        queue_buffer_handoff(
                            &mut retained_buffers,
                            DocumentOwner {
                                handle,
                                relationship: SourceOwnership::LibraryConsumer,
                            },
                            uri.clone(),
                            entry.clone(),
                        );
                    }
                }
            }
        }
        for (owner, documents) in retained_buffers {
            owner.handoff(documents).await;
        }
        let mut routed_buffers = Vec::new();
        for (uri, previous_owners) in open_documents {
            // Source ingestion fans one editor revision out in order. Prefer the workspace
            // author's provenance when that same buffer was also admitted by consumers.
            let entry = previous_owners
                .iter()
                .find(|(_, entry)| entry.workspace_source)
                .or_else(|| previous_owners.first())
                .map(|(_, entry)| entry)
                .expect("an open buffer has an owner");
            for owner in replacement.document_owners(&uri, true).await {
                let retained = owner
                    .handle
                    .snapshot()
                    .index
                    .get(&uri)
                    .filter(|entry| entry.is_editor_open())
                    .cloned()
                    .unwrap_or_else(|| entry.clone());
                queue_buffer_handoff(&mut routed_buffers, owner, uri.clone(), retained);
            }
        }
        for (owner, documents) in routed_buffers {
            owner.handoff(documents).await;
        }
        let mut staged = replacement
            .inner
            .write()
            .expect("project registry poisoned");
        let mut state = self.inner.write().expect("project registry poisoned");
        std::mem::swap(&mut *state, &mut *staged);
    }

    pub(crate) async fn rediscover(&self) {
        let (workspace_roots, library_paths, standard_library_paths) = {
            let state = self.inner.read().expect("project registry poisoned");
            (
                state.workspace_roots.clone(),
                state.library_paths.clone(),
                state.standard_library_paths.clone(),
            )
        };
        self.configure(workspace_roots, library_paths, standard_library_paths)
            .await;
    }

    pub(crate) async fn handle_for_uri(&self, uri: &Url) -> Option<WorkspaceHandle> {
        if let Some(handle) = self.existing_handle_for_uri(uri) {
            let boundary_root = self.boundary_root(uri)?;
            let existing_root = handle
                .snapshot()
                .workspace_roots
                .first()
                .and_then(|root| root.to_file_path().ok())
                .map(|root| canonicalize_or_self(&root));
            if existing_root.as_ref() == Some(&boundary_root) {
                return Some(handle);
            }
        }
        let root = self.boundary_root(uri)?;
        let (library_paths, standard_library_paths) = {
            let state = self.inner.read().expect("project registry poisoned");
            (
                state.library_paths.clone(),
                state.standard_library_paths.clone(),
            )
        };
        let handle = WorkspaceHandle::spawn(ServerState::new(self.services.clone()));
        let root_uri = Url::from_directory_path(&root).ok()?;
        let (library_paths, standard_library_paths, availability, admission_error) =
            self.admitted_library_paths(&root, &library_paths, &standard_library_paths);
        let _ = handle
            .set_startup_config(
                vec![root_uri],
                library_paths,
                standard_library_paths,
                availability,
                !root
                    .join(sysml_query::source::PROJECT_MANIFEST_FILE)
                    .is_file(),
            )
            .await;
        // Lazily-created loose projects did not participate in the initialize-time scan. They
        // must nevertheless cross the publication lifecycle barrier before didOpen diagnostics
        // and semantic requests can observe their first authored document.
        let _ = handle.complete_startup().await;
        let mut state = self.inner.write().expect("project registry poisoned");
        if let Some(error) = admission_error {
            state
                .admission_errors
                .insert(ProjectRoot(root.clone()), error);
        }
        Some(
            state
                .handles
                .entry(ProjectRoot(root))
                .or_insert_with(|| handle.clone())
                .clone(),
        )
    }

    pub(crate) fn existing_handle_for_uri(&self, uri: &Url) -> Option<WorkspaceHandle> {
        let root = self.boundary_root(uri)?;
        self.inner
            .read()
            .expect("project registry poisoned")
            .handles
            .get(&ProjectRoot(root))
            .cloned()
    }

    pub(crate) fn handles(&self) -> Vec<WorkspaceHandle> {
        let state = self.inner.read().expect("project registry poisoned");
        state
            .handles
            .iter()
            .filter(|(root, _)| !state.admission_errors.contains_key(*root))
            .map(|(_, handle)| handle.clone())
            .collect()
    }

    pub(crate) fn all_handles(&self) -> Vec<WorkspaceHandle> {
        self.inner
            .read()
            .expect("project registry poisoned")
            .handles
            .values()
            .cloned()
            .collect()
    }

    /// The root a document's tool-owned files (`.spec42/`) live under, and whether it is a
    /// manifest project rather than the editor-root fallback. `None` for a loose document, which
    /// has no root that stays the same however it is opened.
    pub(crate) fn tool_root(&self, uri: &Url) -> Option<(PathBuf, bool)> {
        let roots = self
            .inner
            .read()
            .expect("project registry poisoned")
            .workspace_roots
            .clone();
        let boundary = project_boundary_for_uri(uri, &roots)?;
        Some((
            boundary.project_root().to_path_buf(),
            boundary.project_manifest().is_some(),
        ))
    }

    pub(crate) fn has_workspace_roots(&self) -> bool {
        !self
            .inner
            .read()
            .expect("project registry poisoned")
            .workspace_roots
            .is_empty()
    }

    pub(crate) fn set_library_defaults(&self, library_paths: Vec<Url>) {
        self.inner
            .write()
            .expect("project registry poisoned")
            .library_paths = library_paths;
    }

    /// The workspace authoring owner and every library consumer ingest the same source event.
    /// Library admission must not hide an independently configured workspace publication.
    pub(crate) async fn mutation_handles_for_uri(
        &self,
        uri: &Url,
        create_workspace: bool,
    ) -> Vec<WorkspaceHandle> {
        self.document_owners(uri, create_workspace)
            .await
            .into_iter()
            .map(|owner| owner.handle)
            .collect()
    }

    /// The same ownership plan governs live events and replacement-session buffer handoff.
    async fn document_owners(&self, uri: &Url, create_workspace: bool) -> Vec<DocumentOwner> {
        let mut handles = self.handles_admitting_library_uri(uri);
        let library_without_workspace = !handles.is_empty() && {
            let roots = self
                .inner
                .read()
                .expect("project registry poisoned")
                .workspace_roots
                .clone();
            project_boundary_for_uri(uri, &roots).is_none()
        };
        let workspace = if library_without_workspace {
            // An installed/external library is authored through its consumers. Opening it must
            // not create an unrelated loose publication, whose diagnostics and identity would
            // then compete with those consumers. Preserve a genuine pre-existing authoring owner.
            self.existing_handle_for_uri(uri).filter(|handle| {
                let state = handle.snapshot();
                state
                    .index
                    .get(&crate::common::util::normalize_file_uri(uri))
                    .is_some_and(|entry| entry.workspace_source)
            })
        } else if create_workspace {
            self.handle_for_uri(uri).await
        } else {
            self.existing_handle_for_uri(uri)
        };
        let mut owners = Vec::new();
        if let Some(workspace) = workspace {
            if self.admission_error_for_uri(uri).is_none() {
                handles.retain(|handle| !handle.same_session(&workspace));
                owners.push(DocumentOwner {
                    handle: workspace,
                    relationship: SourceOwnership::WorkspaceAuthor,
                });
            }
        }
        owners.extend(handles.into_iter().map(|handle| DocumentOwner {
            handle,
            relationship: SourceOwnership::LibraryConsumer,
        }));
        owners
    }

    /// Route reads to an owning publication, including admitted documents outside its root.
    /// Shared libraries need an explicit project context rather than an arbitrary consumer.
    pub(crate) fn query_handle_for_uri(
        &self,
        uri: &Url,
        project_uri: Option<&Url>,
    ) -> Result<WorkspaceHandle, String> {
        if let Some(error) = self.admission_error_for_uri(uri) {
            return Err(error);
        }
        // Workspace and loose documents already have an owner. Project provenance only
        // disambiguates library reads; a previous editor's context cannot override ownership.
        if let Some(handle) = self.existing_handle_for_uri(uri) {
            return Ok(handle);
        }
        if let Some(project_uri) = project_uri {
            if let Some(error) = self.admission_error_for_uri(project_uri) {
                return Err(error);
            }
            let handle = self.existing_handle_for_uri(project_uri).ok_or_else(|| {
                "project context URI is outside the configured workspace projects".to_owned()
            })?;
            let admits_library = self
                .handles_admitting_library_uri(uri)
                .iter()
                .any(|consumer| consumer.same_session(&handle));
            return if admits_library {
                Ok(handle)
            } else {
                Err("document URI is not admitted by the requested project".to_owned())
            };
        }
        let handles = self.handles_admitting_library_uri(uri);
        match handles.as_slice() {
            [handle] => Ok(handle.clone()),
            [] => Err("document URI is outside the configured workspace projects".to_owned()),
            _ => self
                .shared_library_handle(uri, &handles)
                .ok_or_else(|| "shared library document requires project provenance".to_owned()),
        }
    }

    /// The project that answers a context-free read of a library document several projects
    /// admit. Editor requests about a library document the user opened (highlighting, outline,
    /// folding, hover) carry no project. When every admitting project admits it from the same
    /// library root on disk, they publish the same source for it, and a library resolves against
    /// its own library, so any of them gives the same answer: the first in root order does.
    /// Projects that admit it from different roots stay ambiguous.
    fn shared_library_handle(
        &self,
        uri: &Url,
        handles: &[WorkspaceHandle],
    ) -> Option<WorkspaceHandle> {
        let document = canonicalize_or_self(&uri.to_file_path().ok()?);
        let mut admitting_roots = handles.iter().map(|handle| {
            let snapshot = handle.snapshot();
            snapshot
                .library_paths
                .iter()
                .chain(&snapshot.standard_library_paths)
                .filter_map(|root| root.to_file_path().ok())
                .map(|root| canonicalize_or_self(&root))
                .filter(|root| document.starts_with(root))
                .max_by_key(|root| root.components().count())
        });
        let first = admitting_roots.next()??;
        admitting_roots
            .all(|root| root.as_ref() == Some(&first))
            .then(|| handles.first().cloned())
            .flatten()
    }

    /// Every project publication that explicitly admits this library document.
    ///
    /// A library can be shared by several projects, so editor mutations to an opened library
    /// document fan out to each consumer instead of being assigned to an arbitrary project.
    pub(crate) fn handles_admitting_library_uri(&self, uri: &Url) -> Vec<WorkspaceHandle> {
        let Ok(document_path) = uri.to_file_path() else {
            return Vec::new();
        };
        let document_path = canonicalize_or_self(&document_path);
        let uri = crate::common::util::normalize_file_uri(uri);
        self.handles()
            .into_iter()
            .filter(|handle| {
                let snapshot = handle.snapshot();
                snapshot.index.get(&uri).is_some_and(|entry| {
                    entry.is_editor_open() && entry.document.kind().is_library()
                }) || snapshot
                    .library_paths
                    .iter()
                    .chain(&snapshot.standard_library_paths)
                    .filter_map(|root| root.to_file_path().ok())
                    .map(|root| canonicalize_or_self(&root))
                    .any(|root| document_path.starts_with(root))
            })
            .collect()
    }

    pub(crate) fn admission_errors(&self) -> Vec<(PathBuf, String)> {
        self.inner
            .read()
            .expect("project registry poisoned")
            .admission_errors
            .iter()
            .map(|(root, error)| (root.0.clone(), error.clone()))
            .collect()
    }

    /// Declared project directory dependencies, including those preventing admission.
    /// Discovery uses the source authority even when a project has no usable publication.
    pub(crate) fn declared_library_paths(&self) -> BTreeSet<PathBuf> {
        let roots = self
            .inner
            .read()
            .expect("project registry poisoned")
            .handles
            .keys()
            .map(|root| root.0.clone())
            .collect::<Vec<_>>();
        roots
            .iter()
            .filter_map(|root| {
                sysml_query::source::ProjectSourceScope::declared_library_paths(root).ok()
            })
            .flatten()
            .collect()
    }

    pub(crate) fn declared_library_topology_changed(paths: &BTreeSet<PathBuf>, uri: &Url) -> bool {
        let event = crate::common::util::normalize_file_uri(uri);
        paths.iter().any(|path| {
            library_root_url(path).is_some_and(|root| {
                sysml_query::source::uri_under_any(&root, std::slice::from_ref(&event))
            })
        })
    }

    pub(crate) fn is_project_watch_uri(&self, uri: &Url) -> bool {
        let roots = self
            .inner
            .read()
            .expect("project registry poisoned")
            .workspace_roots
            .clone();
        let uri = crate::common::util::normalize_file_uri(uri);
        project_boundary_for_uri(&uri, &roots).is_some()
            || self.existing_handle_for_uri(&uri).is_some()
    }

    pub(crate) fn admission_error_for_uri(&self, uri: &Url) -> Option<String> {
        let root = self.boundary_root(uri)?;
        self.inner
            .read()
            .expect("project registry poisoned")
            .admission_errors
            .get(&ProjectRoot(root))
            .cloned()
    }

    fn boundary_root(&self, uri: &Url) -> Option<PathBuf> {
        let state = self.inner.read().expect("project registry poisoned");
        let roots = state.workspace_roots.clone();
        if roots.is_empty() {
            let path = uri.to_file_path().ok()?;
            let parent = canonicalize_or_self(path.parent()?);
            if parent
                .join(sysml_query::source::PROJECT_MANIFEST_FILE)
                .is_file()
            {
                return Some(parent);
            }
            // With no editor root there is no safe filesystem ceiling to walk toward. Preserve
            // the historical loose-document workspace by sharing the first manifestless session;
            // explicit manifests still create their own publication above.
            if let Some(root) = state.handles.keys().next() {
                return Some(root.0.clone());
            }
            return Some(parent);
        }
        drop(state);
        boundary_root_for_uri(uri, &roots)
    }

    fn admitted_library_paths(
        &self,
        root: &Path,
        fallback_library_paths: &[Url],
        fallback_standard_library_paths: &[Url],
    ) -> (
        Vec<Url>,
        Vec<Url>,
        StandardLibraryAvailability,
        Option<String>,
    ) {
        let scope = match sysml_query::source::ProjectSourceScope::load(root) {
            Ok(scope) => scope,
            Err(error) => {
                return (
                    Vec::new(),
                    Vec::new(),
                    self.standard_library_availability,
                    Some(error.to_string()),
                );
            }
        };
        let with_project_libraries = |mut paths: Vec<Url>| {
            for library in scope.library_paths() {
                let Some(url) = library_root_url(library) else {
                    continue;
                };
                if !paths.iter().any(|existing| existing == &url) {
                    paths.push(url);
                }
            }
            paths
        };
        let Some(catalog) = &self.library_catalog else {
            let manifest = root.join(sysml_query::source::PROJECT_MANIFEST_FILE);
            if manifest.is_file() {
                let resolutions =
                    match library_catalog::resolve_project_manifest_dependencies(&manifest, &[]) {
                        Ok(resolutions) => resolutions,
                        Err(error) => {
                            return (
                                Vec::new(),
                                Vec::new(),
                                self.standard_library_availability,
                                Some(error),
                            )
                        }
                    };
                if resolutions.is_empty() {
                    return (
                        with_project_libraries(fallback_standard_library_paths.to_vec()),
                        fallback_standard_library_paths.to_vec(),
                        self.standard_library_availability,
                        None,
                    );
                }
                return (
                    Vec::new(),
                    Vec::new(),
                    self.standard_library_availability,
                    Some(format!(
                        "Project dependencies from {} were not satisfied because this LSP host supplied no library catalog: {}.",
                        manifest.display(),
                        serde_json::to_string(&resolutions)
                            .unwrap_or_else(|_| "unresolved dependencies".to_string())
                    )),
                );
            }
            return (
                with_project_libraries(fallback_library_paths.to_vec()),
                fallback_standard_library_paths.to_vec(),
                self.standard_library_availability,
                None,
            );
        };
        match library_catalog::resolve_project_dependency_admission(root, catalog) {
            Ok(admission) if admission.manifest_present => (
                with_project_libraries(
                    admission
                        .library_roots
                        .iter()
                        .filter_map(|root| library_root_url(root))
                        .collect(),
                ),
                admission
                    .standard_library_roots
                    .iter()
                    .filter_map(|root| library_root_url(root))
                    .collect(),
                admission.standard_library_availability,
                None,
            ),
            Ok(_) => (
                with_project_libraries(fallback_library_paths.to_vec()),
                fallback_standard_library_paths.to_vec(),
                self.standard_library_availability,
                None,
            ),
            Err(error) => {
                tracing::error!(project_root = %root.display(), %error, "project dependency admission failed");
                // A manifest dependency failure is explicit and admits no fallback libraries.
                (
                    Vec::new(),
                    Vec::new(),
                    self.standard_library_availability,
                    Some(error),
                )
            }
        }
    }
}

fn canonicalize_or_self(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// A manifest-admitted library root as a URL normalised the same way indexed document URIs are.
///
/// `Url::from_directory_path` alone keeps the platform's raw drive-letter casing (`file:///C:/…`),
/// while scanned document URIs are lowercased by `normalize_file_uri` (`file:///c:/…`). Without
/// this the two disagree and `uri_under_any` — the library/workspace classifier used by the
/// diagnostics sweep and `publication_inputs` — never matches, so every admitted-project stdlib
/// file is treated as a workspace document and diagnosed.
fn library_root_url(path: &Path) -> Option<Url> {
    Url::from_directory_path(path)
        .ok()
        .map(|uri| crate::common::util::normalize_file_uri(&uri))
}

fn boundary_root_for_uri(uri: &Url, workspace_roots: &[Url]) -> Option<PathBuf> {
    if workspace_roots.is_empty() {
        let path = uri.to_file_path().ok()?;
        // LSP permits `rootUri: null`. Such a loose document remains a useful manifestless
        // project, bounded at its containing directory rather than being rejected outright.
        return Some(canonicalize_or_self(path.parent()?));
    }
    if let Some(boundary) = project_boundary_for_uri(uri, workspace_roots) {
        let path = uri.to_file_path().ok()?;
        if sysml_query::source::is_sysml_like(&path) {
            // Admission owns configuration-error reporting; never hide that state.
            if let Ok(false) = project_source_selected(uri, workspace_roots) {
                return None;
            }
        }
        return Some(boundary.project_root().to_path_buf());
    }
    // Editors may open a document outside every advertised workspace folder. It is not allowed
    // to leak into an unrelated project, but remains useful as an independent loose project.
    let path = uri.to_file_path().ok()?;
    Some(canonicalize_or_self(path.parent()?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[tokio::test]
    async fn external_library_mutations_do_not_create_a_competing_loose_owner() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("workspace");
        let library = temp.path().join("library");
        fs::create_dir(&root).unwrap();
        fs::create_dir(&library).unwrap();
        let source = library.join("Types.sysml");
        fs::write(&source, "package Types;").unwrap();
        let uri = sysml_query::source::path_to_file_url(&source).unwrap();
        let registry = ProjectRegistry::new(
            Services::default(),
            None,
            StandardLibraryAvailability::Unavailable,
        );
        registry
            .configure(
                vec![library_root_url(&root).unwrap()],
                vec![library_root_url(&library).unwrap()],
                Vec::new(),
            )
            .await;
        let consumer = registry.handles().pop().unwrap();
        for create_workspace in [true, false] {
            let routed = registry
                .mutation_handles_for_uri(&uri, create_workspace)
                .await;
            assert_eq!(routed.len(), 1);
            assert!(routed[0].same_session(&consumer));
            assert_eq!(registry.handles().len(), 1);
            assert!(registry.existing_handle_for_uri(&uri).is_none());
            assert!(registry
                .query_handle_for_uri(&uri, None)
                .unwrap()
                .same_session(&consumer));
        }
    }

    #[tokio::test]
    async fn rediscovery_retains_external_library_buffers_in_their_consumers() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("workspace");
        let library = temp.path().join("library");
        fs::create_dir(&root).unwrap();
        fs::create_dir(&library).unwrap();
        fs::write(root.join("App.sysml"), "package App;").unwrap();
        let source = library.join("Types.sysml");
        fs::write(&source, "package Saved;").unwrap();
        let uri = sysml_query::source::path_to_file_url(&source).unwrap();
        let root_uri = library_root_url(&root).unwrap();
        let registry = ProjectRegistry::new(
            Services::default(),
            None,
            StandardLibraryAvailability::Unavailable,
        );
        registry
            .configure(
                vec![root_uri.clone()],
                vec![library_root_url(&library).unwrap()],
                Vec::new(),
            )
            .await;
        let consumer = registry.handles().pop().unwrap();
        consumer
            .store_document_text_fast(uri.clone(), "package Unsaved;".to_owned(), Some(17))
            .await
            .unwrap();
        assert!(!consumer.snapshot().index[&uri].workspace_source);
        registry.rediscover().await;
        assert_eq!(registry.handles().len(), 1);
        let replacement = registry
            .existing_handle_for_uri(
                &sysml_query::source::path_to_file_url(&root.join("App.sysml")).unwrap(),
            )
            .unwrap();
        let snapshot = replacement.snapshot();
        assert_eq!(snapshot.index[&uri].content(), "package Unsaved;");
        assert_eq!(snapshot.index[&uri].editor_version(), Some(17));
        assert!(!snapshot.index[&uri].workspace_source);
        assert_eq!(
            snapshot.index[&uri].document.kind(),
            sysml_query::source::SourceKind::Library
        );
    }

    #[tokio::test]
    async fn removed_library_roots_retain_routing_until_the_buffer_closes() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("workspace");
        let library = temp.path().join("library");
        fs::create_dir(&root).unwrap();
        fs::create_dir(&library).unwrap();
        let source = library.join("Types.sysml");
        fs::write(&source, "package Saved;").unwrap();
        let uri = sysml_query::source::path_to_file_url(&source).unwrap();
        let registry = ProjectRegistry::new(
            Services::default(),
            None,
            StandardLibraryAvailability::Unavailable,
        );
        registry
            .configure(
                vec![library_root_url(&root).unwrap()],
                vec![library_root_url(&library).unwrap()],
                Vec::new(),
            )
            .await;
        let consumer = registry.handles().pop().unwrap();
        consumer
            .store_document_text_fast(uri.clone(), "package Unsaved;".to_owned(), Some(17))
            .await
            .unwrap();
        consumer.complete_startup().await.unwrap();
        assert!(consumer
            .begin_library_reindex_if_changed(Vec::new())
            .await
            .unwrap()
            .is_some());
        assert!(consumer.snapshot().library_paths.is_empty());
        let routed = registry.mutation_handles_for_uri(&uri, true).await;
        assert_eq!(routed.len(), 1);
        assert!(routed[0].same_session(&consumer));
        assert_eq!(registry.handles().len(), 1);
        consumer
            .set_document_open(uri.clone(), false)
            .await
            .unwrap();
        assert!(registry.handles_admitting_library_uri(&uri).is_empty());
        assert!(registry.query_handle_for_uri(&uri, None).is_err());
    }

    #[tokio::test]
    async fn installed_manifests_cannot_create_workspace_sessions_but_keep_library_provenance() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let library = root.join(".sysand/lib/types");
        fs::create_dir_all(&library).unwrap();
        fs::write(root.join("Model.sysml"), "package Model;").unwrap();
        fs::write(
            library.join(".project.json"),
            r#"{"name":"Types","version":"1.0.0"}"#,
        )
        .unwrap();
        fs::write(library.join("Types.sysml"), "package Types;").unwrap();
        let model_uri = Url::from_file_path(root.join("Model.sysml")).unwrap();
        let library_uri = Url::from_file_path(library.join("Types.sysml")).unwrap();
        let registry = ProjectRegistry::new(
            Services::default(),
            None,
            StandardLibraryAvailability::Unavailable,
        );
        registry
            .configure(
                vec![Url::from_directory_path(root).unwrap()],
                vec![library_root_url(&library).unwrap()],
                Vec::new(),
            )
            .await;
        assert_eq!(registry.handles().len(), 1);
        assert!(registry.handle_for_uri(&library_uri).await.is_none());
        assert_eq!(registry.handles().len(), 1);
        assert!(registry
            .query_handle_for_uri(&library_uri, Some(&model_uri))
            .is_ok());
    }

    #[tokio::test]
    async fn project_config_library_paths_are_admitted_for_the_editor_project() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("workspace");
        let library = temp.path().join("library");
        fs::create_dir(&root).unwrap();
        fs::create_dir(&library).unwrap();
        fs::write(root.join("App.sysml"), "package App;").unwrap();
        fs::write(library.join("Types.sysml"), "package Types;").unwrap();
        fs::write(root.join("spec42.toml"), "library_paths = ['../library']").unwrap();
        fs::write(root.join("syside.toml"), "include = []").unwrap();
        let registry = ProjectRegistry::new(
            Services::default(),
            None,
            StandardLibraryAvailability::Unavailable,
        );
        registry
            .configure(
                vec![library_root_url(&root).unwrap()],
                Vec::new(),
                Vec::new(),
            )
            .await;
        let snapshot = registry.handles().pop().unwrap().snapshot();
        let library_root = library_root_url(&library).unwrap();
        assert!(
            snapshot
                .library_paths
                .iter()
                .any(|path| path == &library_root),
            "{:?}",
            snapshot.library_paths
        );
        let app = sysml_query::source::path_to_file_url(&root.join("App.sysml")).unwrap();
        assert!(registry.handle_for_uri(&app).await.is_some());
    }

    #[tokio::test]
    async fn source_scope_applies_to_open_watch_and_query_routing_after_rediscovery() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        fs::create_dir(root.join("scratch")).unwrap();
        fs::write(root.join("Model.sysml"), "package Model;").unwrap();
        fs::write(root.join("scratch/Draft.sysml"), "package Draft;").unwrap();
        let model = Url::from_file_path(root.join("Model.sysml")).unwrap();
        let draft = Url::from_file_path(root.join("scratch/Draft.sysml")).unwrap();
        let registry = ProjectRegistry::new(
            Services::default(),
            None,
            StandardLibraryAvailability::Unavailable,
        );
        registry
            .configure(
                vec![Url::from_directory_path(root).unwrap()],
                Vec::new(),
                Vec::new(),
            )
            .await;
        let original = registry.handle_for_uri(&model).await.unwrap();
        original
            .store_document_text_fast(model.clone(), "package Unsaved;".into(), None)
            .await
            .unwrap();
        original
            .set_document_open(model.clone(), true)
            .await
            .unwrap();
        assert!(registry.handle_for_uri(&draft).await.is_some());
        fs::write(root.join("spec42.toml"), "exclude = ['scratch/**']").unwrap();
        registry.rediscover().await;
        assert!(registry.handle_for_uri(&draft).await.is_none());
        assert!(registry.query_handle_for_uri(&draft, None).is_err());
        let replacement = registry.handle_for_uri(&model).await.unwrap();
        assert_eq!(
            replacement.snapshot().index.get(&model).unwrap().content(),
            "package Unsaved;"
        );
        fs::remove_file(root.join("spec42.toml")).unwrap();
        registry.rediscover().await;
        assert!(registry.handle_for_uri(&draft).await.is_some());
    }

    #[tokio::test]
    async fn malformed_source_configuration_is_an_explicit_project_admission_error() {
        let temp = tempfile::tempdir().unwrap();
        fs::write(temp.path().join("spec42.toml"), "include = 4").unwrap();
        let uri = Url::from_file_path(temp.path().join("Model.sysml")).unwrap();
        let registry = ProjectRegistry::new(
            Services::default(),
            None,
            StandardLibraryAvailability::Unavailable,
        );
        registry
            .configure(
                vec![Url::from_directory_path(temp.path()).unwrap()],
                Vec::new(),
                Vec::new(),
            )
            .await;
        assert!(registry.admission_error_for_uri(&uri).is_some());
        assert!(registry.handles().is_empty());
    }

    #[tokio::test]
    async fn library_queries_use_admission_and_one_shared_library_root() {
        let temp = tempfile::tempdir().unwrap();
        let a = temp.path().join("a");
        let b = temp.path().join("b");
        let library = temp.path().join("library");
        for path in [&a, &b, &library] {
            fs::create_dir_all(path).unwrap();
        }
        let a_uri = Url::from_file_path(a.join("App.sysml")).unwrap();
        let b_uri = Url::from_file_path(b.join("App.sysml")).unwrap();
        let library_uri = Url::from_file_path(library.join("ScalarValues.kerml")).unwrap();
        fs::write(
            library.join("ScalarValues.kerml"),
            "library package ScalarValues;",
        )
        .unwrap();
        let foreign_uri = Url::from_file_path(temp.path().join("unadmitted.kerml")).unwrap();
        let registry = ProjectRegistry::new(
            Services::default(),
            None,
            StandardLibraryAvailability::Unavailable,
        );
        let library_root = Url::from_directory_path(&library).unwrap();
        for (libraries, standard_libraries) in [
            (vec![library_root.clone()], Vec::new()),
            (Vec::new(), vec![library_root.clone()]),
        ] {
            registry
                .configure(
                    vec![Url::from_directory_path(&a).unwrap()],
                    libraries,
                    standard_libraries,
                )
                .await;
            let owner = registry.existing_handle_for_uri(&a_uri).unwrap();
            assert!(registry
                .query_handle_for_uri(&library_uri, None)
                .unwrap()
                .same_session(&owner));
            assert!(registry.query_handle_for_uri(&foreign_uri, None).is_err());
            assert!(registry
                .query_handle_for_uri(&foreign_uri, Some(&a_uri))
                .is_err());
        }

        registry
            .configure(
                vec![
                    Url::from_directory_path(&a).unwrap(),
                    Url::from_directory_path(&b).unwrap(),
                ],
                vec![library_root.clone()],
                vec![library_root],
            )
            .await;
        // Both projects admit the document from the same library root, so either answers a
        // context-free read the same way: the first in root order does. An explicit context
        // still selects its own project.
        let project_a = registry.existing_handle_for_uri(&a_uri).unwrap();
        assert!(registry
            .query_handle_for_uri(&library_uri, None)
            .unwrap()
            .same_session(&project_a));
        for project_uri in [&a_uri, &b_uri] {
            let owner = registry.existing_handle_for_uri(project_uri).unwrap();
            assert!(registry
                .query_handle_for_uri(&library_uri, Some(project_uri))
                .unwrap()
                .same_session(&owner));
        }
        assert!(registry
            .query_handle_for_uri(&a_uri, Some(&b_uri))
            .unwrap()
            .same_session(&registry.existing_handle_for_uri(&a_uri).unwrap()));
    }

    #[tokio::test]
    async fn sibling_manifest_projects_receive_distinct_handles() {
        let temp = tempfile::tempdir().unwrap();
        let a = temp.path().join("a");
        let b = temp.path().join("b");
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        fs::write(a.join(".project.json"), r#"{"name":"a","version":"1.0.0"}"#).unwrap();
        fs::write(b.join(".project.json"), r#"{"name":"b","version":"1.0.0"}"#).unwrap();
        let a_source = a.join("A.sysml");
        let b_source = b.join("B.sysml");
        fs::write(&a_source, "package A;").unwrap();
        fs::write(&b_source, "package B;").unwrap();

        let registry = ProjectRegistry::new(
            Services::default(),
            None,
            StandardLibraryAvailability::Unavailable,
        );
        assert_eq!(
            sysml_query::source::discover_project_roots(&[temp.path().to_path_buf()]).len(),
            2
        );
        registry
            .configure(
                vec![Url::from_directory_path(temp.path()).unwrap()],
                Vec::new(),
                Vec::new(),
            )
            .await;
        assert_eq!(registry.handles().len(), 3);
        let a_handle = registry
            .handle_for_uri(&Url::from_file_path(&a_source).unwrap())
            .await
            .unwrap();
        let b_handle = registry
            .handle_for_uri(&Url::from_file_path(&b_source).unwrap())
            .await
            .unwrap();
        assert!(!Arc::ptr_eq(&a_handle.snapshot(), &b_handle.snapshot()));
        let a_uri = Url::from_file_path(a_source).unwrap();
        a_handle
            .store_document_text_fast(a_uri.clone(), "package A;".to_owned(), None)
            .await
            .unwrap();
        assert!(a_handle.snapshot().index.contains_key(&a_uri));
        assert!(!b_handle.snapshot().index.contains_key(&a_uri));
    }

    #[tokio::test]
    async fn rediscovery_migrates_open_unsaved_document_to_replacement_session() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let source = root.join("Model.sysml");
        fs::write(&source, "package Saved;").unwrap();
        let uri = Url::from_file_path(&source).unwrap();
        let registry = ProjectRegistry::new(
            Services::default(),
            None,
            StandardLibraryAvailability::Unavailable,
        );
        registry
            .configure(
                vec![Url::from_directory_path(root).unwrap()],
                Vec::new(),
                Vec::new(),
            )
            .await;
        let original = registry.handle_for_uri(&uri).await.unwrap();
        original
            .store_document_text_fast(uri.clone(), "package Unsaved;".to_owned(), None)
            .await
            .unwrap();
        original
            .set_editor_document_open(uri.clone(), 17)
            .await
            .unwrap();

        fs::write(
            root.join(".project.json"),
            r#"{"name":"model","version":"1.0.0"}"#,
        )
        .unwrap();
        registry.rediscover().await;

        let replacement = registry.handle_for_uri(&uri).await.unwrap();
        assert!(!Arc::ptr_eq(&original.snapshot(), &replacement.snapshot()));
        assert_eq!(
            original.snapshot().session.lifecycle(),
            sysml_query::publication::SessionLifecycle::Closed
        );
        assert!(!original.rebuild_publication().await.unwrap());
        let (disk_entries, _) = crate::session::scan_sysml_files(
            vec![Url::from_directory_path(root).unwrap()],
            &registry.services.source,
        )
        .unwrap();
        let parsed_disk =
            crate::session::parse_scanned_documents(disk_entries, false, &registry.services);
        let token = replacement.begin_startup().await.unwrap().unwrap();
        replacement
            .ingest_startup_scan(
                token,
                parsed_disk,
                registry.services.library.catalog_from_documents(Vec::new()),
            )
            .await
            .unwrap();
        let snapshot = replacement.snapshot();
        assert!(snapshot.is_editor_open(&uri));
        assert_eq!(snapshot.index[&uri].editor_version(), Some(17));
        assert_eq!(
            snapshot.index.get(&uri).unwrap().content(),
            "package Unsaved;"
        );
    }

    /// A watcher event whose drive letter differs in case from the workspace folder stays in that
    /// project. VS Code opens `file:///c:/…` while an agent write is often reported as
    /// `file:///C:/…`. Windows path prefixes compare the drive letter case-insensitively, so the
    /// two URIs must not become two projects.
    #[cfg(windows)]
    #[tokio::test]
    async fn opposite_drive_letter_stays_in_the_workspace_project() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let models = root.join("models");
        fs::create_dir_all(&models).unwrap();
        fs::write(
            root.join(".project.json"),
            r#"{"name":"model","version":"1.0.0"}"#,
        )
        .unwrap();
        let source = models.join("Model.sysml");
        fs::write(&source, "package Model;").unwrap();

        let workspace = with_drive_letter_case(&Url::from_directory_path(root).unwrap(), false);
        let lowercase_document =
            with_drive_letter_case(&Url::from_file_path(&source).unwrap(), false);
        let uppercase_document =
            with_drive_letter_case(&Url::from_file_path(&source).unwrap(), true);
        assert!(
            workspace.as_str().contains("file:///c:"),
            "workspace URI kept an uppercase drive letter: {workspace}"
        );
        assert!(
            uppercase_document.as_str().contains("file:///C:"),
            "watcher URI lost its uppercase drive letter: {uppercase_document}"
        );

        let registry = ProjectRegistry::new(
            Services::default(),
            None,
            StandardLibraryAvailability::Unavailable,
        );
        registry
            .configure(vec![workspace], Vec::new(), Vec::new())
            .await;
        assert_eq!(registry.handles().len(), 1);

        let from_editor = registry.handle_for_uri(&lowercase_document).await.unwrap();
        let from_watcher = registry.handle_for_uri(&uppercase_document).await.unwrap();
        assert!(
            from_editor.same_session(&from_watcher),
            "uppercase watcher URI was admitted as a second project"
        );
        assert_eq!(registry.handles().len(), 1);
    }

    /// A watcher event whose directory casing differs from the workspace folder stays in that
    /// project. An agent write is often reported with a different spelling of a path component
    /// (`Workspace` versus `workspace`). The file must not be admitted again as a loose project.
    #[cfg(windows)]
    #[tokio::test]
    async fn different_directory_case_stays_in_the_workspace_project() {
        let temp = tempfile::tempdir().unwrap();
        let folder = temp.path().join("Workspace");
        let models = folder.join("models");
        fs::create_dir_all(&models).unwrap();
        fs::write(
            folder.join(".project.json"),
            r#"{"name":"model","version":"1.0.0"}"#,
        )
        .unwrap();
        let source = models.join("Model.sysml");
        fs::write(&source, "package Model;").unwrap();

        let workspace = Url::from_directory_path(&folder).unwrap();
        let document = Url::from_file_path(&source).unwrap();
        let flipped = Url::parse(&document.as_str().replacen("/Workspace/", "/workspace/", 1))
            .expect("flipped directory case");
        assert_ne!(document.as_str(), flipped.as_str());

        let registry = ProjectRegistry::new(
            Services::default(),
            None,
            StandardLibraryAvailability::Unavailable,
        );
        registry
            .configure(vec![workspace], Vec::new(), Vec::new())
            .await;
        assert_eq!(registry.handles().len(), 1);

        let from_scan = registry.handle_for_uri(&document).await.unwrap();
        let from_watcher = registry.handle_for_uri(&flipped).await.unwrap();
        assert!(
            from_scan.same_session(&from_watcher),
            "differently cased watcher URI was admitted as a second project"
        );
        assert_eq!(registry.handles().len(), 1);
    }

    /// A manifest-admitted library root must classify its own files as library files. Before the
    /// fix, `library_root_url` was a bare `Url::from_directory_path` whose drive-letter casing
    /// (`file:///C:/…`) disagreed with the lowercased casing of scanned document URIs
    /// (`file:///c:/…` from `normalize_file_uri`), so `uri_under_any` never matched and every
    /// stdlib file under an admitted project was diagnosed as a workspace document.
    #[test]
    fn library_root_url_matches_normalized_document_uris_under_it() {
        let temp = tempfile::tempdir().unwrap();
        let lib_dir = temp
            .path()
            .join("Kernel_Semantic_Library-1.1.0-dev.20260501");
        fs::create_dir(&lib_dir).unwrap();
        let lib_file = lib_dir.join("Links.kerml");
        fs::write(&lib_file, "package Links;").unwrap();

        let root_url = library_root_url(&lib_dir).expect("library root url");
        let file_url = crate::common::util::normalize_file_uri(
            &Url::from_file_path(&lib_file).expect("file url"),
        );

        assert!(
            sysml_query::source::uri_under_any(&file_url, std::slice::from_ref(&root_url)),
            "normalized document URI {file_url} must be recognised under library root {root_url}",
        );
    }

    /// Rebuild a file URL with an explicit Windows drive-letter case.
    ///
    /// `Url::from_file_path` asks the path parser for the drive letter, and that parser reports
    /// it in uppercase, so rewriting the `Path` and converting again cannot produce `file:///c:/`.
    /// The letter has to be edited in the URL text.
    #[cfg(windows)]
    fn with_drive_letter_case(url: &Url, uppercase: bool) -> Url {
        let text = url.as_str().replacen("file:///C:", "file:///c:", 1);
        let text = if uppercase {
            text.replacen("file:///c:", "file:///C:", 1)
        } else {
            text
        };
        Url::parse(&text).expect("rewritten file URL")
    }
}
