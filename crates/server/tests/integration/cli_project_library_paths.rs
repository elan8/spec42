use std::fs;
use std::path::PathBuf;
use std::process::Command;

#[test]
fn reports_project_library_declarations_after_configuration_changes() {
    let temp = tempfile::tempdir().unwrap();
    let project = temp.path().join("project");
    let library = temp.path().join("external library");
    let other = temp.path().join("new library");
    fs::create_dir(&project).unwrap();
    fs::create_dir(&library).unwrap();
    let config = project.join("spec42.toml");
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_spec42"))
            .arg("project-library-paths")
            .arg(&project)
            .output()
            .unwrap()
    };
    let paths = || {
        let output = run();
        assert!(output.status.success());
        serde_json::from_slice::<Vec<PathBuf>>(&output.stdout).unwrap()
    };
    assert!(paths().is_empty());
    fs::write(
        &config,
        "library_paths = ['../external library', '../external library', '../new library']",
    )
    .unwrap();
    let declared = paths();
    assert_eq!(declared.len(), 2);
    assert_eq!(
        fs::canonicalize(&declared[0]).unwrap(),
        fs::canonicalize(&library).unwrap()
    );
    assert_eq!(declared[1].file_name(), other.file_name());
    assert!(declared[1].is_absolute());
    assert!(!declared[1].exists());
    fs::create_dir(&other).unwrap();
    fs::write(&config, "library_paths = ['../new library']").unwrap();
    assert_eq!(paths().len(), 1);
    assert_eq!(paths()[0].file_name(), other.file_name());
    fs::write(&config, "library_paths = [").unwrap();
    assert!(!run().status.success());
    fs::remove_file(config).unwrap();
    assert!(paths().is_empty());
}
