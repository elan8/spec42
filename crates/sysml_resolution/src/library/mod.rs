//! Library-closure resolution: which files under the configured library roots a workspace needs.
//!
//! Library files are never admitted by default. The workspace's imports, typing references,
//! declared packages and unit literals seed a transitive closure over a package index of the
//! roots; workspace declarations take precedence over library packages of the same name. Every
//! fact comes from the syntax authority's parsed trees, the index is memoised by the listing's
//! digests, and the files are read through the source authority — nothing here scans text.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use source_identity::{LibraryListingKey, LibrarySourceIdentity, SourceRole};
use sysml_source::{SourceAuthority, SourceDocument, SourceError, SourceKind};

use crate::syntax::{ParsedSource, SyntaxAuthority, SyntaxClosureFacts};

/// Packages that must accompany any workspace that writes a value-with-unit literal.
const QUANTITY_UNIT_CLOSURE_PACKAGES: &[&str] = &[
    "Measurement",
    "ISQ",
    "ISQBase",
    "ISQSpaceTime",
    "ISQMechanics",
    "ISQElectromagnetism",
    "ISQThermodynamics",
    "SI",
    "SIPrefixes",
    "USCustomaryUnits",
];

// Static operator typing consumes these normative signatures even when source
// writes `x + y` rather than an explicit function import. Like implied library
// specializations, these are standard-library-role anchors, not ordinary imports.
const SCALAR_OPERATOR_SIGNATURE_PACKAGES: &[&str] = &[
    "BaseFunctions",
    "DataFunctions",
    "ScalarFunctions",
    "NumericalFunctions",
    "BooleanFunctions",
    "StringFunctions",
    "ComplexFunctions",
    "RealFunctions",
    "RationalFunctions",
    "IntegerFunctions",
    "NaturalFunctions",
];

/// One configured library root and the provenance its files carry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryRoot {
    pub path: PathBuf,
    pub kind: SourceKind,
}

/// Options for [`LibraryClosureAuthority::resolve`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryClosureOptions {
    /// When the workspace imports `sysml::*` (or `sysml`), admit every package under a
    /// standard-library root.
    pub bootstrap_sysml_namespace: bool,
    /// Seed the closure from typing references and specialisations, not only imports.
    pub bootstrap_typing_references: bool,
    /// Packages that seed the closure whether or not the workspace references them.
    pub seed_packages: Vec<String>,
}

/// Packages every closure admits whether or not the workspace names them: the standard view
/// definitions and Spec42's own matrix renderings, bundled with Spec42. Create View offers the
/// views that fit an element before any view in the model names these packages, so they must be
/// admitted first. Both are small; `StandardViewDefinitions` brings `Views` with it.
pub const DEFAULT_SEED_PACKAGES: [&str; 2] = ["StandardViewDefinitions", "Spec42ViewRenderings"];

impl Default for LibraryClosureOptions {
    fn default() -> Self {
        Self {
            bootstrap_sysml_namespace: true,
            bootstrap_typing_references: true,
            seed_packages: DEFAULT_SEED_PACKAGES.map(str::to_string).to_vec(),
        }
    }
}

/// The resolved closure: the library documents a workspace needs, and the workspace facts that
/// produced it (a cache key for anything derived from the closure).
#[derive(Debug, Clone)]
pub struct LibraryClosure {
    pub documents: Vec<SourceDocument>,
    pub signature: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct PackageKey(String);

#[derive(Debug, Clone)]
struct IndexedDocument {
    document: SourceDocument,
    parsed: ParsedSource,
}

#[derive(Debug, Default)]
struct PackageIndex {
    documents: Vec<IndexedDocument>,
    packages: HashMap<PackageKey, Vec<IndexedDocument>>,
    unit_catalogs: Vec<IndexedDocument>,
    standard_packages: HashSet<PackageKey>,
}

/// Immutable, content-identified library inventory captured at a host's source barrier.
/// Selection against later editor revisions performs no filesystem reads.
#[derive(Debug, Clone)]
pub struct LibraryCatalog {
    index: Arc<PackageIndex>,
    syntax: Arc<SyntaxAuthority>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryAdmissionPolicy {
    Referenced,
    All,
}

impl LibraryCatalog {
    pub fn source_document(&self, uri: &str) -> Option<&SourceDocument> {
        self.index
            .documents
            .iter()
            .find(|entry| entry.document.uri().as_str() == uri)
            .map(|entry| &entry.document)
    }
    pub fn documents(&self) -> impl ExactSizeIterator<Item = &SourceDocument> {
        self.index.documents.iter().map(|entry| &entry.document)
    }

