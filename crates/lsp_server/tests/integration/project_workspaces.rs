use std::path::Path;

use super::harness::{next_id, read_response, send_message, spawn_server, spawn_server_with_env};

#[test]
fn declared_library_directory_events_recover_admission_and_preserve_unsaved_source() {
    use super::harness::TestSession;
    use serde_json::json;

    let temp = tempfile::tempdir().unwrap();
    let base = temp.path().canonicalize().unwrap();
    let project = base.join("project");
    let external = base.join("external");
    std::fs::create_dir(&project).unwrap();
    std::fs::write(
        project.join("spec42.toml"),
        "library_paths = ['../external']",
    )
    .unwrap();
    let model = project.join("App.sysml");
    let saved = "package App;";
    let unsaved = "package App { private import Lib::*; part edited : Widget; }";
    std::fs::write(&model, saved).unwrap();
    let uri = sysml_query::source::path_to_file_url(&model).unwrap();
    let mut session = TestSession::new();
    session.initialize_with_root(
        "missing-library-recovery",
        &url::Url::from_directory_path(&project).unwrap(),
    );
    session.did_open(uri.as_str(), saved, 1);
    session.did_change_full(uri.as_str(), unsaved, 2);
    let request = json!({"textDocument":{"uri":uri},"position":{"line":0,"character":position_of(unsaved,"Widget")}});
    let error = session.request_once("textDocument/definition", request.clone());
    assert!(
        error["error"]["message"]
            .as_str()
            .unwrap()
            .contains("not a directory"),
        "{error}"
    );

    std::fs::create_dir(&external).unwrap();
    let definition = external.join("Lib.sysml");
    std::fs::write(&definition, "package Lib { part def Widget; }").unwrap();
    let external_uri = url::Url::from_directory_path(&external).unwrap();
    session.notify(
        "workspace/didChangeWatchedFiles",
        json!({"changes":[{"uri":external_uri,"type":1}]}),
    );
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    let expected = sysml_query::source::path_to_file_url(&definition).unwrap();
    loop {
        let response = session.request_once("textDocument/definition", request.clone());
        if response["result"]["uri"].as_str() == Some(expected.as_str()) {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "library recovery failed: {response}"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    // The unsaved source was retained across admission rather than re-read from disk.
    assert_eq!(std::fs::read_to_string(&model).unwrap(), saved);
}

const SYSTEMS_RESOURCE: &str = "https://www.omg.org/spec/SysML/20250201/Systems-Library.kpar";

fn write_manifest(root: &Path, usage: serde_json::Value) {
    std::fs::write(
        root.join(".project.json"),
        serde_json::json!({
            "name": root.file_name().unwrap().to_string_lossy(),
            "version": "1.0.0",
            "usage": usage,
        })
        .to_string(),
    )
    .unwrap();
}

fn initialize(
    child: &mut std::process::Child,
    root: &Path,
) -> (std::process::ChildStdin, std::process::ChildStdout) {
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = child.stdout.take().unwrap();
    let id = next_id();
    send_message(
        &mut stdin,
        &serde_json::json!({
            "jsonrpc":"2.0", "id":id, "method":"initialize",
            "params": {
                "processId":null,
                "rootUri":url::Url::from_directory_path(root).unwrap(),
                "capabilities":{},
                "clientInfo":{"name":"project-workspaces-test","version":"1"}
            }
        })
        .to_string(),
    );
    read_response(&mut stdout, id).expect("initialize response");
    send_message(
        &mut stdin,
        &serde_json::json!({"jsonrpc":"2.0","method":"initialized","params":{}}).to_string(),
    );
    (stdin, stdout)
}

fn open(stdin: &mut std::process::ChildStdin, uri: &url::Url, text: &str) {
    send_message(
        stdin,
        &serde_json::json!({
            "jsonrpc":"2.0", "method":"textDocument/didOpen",
            "params":{"textDocument":{"uri":uri,"languageId":"sysml","version":1,"text":text}}
        })
        .to_string(),
    );
}

fn definition(
    stdin: &mut std::process::ChildStdin,
    stdout: &mut std::process::ChildStdout,
    uri: &url::Url,
    character: u32,
) -> serde_json::Value {
    let id = next_id();
    send_message(
        stdin,
        &serde_json::json!({
            "jsonrpc":"2.0", "id":id, "method":"textDocument/definition",
            "params":{"textDocument":{"uri":uri},"position":{"line":0,"character":character}}
        })
        .to_string(),
    );
    serde_json::from_str(&read_response(stdout, id).unwrap()).unwrap()
}

fn position_of(text: &str, needle: &str) -> u32 {
    (text.find(needle).unwrap() + 1) as u32
}

fn fake_stdlib(root: &Path) {
    for name in [
        "Kernel_Semantic_Library-1.1.0-dev.20260501",
        "Kernel_Data_Type_Library-1.1.0-dev.20260501",
        "Kernel_Function_Library-1.1.0-dev.20260501",
        "SysML_Systems_Library-2.1.0-dev.20260501",
        "SysML_Quantities_and_Units_Library-2.1.0-dev.20260501",
        "SysML_Analysis_Library-2.1.0-dev.20260501",
        "SysML_Cause_and_Effect_Library-2.1.0-dev.20260501",
        "SysML_Geometry_Library-2.1.0-dev.20260501",
        "SysML_Metadata_Library-2.1.0-dev.20260501",
        "SysML_Requirement_Derivation_Library-2.1.0-dev.20260501",
    ] {
        std::fs::create_dir_all(root.join(name)).unwrap();
    }
    std::fs::write(
        root.join("SysML_Systems_Library-2.1.0-dev.20260501/Systems.sysml"),
        "package Systems { part def SystemThing; }",
    )
    .unwrap();
    std::fs::write(
        root.join("SysML_Analysis_Library-2.1.0-dev.20260501/Analysis.sysml"),
        "package Analysis { part def AnalysisThing; }",
    )
    .unwrap();
}

#[test]
fn sibling_manifest_projects_are_navigation_isolated() {
    let temp = tempfile::tempdir().unwrap();
    let repo = temp.path().canonicalize().unwrap();
    let a = repo.join("a");
    let b = repo.join("b");
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(&b).unwrap();
    write_manifest(&a, serde_json::json!([]));
    write_manifest(&b, serde_json::json!([]));
    std::fs::write(a.join("defs.sysml"), "package Same { part def Shared; }").unwrap();
    std::fs::write(
        b.join("defs.sysml"),
        "package Same { part def Shared; part def BOnly; }",
    )
    .unwrap();
    let use_text = "package Use { private import Same::*; part own : Shared; part leak : BOnly; }";
    let use_path = a.join("use.sysml");
    std::fs::write(&use_path, use_text).unwrap();
    let use_uri = url::Url::from_file_path(use_path).unwrap();

    let mut child = spawn_server();
    let (mut stdin, mut stdout) = initialize(&mut child, &repo);
    std::thread::sleep(std::time::Duration::from_millis(500));
    open(&mut stdin, &use_uri, use_text);
    std::thread::sleep(std::time::Duration::from_millis(300));

    let own = definition(
        &mut stdin,
        &mut stdout,
        &use_uri,
        position_of(use_text, "Shared"),
    );
    assert!(own["result"]["uri"]
        .as_str()
        .unwrap()
        .contains("/a/defs.sysml"));
    let leak = definition(
        &mut stdin,
        &mut stdout,
        &use_uri,
        position_of(use_text, "BOnly"),
    );
    assert!(leak["result"].is_null(), "sibling symbol leaked: {leak}");
    let _ = child.kill();
}

#[test]
fn manifest_usage_adds_to_mandatory_libraries_and_manifestless_keeps_defaults() {
    let temp = tempfile::tempdir().unwrap();
    let repo = temp.path().join("repo");
    let stdlib = temp.path().join("stdlib");
    std::fs::create_dir_all(&repo).unwrap();
    fake_stdlib(&stdlib);
    let declared = repo.join("declared");
    let loose = repo.join("loose");
    std::fs::create_dir_all(&declared).unwrap();
    std::fs::create_dir_all(&loose).unwrap();
    write_manifest(
        &declared,
        serde_json::json!([{"resource":SYSTEMS_RESOURCE,"versionConstraint":"2.0.0"}]),
    );
    let declared_text = "package P { private import Systems::*; private import Analysis::*; part s : SystemThing; part a : AnalysisThing; }";
    let declared_path = declared.join("model.sysml");
    std::fs::write(&declared_path, declared_text).unwrap();
    let loose_text = "package Q { private import Analysis::*; part a : AnalysisThing; }";
    let loose_path = loose.join("model.sysml");
    std::fs::write(&loose_path, loose_text).unwrap();
    let declared_uri = url::Url::from_file_path(declared_path).unwrap();
    let loose_uri = url::Url::from_file_path(loose_path).unwrap();

    let mut child = spawn_server_with_env(&[("SPEC42_LSP_TEST_STDLIB", &stdlib)]);
    let (mut stdin, mut stdout) = initialize(&mut child, &repo);
    std::thread::sleep(std::time::Duration::from_millis(800));
    open(&mut stdin, &declared_uri, declared_text);
    open(&mut stdin, &loose_uri, loose_text);
    std::thread::sleep(std::time::Duration::from_millis(300));

    let systems = definition(
        &mut stdin,
        &mut stdout,
        &declared_uri,
        position_of(declared_text, "SystemThing"),
    );
    assert!(systems["result"]["uri"]
        .as_str()
        .unwrap()
        .contains("Systems.sysml"));
    let mandatory = definition(
        &mut stdin,
        &mut stdout,
        &declared_uri,
        position_of(declared_text, "AnalysisThing"),
    );
    assert!(mandatory["result"]["uri"]
        .as_str()
        .unwrap()
        .contains("Analysis.sysml"));
    let default_analysis = definition(
        &mut stdin,
        &mut stdout,
        &loose_uri,
        position_of(loose_text, "AnalysisThing"),
    );
    assert!(default_analysis["result"]["uri"]
        .as_str()
        .unwrap()
        .contains("Analysis.sysml"));

    let _ = child.kill();
}

#[test]
fn empty_manifest_usage_retains_mandatory_standard_libraries() {
    let temp = tempfile::tempdir().unwrap();
    let repo = temp.path().join("repo");
    let stdlib = temp.path().join("stdlib");
    let project = repo.join("model");
    std::fs::create_dir_all(&project).unwrap();
    fake_stdlib(&stdlib);
    write_manifest(&project, serde_json::json!([]));
    let text = "package P { private import Analysis::*; part a : AnalysisThing; }";
    let path = project.join("model.sysml");
    std::fs::write(&path, text).unwrap();
    let uri = url::Url::from_file_path(path).unwrap();

    let mut child = spawn_server_with_env(&[("SPEC42_LSP_TEST_STDLIB", &stdlib)]);
    let (mut stdin, mut stdout) = initialize(&mut child, &repo);
    std::thread::sleep(std::time::Duration::from_millis(500));
    open(&mut stdin, &uri, text);
    std::thread::sleep(std::time::Duration::from_millis(300));
    let resolved = definition(
        &mut stdin,
        &mut stdout,
        &uri,
        position_of(text, "AnalysisThing"),
    );
    assert!(resolved["result"]["uri"]
        .as_str()
        .unwrap()
        .contains("Analysis.sysml"));
    let _ = child.kill();
}

#[test]
fn dependency_mismatch_is_an_explicit_lsp_error_without_fallback() {
    let temp = tempfile::tempdir().unwrap();
    let repo = temp.path().join("repo");
    let stdlib = temp.path().join("stdlib");
    let project = repo.join("bad");
    std::fs::create_dir_all(&project).unwrap();
    fake_stdlib(&stdlib);
    write_manifest(
        &project,
        serde_json::json!([{"resource":SYSTEMS_RESOURCE,"versionConstraint":"9.0.0"}]),
    );
    let text = "package P { private import Systems::*; part s : SystemThing; }";
    let path = project.join("model.sysml");
    std::fs::write(&path, text).unwrap();
    let uri = url::Url::from_file_path(path).unwrap();

    let mut child = spawn_server_with_env(&[("SPEC42_LSP_TEST_STDLIB", &stdlib)]);
    let (mut stdin, mut stdout) = initialize(&mut child, &repo);
    std::thread::sleep(std::time::Duration::from_millis(300));
    open(&mut stdin, &uri, text);
    let response = definition(
        &mut stdin,
        &mut stdout,
        &uri,
        position_of(text, "SystemThing"),
    );
    let message = response["error"]["message"].as_str().unwrap_or_default();
    assert!(
        message.contains("not satisfied"),
        "unexpected response: {response}"
    );
    assert!(!response.to_string().contains("Systems.sysml"));
    let _ = child.kill();
}

fn request(
    stdin: &mut std::process::ChildStdin,
    stdout: &mut std::process::ChildStdout,
    method: &str,
    params: serde_json::Value,
) -> serde_json::Value {
    let id = next_id();
    send_message(
        stdin,
        &serde_json::json!({"jsonrpc":"2.0", "id":id, "method":method, "params":params})
            .to_string(),
    );
    serde_json::from_str(&read_response(stdout, id).unwrap()).unwrap()
}

/// Two sibling projects that both use the standard library: the editor requests it makes for a
/// standard-library document after a jump into it (outline, highlighting, folding, hover) carry
/// no project, and must be answered rather than refused for lacking project provenance.
#[test]
fn a_standard_library_document_shared_by_two_projects_answers_editor_requests() {
    let temp = tempfile::tempdir().unwrap();
    let repo = temp.path().join("repo");
    let stdlib = temp.path().join("stdlib");
    std::fs::create_dir_all(&repo).unwrap();
    fake_stdlib(&stdlib);
    let usage =
        serde_json::json!([{"resource":SYSTEMS_RESOURCE,"versionConstraint":"2.1.0-dev.20260501"}]);
    let mut uses = Vec::new();
    for project in ["a", "b"] {
        let root = repo.join(project);
        std::fs::create_dir_all(&root).unwrap();
        write_manifest(&root, usage.clone());
        let text = "package P { private import Systems::*; part s : SystemThing; }";
        let path = root.join("model.sysml");
        std::fs::write(&path, text).unwrap();
        uses.push((url::Url::from_file_path(path).unwrap(), text));
    }
    let library_uri = url::Url::from_file_path(
        stdlib
            .canonicalize()
            .unwrap()
            .join("SysML_Systems_Library-2.1.0-dev.20260501/Systems.sysml"),
    )
    .unwrap();

    let mut child = spawn_server_with_env(&[("SPEC42_LSP_TEST_STDLIB", &stdlib)]);
    let (mut stdin, mut stdout) = initialize(&mut child, &repo);
    std::thread::sleep(std::time::Duration::from_millis(800));
    for (uri, text) in &uses {
        open(&mut stdin, uri, text);
    }
    std::thread::sleep(std::time::Duration::from_millis(300));

    let editor_requests = |stdin: &mut std::process::ChildStdin,
                           stdout: &mut std::process::ChildStdout| {
        for (method, params) in [
            (
                "textDocument/documentSymbol",
                serde_json::json!({"textDocument":{"uri":library_uri}}),
            ),
            (
                "textDocument/semanticTokens/full",
                serde_json::json!({"textDocument":{"uri":library_uri}}),
            ),
            (
                "textDocument/foldingRange",
                serde_json::json!({"textDocument":{"uri":library_uri}}),
            ),
            (
                "textDocument/hover",
                serde_json::json!({"textDocument":{"uri":library_uri},
                                   "position":{"line":0,"character":24}}),
            ),
        ] {
            let response = request(stdin, stdout, method, params);
            assert!(
                response.get("error").is_none(),
                "{method} on the shared standard library failed: {response}"
            );
        }
    };

    // Before any navigation, either project answers: both admit the same library root.
    editor_requests(&mut stdin, &mut stdout);

    // The same after a jump from project b into the library, which is how the editor opens it.
    let (b_uri, b_text) = &uses[1];
    let jump = definition(
        &mut stdin,
        &mut stdout,
        b_uri,
        position_of(b_text, "SystemThing"),
    );
    assert!(
        jump["result"]["uri"]
            .as_str()
            .is_some_and(|uri| uri.ends_with("Systems.sysml")),
        "{jump}"
    );
    editor_requests(&mut stdin, &mut stdout);
    let _ = child.kill();
}
