use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::error::{WorkspaceError, WorkspaceResult};
use crate::snapshot::{HostContext, HostWorkspaceSnapshot, WorkspaceLoadRequest};
use crate::version::HostSchemaVersions;
use library_catalog::{
    resolve_library_catalog, HostLibraryRequest, LibraryCatalog, StandardLibraryConfig,
};
use std::sync::Arc;
use sysml_query::source::{SourceProvider, SourceService};
use sysml_query::Services;

/// Engine-level metadata (version identity for built snapshots).
#[derive(Debug, Clone)]
pub struct HostEngineMetadata {
    pub engine_version: String,
    pub schema_versions: HostSchemaVersions,
}

#[derive(Debug)]
pub struct Spec42Engine {
    cache_dir: PathBuf,
    catalog: LibraryCatalog,
    metadata: HostEngineMetadata,
    services: Services,
}

#[derive(Debug, Default)]
pub struct EngineBuilder {
    cache_dir: Option<PathBuf>,
    server_embedding_mode: bool,
    no_stdlib: bool,
    stdlib_path_override: Option<PathBuf>,
    kpar_library_path_overrides: BTreeMap<String, PathBuf>,
    project_library_paths: BTreeMap<String, PathBuf>,
    disabled_kpar_libraries: BTreeSet<String>,
    library_paths: Vec<PathBuf>,
    extra_library_paths: Vec<PathBuf>,
    standard_library: StandardLibraryConfig,
    use_embedded_stdlib: bool,
    use_embedded_kpar_libraries: bool,
    config_stdlib_path: Option<PathBuf>,
    config_no_stdlib: bool,
    release_lowering: bool,
}

impl Spec42Engine {
    pub fn builder() -> EngineBuilder {
        EngineBuilder::default()
    }

    pub fn cache_dir(&self) -> &Path {
        &self.cache_dir
    }

    pub fn library_catalog(&self) -> &LibraryCatalog {
        &self.catalog
    }

    pub fn package_roots(&self) -> &[PathBuf] {
        &self.catalog.package_roots
    }

    pub fn metadata(&self) -> &HostEngineMetadata {
        &self.metadata
    }

    /// The one set of services this engine publishes through. A host embedding the engine in a
    /// server shares these with the editor host rather than constructing its own.
    pub fn services(&self) -> &Services {
        &self.services
    }

    /// The source service every document of this engine is admitted through.
    pub fn source(&self) -> &SourceService {
        &self.services.source
    }

    pub fn schema_versions(&self) -> HostSchemaVersions {
        self.metadata.schema_versions
    }

    pub fn load_workspace(
        &self,
        provider: impl SourceProvider,
        request: WorkspaceLoadRequest,
        context: HostContext,
    ) -> WorkspaceResult<Arc<HostWorkspaceSnapshot>> {
        crate::snapshot::load_workspace_snapshot(self, provider, request, context)
    }

    pub fn update_snapshot(
        &self,
        previous: &HostWorkspaceSnapshot,
        changes: crate::snapshot::DocumentChanges,
        request: WorkspaceLoadRequest,
        context: HostContext,
    ) -> WorkspaceResult<Arc<HostWorkspaceSnapshot>> {
        crate::snapshot::update_workspace_snapshot(self, previous, changes, request, context)
    }
}

impl EngineBuilder {
    pub fn cache_dir(mut self, path: impl Into<PathBuf>) -> Self {
        self.cache_dir = Some(path.into());
        self
    }

    pub fn server_embedding_mode(mut self, enabled: bool) -> Self {
        self.server_embedding_mode = enabled;
        self
    }

    pub fn no_stdlib(mut self, disabled: bool) -> Self {
        self.no_stdlib = disabled;
        self
    }

    pub fn standard_library_path(mut self, path: impl Into<PathBuf>) -> Self {
        self.stdlib_path_override = Some(path.into());
        self
    }

    pub fn kpar_library_path(mut self, id: impl Into<String>, path: impl Into<PathBuf>) -> Self {
        self.kpar_library_path_overrides
            .insert(id.into(), path.into());
        self
    }