    /// Select the canonical closure for these exact authored sources. Library overlays replace
    /// saved catalogue revisions while inheriting their root provenance and stable location.
    /// Authored sources are always included, even when no other source references them.
    /// If a batch includes several revisions of one URI, only its last revision seeds selection.
    pub fn publication_documents(
        &self,
        authored: &crate::syntax::PreparedSyntax,
        options: &LibraryClosureOptions,
        policy: LibraryAdmissionPolicy,
    ) -> Vec<SourceDocument> {
        let authored_sources = authored
            .sources()
            .map(|(document, syntax)| (document.uri(), (document, syntax)))
            .collect::<std::collections::BTreeMap<_, _>>();
        let authored_documents = authored_sources
            .values()
            .map(|(document, _)| *document)
            .map(|document| {
                if document.kind().is_library() {
                    if let Some(saved) = self
                        .index
                        .documents
                        .iter()
                        .find(|saved| saved.document.uri() == document.uri())
                    {
                        let mut document = document.with_kind(saved.document.kind());
                        if let Some((slot, relative)) = saved.document.library_location() {
                            document = document.with_library_location(slot, relative.to_owned());
                        }
                        return document;
                    }
                }
                document.clone()
            })
            .collect::<Vec<_>>();
        let overlays = authored_documents
            .iter()
            .filter(|document| document.kind().is_library())
            .collect::<Vec<_>>();
        let overlay_index = (!overlays.is_empty()).then(|| {
            let mut documents = self
                .documents()
                .filter(|document| {
                    !overlays
                        .iter()
                        .any(|overlay| overlay.uri() == document.uri())
                })
                .cloned()
                .collect::<Vec<_>>();
            documents.extend(overlays.iter().map(|document| (*document).clone()));
            build_index(&self.syntax, documents)
        });
        let index = overlay_index.as_ref().unwrap_or(&self.index);
        let facts = authored_sources
            .values()
            .map(|(_, syntax)| syntax.closure_facts())
            .collect::<Vec<_>>();
        let selected = match policy {
            LibraryAdmissionPolicy::Referenced => resolve_closure(index, &facts, options),
            LibraryAdmissionPolicy::All => index
                .documents
                .iter()
                .map(|entry| entry.document.clone())
                .collect(),
        };
        // Source authority URIs are canonical; authored revisions have precedence for the same
        // identity. Ordering is independent of package traversal and parallel preparation.
        let mut documents = std::collections::BTreeMap::new();
        for document in selected.into_iter().chain(authored_documents) {
            documents.insert(document.uri().clone(), document);
        }
        documents.into_values().collect()
    }
}

/// The authority over library closure. One per host; the package index is rebuilt only when the
/// listing under the roots changes.
#[derive(Debug)]
pub struct LibraryClosureAuthority {
    source: Arc<SourceAuthority>,
    syntax: Arc<SyntaxAuthority>,
    index: Mutex<Option<(LibraryListingKey, Arc<PackageIndex>)>>,
}

impl LibraryClosureAuthority {
    pub fn new(source: Arc<SourceAuthority>, syntax: Arc<SyntaxAuthority>) -> Self {
        Self {
            source,
            syntax,
            index: Mutex::new(None),
        }
    }

    pub fn prepare_catalog(&self, roots: &[LibraryRoot]) -> Result<LibraryCatalog, SourceError> {
        Ok(LibraryCatalog {
            index: self.package_index(roots)?,
            syntax: Arc::clone(&self.syntax),
        })
    }

    /// A host supplying already admitted library sources uses the same canonical index builder.
    pub fn catalog_from_documents(&self, documents: Vec<SourceDocument>) -> LibraryCatalog {
        LibraryCatalog {
            index: Arc::new(build_index(&self.syntax, documents)),
            syntax: Arc::clone(&self.syntax),
        }
    }

    /// A stable signature of the workspace facts that seed closure resolution.
    pub fn seed_signature(
        &self,
        workspace: &[ParsedSource],
        options: &LibraryClosureOptions,
    ) -> Vec<String> {
        let facts = workspace
            .iter()
            .map(ParsedSource::closure_facts)
            .collect::<Vec<_>>();
        seed_signature(&facts, options)
    }

    /// The library documents `workspace` needs from `roots`.
    pub fn resolve(
        &self,
        workspace: &[ParsedSource],
        roots: &[LibraryRoot],
        options: &LibraryClosureOptions,
    ) -> Result<LibraryClosure, SourceError> {
        let facts = workspace
            .iter()
            .map(ParsedSource::closure_facts)
            .collect::<Vec<_>>();
        let signature = seed_signature(&facts, options);
        if roots.is_empty() {
            return Ok(LibraryClosure {
                documents: Vec::new(),
                signature,
            });
        }
        let index = self.package_index(roots)?;
        let documents = resolve_closure(&index, &facts, options);
        Ok(LibraryClosure {
            documents,
            signature,
        })
    }

