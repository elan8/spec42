use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

use crate::library::bundle::{
    self, discover_library_roots, is_embedded_stdlib_kpar_bundle, is_kpar_bytes,
    materialize_embedded_stdlib_kpar_bundle, materialize_kpar_bytes, normalize_content_path,
};

pub const DEFAULT_STDLIB_VERSION: &str = env!("SPEC42_STDLIB_VERSION");
pub const DEFAULT_STDLIB_REPO: &str = env!("SPEC42_STDLIB_REPO");
pub const DEFAULT_STDLIB_CONTENT_PATH: &str = env!("SPEC42_STDLIB_CONTENT_PATH");
pub const DEFAULT_STDLIB_FORMAT: &str = env!("SPEC42_STDLIB_FORMAT");
/// Recorded in `metadata.toml` when the tree was materialized from the binary-embedded zip.
pub const EMBEDDED_STDLIB_REPO: &str = "embedded";
include!(concat!(env!("OUT_DIR"), "/stdlib_projects_registry.rs"));

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StandardLibraryProjectConfig {
    pub archive: String,
    pub name: String,
    pub version: String,
    pub resources: Vec<String>,
}

/// Minimal zip produced by `build.rs` (`bundled-sysml-kpar/*.kpar`). Empty when `embed-stdlib` is disabled.
#[cfg(feature = "embed-stdlib")]
pub const EMBEDDED_STDLIB_ARCHIVE: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/sysml.library.embedded.zip"));

#[cfg(not(feature = "embed-stdlib"))]
pub const EMBEDDED_STDLIB_ARCHIVE: &[u8] = &[];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StandardLibraryConfig {
    pub version: String,
    pub repo: String,
    pub content_path: String,
    #[serde(default = "default_stdlib_format")]
    pub format: String,
    #[serde(default)]
    pub projects: Vec<StandardLibraryProjectConfig>,
}

fn default_stdlib_format() -> String {
    DEFAULT_STDLIB_FORMAT.to_string()
}

impl StandardLibraryConfig {
    pub fn is_kpar(&self) -> bool {
        self.format.eq_ignore_ascii_case(bundle::FORMAT_KPAR)
    }
}