    pub fn project_library_path(
        mut self,
        resource: impl Into<String>,
        path: impl Into<PathBuf>,
    ) -> Self {
        self.project_library_paths
            .insert(resource.into(), path.into());
        self
    }

    pub fn disable_kpar_library(mut self, id: impl Into<String>) -> Self {
        self.disabled_kpar_libraries.insert(id.into());
        self
    }

    pub fn library_paths(mut self, paths: Vec<PathBuf>) -> Self {
        self.library_paths = paths;
        self
    }

    pub fn extra_library_paths(mut self, paths: Vec<PathBuf>) -> Self {
        self.extra_library_paths = paths;
        self
    }

    pub fn standard_library_config(mut self, config: StandardLibraryConfig) -> Self {
        self.standard_library = config;
        self
    }

    pub fn config_stdlib_path(mut self, path: impl Into<PathBuf>) -> Self {
        self.config_stdlib_path = Some(path.into());
        self
    }

    pub fn config_no_stdlib(mut self, disabled: bool) -> Self {
        self.config_no_stdlib = disabled;
        self
    }

    /// Do not keep lowering products between publications. For an engine that publishes once.
    pub fn release_lowering(mut self, enabled: bool) -> Self {
        self.release_lowering = enabled;
        self
    }

    pub fn embed_standard_library(mut self) -> Self {
        self.use_embedded_stdlib = true;
        self
    }

    pub fn embed_kpar_libraries(mut self) -> Self {
        self.use_embedded_kpar_libraries = true;
        self
    }

    pub fn build(self) -> WorkspaceResult<Spec42Engine> {
        let cache_dir = self.cache_dir.ok_or_else(|| {
            WorkspaceError::unresolved_library_environment(
                "cache_dir is required to build a Spec42Engine",
            )
        })?;

        let request = HostLibraryRequest {
            cache_dir: cache_dir.clone(),
            no_stdlib: self.no_stdlib,
            stdlib_path_override: self.stdlib_path_override,
            kpar_library_path_overrides: self.kpar_library_path_overrides,
            project_library_paths: self.project_library_paths,
            disabled_kpar_libraries: self.disabled_kpar_libraries,
            library_paths: self.library_paths,
            standard_library: self.standard_library,
            use_embedded_stdlib: self.use_embedded_stdlib,
            use_embedded_kpar_libraries: self.use_embedded_kpar_libraries,
            config_stdlib_path: self.config_stdlib_path,
            config_no_stdlib: self.config_no_stdlib,
            extra_library_paths: self.extra_library_paths,
        };

        let catalog = resolve_library_catalog(&request)
            .map_err(|error| WorkspaceError::unresolved_library_environment(error.to_string()))?;
        Ok(Spec42Engine {
            cache_dir,
            catalog,
            metadata: HostEngineMetadata {
                engine_version: env!("CARGO_PKG_VERSION").to_string(),
                schema_versions: HostSchemaVersions::current(),
            },
            services: if self.release_lowering {
                Services::releasing_lowering()
            } else {
                Services::new()
            },
        })
    }

    pub fn from_request(request: HostLibraryRequest) -> Self {
        let mut builder = Self::default()
            .cache_dir(request.cache_dir)
            .no_stdlib(request.no_stdlib)
            .config_no_stdlib(request.config_no_stdlib)
            .library_paths(request.library_paths)
            .extra_library_paths(request.extra_library_paths)
            .standard_library_config(request.standard_library);
        builder.kpar_library_path_overrides = request.kpar_library_path_overrides;
        builder.project_library_paths = request.project_library_paths;
        builder.disabled_kpar_libraries = request.disabled_kpar_libraries;
        if let Some(path) = request.stdlib_path_override {
            builder = builder.standard_library_path(path);
        }
        if let Some(path) = request.config_stdlib_path {
            builder = builder.config_stdlib_path(path);
        }
        if request.use_embedded_stdlib {
            builder = builder.embed_standard_library();
        }
        if request.use_embedded_kpar_libraries {
            builder = builder.embed_kpar_libraries();
        }
        builder
    }
}