    fn package_index(&self, roots: &[LibraryRoot]) -> Result<Arc<PackageIndex>, SourceError> {
        let mut listed = Vec::new();
        for (slot, root) in roots.iter().enumerate() {
            let report = self
                .source
                .list(std::slice::from_ref(&root.path), root.kind)?;
            listed.extend(report.documents.into_iter().map(|document| {
                let relative = document.path_hint().unwrap_or("").to_owned();
                document.with_library_location(slot as u32, relative)
            }));
        }
        let key = listing_key(&listed);
        if let Some((cached_key, index)) = self.index.lock().unwrap().as_ref() {
            if *cached_key == key {
                return Ok(Arc::clone(index));
            }
        }
        let index = Arc::new(build_index(&self.syntax, listed));
        *self.index.lock().unwrap() = Some((key, Arc::clone(&index)));
        Ok(index)
    }
}

fn build_index(syntax: &Arc<SyntaxAuthority>, listed: Vec<SourceDocument>) -> PackageIndex {
    use rayon::prelude::*;
    let syntax = Arc::clone(syntax);
    let parsed = listed
        .into_par_iter()
        .map(|document| {
            let parsed = syntax.parse(&document);
            IndexedDocument { document, parsed }
        })
        .collect::<Vec<_>>();
    let mut index = PackageIndex::default();
    for entry in &parsed {
        let facts = entry.parsed.closure_facts();
        let path_hint = entry.document.path_hint().unwrap_or("");
        if is_unit_catalog_path(entry.document.uri().path(), path_hint)
            || facts.declares_unit_definitions
        {
            index.unit_catalogs.push(entry.clone());
        }
        for package in facts.declared_packages {
            let key = PackageKey(package);
            if entry.document.kind() == SourceKind::StandardLibrary {
                index.standard_packages.insert(key.clone());
            }
            index.packages.entry(key).or_default().push(entry.clone());
        }
    }
    index.documents = parsed;
    index
}

fn listing_key(listed: &[SourceDocument]) -> LibraryListingKey {
    LibraryListingKey::new(listed.iter().map(|document| {
        LibrarySourceIdentity::new(
            document.uri().as_str(),
            match document.kind() {
                SourceKind::Workspace => SourceRole::Workspace,
                SourceKind::StandardLibrary => SourceRole::StandardLibrary,
                SourceKind::Library => SourceRole::Library,
                SourceKind::External => SourceRole::External,
            },
            document.language(),
            document.digest(),
            document.library_location(),
        )
    }))
}

fn references_sysml_namespace(facts: &SyntaxClosureFacts) -> bool {
    facts
        .import_targets
        .iter()
        .chain(facts.type_reference_targets.iter())
        .any(|target| target == "SysML" || target.starts_with("SysML::"))
}

fn seed_signature(facts: &[SyntaxClosureFacts], options: &LibraryClosureOptions) -> Vec<String> {
    let mut signature = Vec::new();
    signature.extend(
        SCALAR_OPERATOR_SIGNATURE_PACKAGES
            .iter()
            .map(|package| format!("language-operator-signatures:{package}")),
    );
    signature.push(format!(
        "option:bootstrap-sysml={}",
        options.bootstrap_sysml_namespace
    ));
    signature.push(format!(
        "option:bootstrap-typing={}",
        options.bootstrap_typing_references
    ));
    signature.extend(
        options
            .seed_packages
            .iter()
            .map(|package| format!("seed:{package}")),
    );
    for facts in facts {
        if options.bootstrap_sysml_namespace && references_sysml_namespace(facts) {
            signature.push("workspace:sysml-namespace".to_string());
        }
        signature.extend(
            facts
                .import_targets
                .iter()
                .map(|target| format!("import:{target}")),
        );
        if options.bootstrap_typing_references {
            signature.extend(
                facts
                    .type_reference_targets
                    .iter()
                    .map(|target| format!("type:{target}")),
            );
        }
        signature.extend(
            facts
                .declared_packages
                .iter()
                .map(|package| format!("workspace-package:{package}")),
        );
        if facts.uses_unit_literals {
            signature.push("workspace:unit-literal".to_string());
        }
    }
    signature.sort_unstable();
    signature.dedup();
    signature
}

fn resolve_closure(
    index: &PackageIndex,
    facts: &[SyntaxClosureFacts],
    options: &LibraryClosureOptions,
) -> Vec<SourceDocument> {
    let workspace_packages: HashSet<PackageKey> = facts
        .iter()
        .flat_map(|facts| facts.declared_packages.iter().cloned().map(PackageKey))
        .collect();

    let mut seeds = HashSet::<PackageKey>::new();
    seeds.extend(options.seed_packages.iter().cloned().map(PackageKey));
    let mut wants_sysml_bootstrap = false;
    for facts in facts {
        if options.bootstrap_sysml_namespace && references_sysml_namespace(facts) {
            seeds.insert(PackageKey("SysML".to_string()));
        }
        for target in &facts.import_targets {
            if options.bootstrap_sysml_namespace
                && (target == "sysml" || target.starts_with("sysml::"))
            {
                wants_sysml_bootstrap = true;
            }
            seeds.extend(package_keys_for_import_target(target).map(PackageKey));
        }
        if options.bootstrap_typing_references {
            for target in &facts.type_reference_targets {
                seeds.extend(package_keys_for_import_target(target).map(PackageKey));
            }
        }
        if facts.uses_unit_literals {
            seeds.extend(
                QUANTITY_UNIT_CLOSURE_PACKAGES
                    .iter()
                    .map(|package| PackageKey((*package).to_string())),
            );
        }
    }
    if wants_sysml_bootstrap {
        seeds.extend(index.standard_packages.iter().cloned());
    }
    // The packages the resolver's generated library rules anchor into (`Parts::parts`,
    // `Items::Item`, `Views::views`, ...). No workspace imports them, yet every implied
    // specialization resolves against them, so they are admitted whenever a standard-library
    // root provides them — including when a workspace package shares the name, because the
    // resolver looks anchors up by standard-library role, never by bare name.
    let anchor_packages: HashSet<PackageKey> = crate::resolve::implied::library_anchor_packages()
        .into_iter()
        .chain(SCALAR_OPERATOR_SIGNATURE_PACKAGES.iter().copied())
        .map(|package| PackageKey(package.to_string()))
        .filter(|package| index.standard_packages.contains(package))
        .collect();
    seeds.extend(anchor_packages.iter().cloned());

    let mut queue: VecDeque<PackageKey> = seeds.into_iter().collect();
    // Every workspace package's own imports and references are followed as well: an import
    // satisfied by a workspace package still pulls in what that package needs.
    for package in &workspace_packages {
        enqueue_workspace_package(facts, package, options, &mut queue);
    }

    let mut visited = HashSet::<PackageKey>::new();
    let mut admitted = HashSet::<String>::new();
    let mut documents = Vec::<SourceDocument>::new();
    while let Some(package) = queue.pop_front() {
        if !visited.insert(package.clone()) {
            continue;
        }
        let shadowed = workspace_packages.contains(&package);
        if shadowed {
            // Satisfied by a workspace package: follow its imports; the library's same-named
            // package is admitted only when it is a standard-library anchor package.
            enqueue_workspace_package(facts, &package, options, &mut queue);
            if !anchor_packages.contains(&package) {
                continue;
            }
        }
        let Some(entries) = index.packages.get(&package) else {
            continue;
        };
        for entry in entries {
            if shadowed && entry.document.kind() != SourceKind::StandardLibrary {
                continue;
            }
            if !admitted.insert(entry.document.uri().to_string()) {
                continue;
            }
            let facts = entry.parsed.closure_facts();
            for target in &facts.import_targets {
                queue.extend(package_keys_for_import_target(target).map(PackageKey));
            }
            if options.bootstrap_typing_references {
                for target in &facts.type_reference_targets {
                    queue.extend(package_keys_for_import_target(target).map(PackageKey));
                }
            }
            documents.push(entry.document.clone());
        }
    }
    for unit in &index.unit_catalogs {
        if admitted.insert(unit.document.uri().to_string()) {
            documents.push(unit.document.clone());
        }
    }
    documents.sort_by(|left, right| left.uri().as_str().cmp(right.uri().as_str()));
    documents
}

fn enqueue_workspace_package(
    facts: &[SyntaxClosureFacts],
    package: &PackageKey,
    options: &LibraryClosureOptions,
    queue: &mut VecDeque<PackageKey>,
) {
    for facts in facts {
        for targets in facts
            .packages
            .iter()
            .filter(|targets| targets.qualified_name == package.0)
        {
            for target in &targets.import_targets {
                queue.extend(package_keys_for_import_target(target).map(PackageKey));
            }
            if options.bootstrap_typing_references {
                for target in &targets.type_reference_targets {
                    queue.extend(package_keys_for_import_target(target).map(PackageKey));
                }
            }
        }
    }
}

/// Every namespace prefix an import target names: `A::B::C::*` seeds `A`, `A::B`, `A::B::C`.
fn package_keys_for_import_target(target: &str) -> impl Iterator<Item = String> + '_ {
    let target = target
        .trim()
        .trim_end_matches("::*")
        .trim_end_matches("::**");
    let parts: Vec<&str> = if target.is_empty() {
        Vec::new()
    } else {
        target.split("::").collect()
    };
    (0..parts.len()).map(move |end| parts[..=end].join("::"))
}

/// Library layout convention: unit catalogues live under `Quantities and Units` (or a
/// `QUDV` / `SI` file) in the OMG distributions and their KPAR repackagings.
fn is_unit_catalog_path(uri_path: &str, relative_path: &str) -> bool {
    let full = uri_path.to_ascii_lowercase();
    let relative = relative_path.replace('\\', "/").to_ascii_lowercase();
    full.ends_with("units.sysml")
        || relative.contains("quantities and units/")
        || relative.contains("quantities%20and%20units/")
        || relative.contains("quantities_and_units")
        || relative.contains("qudv")
        || relative.ends_with("/si.sysml")
        || relative == "si.sysml"
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;

    #[test]
    fn catalogue_selection_tracks_current_imports_and_prunes_unused_sources_without_io() {
        let root = tempfile::tempdir().unwrap();
        for name in ["First", "Second", "Unused"] {
            fs::write(
                root.path().join(format!("{name}.sysml")),
                format!("package {name};"),
            )
            .unwrap();
        }
        let authority = authority();
        let catalog = authority.prepare_catalog(&library(root.path())).unwrap();
        let again = authority.prepare_catalog(&library(root.path())).unwrap();
        assert!(Arc::ptr_eq(&catalog.index, &again.index));
        let authored = |text: &str| {
            let document = authority
                .source
                .admit(
                    "memory://workspace/model.sysml",
                    text,
                    SourceKind::Workspace,
                )
                .unwrap();
            authority.syntax.prepare([&document])
        };
        let options = LibraryClosureOptions::default();
        let first = authored("package App { private import First::*; }");
        let second = authored("package App { private import Second::*; }");
        let selected = |batch: &crate::syntax::PreparedSyntax| {
            catalog.publication_documents(batch, &options, LibraryAdmissionPolicy::Referenced)
        };
        let first_documents = selected(&first);
        let second_documents = selected(&second);
        let library_uris = |documents: &[SourceDocument]| {
            documents
                .iter()
                .filter(|document| document.kind().is_library())
                .map(|document| document.uri().clone())
                .collect::<Vec<_>>()
        };
        let first_uri = authority
            .source
            .admit_path(&root.path().join("First.sysml"), SourceKind::Library)
            .unwrap()
            .uri()
            .clone();
        let second_uri = authority
            .source
            .admit_path(&root.path().join("Second.sysml"), SourceKind::Library)
            .unwrap()
            .uri()
            .clone();
        assert_eq!(library_uris(&first_documents), vec![first_uri]);
        assert_eq!(library_uris(&second_documents), vec![second_uri]);
        fs::remove_file(root.path().join("Second.sysml")).unwrap();
        assert_eq!(
            selected(&second),
            second_documents,
            "selection reads the captured inventory, not disk"
        );
        let fresh = authority.prepare_catalog(&library(root.path())).unwrap();
        let fresh_documents =
            fresh.publication_documents(&second, &options, LibraryAdmissionPolicy::Referenced);
        assert!(library_uris(&fresh_documents).is_empty());
        assert_eq!(
            catalog
                .publication_documents(&second, &options, LibraryAdmissionPolicy::All)
                .len(),
            4
        );
    }

    #[test]
    fn catalogue_selection_uses_only_the_last_authored_revision_for_each_uri() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("First.sysml"), "package First;").unwrap();
        fs::write(root.path().join("Second.sysml"), "package Second;").unwrap();
        let authority = authority();
        let catalog = authority.prepare_catalog(&library(root.path())).unwrap();
        let first = authority
            .source
            .admit(
                "memory://workspace/model.sysml",
                "package App { private import First::*; }",
                SourceKind::Workspace,
            )
            .unwrap();
        let second = authority
            .source
            .admit(
                first.uri().as_str(),
                "package App { private import Second::*; }",
                SourceKind::Workspace,
            )
            .unwrap();
        let options = LibraryClosureOptions::default();
        let select = |sources: &[&SourceDocument]| {
            catalog.publication_documents(
                &authority.syntax.prepare(sources.iter().copied()),
                &options,
                LibraryAdmissionPolicy::Referenced,
            )
        };
        assert_eq!(select(&[&first, &second]), select(&[&second]));
        assert_eq!(select(&[&second, &first]), select(&[&first]));
        assert_ne!(select(&[&first]), select(&[&second]));
    }

    #[test]
    fn library_overlays_replace_saved_packages_and_preserve_language_role_and_location() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("Saved.kerml");
        fs::write(&path, "package Saved;").unwrap();
        fs::write(root.path().join("Dependency.kerml"), "package Dependency;").unwrap();
        let authority = authority();
        let catalog = authority.prepare_catalog(&standard(root.path())).unwrap();
        let uri = authority
            .source
            .admit_path(&path, SourceKind::StandardLibrary)
            .unwrap()
            .uri()
            .clone();
        let saved = catalog
            .documents()
            .find(|document| document.uri() == &uri)
            .unwrap();
        let overlay = authority
            .source
            .admit(
                saved.uri().as_str(),
                "package Unsaved { private import Dependency::*; }",
                SourceKind::Library,
            )
            .unwrap();
        let batch = authority.syntax.prepare([&overlay]);
        let documents = catalog.publication_documents(
            &batch,
            &LibraryClosureOptions::default(),
            LibraryAdmissionPolicy::Referenced,
        );
        assert_eq!(documents.len(), 2);
        let admitted = documents
            .iter()
            .find(|document| document.uri() == saved.uri())
            .unwrap();
        assert_eq!(admitted.digest(), overlay.digest());
        assert_eq!(admitted.language(), overlay.language());
        assert_eq!(admitted.kind(), SourceKind::StandardLibrary);
        assert_eq!(admitted.library_location(), saved.library_location());
        assert_eq!(
            catalog
                .source_document(saved.uri().as_str())
                .unwrap()
                .digest(),
            saved.digest()
        );
        let all = catalog.publication_documents(
            &batch,
            &LibraryClosureOptions::default(),
            LibraryAdmissionPolicy::All,
        );
        assert_eq!(all, documents);
    }

    fn authority() -> LibraryClosureAuthority {
        LibraryClosureAuthority::new(
            Arc::new(SourceAuthority::new()),
            Arc::new(SyntaxAuthority::new()),
        )
    }

    fn workspace(sources: &[(&str, &str)]) -> Vec<ParsedSource> {
        let syntax = SyntaxAuthority::new();
        sources
            .iter()
            .map(|(_, content)| syntax.parse_text(content))
            .collect()
    }

    fn library(path: &Path) -> Vec<LibraryRoot> {
        vec![LibraryRoot {
            path: path.to_path_buf(),
            kind: SourceKind::Library,
        }]
    }

    fn standard(path: &Path) -> Vec<LibraryRoot> {
        vec![LibraryRoot {
            path: path.to_path_buf(),
            kind: SourceKind::StandardLibrary,
        }]
    }

    fn paths(closure: &LibraryClosure) -> Vec<String> {
        closure
            .documents
            .iter()
            .map(|document| document.uri().path().to_owned())
            .collect()
    }

    #[test]
    fn scalar_operator_signatures_are_standard_role_anchors_without_authored_imports() {
        let temp = tempfile::tempdir().unwrap();
        let stdlib = temp.path().join("standard");
        let project = temp.path().join("project");
        fs::create_dir_all(&stdlib).unwrap();
        fs::create_dir_all(&project).unwrap();
        for (name, source) in [
            (
                "NaturalFunctions",
                "standard library package NaturalFunctions { private import IntegerFunctions::*; }",
            ),
            (
                "IntegerFunctions",
                "standard library package IntegerFunctions { private import DataFunctions::*; }",
            ),
            ("DataFunctions", "standard library package DataFunctions;"),
            ("Unused", "standard library package Unused;"),
        ] {
            fs::write(stdlib.join(format!("{name}.kerml")), source).unwrap();
        }
        fs::write(
            project.join("StringFunctions.sysml"),
            "package StringFunctions;",
        )
        .unwrap();
        let mut roots = standard(&stdlib);
        roots.extend(library(&project));
        let closure = authority()
            .resolve(
                &workspace(&[(
                    "model.sysml",
                    "package NaturalFunctions; package App { attribute n = 11 - 1; }",
                )]),
                &roots,
                &LibraryClosureOptions::default(),
            )
            .unwrap();
        let names = closure
            .documents
            .iter()
            .map(|document| {
                (
                    Path::new(document.uri().path())
                        .file_stem()
                        .unwrap()
                        .to_str()
                        .unwrap()
                        .to_owned(),
                    document.kind(),
                )
            })
            .collect::<std::collections::BTreeMap<_, _>>();
        assert_eq!(
            names,
            std::collections::BTreeMap::from([
                ("DataFunctions".to_owned(), SourceKind::StandardLibrary),
                ("IntegerFunctions".to_owned(), SourceKind::StandardLibrary),
                ("NaturalFunctions".to_owned(), SourceKind::StandardLibrary),
            ])
        );
    }

    #[test]
    fn closure_seed_signature_tracks_workspace_imports() {
        let authority = authority();
        let without = workspace(&[(
            "Model.sysml",
            "package Model { private import ScalarValues::*; attribute value : Real; }",
        )]);
        let with = workspace(&[(
            "Model.sysml",
            "package Model { private import ScalarValues::*; private import ModelingMetadata::*; attribute value : Real; }",
        )]);
        let options = LibraryClosureOptions::default();
        let first = authority.seed_signature(&without, &options);
        let second = authority.seed_signature(&with, &options);
        assert_ne!(first, second);
        assert!(second
            .iter()
            .any(|seed| seed == "import:ModelingMetadata::*"));
    }

    /// Create View offers views before the model names any view package, so a closure admits the
    /// standard view definitions and Spec42's matrix renderings by default.
    #[test]
    fn closure_admits_the_view_packages_a_model_has_not_named_yet() {
        let temp = tempfile::tempdir().unwrap();
        let lib = temp.path().join("lib");
        fs::create_dir_all(&lib).unwrap();
        fs::write(
            lib.join("StandardViewDefinitions.sysml"),
            "standard library package StandardViewDefinitions { view def GeneralView; }",
        )
        .unwrap();
        fs::write(
            lib.join("Spec42ViewRenderings.sysml"),
            "library package Spec42ViewRenderings { rendering asSatisfactionMatrix; }",
        )
        .unwrap();
        fs::write(lib.join("Unused.sysml"), "package Unused { part def X; }").unwrap();
        let closure = authority()
            .resolve(
                &workspace(&[("model.sysml", "package App { requirement fast; }")]),
                &library(&lib),
                &LibraryClosureOptions::default(),
            )
            .unwrap();
        let paths = paths(&closure);
        for admitted in [
            "StandardViewDefinitions.sysml",
            "Spec42ViewRenderings.sysml",
        ] {
            assert!(paths.iter().any(|p| p.ends_with(admitted)), "{paths:?}");
        }
        assert!(
            !paths.iter().any(|p| p.ends_with("Unused.sysml")),
            "{paths:?}"
        );
    }

    #[test]
    fn closure_loads_transitive_library_package_and_omits_unreferenced_files() {
        let temp = tempfile::tempdir().unwrap();
        let lib = temp.path().join("lib");
        fs::create_dir_all(&lib).unwrap();
        fs::write(
            lib.join("Base.sysml"),
            "package Base { attribute def Name; }",
        )
        .unwrap();
        fs::write(
            lib.join("Consumer.sysml"),
            "package Demo { private import Base::*; part def P { attribute n : Name; } }",
        )
        .unwrap();
        fs::write(lib.join("Unused.sysml"), "package Unused { part def X; }").unwrap();
        let closure = authority()
            .resolve(
                &workspace(&[(
                    "model.sysml",
                    "package App { private import Demo::*; part def AppPart; }",
                )]),
                &library(&lib),
                &LibraryClosureOptions::default(),
            )
            .unwrap();
        let paths = paths(&closure);
        assert!(paths.iter().any(|p| p.ends_with("Base.sysml")), "{paths:?}");
        assert!(
            paths.iter().any(|p| p.ends_with("Consumer.sysml")),
            "{paths:?}"
        );
        assert!(
            !paths.iter().any(|p| p.ends_with("Unused.sysml")),
            "{paths:?}"
        );
        assert!(closure
            .documents
            .iter()
            .all(|document| document.kind() == SourceKind::Library));
    }

    #[test]
    fn closure_loads_qualified_type_reference_and_specialization_packages() {
        let temp = tempfile::tempdir().unwrap();
        let lib = temp.path().join("lib");
        fs::create_dir_all(&lib).unwrap();
        fs::write(
            lib.join("OtherPkg.sysml"),
            "package OtherPkg { part def Base { attribute x; } }",
        )
        .unwrap();
        fs::write(
            lib.join("Domain.sysml"),
            "package Domain { part def Robot :> OtherPkg::Base { part motor; } }",
        )
        .unwrap();
        let ws = workspace(&[("model.sysml", "package App { part app : Domain::Robot; }")]);
        let closure = authority()
            .resolve(&ws, &library(&lib), &LibraryClosureOptions::default())
            .unwrap();
        let paths = paths(&closure);
        assert!(
            paths.iter().any(|p| p.ends_with("Domain.sysml")),
            "{paths:?}"
        );
        assert!(
            paths.iter().any(|p| p.ends_with("OtherPkg.sysml")),
            "{paths:?}"
        );

        let without_typing = authority()
            .resolve(
                &ws,
                &library(&lib),
                &LibraryClosureOptions {
                    bootstrap_typing_references: false,
                    ..LibraryClosureOptions::default()
                },
            )
            .unwrap();
        assert!(without_typing.documents.is_empty());
    }

    #[test]
    fn closure_loads_sysml_package_when_workspace_references_sysml_qualified_names() {
        let temp = tempfile::tempdir().unwrap();
        let lib = temp.path().join("sysml.library");
        fs::create_dir_all(&lib).unwrap();
        fs::write(
            lib.join("SysML.sysml"),
            "standard library package SysML { package Systems { metadata def RequirementUsage; metadata def Usage; } }",
        )
        .unwrap();
        fs::write(
            lib.join("ScalarValues.sysml"),
            "standard library package ScalarValues { attribute def Real; }",
        )
        .unwrap();
        let ws = workspace(&[(
            "RequirementMetadata.sysml",
            "package RequirementMetadata { metadata def RequirementRole { :> annotatedElement : SysML::RequirementUsage; } }",
        )]);
        let closure = authority()
            .resolve(&ws, &standard(&lib), &LibraryClosureOptions::default())
            .unwrap();
        let paths = paths(&closure);
        assert!(
            paths.iter().any(|p| p.ends_with("SysML.sysml")),
            "{paths:?}"
        );
        assert!(
            !paths.iter().any(|p| p.ends_with("ScalarValues.sysml")),
            "{paths:?}"
        );
    }

    #[test]
    fn importing_the_sysml_namespace_admits_every_standard_library_package() {
        let temp = tempfile::tempdir().unwrap();
        let lib = temp.path().join("sysml.library");
        fs::create_dir_all(&lib).unwrap();
        fs::write(lib.join("A.sysml"), "standard library package A;").unwrap();
        fs::write(lib.join("B.sysml"), "standard library package B;").unwrap();
        let ws = workspace(&[("m.sysml", "package M { private import sysml::*; }")]);
        let closure = authority()
            .resolve(&ws, &standard(&lib), &LibraryClosureOptions::default())
            .unwrap();
        assert_eq!(closure.documents.len(), 2);
    }

    #[test]
    fn closure_skips_library_package_shadowed_by_workspace() {
        let temp = tempfile::tempdir().unwrap();
        let lib = temp.path().join("lib");
        fs::create_dir_all(&lib).unwrap();
        fs::write(
            lib.join("WebShopExample.sysml"),
            "package WebShopExample { part def LibraryOnlyPart; }",
        )
        .unwrap();
        fs::write(
            lib.join("ScalarValues.sysml"),
            "standard library package ScalarValues { attribute def Real; }",
        )
        .unwrap();
        let ws = workspace(&[
            (
                "webshop.sysml",
                "package WebShopExample { private import ScalarValues::Real; part def WorkspaceOnlyPart; }",
            ),
            (
                "Views.sysml",
                "package Views { private import WebShopExample::*; view structure { expose WebShopExample::WorkspaceOnlyPart; } }",
            ),
        ]);
        let closure = authority()
            .resolve(&ws, &library(&lib), &LibraryClosureOptions::default())
            .unwrap();
        let paths = paths(&closure);
        assert!(
            !paths.iter().any(|p| p.ends_with("WebShopExample.sysml")),
            "{paths:?}"
        );
        assert!(
            paths.iter().any(|p| p.ends_with("ScalarValues.sysml")),
            "{paths:?}"
        );
    }

    #[test]
    fn closure_admits_standard_library_anchor_packages_even_when_shadowed() {
        let temp = tempfile::tempdir().unwrap();
        let lib = temp.path().join("lib");
        fs::create_dir_all(&lib).unwrap();
        fs::write(
            lib.join("Parts.sysml"),
            "standard library package Parts { part parts; }",
        )
        .unwrap();
        fs::write(
            lib.join("Views.sysml"),
            "standard library package Views { view views; }",
        )
        .unwrap();
        fs::write(
            lib.join("Unrelated.sysml"),
            "standard library package Unrelated { part def Nothing; }",
        )
        .unwrap();
        let ws = workspace(&[(
            "Views.sysml",
            "package Views { part timer; view structure { expose timer; } }",
        )]);
        let closure = authority()
            .resolve(&ws, &standard(&lib), &LibraryClosureOptions::default())
            .unwrap();
        let admitted = paths(&closure);
        assert!(
            admitted.iter().any(|p| p.ends_with("Parts.sysml")),
            "{admitted:?}"
        );
        assert!(
            admitted.iter().any(|p| p.ends_with("Views.sysml")),
            "{admitted:?}"
        );
        assert!(
            !admitted.iter().any(|p| p.ends_with("Unrelated.sysml")),
            "{admitted:?}"
        );

        // A dependency root that merely reuses an anchor name is not a standard library.
        let closure = authority()
            .resolve(&ws, &library(&lib), &LibraryClosureOptions::default())
            .unwrap();
        assert!(paths(&closure).is_empty(), "{:?}", paths(&closure));
    }

    #[test]
    fn closure_loads_nested_library_package_beside_shared_workspace_namespace() {
        let temp = tempfile::tempdir().unwrap();
        let lib = temp.path().join("lib");
        fs::create_dir_all(&lib).unwrap();
        fs::write(
            lib.join("Method.sysml"),
            "package Elan8 { package Method { package Core { part def ProjectInfo; } } }",
        )
        .unwrap();
        let ws = workspace(&[(
            "Photonics.sysml",
            "package Elan8 { package Photonics { item def OpticalSignal; } } package App { private import Elan8::Method::Core::*; part project : ProjectInfo; }",
        )]);
        let closure = authority()
            .resolve(&ws, &library(&lib), &LibraryClosureOptions::default())
            .unwrap();
        assert!(paths(&closure).iter().any(|p| p.ends_with("Method.sysml")));
    }

    #[test]
    fn unit_catalogs_load_by_path_or_by_content_independent_of_imports() {
        let temp = tempfile::tempdir().unwrap();
        let lib = temp.path().join("lib");
        let units_dir = lib.join("Quantities and Units");
        fs::create_dir_all(&units_dir).unwrap();
        fs::write(lib.join("Base.sysml"), "package Base { part def Y; }").unwrap();
        fs::write(
            units_dir.join("units.sysml"),
            "package Units { attribute <kg> kilogram : MassUnit; }",
        )
        .unwrap();
        fs::write(
            lib.join("Measurements.sysml"),
            "package Measurements { attribute <widget> widget : WidgetUnit; }",
        )
        .unwrap();
        fs::write(
            lib.join("Plain.sysml"),
            "package Plain { attribute plain : Thing; }",
        )
        .unwrap();
        let ws = workspace(&[("model.sysml", "package App { private import Base::*; }")]);
        let closure = authority()
            .resolve(&ws, &library(&lib), &LibraryClosureOptions::default())
            .unwrap();
        let paths = paths(&closure);
        assert!(
            paths.iter().any(|p| p.ends_with("units.sysml")),
            "{paths:?}"
        );
        assert!(
            paths.iter().any(|p| p.ends_with("Measurements.sysml")),
            "{paths:?}"
        );
        assert!(
            !paths.iter().any(|p| p.ends_with("Plain.sysml")),
            "{paths:?}"
        );
    }

    #[test]
    fn a_unit_literal_seeds_the_quantity_packages() {
        let temp = tempfile::tempdir().unwrap();
        let lib = temp.path().join("lib");
        fs::create_dir_all(&lib).unwrap();
        fs::write(lib.join("SI.sysml"), "package SI { attribute def Length; }").unwrap();
        let ws = workspace(&[("m.sysml", "package M { attribute length = 10 [m]; }")]);
        let closure = authority()
            .resolve(&ws, &library(&lib), &LibraryClosureOptions::default())
            .unwrap();
        assert!(paths(&closure).iter().any(|p| p.ends_with("SI.sysml")));
    }

    #[test]
    fn the_package_index_is_reused_while_the_listing_is_unchanged() {
        let temp = tempfile::tempdir().unwrap();
        let lib = temp.path().join("lib");
        fs::create_dir_all(&lib).unwrap();
        fs::write(lib.join("Base.sysml"), "package Base { part def Y; }").unwrap();
        let authority = authority();
        let ws = workspace(&[("m.sysml", "package App { private import Base::*; }")]);
        authority
            .resolve(&ws, &library(&lib), &LibraryClosureOptions::default())
            .unwrap();
        let first = Arc::as_ptr(&authority.index.lock().unwrap().as_ref().unwrap().1);
        authority
            .resolve(&ws, &library(&lib), &LibraryClosureOptions::default())
            .unwrap();
        let second = Arc::as_ptr(&authority.index.lock().unwrap().as_ref().unwrap().1);
        assert_eq!(first, second, "same listing, same index");
        fs::write(lib.join("More.sysml"), "package More;").unwrap();
        authority
            .resolve(&ws, &library(&lib), &LibraryClosureOptions::default())
            .unwrap();
        let third = Arc::as_ptr(&authority.index.lock().unwrap().as_ref().unwrap().1);
        assert_ne!(first, third, "a changed listing rebuilds the index");
        assert_eq!(
            authority.syntax.memo_len(),
            2,
            "both library trees sit in the authority's memo after the rebuild"
        );
    }

    #[test]
    fn listing_key_commits_caller_mapped_content_provenance_location_and_order() {
        let source = SourceAuthority::new();
        let first = source
            .admit_memory("library", "a.sysml", "package A;", SourceKind::Library)
            .unwrap()
            .with_library_location(0, "a.sysml");
        let second = source
            .admit_memory("library", "b.sysml", "package B;", SourceKind::Library)
            .unwrap()
            .with_library_location(1, "b.sysml");
        let base = listing_key(&[first.clone(), second.clone()]);

        let edited = source
            .admit_memory(
                "library",
                "a.sysml",
                "package Changed;",
                SourceKind::Library,
            )
            .unwrap()
            .with_library_location(0, "a.sysml");
        assert_ne!(base, listing_key(&[edited, second.clone()]));
        assert_ne!(
            base,
            listing_key(&[first.with_kind(SourceKind::StandardLibrary), second.clone()])
        );
        assert_ne!(
            base,
            listing_key(&[
                second.clone().with_library_location(0, "b.sysml"),
                first.with_library_location(1, "a.sysml"),
            ])
        );
        assert_ne!(base, listing_key(&[second, first]));
    }

    #[test]
    fn content_edit_rebuilds_listing_cache_with_cold_warm_answer_parity() {
        let temp = tempfile::tempdir().unwrap();
        let lib = temp.path().join("lib");
        fs::create_dir_all(&lib).unwrap();
        let file = lib.join("Base.sysml");
        fs::write(&file, "package Base;").unwrap();
        let warm = authority();
        warm.resolve(
            &workspace(&[("m.sysml", "package App { private import Base::*; }")]),
            &library(&lib),
            &LibraryClosureOptions::default(),
        )
        .unwrap();

        fs::write(&file, "package Changed;").unwrap();
        let workspace = workspace(&[("m.sysml", "package App { private import Changed::*; }")]);
        let warm_result = warm
            .resolve(
                &workspace,
                &library(&lib),
                &LibraryClosureOptions::default(),
            )
            .unwrap();
        let cold_result = authority()
            .resolve(
                &workspace,
                &library(&lib),
                &LibraryClosureOptions::default(),
            )
            .unwrap();
        assert_eq!(paths(&warm_result), paths(&cold_result));
        assert_eq!(
            warm_result
                .documents
                .iter()
                .map(SourceDocument::digest)
                .collect::<Vec<_>>(),
            cold_result
                .documents
                .iter()
                .map(SourceDocument::digest)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn closure_parsing_does_not_inherit_the_callers_small_stack() {
        let temp = tempfile::tempdir().unwrap();
        let lib = temp.path().join("lib");
        fs::create_dir_all(&lib).unwrap();
        fs::write(
            lib.join("ScalarValues.sysml"),
            "package ScalarValues { attribute def Real; }",
        )
        .unwrap();
        let mut source =
            String::from("package ArchitectureCommon { private import ScalarValues::*;\n");
        for index in 0..100 {
            source.push_str(&format!(
                "item def Telemetry{index} {{ attribute value : Real; }}\n"
            ));
        }
        source.push_str("}\n");
        let roots = library(&lib);
        let worker = std::thread::Builder::new()
            .name("small-stack-library-caller".into())
            .stack_size(256 * 1024)
            .spawn(move || {
                let ws = workspace(&[("ArchitectureCommon.sysml", &source)]);
                authority().resolve(&ws, &roots, &LibraryClosureOptions::default())
            })
            .unwrap();
        let closure = worker.join().unwrap().unwrap();
        assert!(paths(&closure)
            .iter()
            .any(|p| p.ends_with("ScalarValues.sysml")));
    }
}