impl Default for StandardLibraryConfig {
    fn default() -> Self {
        Self {
            version: DEFAULT_STDLIB_VERSION.to_string(),
            repo: DEFAULT_STDLIB_REPO.to_string(),
            content_path: DEFAULT_STDLIB_CONTENT_PATH.to_string(),
            format: DEFAULT_STDLIB_FORMAT.to_string(),
            projects: serde_json::from_str(STDLIB_PROJECTS_JSON)
                .expect("generated standard-library project config"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StandardLibraryMetadata {
    pub installed_version: String,
    pub install_path: String,
    pub installed_at: String,
    pub repo: String,
    pub content_path: String,
    #[serde(default)]
    pub format: String,
    #[serde(default)]
    pub library_roots: Vec<String>,
    #[serde(default)]
    pub project_name: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StandardLibraryStatus {
    pub pinned_version: String,
    pub installed_version: Option<String>,
    pub install_path: Option<String>,
    pub is_installed: bool,
    pub source: Option<String>,
    pub is_canonical_managed: bool,
    pub version_matches: bool,
    pub path_matches: bool,
    pub status_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StandardLibraryPaths {
    pub managed_root: PathBuf,
    pub metadata_path: PathBuf,
}

pub fn project_dirs() -> Result<ProjectDirs, String> {
    ProjectDirs::from("io", "Elan8", "spec42")
        .ok_or_else(|| "Could not determine a user config directory for spec42.".to_string())
}

pub fn standard_library_paths_from_data_dir(data_dir: PathBuf) -> StandardLibraryPaths {
    let managed_root = data_dir.join("standard-library");
    let metadata_path = managed_root.join("metadata.toml");
    StandardLibraryPaths {
        managed_root,
        metadata_path,
    }
}

pub fn managed_install_path(
    paths: &StandardLibraryPaths,
    config: &StandardLibraryConfig,
) -> PathBuf {
    let content = "kpar".to_string();
    paths
        .managed_root
        .join("versions")
        .join(&config.version)
        .join(content)
}

/// The resolution roots one standard-library install offers, defaulted once.
///
/// Recorded metadata wins when every root it names still exists; otherwise the install directory
/// is discovered. The empty case is settled here and only here: an install with no discoverable
/// root resolves against the install directory itself, so a caller never re-applies the default
/// and the two layers cannot disagree about what an empty discovery means.
pub fn stdlib_library_roots(
    install_path: &Path,
    metadata: Option<&StandardLibraryMetadata>,
) -> Vec<PathBuf> {
    if let Some(metadata) = metadata {
        if !metadata.library_roots.is_empty() {
            let roots = metadata
                .library_roots
                .iter()
                .map(PathBuf::from)
                .collect::<Vec<_>>();
            if roots.iter().all(|path| path.is_dir()) {
                return roots;
            }
        }
    }
    let discovered = discover_library_roots(install_path);
    if discovered.is_empty() {
        return vec![install_path.to_path_buf()];
    }
    discovered
}

pub fn load_managed_metadata(
    paths: &StandardLibraryPaths,
) -> Result<Option<StandardLibraryMetadata>, String> {
    if !paths.metadata_path.is_file() {
        return Ok(None);
    }
    let raw = fs::read_to_string(&paths.metadata_path)
        .map_err(|err| format!("Failed to read {}: {err}", paths.metadata_path.display()))?;
    toml::from_str(&raw)
        .map(Some)
        .map_err(|err| format!("Failed to parse {}: {err}", paths.metadata_path.display()))
}

pub fn save_managed_metadata(
    paths: &StandardLibraryPaths,
    metadata: &StandardLibraryMetadata,
) -> Result<(), String> {
    ensure_directory_path(&paths.managed_root, "Managed standard-library root")?;
    let raw = toml::to_string(metadata)
        .map_err(|err| format!("Failed to serialize standard library metadata: {err}"))?;
    let temp_path = paths.metadata_path.with_extension("toml.tmp");
    fs::write(&temp_path, raw)
        .map_err(|err| format!("Failed to write {}: {err}", temp_path.display()))?;
    fs::rename(&temp_path, &paths.metadata_path).map_err(|err| {
        format!(
            "Failed to move {} into place at {}: {err}",
            temp_path.display(),
            paths.metadata_path.display()
        )
    })
}

fn ensure_directory_path(path: &Path, role: &str) -> Result<(), String> {
    if path.exists() && !path.is_dir() {
        return Err(format!(
            "{role} path {} exists as a file; expected a directory.",
            path.display()
        ));
    }
    fs::create_dir_all(path).map_err(|err| format!("Failed to create {}: {err}", path.display()))
}

pub fn remove_managed_metadata(paths: &StandardLibraryPaths) -> Result<(), String> {
    if paths.metadata_path.exists() {
        fs::remove_file(&paths.metadata_path)
            .map_err(|err| format!("Failed to remove {}: {err}", paths.metadata_path.display()))?;
    }
    Ok(())
}

pub fn managed_status(
    paths: &StandardLibraryPaths,
    config: &StandardLibraryConfig,
) -> Result<StandardLibraryStatus, String> {
    let metadata = load_managed_metadata(paths)?;
    let expected_path = managed_install_path(paths, config);
    let version_matches = metadata
        .as_ref()
        .is_some_and(|metadata| metadata.installed_version == config.version);
    let path_matches = metadata.as_ref().is_some_and(|metadata| {
        canonicalize_lossy(Path::new(&metadata.install_path)) == canonicalize_lossy(&expected_path)
    });
    let path_ready = metadata
        .as_ref()
        .is_some_and(|metadata| install_path_is_ready(Path::new(&metadata.install_path)));
    let is_installed = version_matches && path_matches && path_ready;
    let status_message = metadata.as_ref().and_then(|metadata| {
        if !path_ready {
            Some(format!(
                "Managed standard library path is not readable: {}",
                metadata.install_path
            ))
        } else if !version_matches {
            Some(format!(
                "Managed standard library version {} is stale; pinned version is {}.",
                metadata.installed_version, config.version
            ))
        } else if !path_matches {
            Some(format!(
                "Managed standard library path {} does not match pinned path {}.",
                metadata.install_path,
                expected_path.display()
            ))
        } else {
            None
        }
    });
    Ok(StandardLibraryStatus {
        pinned_version: config.version.clone(),
        installed_version: metadata
            .as_ref()
            .map(|metadata| metadata.installed_version.clone()),
        install_path: metadata
            .as_ref()
            .map(|metadata| metadata.install_path.clone()),
        is_installed,
        source: metadata.as_ref().map(|m| {
            if m.repo == EMBEDDED_STDLIB_REPO {
                "bundled".to_string()
            } else {
                "managed".to_string()
            }
        }),
        is_canonical_managed: is_installed,
        version_matches,
        path_matches,
        status_message,
    })
}

/// Materialize the embedded standard library (same on-disk layout as a managed download).
pub fn install_embedded_standard_library(
    paths: &StandardLibraryPaths,
    config: &StandardLibraryConfig,
) -> Result<StandardLibraryMetadata, String> {
    #[allow(clippy::const_is_empty)]
    if EMBEDDED_STDLIB_ARCHIVE.is_empty() {
        return Err(
            "This spec42 binary was built without an embedded SysML standard library.".to_string(),
        );
    }
    let mut cfg = config.clone();
    cfg.repo = EMBEDDED_STDLIB_REPO.to_string();
    install_standard_library_from_bytes(paths, &cfg, EMBEDDED_STDLIB_ARCHIVE)
}

const INSTALL_LOCK_FILE: &str = ".install.lock";
const INSTALL_LOCK_POLL_MS: u64 = 50;
const INSTALL_LOCK_TIMEOUT_MS: u64 = 120_000;

struct InstallLockGuard {
    lock_path: PathBuf,
    _file: fs::File,
}

impl Drop for InstallLockGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.lock_path);
    }
}

fn acquire_install_lock(paths: &StandardLibraryPaths) -> Result<InstallLockGuard, String> {
    ensure_directory_path(&paths.managed_root, "Managed standard-library root")?;
    let lock_path = paths.managed_root.join(INSTALL_LOCK_FILE);
    let deadline = Instant::now() + Duration::from_millis(INSTALL_LOCK_TIMEOUT_MS);
    loop {
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&lock_path)
        {
            Ok(mut file) => {
                let _ = writeln!(file, "{}", std::process::id());
                return Ok(InstallLockGuard {
                    lock_path,
                    _file: file,
                });
            }
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
                if Instant::now() >= deadline {
                    return Err(format!(
                        "Timed out waiting for standard-library install lock at {}",
                        lock_path.display()
                    ));
                }
                thread::sleep(Duration::from_millis(INSTALL_LOCK_POLL_MS));
            }
            Err(err) => {
                return Err(format!(
                    "Failed to acquire standard-library install lock at {}: {err}",
                    lock_path.display()
                ));
            }
        }
    }
}

fn metadata_for_ready_install(
    paths: &StandardLibraryPaths,
    config: &StandardLibraryConfig,
    normalized_content_path: &str,
    install_path: &Path,
) -> Result<StandardLibraryMetadata, String> {
    let installed_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs().to_string())
        .unwrap_or_else(|_| "0".to_string());
    let metadata = StandardLibraryMetadata {
        installed_version: config.version.clone(),
        install_path: install_path.display().to_string(),
        installed_at,
        repo: config.repo.clone(),
        content_path: normalized_content_path.to_string(),
        format: config.format.clone(),
        library_roots: stdlib_library_roots(install_path, None)
            .into_iter()
            .map(|path| path.display().to_string())
            .collect(),
        project_name: None,
    };
    save_managed_metadata(paths, &metadata)?;
    Ok(metadata)
}

