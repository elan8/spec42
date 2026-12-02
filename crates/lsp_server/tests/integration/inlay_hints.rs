use serde_json::{json, Value};

use super::harness::TestSession;

const MODEL: &str = "package Hints {
    attribute def Count;
    part def Template {
        attribute input : Count;
        attribute total : Count = input + 2;
    }
    part def Specialized :> Template {
        attribute :>> input = 4;
    }
    part actual : Specialized;
    part incomplete : Template;
    attribute answer = 2 + 3;
    attribute unknown = missing + 1;
    attribute literal = 42;
}";

fn hints(session: &mut TestSession, uri: &str, start: u32, end: u32) -> Vec<Value> {
    let response = session.request(
        "textDocument/inlayHint",
        json!({
            "textDocument": { "uri": uri },
            "range": {
                "start": { "line": start, "character": 0 },
                "end": { "line": end, "character": 0 }
            }
        }),
    );
    response["result"]
        .as_array()
        .unwrap_or_else(|| panic!("expected inlay hints: {response}"))
        .clone()
}

fn settings(session: &mut TestSession, evaluated_values: bool, implicit_types: bool) {
    session.notify(
        "workspace/didChangeConfiguration",
        json!({ "settings": { "spec42": { "inlayHints": {
            "evaluatedValues": evaluated_values,
            "implicitTypes": implicit_types
        } } } }),
    );
    session.barrier();
}

#[test]
fn inlay_hints_show_only_resolved_results_and_follow_settings() {
    let mut session =
        TestSession::new_with_env(&[("SPEC42_LSP_TEST_NO_STDLIB", std::path::Path::new("1"))]);
    let uri = "file:///c:/spec42-lsp-tests/inlay-hints.sysml";
    session.initialize_with_options(
        "inlay_hints",
        Some(json!({ "performanceLogging": { "enabled": true } })),
    );
    session.did_open(uri, MODEL, 1);
    session.wait_for_publication_version(uri, 1);

    let all = hints(&mut session, uri, 0, 14);
    let labels = |hints: Vec<Value>| {
        hints
            .into_iter()
            .map(|hint| hint["label"].clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        labels(all),
        [json!(": Count"), json!("total ⇒ 6"), json!("⇒ 5")]
    );
    assert_eq!(
        hints(&mut session, uri, 11, 12)[0]["position"],
        json!({
            "line": 11, "character": 28
        })
    );
    assert!(hints(&mut session, uri, 12, 14).is_empty());
    assert!(hints(&mut session, uri, 10, 11).is_empty());

    settings(&mut session, false, true);
    assert_eq!(labels(hints(&mut session, uri, 0, 14)), [json!(": Count")]);
    settings(&mut session, true, false);
    assert_eq!(
        labels(hints(&mut session, uri, 0, 14)),
        [json!("total ⇒ 6"), json!("⇒ 5")]
    );
    settings(&mut session, false, false);
    assert!(hints(&mut session, uri, 0, 14).is_empty());
}

#[test]
fn inlay_hints_render_resolved_units_and_omit_unresolved_units() {
    let stdlib = tempfile::tempdir().expect("standard-library fixture");
    let systems = stdlib.path().join("SysML_Systems_Library-2.0.0");
    std::fs::create_dir(&systems).unwrap();
    std::fs::write(
        systems.join("Units.sysml"),
        "standard library package MeasurementReferences { attribute def MeasurementUnit; }
         standard library package SI {
             attribute <kg> kilogram : MeasurementReferences::MeasurementUnit;
         }",
    )
    .unwrap();
    let workspace = tempfile::tempdir().expect("test workspace");
    let root = url::Url::from_directory_path(workspace.path()).unwrap();
    let uri = root.join("inlay-hint-units.sysml").unwrap();
    let mut session = TestSession::new_with_env(&[("SPEC42_LSP_TEST_STDLIB", stdlib.path())]);
    let model = "package Rollup {
        private import SI::*;
        part def Template {
            attribute input;
            attribute total = input + 2 [kg];
        }
        part actual : Template {
            attribute :>> input = 3 [kg];
        }
        attribute direct = (2 [kg] + 3 [kilogram]);
        attribute unresolved = 3 [noSuchUnit];
        attribute copy = unresolved;
    }";
    session.initialize_with_root_and_options(
        "inlay_hint_units",
        Some(&root),
        Some(json!({
            "performanceLogging": { "enabled": true },
            "libraryPaths": [systems]
        })),
    );
    session.did_open(uri.as_str(), model, 1);
    session.wait_for_publication_version(uri.as_str(), 1);
    let all = hints(&mut session, uri.as_str(), 0, 12);
    assert_eq!(
        all.iter().map(|hint| &hint["label"]).collect::<Vec<_>>(),
        [&json!("total ⇒ 5 [kg]"), &json!("⇒ 5 [kg]")]
    );
    assert_eq!(
        all[1]["position"]["character"],
        model.lines().nth(9).unwrap().find(';').unwrap()
    );
}
