use std::collections::BTreeSet;
use std::path::Path;

use tower_lsp::lsp_types::{
    DidChangeWatchedFilesRegistrationOptions, FileSystemWatcher, GlobPattern, OneOf, Registration,
    RelativePattern, Unregistration, Url, WatchKind,
};
use tower_lsp::Client;

use super::project_registry::ProjectRegistry;

const METHOD: &str = "workspace/didChangeWatchedFiles";

#[derive(Default)]
pub(super) struct ProjectLibraryWatch {
    pub supported: bool,
    revision: u64,
    registration: Option<(String, Vec<FileSystemWatcher>)>,
}

impl ProjectLibraryWatch {
    pub async fn update(&mut self, client: &Client, projects: &ProjectRegistry) {
        if !self.supported {
            return;
        }
        let watchers = projects
            .declared_library_paths()
            .iter()
            .flat_map(|path| library_watchers(path))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();
        if self
            .registration
            .as_ref()
            .is_some_and(|(_, current)| *current == watchers)
        {
            return;
        }
        let next = if watchers.is_empty() {
            None
        } else {
            self.revision += 1;
            let id = format!("spec42-project-libraries-{}", self.revision);
            let options = DidChangeWatchedFilesRegistrationOptions {
                watchers: watchers.clone(),
            };
            let result = client
                .register_capability(vec![Registration {
                    id: id.clone(),
                    method: METHOD.into(),
                    register_options: Some(
                        serde_json::to_value(options).expect("watch options serialize"),
                    ),
                }])
                .await;
            if let Err(error) = result {
                tracing::warn!(%error, "could not register project library filesystem watchers");
                return;
            }
            Some((id, watchers))
        };
        if let Some((id, _)) = std::mem::replace(&mut self.registration, next) {
            if let Err(error) = client
                .unregister_capability(vec![Unregistration {
                    id,
                    method: METHOD.into(),
                }])
                .await
            {
                tracing::warn!(%error, "could not unregister project library filesystem watchers");
            }
        }
    }
}

fn watcher(base: &Path, pattern: &str, kind: WatchKind) -> Option<FileSystemWatcher> {
    Some(FileSystemWatcher {
        glob_pattern: GlobPattern::Relative(RelativePattern {
            base_uri: OneOf::Right(Url::from_directory_path(base).ok()?),
            pattern: pattern.into(),
        }),
        kind: Some(kind),
    })
}

fn library_watchers(path: &Path) -> Vec<FileSystemWatcher> {
    let mut watchers = Vec::new();
    if path.is_dir() {
        watchers.extend(watcher(
            path,
            "**/*.{sysml,kerml}",
            WatchKind::Create | WatchKind::Change | WatchKind::Delete,
        ));
    }
    // A missing root cannot support recursive watching. Observe the first missing component
    // from its closest existing parent, or the root itself for deletion/recreation.
    if let Some(parent) = path.ancestors().skip(1).find(|parent| parent.is_dir()) {
        watchers.extend(watcher(parent, "*", WatchKind::Create | WatchKind::Delete));
    }
    watchers
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_library_ancestors_are_observed_until_the_root_exists() {
        let temp = tempfile::tempdir().unwrap();
        let parent = temp.path().join("parent");
        let root = parent.join("library");
        let missing = library_watchers(&root);
        assert_eq!(
            missing,
            vec![watcher(temp.path(), "*", WatchKind::Create | WatchKind::Delete).unwrap()]
        );
        std::fs::create_dir(&parent).unwrap();
        assert_eq!(
            library_watchers(&root),
            vec![watcher(&parent, "*", WatchKind::Create | WatchKind::Delete).unwrap()]
        );
        std::fs::create_dir(&root).unwrap();
        assert_eq!(
            library_watchers(&root),
            vec![
                watcher(
                    &root,
                    "**/*.{sysml,kerml}",
                    WatchKind::Create | WatchKind::Change | WatchKind::Delete
                )
                .unwrap(),
                watcher(&parent, "*", WatchKind::Create | WatchKind::Delete).unwrap(),
            ]
        );
    }
}