pub fn install_standard_library_from_bytes(
    paths: &StandardLibraryPaths,
    config: &StandardLibraryConfig,
    archive_bytes: &[u8],
) -> Result<StandardLibraryMetadata, String> {
    let normalized_content_path = "kpar".to_string();

    ensure_directory_path(&paths.managed_root, "Managed standard-library root")?;

    let install_path = managed_install_path(paths, config);
    if install_path_is_ready(&install_path) {
        return metadata_for_ready_install(paths, config, &normalized_content_path, &install_path);
    }

    let _install_lock = acquire_install_lock(paths)?;
    if install_path_is_ready(&install_path) {
        return metadata_for_ready_install(paths, config, &normalized_content_path, &install_path);
    }

    let version_root = install_path
        .parent()
        .ok_or_else(|| "Managed install root is malformed.".to_string())?;
    let managed_versions_root = paths.managed_root.join("versions");
    if !version_root.starts_with(&managed_versions_root) {
        return Err(format!(
            "Refusing to replace {} because it is outside {}.",
            version_root.display(),
            managed_versions_root.display()
        ));
    }
    if version_root.exists() && !version_root.is_dir() {
        return Err(format!(
            "Managed version path {} exists as a file; expected a directory.",
            version_root.display()
        ));
    }
    let staging_root =
        paths
            .managed_root
            .join(format!("staging-{}-{}", config.version, std::process::id()));
    if staging_root.exists() {
        fs::remove_dir_all(&staging_root)
            .map_err(|err| format!("Failed to clear {}: {err}", staging_root.display()))?;
    }
    let staging_version_root = staging_root.join(&config.version);
    let staging_install_path = staging_version_root.join(&normalized_content_path);
    // Not pre-created: `materialize_kpar_bytes` (a real KPAR archive) requires its destination
    // to not exist yet and creates it itself as part of an atomic publish. Pre-creating it here
    // would make every KPAR install fail that check against a directory this function just
    // made. `materialize_embedded_stdlib_kpar_bundle` (the other branch) always creates its own
    // destination unconditionally, so leaving this to the callee is correct for both.

    let project_name = if is_kpar_bytes(archive_bytes) {
        let materialized = materialize_kpar_bytes(archive_bytes, &staging_install_path)?;
        Some(materialized.project.name)
    } else if is_embedded_stdlib_kpar_bundle(archive_bytes) {
        materialize_embedded_stdlib_kpar_bundle(archive_bytes, &staging_install_path)?;
        None
    } else {
        return Err("Expected a KPAR archive for standard library installation.".to_string());
    };
    if version_root.exists() {
        fs::remove_dir_all(version_root).map_err(|err| {
            format!(
                "Failed to replace corrupt managed stdlib directory {}: {err}",
                version_root.display()
            )
        })?;
    }
    if let Some(parent) = version_root.parent() {
        ensure_directory_path(parent, "Managed standard-library versions root")?;
    }
    fs::rename(&staging_version_root, version_root).map_err(|err| {
        format!(
            "Failed replacing managed stdlib version directory {} with {}: {err}",
            staging_version_root.display(),
            version_root.display()
        )
    })?;
    if staging_root.exists() {
        let _ = fs::remove_dir_all(&staging_root);
    }
    if !install_path_is_ready(&install_path) {
        return Err(format!(
            "Managed standard library install at {} is not readable after extraction.",
            install_path.display()
        ));
    }

    let library_roots = stdlib_library_roots(&install_path, None)
        .into_iter()
        .map(|path| path.display().to_string())
        .collect();

    let installed_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs().to_string())
        .unwrap_or_else(|_| "0".to_string());
    let metadata = StandardLibraryMetadata {
        installed_version: config.version.clone(),
        install_path: install_path.display().to_string(),
        installed_at,
        repo: config.repo.clone(),
        content_path: normalized_content_path,
        format: config.format.clone(),
        library_roots,
        project_name,
    };
    save_managed_metadata(paths, &metadata)?;
    Ok(metadata)
}

pub fn remove_standard_library(paths: &StandardLibraryPaths) -> Result<bool, String> {
    let metadata = load_managed_metadata(paths)?;
    let Some(metadata) = metadata else {
        return Ok(false);
    };
    let install_path = PathBuf::from(&metadata.install_path);
    let managed_versions_root = paths.managed_root.join("versions");
    let version_root = install_path
        .parent()
        .ok_or_else(|| "Managed install root is malformed.".to_string())?;
    if !version_root.starts_with(&managed_versions_root) {
        return Err(format!(
            "Refusing to remove {} because it is outside {}.",
            version_root.display(),
            managed_versions_root.display()
        ));
    }
    if version_root.exists() {
        fs::remove_dir_all(version_root)
            .map_err(|err| format!("Failed to remove {}: {err}", version_root.display()))?;
    }
    remove_managed_metadata(paths)?;
    Ok(true)
}

pub fn legacy_vscode_stdlib_path(config: &StandardLibraryConfig) -> Option<PathBuf> {
    let base = legacy_vscode_base_dir()?;
    let exact = base
        .join(&config.version)
        .join(normalize_content_path(&config.content_path));
    if exact.is_dir() {
        return Some(exact);
    }
    let mut discovered = fs::read_dir(&base)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| {
            entry
                .path()
                .join(normalize_content_path(&config.content_path))
        })
        .filter(|path| path.is_dir())
        .collect::<Vec<_>>();
    discovered.sort();
    discovered.pop()
}

fn legacy_vscode_base_dir() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(app_data) = std::env::var_os("APPDATA") {
        candidates.push(PathBuf::from(app_data));
    }
    if let Some(user_profile) = std::env::var_os("USERPROFILE") {
        candidates.push(PathBuf::from(user_profile).join("AppData").join("Roaming"));
    }
    candidates
        .into_iter()
        .map(|root| {
            root.join("Code")
                .join("User")
                .join("globalStorage")
                .join("elan8.spec42")
                .join("standard-library")
        })
        .find(|path| path.is_dir())
}

pub fn install_path_is_ready(path: &Path) -> bool {
    path.is_dir() && !discover_library_roots(path).is_empty()
}

fn canonicalize_lossy(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;
    use kpar::pack::{build_kpar, ArchiveTimestamp, PackOptions};
    use kpar::schema::Project;

    fn minimal_stdlib_kpar_bytes(work: &Path) -> Vec<u8> {
        let lib = work.join("lib");
        fs::create_dir_all(&lib).expect("create lib dir");
        fs::write(
            lib.join("ScalarValues.sysml"),
            b"standard library package ScalarValues { attribute def Real; }",
        )
        .expect("write model");
        let kpar_path = work.join("stdlib.kpar");
        let project = Project {
            name: "TestStdlib".to_string(),
            version: "1.0.0".to_string(),
            description: None,
            license: None,
            publisher: None,
            maintainer: vec![],
            website: None,
            topic: vec![],
            usage: vec![],
        };
        let options = PackOptions {
            project,
            source_roots: vec![lib],
            named_source_roots: vec![],
            excludes: vec![],
            timestamp: ArchiveTimestamp::default(),
            compression: kpar::pack::ArchiveCompression::default(),
        };
        build_kpar(&options, &kpar_path).expect("pack kpar");
        fs::read(&kpar_path).expect("read kpar")
    }

    #[test]
    fn legacy_vscode_path_is_computed_from_appdata() {
        let temp = tempfile::tempdir().expect("temp dir");
        let base = temp.path().join("Roaming");
        fs::create_dir_all(
            base.join("Code")
                .join("User")
                .join("globalStorage")
                .join("elan8.spec42")
                .join("standard-library")
                .join(DEFAULT_STDLIB_VERSION)
                .join(DEFAULT_STDLIB_CONTENT_PATH),
        )
        .expect("create vscode path");
        std::env::set_var("APPDATA", &base);
        let resolved = legacy_vscode_stdlib_path(&StandardLibraryConfig::default());
        assert!(resolved.is_some());
    }

    #[test]
    fn install_from_bytes_writes_metadata_and_reports_ready_status() {
        let temp = tempfile::tempdir().expect("temp dir");
        let paths = standard_library_paths_from_data_dir(temp.path().to_path_buf());
        let bytes = minimal_stdlib_kpar_bytes(temp.path());
        let config = StandardLibraryConfig::default();
        let metadata =
            install_standard_library_from_bytes(&paths, &config, &bytes).expect("install");

        assert!(Path::new(&metadata.install_path).is_dir());
        assert!(
            metadata
                .library_roots
                .iter()
                .all(|root| !root.contains("staging")),
            "library roots must point at the final install location, got {:?}",
            metadata.library_roots
        );
        for root in &metadata.library_roots {
            assert!(
                Path::new(root).is_dir(),
                "library root should exist on disk: {root}"
            );
        }
        let status = managed_status(&paths, &config).expect("status");
        assert!(status.is_installed);
        assert!(status.is_canonical_managed);
        assert!(status.version_matches);
        assert!(status.path_matches);
        assert!(status.status_message.is_none());
        assert_eq!(status.source.as_deref(), Some("managed"));
    }

    #[test]
    fn managed_status_marks_stale_version_as_not_ready() {
        let temp = tempfile::tempdir().expect("temp dir");
        let paths = standard_library_paths_from_data_dir(temp.path().to_path_buf());
        let stale_install_path = paths
            .managed_root
            .join("versions")
            .join("2026-02")
            .join("kpar");
        fs::create_dir_all(&stale_install_path).expect("create stale install path");
        fs::write(
            stale_install_path.join("ScalarValues.sysml"),
            "standard library package ScalarValues { attribute def Real; }",
        )
        .expect("write stale stdlib file");
        save_managed_metadata(
            &paths,
            &StandardLibraryMetadata {
                installed_version: "2026-02".to_string(),
                install_path: stale_install_path.display().to_string(),
                installed_at: "0".to_string(),
                repo: EMBEDDED_STDLIB_REPO.to_string(),
                content_path: "kpar".to_string(),
                format: DEFAULT_STDLIB_FORMAT.to_string(),
                library_roots: vec![stale_install_path.display().to_string()],
                project_name: None,
            },
        )
        .expect("save stale metadata");

        let status = managed_status(&paths, &StandardLibraryConfig::default()).expect("status");

        assert!(!status.is_installed);
        assert!(!status.is_canonical_managed);
        assert!(!status.version_matches);
        assert!(!status.path_matches);
        assert_eq!(status.installed_version.as_deref(), Some("2026-02"));
        assert!(status
            .status_message
            .as_deref()
            .is_some_and(|message| message.contains("stale")));
    }

    #[test]
    fn install_from_bytes_is_idempotent_when_install_is_already_ready() {
        let temp = tempfile::tempdir().expect("temp dir");
        let paths = standard_library_paths_from_data_dir(temp.path().to_path_buf());
        let bytes = minimal_stdlib_kpar_bytes(temp.path());
        let config = StandardLibraryConfig::default();
        let first = install_standard_library_from_bytes(&paths, &config, &bytes).expect("install");
        let second =
            install_standard_library_from_bytes(&paths, &config, &bytes).expect("reinstall");

        assert_eq!(first.install_path, second.install_path);
        assert!(Path::new(&second.install_path).is_dir());
        assert!(load_managed_metadata(&paths).expect("metadata").is_some());
    }

    #[test]
    fn install_from_bytes_errors_when_managed_root_is_a_file() {
        let temp = tempfile::tempdir().expect("temp dir");
        let paths = standard_library_paths_from_data_dir(temp.path().to_path_buf());
        fs::write(&paths.managed_root, "not a directory").expect("write blocking file");

        let bytes = minimal_stdlib_kpar_bytes(temp.path());
        let err =
            install_standard_library_from_bytes(&paths, &StandardLibraryConfig::default(), &bytes)
                .expect_err("expected managed-root error");
        assert!(err.contains("exists as a file"));
    }

    #[cfg(feature = "embed-stdlib")]
    #[test]
    fn embedded_install_materializes_scalar_values_and_records_stem_roots() {
        if EMBEDDED_STDLIB_ARCHIVE.is_empty() {
            return;
        }
        let temp = tempfile::tempdir().expect("temp dir");
        let paths = standard_library_paths_from_data_dir(temp.path().to_path_buf());
        let metadata = install_embedded_standard_library(&paths, &StandardLibraryConfig::default())
            .expect("install embedded stdlib");

        let install_path = PathBuf::from(&metadata.install_path);
        let scalar_values = install_path
            .join("Kernel_Data_Type_Library-1.1.0-dev.20260501")
            .join("ScalarValues.kerml");
        assert!(
            scalar_values.is_file(),
            "expected ScalarValues.kerml at {}, roots {:?}",
            scalar_values.display(),
            metadata.library_roots
        );
        assert!(
            metadata.library_roots.len() >= 2,
            "expected per-KPAR library roots, got {:?}",
            metadata.library_roots
        );
        assert!(
            metadata
                .library_roots
                .iter()
                .all(|root| !root.contains("staging")),
            "library roots must not reference staging paths: {:?}",
            metadata.library_roots
        );
    }
}
