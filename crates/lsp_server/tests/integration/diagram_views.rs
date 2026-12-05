use std::path::{Path, PathBuf};

use super::harness::TestSession;

/// The table of the first view in the catalog: its handle, the model digest and the product's
/// element table.
fn read_table(
    session: &mut TestSession,
    uri: &str,
) -> (serde_json::Value, serde_json::Value, serde_json::Value) {
    use serde_json::json;
    let catalog = session.request("spec42/diagramViews", json!({ "modelUri": uri }));
    let view = &catalog["result"]["views"][0];
    let digest = &catalog["result"]["modelDigest"];
    let projection = session.request(
        "spec42/diagram",
        json!({ "modelUri": uri, "handle": view["handle"], "expectedModelDigest": digest }),
    );
    let product: serde_json::Value = serde_json::from_str(
        projection["result"]["productJson"]
            .as_str()
            .expect("diagram product"),
    )
    .unwrap();
    (
        view["handle"].clone(),
        digest.clone(),
        product["elementTable"].clone(),
    )
}

fn open_table_session(
    stdlib: &Path,
    path: &Path,
    text: &str,
    version: i32,
) -> (TestSession, String) {
    open_table_session_with(stdlib, path, text, version, serde_json::Value::Null)
}

fn open_table_session_with(
    stdlib: &Path,
    path: &Path,
    text: &str,
    version: i32,
    options: serde_json::Value,
) -> (TestSession, String) {
    use serde_json::json;
    std::fs::write(path, text).expect("model source");
    let uri = url::Url::from_file_path(path).unwrap().to_string();
    let root_uri = url::Url::from_directory_path(path.parent().unwrap()).unwrap();
    let mut session = TestSession::new_with_env(&[("SPEC42_LSP_TEST_STDLIB", stdlib)]);
    session.request("initialize", json!({
        "processId": null, "rootUri": root_uri, "initializationOptions": options,
        "capabilities": { "workspace": { "applyEdit": true, "workspaceEdit": { "documentChanges": true } } }
    }));
    session.notify("initialized", json!({}));
    session.did_open(&uri, text, version);
    session.wait_for_publications(&[&uri]);
    (session, uri)
}

fn refusal_code(response: &serde_json::Value) -> &str {
    response["error"]["data"]["code"]
        .as_str()
        .unwrap_or_else(|| panic!("a typed refusal: {response}"))
}

#[test]
fn requirement_documentation_table_edit_changes_only_the_authored_body() {
    use serde_json::json;
    let stdlib = tempfile::tempdir().expect("standard-library fixture");
    standard_library_fixture(stdlib.path());
    std::fs::write(
        stdlib
            .path()
            .join("SysML_Systems_Library-2.0.0/Views.sysml"),
        "standard library package Views { rendering asElementTable; }",
    )
    .expect("table rendering definition");
    std::fs::write(
        stdlib.path().join("SysML_Systems_Library-2.0.0/LibraryRequirements.sysml"),
        "standard library package LibraryRequirements { requirement def External { doc /* Library wording. */ } }",
    ).expect("read-only requirement");
    let root = tempfile::tempdir().expect("model workspace");
    let path = root.path().join("Requirements.sysml");
    let text = concat!(
        "package Requirements {\n",
        "    requirement def 'Brake 🧪' { doc locale \"en\" /* Original wording. */ comment /* Keep. */ }\n",
        "    requirement def Ambiguous { doc /* First */ doc /* Second */ }\n",
        "    view table : StandardViewDefinitions::GeneralView {\n",
        "        expose 'Brake 🧪'; expose Ambiguous; expose LibraryRequirements::External;\n",
        "        render Views::asElementTable;\n",
        "    }\n",
        "}\n",
    );
    let (mut session, uri) = open_table_session(stdlib.path(), &path, text, 7);
    let (handle, digest, table) = read_table(&mut session, &uri);
    let rows = table["rows"].as_array().expect("table rows");
    let row = |name| rows.iter().position(|row| row["cells"][1] == name).unwrap();
    let method = "spec42/modelEdit";
    let mut params = json!({
        "projectUri": uri, "modelDigest": digest, "viewHandle": handle,
        "target": { "kind": "documentation", "row": row("Brake 🧪") },
    });

    // Affordances are the planner's answers: the library row and the ambiguous row are absent.
    let affordances = session.request(
        "spec42/modelEditAffordances",
        json!({ "projectUri": uri, "modelDigest": digest, "viewHandle": handle }),
    );
    let targets = affordances["result"]["targets"]
        .as_array()
        .expect("targets");
    assert!(targets.contains(&json!({ "kind": "documentation", "row": row("Brake 🧪") })));
    assert!(targets.contains(&json!({ "kind": "name", "row": row("Ambiguous") })));
    assert!(!targets.contains(&json!({ "kind": "documentation", "row": row("Ambiguous") })));
    assert!(!targets
        .iter()
        .any(|target| target["row"] == json!(row("External"))));

    let ready = session.request(method, params.clone());
    assert_eq!(ready["result"]["state"], "ready");
    assert_eq!(ready["result"]["text"], "Original wording.");

    params["value"] = json!("Revised wording.");
    let (applied, edit) = session.request_with_workspace_edit(method, params.clone());
    assert_eq!(applied["result"], json!({ "state": "applied" }));
    let edit = edit.expect("workspace edit");
    let target_uri = edit["documentChanges"][0]["textDocument"]["uri"]
        .as_str()
        .unwrap();
    let target_path = url::Url::parse(target_uri).unwrap().to_file_path().unwrap();
    assert_eq!(
        target_path.canonicalize().unwrap(),
        path.canonicalize().unwrap()
    );
    assert_eq!(ready["result"]["documentUri"], target_uri);
    let line = text.lines().nth(1).unwrap();
    let start = line[..line.find("/* Original").unwrap() + 2]
        .encode_utf16()
        .count();
    let end = start + " Original wording. ".len();
    assert_eq!(
        edit["documentChanges"],
        json!([{
            "textDocument": { "uri": target_uri, "version": 7 },
            "edits": [{
                "range": { "start": { "line": 1, "character": start }, "end": { "line": 1, "character": end } },
                "newText": " Revised wording. "
            }]
        }])
    );

    let mut multiline = params.clone();
    multiline["value"] = json!("First line.\nSecond line.");
    let (applied, edit) = session.request_with_workspace_edit(method, multiline);
    assert_eq!(applied["result"], json!({ "state": "applied" }));
    assert_eq!(
        edit.unwrap()["documentChanges"][0]["edits"][0]["newText"],
        "\n     * First line.\n     * Second line.\n     "
    );

    for (row_index, code) in [
        (row("Ambiguous"), "ambiguous"),
        (row("External"), "library"),
    ] {
        let mut refused = params.clone();
        refused["target"]["row"] = json!(row_index);
        let (response, edit) = session.request_with_workspace_edit(method, refused);
        assert!(edit.is_none());
        assert_eq!(refusal_code(&response), code);
    }

    let mut invalid = params.clone();
    invalid["value"] = json!("Ends the comment */");
    let (refused, edit) = session.request_with_workspace_edit(method, invalid);
    assert!(edit.is_none());
    assert_eq!(refusal_code(&refused), "invalid-value");

    session.did_change_full(
        &uri,
        &text.replace("Original wording.", "Revised wording."),
        8,
    );
    let (stale, edit) = session.request_with_workspace_edit(method, params.clone());
    assert!(edit.is_none());
    assert_eq!(stale["error"]["code"], -32801);

    // An editor undo enters through normal document synchronization as another text revision.
    session.did_change_full(&uri, text, 9);
    session.wait_for_publications(&[&uri]);
    let (handle, digest, _) = read_table(&mut session, &uri);
    params["viewHandle"] = handle;
    params["modelDigest"] = digest;
    params.as_object_mut().unwrap().remove("value");
    let restored = session.request(method, params.clone());
    assert_eq!(restored["result"]["state"], "ready", "{restored}");
    assert_eq!(restored["result"]["text"], "Original wording.");

    // A multi-line edit of a CRLF document writes CRLF line breaks, not mixed ones.
    let crlf = text.replace('\n', "\r\n");
    session.did_change_full(&uri, &crlf, 10);
    session.wait_for_publications(&[&uri]);
    let (handle, digest, _) = read_table(&mut session, &uri);
    let mut crlf_edit = params;
    crlf_edit["modelDigest"] = digest;
    crlf_edit["viewHandle"] = handle;
    crlf_edit["value"] = json!("First line.\nSecond line.");
    let (applied, edit) = session.request_with_workspace_edit(method, crlf_edit);
    assert_eq!(
        applied["result"],
        json!({ "state": "applied" }),
        "{applied}"
    );
    assert_eq!(
        edit.unwrap()["documentChanges"][0]["edits"][0]["newText"],
        "\r\n     * First line.\r\n     * Second line.\r\n     "
    );
}

#[test]
fn requirement_table_value_edit_replaces_one_authored_expression() {
    use serde_json::json;
    let stdlib = tempfile::tempdir().expect("standard-library fixture");
    standard_library_fixture(stdlib.path());
    std::fs::write(
        stdlib
            .path()
            .join("SysML_Systems_Library-2.0.0/Views.sysml"),
        "standard library package Views { rendering asElementTable { view columnView; } }",
    )
    .expect("table rendering definition");
    let root = tempfile::tempdir().expect("model workspace");
    let path = root.path().join("Requirements.sysml");
    let text = concat!(
        "package Requirements {\n",
        "    requirement def 'Limit 🧪' { attribute threshold = 21; attribute enabled = true; }\n",
        "    requirement def Calculated { attribute threshold = 1 + 2; }\n",
        "    requirement def Derived :> 'Limit 🧪';\n",
        "    rendering requirementTable :> Views::asElementTable {\n",
        "        view threshold :> columnView { expose 'Limit 🧪'::threshold; expose Calculated::threshold; }\n",
        "        view enabled :> columnView { expose 'Limit 🧪'::enabled; }\n",
        "        view both :> columnView { expose 'Limit 🧪'::threshold; expose 'Limit 🧪'::enabled; }\n",
        "    }\n",
        "    view table : StandardViewDefinitions::GeneralView {\n",
        "        expose 'Limit 🧪'; expose Calculated; expose Derived; render requirementTable;\n",
        "    }\n",
        "}\n",
    );
    let (mut session, uri) = open_table_session(stdlib.path(), &path, text, 4);
    let (handle, digest, table) = read_table(&mut session, &uri);
    let rows = table["rows"].as_array().expect("table rows");
    let row = |name| rows.iter().position(|row| row["cells"][1] == name).unwrap();
    let columns = table["columns"].as_array().expect("table columns");
    let column = |name| {
        columns
            .iter()
            .position(|column| column["name"] == name)
            .unwrap()
    };
    let threshold = column("threshold");
    let enabled = column("enabled");
    let limit = row("Limit 🧪");
    assert_eq!(rows[limit]["cells"][threshold], "threshold = 21");
    assert_eq!(rows[limit]["cells"][enabled], "enabled = true");
    // An inherited value shows, though only a value authored on the row's element is editable.
    assert_eq!(rows[row("Derived")]["cells"][threshold], "threshold = 21");
    assert_eq!(rows[row("Calculated")]["cells"][threshold], "threshold = 3");

    let affordances = session.request(
        "spec42/modelEditAffordances",
        json!({ "projectUri": uri, "modelDigest": digest, "viewHandle": handle }),
    );
    let value = |row, column| json!({ "kind": "featureValue", "row": row, "column": column });
    let targets = affordances["result"]["targets"]
        .as_array()
        .expect("targets");
    assert!(targets.contains(&value(limit, threshold)));
    assert!(targets.contains(&value(limit, enabled)));
    assert!(targets.contains(&value(row("Calculated"), threshold)));
    assert!(!targets.contains(&value(row("Derived"), threshold)));
    assert!(!targets.contains(&value(limit, column("both"))));

    let method = "spec42/modelEdit";
    let mut params = json!({
        "projectUri": uri, "modelDigest": digest, "viewHandle": handle,
        "target": value(limit, threshold),
    });
    let ready = session.request(method, params.clone());
    assert_eq!(ready["result"]["text"], "21", "{ready}");
    let mut calculated = params.clone();
    calculated["target"] = value(row("Calculated"), threshold);
    assert_eq!(
        session.request(method, calculated)["result"]["text"],
        "1 + 2"
    );

    for (target, code) in [
        (value(limit, 1), "absent"),
        (value(limit, column("both")), "absent"),
        (value(row("Derived"), threshold), "not-authored"),
    ] {
        let mut refused = params.clone();
        refused["target"] = target;
        let response = session.request(method, refused);
        assert_eq!(refusal_code(&response), code);
    }

    for injected in ["23; attribute a", "1 +", "", "24 { }"] {
        params["value"] = json!(injected);
        let (response, edit) = session.request_with_workspace_edit(method, params.clone());
        assert!(edit.is_none(), "{injected}");
        assert_eq!(refusal_code(&response), "invalid-value");
    }
    params["value"] = json!("21");
    let (response, edit) = session.request_with_workspace_edit(method, params.clone());
    assert_eq!(response["result"]["state"], "applied");
    assert!(edit.is_none());

    params["value"] = json!("2 * 12");
    let (response, edit) = session.request_with_workspace_edit(method, params.clone());
    assert_eq!(response["result"]["state"], "applied");
    let line = text.lines().nth(1).unwrap();
    let start = line[..line.find("21").unwrap()].encode_utf16().count();
    assert_eq!(
        edit.unwrap()["documentChanges"],
        json!([{
            "textDocument": { "uri": ready["result"]["documentUri"], "version": 4 },
            "edits": [{
                "range": { "start": { "line": 1, "character": start }, "end": { "line": 1, "character": start + 2 } },
                "newText": "2 * 12"
            }]
        }])
    );
    let updated = text.replace("threshold = 21", "threshold = 2 * 12");
    session.did_change_full(&uri, &updated, 5);
    session.wait_for_publications(&[&uri]);
    let (_, new_digest, table) = read_table(&mut session, &uri);
    assert_ne!(new_digest, digest);
    assert_eq!(table["rows"][limit]["cells"][threshold], "threshold = 24");
    let (response, edit) = session.request_with_workspace_edit(method, params);
    assert_eq!(response["error"]["code"], -32801);
    assert!(edit.is_none());
}

#[test]
fn table_name_edit_renames_the_element_and_its_references() {
    use serde_json::json;
    let stdlib = tempfile::tempdir().expect("standard-library fixture");
    standard_library_fixture(stdlib.path());
    std::fs::write(
        stdlib
            .path()
            .join("SysML_Systems_Library-2.0.0/Views.sysml"),
        "standard library package Views { rendering asElementTable; }",
    )
    .expect("table rendering definition");
    let root = tempfile::tempdir().expect("model workspace");
    let path = root.path().join("Requirements.sysml");
    let text = concat!(
        "package Requirements {\n",
        "    requirement early : S1;\n",
        "    requirement def <S1> Speed;\n",
        "    requirement def Range;\n",
        "    requirement top : Speed;\n",
        "    view table : StandardViewDefinitions::GeneralView {\n",
        "        expose Speed; expose Range; render Views::asElementTable;\n",
        "    }\n",
        "}\n",
    );
    // A reference ahead of the declaration does not stand in for it.
    let (mut session, uri) = open_table_session(stdlib.path(), &path, text, 2);
    let (handle, digest, table) = read_table(&mut session, &uri);
    let rows = table["rows"].as_array().expect("table rows");
    let row = |name| rows.iter().position(|row| row["cells"][1] == name).unwrap();
    let method = "spec42/modelEdit";
    let mut params = json!({
        "projectUri": uri, "modelDigest": digest, "viewHandle": handle,
        "target": { "kind": "name", "row": row("Speed") },
    });
    assert_eq!(
        session.request(method, params.clone())["result"]["text"],
        "Speed"
    );

    for (name, code) in [("Range", "collision"), ("two words", "invalid-name")] {
        params["value"] = json!(name);
        let (response, edit) = session.request_with_workspace_edit(method, params.clone());
        assert!(edit.is_none());
        assert_eq!(refusal_code(&response), code);
    }

    params["value"] = json!("MaximumSpeed");
    let (response, edit) = session.request_with_workspace_edit(method, params);
    assert_eq!(response["result"]["state"], "applied", "{response}");
    let edits = edit.unwrap()["documentChanges"][0]["edits"].clone();
    let lines = edits
        .as_array()
        .unwrap()
        .iter()
        .map(|edit| {
            assert_eq!(edit["newText"], "MaximumSpeed");
            edit["range"]["start"]["line"].as_u64().unwrap()
        })
        .collect::<Vec<_>>();
    // The early reference, the declaration, the typing reference and the exposure.
    assert_eq!(lines, [1, 2, 4, 6]);
}

#[test]
fn table_identifier_edit_changes_inserts_and_removes_short_names() {
    use serde_json::json;
    let stdlib = tempfile::tempdir().expect("standard-library fixture");
    standard_library_fixture(stdlib.path());
    std::fs::write(
        stdlib
            .path()
            .join("SysML_Systems_Library-2.0.0/Views.sysml"),
        "standard library package Views { rendering asElementTable; }",
    )
    .expect("table rendering definition");
    let root = tempfile::tempdir().expect("model workspace");
    let path = root.path().join("Requirements.sysml");
    let text = concat!(
        "package Requirements {\n",
        "    requirement def <R1> Speed;\n",
        "    requirement def Range;\n",
        "    requirement def <R3> Mass;\n",
        "    requirement top : R1;\n",
        "    requirement qualified : Requirements::R1;\n",
        "    requirement named : Speed;\n",
        "    view table : StandardViewDefinitions::GeneralView {\n",
        "        expose Speed; expose Range; expose Mass; render Views::asElementTable;\n",
        "    }\n",
        "}\n",
    );
    let (mut session, uri) = open_table_session(stdlib.path(), &path, text, 3);
    let (handle, digest, table) = read_table(&mut session, &uri);
    let rows = table["rows"].as_array().expect("table rows");
    let row = |name| rows.iter().position(|row| row["cells"][1] == name).unwrap();
    let method = "spec42/modelEdit";
    let edit = |row: usize, value: Option<&str>| {
        let mut params = json!({
            "projectUri": uri, "modelDigest": digest, "viewHandle": handle,
            "target": { "kind": "shortName", "row": row },
        });
        if let Some(value) = value {
            params["value"] = json!(value);
        }
        params
    };
    let affordances = session.request(
        "spec42/modelEditAffordances",
        json!({ "projectUri": uri, "modelDigest": digest, "viewHandle": handle }),
    );
    assert!(affordances["result"]["targets"]
        .as_array()
        .unwrap()
        .contains(&json!({ "kind": "shortName", "row": row("Range") })));
    let prepared = session.request(method, edit(row("Speed"), None));
    assert_eq!(prepared["result"]["text"], "R1", "{prepared}");
    assert_eq!(
        session.request(method, edit(row("Range"), None))["result"]["text"],
        ""
    );

    let changes = |session: &mut TestSession, params| {
        let (response, edit) = session.request_with_workspace_edit(method, params);
        assert_eq!(response["result"]["state"], "applied", "{response}");
        edit.expect("workspace edit")["documentChanges"][0]["edits"]
            .as_array()
            .unwrap()
            .iter()
            .map(|edit| {
                (
                    edit["range"]["start"]["line"].as_u64().unwrap(),
                    edit["range"]["start"]["character"].as_u64().unwrap(),
                    edit["range"]["end"]["character"].as_u64().unwrap(),
                    edit["newText"].as_str().unwrap().to_owned(),
                )
            })
            .collect::<Vec<_>>()
    };
    // The declaration's short name and the references that spell it, qualified or not; the
    // reference by name is unaffected.
    assert_eq!(
        changes(
            &mut session,
            edit(row("Speed"), Some("REQ-1".replace('-', "_").as_str()))
        ),
        [
            (1, 21, 23, "REQ_1".to_owned()),
            (4, 22, 24, "REQ_1".to_owned()),
            (5, 42, 44, "REQ_1".to_owned())
        ]
    );
    assert_eq!(
        changes(&mut session, edit(row("Range"), Some("R2"))),
        [(2, 20, 20, "<R2> ".to_owned())]
    );
    assert_eq!(
        changes(&mut session, edit(row("Mass"), Some(""))),
        [(3, 20, 25, String::new())]
    );
    for (row, value, code) in [
        (row("Speed"), "", "referenced"),
        (row("Range"), "R3", "collision"),
        (row("Range"), "not valid", "invalid-name"),
    ] {
        let (response, edit) = session.request_with_workspace_edit(method, edit(row, Some(value)));
        assert!(edit.is_none());
        assert_eq!(refusal_code(&response), code);
    }
}

#[test]
fn table_rows_are_added_to_the_exposed_package_and_deleted_when_unreferenced() {
    use serde_json::json;
    let stdlib = tempfile::tempdir().expect("standard-library fixture");
    standard_library_fixture(stdlib.path());
    std::fs::write(
        stdlib
            .path()
            .join("SysML_Systems_Library-2.0.0/Views.sysml"),
        "standard library package Views { rendering asElementTable; }",
    )
    .expect("table rendering definition");
    let root = tempfile::tempdir().expect("model workspace");
    let path = root.path().join("Requirements.sysml");
    let text = concat!(
        "package Model {\n",
        "    package Requirements {\n",
        "        // Kept.\n",
        "        requirement speed;\n",
        "        requirement range { doc /* Kept with its element. */ }\n",
        "    }\n",
        "    part vehicle;\n",
        "    satisfy Requirements::speed by vehicle;\n",
        "    view table : StandardViewDefinitions::GeneralView {\n",
        "        expose Requirements::*; render Views::asElementTable;\n",
        "    }\n",
        "    view named : StandardViewDefinitions::GeneralView {\n",
        "        expose Requirements::speed; render Views::asElementTable;\n",
        "    }\n",
        "    package Later {}\n",
        "    view empty : StandardViewDefinitions::GeneralView {\n",
        "        expose Later::*; render Views::asElementTable;\n",
        "    }\n",
        "}\n",
    );
    let (mut session, uri) = open_table_session(stdlib.path(), &path, text, 1);
    let catalog = session.request("spec42/diagramViews", json!({ "modelUri": uri }));
    let digest = catalog["result"]["modelDigest"].clone();
    let views = catalog["result"]["views"].as_array().unwrap();
    let handle = |name: &str| {
        views
            .iter()
            .find(|view| view["name"] == name)
            .unwrap_or_else(|| panic!("view {name} in {views:?}"))["handle"]
            .clone()
    };
    let (table, named, empty) = (handle("table"), handle("named"), handle("empty"));
    let projection = session.request(
        "spec42/diagram",
        json!({ "modelUri": uri, "handle": table, "expectedModelDigest": digest }),
    );
    let product: serde_json::Value =
        serde_json::from_str(projection["result"]["productJson"].as_str().unwrap()).unwrap();
    let rows = product["elementTable"]["rows"].as_array().unwrap();
    let row = |name| rows.iter().position(|row| row["cells"][1] == name).unwrap();
    let method = "spec42/modelEdit";
    let params = |handle: &serde_json::Value, target: serde_json::Value| json!({ "projectUri": uri, "modelDigest": digest, "viewHandle": handle, "target": target });
    let affordances = |session: &mut TestSession, handle: &serde_json::Value| {
        session.request(
            "spec42/modelEditAffordances",
            json!({ "projectUri": uri, "modelDigest": digest, "viewHandle": handle }),
        )["result"]["targets"]
            .clone()
    };
    let offered = affordances(&mut session, &table);
    let offered = offered.as_array().unwrap();
    assert!(offered.contains(&json!({ "kind": "addRow" })));
    assert!(offered.contains(&json!({ "kind": "delete", "row": row("range") })));
    assert!(!offered.contains(&json!({ "kind": "delete", "row": row("speed") })));
    assert!(!affordances(&mut session, &named)
        .as_array()
        .unwrap()
        .contains(&json!({ "kind": "addRow" })));
    // A table without rows yet still adds its first.
    assert_eq!(
        affordances(&mut session, &empty),
        json!([{ "kind": "addRow" }])
    );

    let single_edit = |session: &mut TestSession, params: serde_json::Value| {
        let (response, edit) = session.request_with_workspace_edit(method, params);
        assert_eq!(response["result"]["state"], "applied", "{response}");
        edit.expect("workspace edit")["documentChanges"][0]["edits"][0].clone()
    };
    let mut add = params(&table, json!({ "kind": "addRow" }));
    add["value"] = json!("mass");
    assert_eq!(
        single_edit(&mut session, add.clone()),
        json!({
            "range": { "start": { "line": 5, "character": 0 }, "end": { "line": 5, "character": 0 } },
            "newText": "        requirement mass;\n"
        })
    );
    for (value, code) in [("speed", "collision"), ("two words", "invalid-name")] {
        add["value"] = json!(value);
        let (response, edit) = session.request_with_workspace_edit(method, add.clone());
        assert!(edit.is_none());
        assert_eq!(refusal_code(&response), code);
    }

    let mut delete = params(&table, json!({ "kind": "delete", "row": row("range") }));
    delete["value"] = json!("");
    assert_eq!(
        single_edit(&mut session, delete),
        json!({
            "range": { "start": { "line": 4, "character": 0 }, "end": { "line": 5, "character": 0 } },
            "newText": ""
        })
    );
    let mut referenced = params(&table, json!({ "kind": "delete", "row": row("speed") }));
    referenced["value"] = json!("");
    let (response, edit) = session.request_with_workspace_edit(method, referenced);
    assert!(edit.is_none());
    assert_eq!(refusal_code(&response), "referenced");
}

#[test]
fn satisfaction_matrix_cells_add_and_remove_satisfy_members() {
    use serde_json::json;
    let stdlib = tempfile::tempdir().expect("standard-library fixture");
    standard_library_fixture(stdlib.path());
    let systems = stdlib.path().join("SysML_Systems_Library-2.0.0");
    std::fs::write(
        systems.join("Views.sysml"),
        "standard library package Views { abstract rendering renderings; }",
    )
    .expect("rendering base");
    let renderings = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../libraries/diagram-renderings")
        .canonicalize()
        .expect("matrix renderings library");
    let root = tempfile::tempdir().expect("model workspace");
    let path = root.path().join("Trace.sysml");
    let text = concat!(
        "package Trace {\n",
        "    package Requirements {\n",
        "        requirement speed;\n",
        "        requirement range;\n",
        "    }\n",
        "    part vehicle;\n",
        "    part charger;\n",
        "    satisfy Requirements::speed by vehicle;\n",
        "    part def Battery;\n",
        "    view matrix : StandardViewDefinitions::GridView {\n",
        "        expose Requirements::*; expose vehicle; expose charger; expose Battery;\n",
        "        render Spec42ViewRenderings::asSatisfactionMatrix;\n",
        "    }\n",
        "}\n",
    );
    let (mut session, uri) = open_table_session_with(
        stdlib.path(),
        &path,
        text,
        1,
        json!({ "libraryPaths": [renderings] }),
    );
    let catalog = session.request("spec42/diagramViews", json!({ "modelUri": uri }));
    let digest = catalog["result"]["modelDigest"].clone();
    let handle = catalog["result"]["views"]
        .as_array()
        .unwrap()
        .iter()
        .find(|view| view["name"] == "matrix")
        .expect("matrix view")["handle"]
        .clone();
    let projection = session.request(
        "spec42/diagram",
        json!({ "modelUri": uri, "handle": handle, "expectedModelDigest": digest }),
    );
    let product: serde_json::Value = serde_json::from_str(
        projection["result"]["productJson"]
            .as_str()
            .expect("product"),
    )
    .unwrap();
    let grid = &product["projection"]["metadata"];
    assert_eq!(grid["layout"], "relationship-matrix", "{grid}");
    let label = |node: &serde_json::Value| {
        let index = node.as_u64().expect("node index") as usize;
        product["projection"]["nodes"][index]["name"]
            .as_str()
            .unwrap_or_default()
            .to_owned()
    };
    let axis = |name: &str| {
        grid[name]
            .as_array()
            .unwrap()
            .iter()
            .map(label)
            .collect::<Vec<_>>()
    };
    // Every exposed element that can take an end is listed, not only those that already do; a
    // definition is not a feature, so it satisfies nothing.
    assert_eq!(axis("rows"), ["speed", "range"]);
    assert_eq!(axis("columns"), ["vehicle", "charger"]);
    let cell =
        |row: usize, column: usize| json!({ "kind": "matrixCell", "row": row, "column": column });

    let affordances = session.request(
        "spec42/modelEditAffordances",
        json!({ "projectUri": uri, "modelDigest": digest, "viewHandle": handle }),
    );
    let offered = affordances["result"]["targets"]
        .as_array()
        .expect("targets");
    for (row, column) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
        assert!(
            offered.contains(&cell(row, column)),
            "{row},{column}: {affordances}"
        );
    }

    let toggle = |session: &mut TestSession, row, column| {
        let params = json!({
            "projectUri": uri, "modelDigest": digest, "viewHandle": handle,
            "target": cell(row, column), "value": "",
        });
        let (response, edit) = session.request_with_workspace_edit("spec42/modelEdit", params);
        assert_eq!(response["result"]["state"], "applied", "{response}");
        edit.expect("workspace edit")["documentChanges"][0]["edits"][0].clone()
    };
    // An empty cell adds the relationship in the nearest namespace owning both ends.
    assert_eq!(
        toggle(&mut session, 1, 1),
        json!({
            "range": { "start": { "line": 13, "character": 0 }, "end": { "line": 13, "character": 0 } },
            "newText": "    satisfy Requirements::range by charger;\n"
        })
    );
    // A cell showing an authored satisfy removes that member.
    assert_eq!(
        toggle(&mut session, 0, 0),
        json!({
            "range": { "start": { "line": 7, "character": 0 }, "end": { "line": 8, "character": 0 } },
            "newText": ""
        })
    );
}

#[test]
fn general_view_nodes_rename_add_usages_and_delete() {
    use serde_json::json;
    let stdlib = tempfile::tempdir().expect("standard-library fixture");
    standard_library_fixture(stdlib.path());
    let root = tempfile::tempdir().expect("model workspace");
    let path = root.path().join("Vehicle.sysml");
    let text = concat!(
        "package Vehicle {\n",
        "    part def Car {\n",
        "        part engine : Engine;\n",
        "    }\n",
        "    part def Engine;\n",
        "    part def Spare;\n",
        "    view structure : StandardViewDefinitions::GeneralView {\n",
        "        expose Vehicle; expose Vehicle::*;\n",
        "    }\n",
        "}\n",
    );
    let (mut session, uri) = open_table_session(stdlib.path(), &path, text, 1);
    let catalog = session.request("spec42/diagramViews", json!({ "modelUri": uri }));
    let digest = catalog["result"]["modelDigest"].clone();
    let handle = catalog["result"]["views"]
        .as_array()
        .unwrap()
        .iter()
        .find(|view| view["name"] == "structure")
        .expect("structure view")["handle"]
        .clone();
    let projection = session.request(
        "spec42/diagram",
        json!({ "modelUri": uri, "handle": handle, "expectedModelDigest": digest }),
    );
    let product: serde_json::Value = serde_json::from_str(
        projection["result"]["productJson"]
            .as_str()
            .expect("product"),
    )
    .unwrap();
    let key = |name: &str| {
        product["projection"]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|node| node["name"] == name)
            .unwrap_or_else(|| panic!("node {name}"))["presentationKey"]
            .clone()
    };
    let (car, engine, spare, vehicle) = (key("Car"), key("Engine"), key("Spare"), key("Vehicle"));

    let affordances = session.request(
        "spec42/modelEditAffordances",
        json!({ "projectUri": uri, "modelDigest": digest, "viewHandle": handle }),
    );
    let offered = affordances["result"]["targets"]
        .as_array()
        .expect("targets");
    let usage = |node: &serde_json::Value, usage: &str| json!({ "kind": "addUsage", "node": node, "usage": usage });
    assert!(offered.contains(&usage(&car, "port")), "{affordances}");
    assert!(offered.contains(&usage(&vehicle, "part")));
    assert!(!offered.contains(&usage(&vehicle, "port")));
    assert!(offered.contains(&json!({ "kind": "deleteNode", "node": spare })));
    assert!(!offered.contains(&json!({ "kind": "deleteNode", "node": engine })));

    let method = "spec42/modelEdit";
    let edit = |target: serde_json::Value, value: &str| {
        json!({
            "projectUri": uri, "modelDigest": digest, "viewHandle": handle,
            "target": target, "value": value,
        })
    };
    let applied = |session: &mut TestSession, params| {
        let (response, edit) = session.request_with_workspace_edit(method, params);
        assert_eq!(response["result"]["state"], "applied", "{response}");
        edit.expect("workspace edit")["documentChanges"][0]["edits"].clone()
    };
    // Rename is the editor's rename: the typing reference follows.
    let renamed = applied(
        &mut session,
        edit(json!({ "kind": "renameNode", "node": engine }), "Motor"),
    );
    assert_eq!(renamed.as_array().unwrap().len(), 2, "{renamed}");
    assert_eq!(
        applied(&mut session, edit(usage(&car, "part"), "wheel")),
        json!([{
            "range": { "start": { "line": 3, "character": 0 }, "end": { "line": 3, "character": 0 } },
            "newText": "        part wheel;\n"
        }])
    );
    // A `;` declaration gains a body for its first member.
    assert_eq!(
        applied(&mut session, edit(usage(&engine, "port"), "shaft")),
        json!([{
            "range": { "start": { "line": 4, "character": 19 }, "end": { "line": 4, "character": 20 } },
            "newText": " {\n        port shaft;\n    }"
        }])
    );
    assert_eq!(
        applied(
            &mut session,
            edit(json!({ "kind": "deleteNode", "node": spare }), "")
        ),
        json!([{
            "range": { "start": { "line": 5, "character": 0 }, "end": { "line": 6, "character": 0 } },
            "newText": ""
        }])
    );
    for (target, value, code) in [
        (usage(&vehicle, "port"), "p", "not-ownable"),
        (usage(&car, "part"), "engine", "collision"),
        (
            json!({ "kind": "deleteNode", "node": engine }),
            "",
            "referenced",
        ),
    ] {
        let (response, edit) = session.request_with_workspace_edit(method, edit(target, value));
        assert!(edit.is_none());
        assert_eq!(refusal_code(&response), code);
    }
}

#[test]
fn edits_report_what_they_created_and_views_can_expose_it() {
    use serde_json::json;
    let stdlib = tempfile::tempdir().expect("standard-library fixture");
    standard_library_fixture(stdlib.path());
    let root = tempfile::tempdir().expect("model workspace");
    let path = root.path().join("Vehicle.sysml");
    let text = concat!(
        "package Vehicle {\n",
        "    part def Car {\n",
        "        part engine;\n",
        "    }\n",
        "    part def Spare;\n",
        "    view narrow : StandardViewDefinitions::GeneralView {\n",
        "        expose Car;\n",
        "    }\n",
        "}\n",
    );
    let (mut session, uri) = open_table_session(stdlib.path(), &path, text, 1);
    let catalog = session.request("spec42/diagramViews", json!({ "modelUri": uri }));
    let digest = catalog["result"]["modelDigest"].clone();
    let views = catalog["result"]["views"].as_array().unwrap().clone();
    let handle = |name: &str| {
        views
            .iter()
            .find(|view| view["name"] == name)
            .expect("view")["handle"]
            .clone()
    };
    let (narrow, default) = (handle("narrow"), handle("General View"));
    let projection = session.request(
        "spec42/diagram",
        json!({ "modelUri": uri, "handle": narrow, "expectedModelDigest": digest }),
    );
    let product: serde_json::Value =
        serde_json::from_str(projection["result"]["productJson"].as_str().unwrap()).unwrap();
    let car = product["projection"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|node| node["name"] == "Car")
        .expect("Car node")["presentationKey"]
        .clone();
    let params = |handle: &serde_json::Value, target: serde_json::Value, value: Option<&str>| {
        let mut params = json!({
            "projectUri": uri, "modelDigest": digest, "viewHandle": handle, "target": target,
        });
        if let Some(value) = value {
            params["value"] = json!(value);
        }
        params
    };
    let method = "spec42/modelEdit";
    let (response, _) = session.request_with_workspace_edit(
        method,
        params(
            &narrow,
            json!({ "kind": "addUsage", "node": car, "usage": "part" }),
            Some("wheel"),
        ),
    );
    let target_uri = response["result"]["created"]["location"]["uri"].clone();
    assert_eq!(
        response["result"],
        json!({
            "state": "applied",
            "created": {
                "qualifiedName": "Vehicle::Car::wheel",
                "location": {
                    "uri": target_uri,
                    "range": { "start": { "line": 3, "character": 8 }, "end": { "line": 3, "character": 8 } }
                }
            }
        })
    );

    let expose = |name: &str| json!({ "kind": "exposeElement", "qualifiedName": name });
    let ready = session.request(method, params(&narrow, expose("Vehicle::Spare"), None));
    assert_eq!(ready["result"]["state"], "ready", "{ready}");
    let (applied, edit) = session
        .request_with_workspace_edit(method, params(&narrow, expose("Vehicle::Spare"), Some("")));
    assert_eq!(applied["result"], json!({ "state": "applied" }));
    assert_eq!(
        edit.unwrap()["documentChanges"][0]["edits"],
        json!([{
            "range": { "start": { "line": 7, "character": 0 }, "end": { "line": 7, "character": 0 } },
            "newText": "        expose Spare;\n"
        }])
    );
    let response = session.request(method, params(&narrow, expose("Vehicle::Car"), None));
    assert_eq!(refusal_code(&response), "already-exposed");
    // Edits address the view the client rendered last; a default view has no declaration.
    let rendered = session.request(
        "spec42/diagram",
        json!({ "modelUri": uri, "handle": default, "expectedModelDigest": digest }),
    );
    let product: serde_json::Value =
        serde_json::from_str(rendered["result"]["productJson"].as_str().unwrap()).unwrap();
    let response = session.request(method, params(&default, expose("Vehicle::Spare"), None));
    assert_eq!(refusal_code(&response), "absent");
    // Node edits work on a default view as on a declared one.
    let car = product["projection"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|node| node["name"] == "Car")
        .expect("Car node in the default view")["presentationKey"]
        .clone();
    let (response, edit) = session.request_with_workspace_edit(
        method,
        params(
            &default,
            json!({ "kind": "addUsage", "node": car, "usage": "attribute" }),
            Some("mass"),
        ),
    );
    assert_eq!(
        response["result"]["created"]["qualifiedName"], "Vehicle::Car::mass",
        "{response}"
    );
    assert!(edit.is_some());
}

#[test]
fn diagram_usages_are_typed_by_a_chosen_definition() {
    use serde_json::json;
    let stdlib = tempfile::tempdir().expect("standard-library fixture");
    standard_library_fixture(stdlib.path());
    let root = tempfile::tempdir().expect("model workspace");
    let path = root.path().join("Vehicle.sysml");
    let text = concat!(
        "package Vehicle {\n",
        "    part def Wheel;\n",
        "    attribute def Mass;\n",
        "    part def Car {\n",
        "        part body;\n",
        "    }\n",
        "    part def Trailer {\n",
        "        attribute Wheel;\n",
        "    }\n",
        "    part def Caravan :> Trailer {\n",
        "    }\n",
        "    view structure : StandardViewDefinitions::GeneralView {\n",
        "        expose Vehicle::*;\n",
        "    }\n",
        "}\n",
    );
    let (mut session, uri) = open_table_session(stdlib.path(), &path, text, 1);
    let catalog = session.request("spec42/diagramViews", json!({ "modelUri": uri }));
    let digest = catalog["result"]["modelDigest"].clone();
    let handle = catalog["result"]["views"]
        .as_array()
        .unwrap()
        .iter()
        .find(|view| view["name"] == "structure")
        .expect("structure view")["handle"]
        .clone();
    let projection = session.request(
        "spec42/diagram",
        json!({ "modelUri": uri, "handle": handle, "expectedModelDigest": digest }),
    );
    let product: serde_json::Value =
        serde_json::from_str(projection["result"]["productJson"].as_str().unwrap()).unwrap();
    let key = |name: &str| {
        product["projection"]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|node| node["name"] == name)
            .unwrap_or_else(|| panic!("node {name}"))["presentationKey"]
            .clone()
    };
    let types = |session: &mut TestSession, usage: &str| {
        session.request(
            "spec42/modelEditTypes",
            json!({ "projectUri": uri, "modelDigest": digest, "viewHandle": handle, "usage": usage }),
        )["result"]["types"]
            .clone()
    };
    assert_eq!(
        types(&mut session, "part"),
        json!([
            "Vehicle::Car",
            "Vehicle::Caravan",
            "Vehicle::Trailer",
            "Vehicle::Wheel"
        ])
    );
    assert!(types(&mut session, "attribute")
        .as_array()
        .unwrap()
        .contains(&json!("Vehicle::Mass")));

    let add = |node: &str, usage: &str, name: &str, typed_by: &str| {
        json!({
            "projectUri": uri, "modelDigest": digest, "viewHandle": handle,
            "target": { "kind": "addUsage", "node": key(node), "usage": usage, "typedBy": typed_by },
            "value": name,
        })
    };
    let inserted = |session: &mut TestSession, params| {
        let (response, edit) = session.request_with_workspace_edit("spec42/modelEdit", params);
        assert_eq!(response["result"]["state"], "applied", "{response}");
        edit.expect("workspace edit")["documentChanges"][0]["edits"][0]["newText"].clone()
    };
    assert_eq!(
        inserted(&mut session, add("Car", "part", "front", "Vehicle::Wheel")),
        "        part front : Wheel;\n"
    );
    // Inside Trailer, `Wheel` names Trailer's own attribute, so the type is spelled in full.
    assert_eq!(
        inserted(
            &mut session,
            add("Trailer", "part", "axle", "Vehicle::Wheel")
        ),
        "        part axle : Vehicle::Wheel;\n"
    );
    // Caravan inherits that attribute, which captures `Wheel` there too.
    assert_eq!(
        inserted(
            &mut session,
            add("Caravan", "part", "spare", "Vehicle::Wheel")
        ),
        "        part spare : Vehicle::Wheel;\n"
    );
    assert_eq!(
        inserted(
            &mut session,
            add("Car", "attribute", "mass", "Vehicle::Mass")
        ),
        "        attribute mass : Mass;\n"
    );
    let (response, edit) = session.request_with_workspace_edit(
        "spec42/modelEdit",
        add("Car", "attribute", "m", "Vehicle::Wheel"),
    );
    assert!(edit.is_none());
    assert_eq!(refusal_code(&response), "wrong-type");
}

#[test]
fn interconnection_ports_are_connected_in_their_shared_context() {
    use serde_json::json;
    let stdlib = tempfile::tempdir().expect("standard-library fixture");
    standard_library_fixture(stdlib.path());
    let root = tempfile::tempdir().expect("model workspace");
    let path = root.path().join("Plant.sysml");
    let text = concat!(
        "package Plant {\n",
        "    port def Shaft;\n",
        "    part def Engine { port output : Shaft; }\n",
        "    part def Gearbox { port input : Shaft; }\n",
        "    part def Drive {\n",
        "        part engine : Engine;\n",
        "        part gearbox : Gearbox;\n",
        "    }\n",
        "    part drive : Drive;\n",
        "    view wiring : StandardViewDefinitions::InterconnectionView {\n",
        "        expose drive;\n",
        "    }\n",
        "}\n",
    );
    let (mut session, uri) = open_table_session(stdlib.path(), &path, text, 1);
    let catalog = session.request("spec42/diagramViews", json!({ "modelUri": uri }));
    let digest = catalog["result"]["modelDigest"].clone();
    let handle = catalog["result"]["views"]
        .as_array()
        .unwrap()
        .iter()
        .find(|view| view["name"] == "wiring")
        .expect("wiring view")["handle"]
        .clone();
    let projection = session.request(
        "spec42/diagram",
        json!({ "modelUri": uri, "handle": handle, "expectedModelDigest": digest }),
    );
    let product: serde_json::Value =
        serde_json::from_str(projection["result"]["productJson"].as_str().unwrap()).unwrap();
    let nodes = product["projection"]["nodes"].as_array().unwrap();
    let key = |name: &str| {
        nodes
            .iter()
            .find(|node| node["name"] == name)
            .unwrap_or_else(|| {
                panic!(
                    "node {name} in {:?}",
                    nodes.iter().map(|node| &node["name"]).collect::<Vec<_>>()
                )
            })["presentationKey"]
            .clone()
    };
    let (output, input, engine, drive) = (key("output"), key("input"), key("engine"), key("drive"));

    let affordances = session.request(
        "spec42/modelEditAffordances",
        json!({ "projectUri": uri, "modelDigest": digest, "viewHandle": handle }),
    );
    let offered = affordances["result"]["targets"]
        .as_array()
        .expect("targets");
    for node in [&output, &input, &engine] {
        assert!(
            offered.contains(&json!({ "kind": "connectFrom", "node": node })),
            "{affordances}"
        );
    }

    let connect = |from: &serde_json::Value, to: &serde_json::Value| {
        json!({
            "projectUri": uri, "modelDigest": digest, "viewHandle": handle,
            "target": { "kind": "connect", "from": from, "to": to }, "value": "",
        })
    };
    let (response, edit) =
        session.request_with_workspace_edit("spec42/modelEdit", connect(&output, &input));
    assert_eq!(response["result"]["state"], "applied", "{response}");
    assert_eq!(
        edit.expect("workspace edit")["documentChanges"][0]["edits"],
        json!([{
            "range": { "start": { "line": 8, "character": 22 }, "end": { "line": 8, "character": 23 } },
            "newText": " {\n        connect engine.output to gearbox.input;\n    }"
        }])
    );
    // An end cannot contain the other.
    let (response, edit) =
        session.request_with_workspace_edit("spec42/modelEdit", connect(&drive, &output));
    assert!(edit.is_none());
    assert_eq!(refusal_code(&response), "not-connectable");
}

#[test]
fn a_drawn_connection_is_deleted_through_the_usage_that_declares_it() {
    use serde_json::json;
    let stdlib = tempfile::tempdir().expect("standard-library fixture");
    standard_library_fixture(stdlib.path());
    let root = tempfile::tempdir().expect("model workspace");
    let path = root.path().join("Plant.sysml");
    let text = concat!(
        "package Plant {\n",
        "    port def Shaft;\n",
        "    part def Engine { port output : Shaft; }\n",
        "    part def Gearbox { port input : Shaft; }\n",
        "    part drive {\n",
        "        part engine : Engine;\n",
        "        part gearbox : Gearbox;\n",
        "        connect engine.output to gearbox.input;\n",
        "    }\n",
        "    view wiring : StandardViewDefinitions::InterconnectionView {\n",
        "        expose drive;\n",
        "    }\n",
        "}\n",
    );
    let (mut session, uri) = open_table_session(stdlib.path(), &path, text, 1);
    let catalog = session.request("spec42/diagramViews", json!({ "modelUri": uri }));
    let digest = catalog["result"]["modelDigest"].clone();
    let handle = catalog["result"]["views"]
        .as_array()
        .unwrap()
        .iter()
        .find(|view| view["name"] == "wiring")
        .expect("wiring view")["handle"]
        .clone();
    let projection = session.request(
        "spec42/diagram",
        json!({ "modelUri": uri, "handle": handle, "expectedModelDigest": digest }),
    );
    let product: serde_json::Value =
        serde_json::from_str(projection["result"]["productJson"].as_str().unwrap()).unwrap();
    let nodes = product["projection"]["nodes"].as_array().unwrap();
    // The edge a connection is drawn as originates at the connection usage, not at an end.
    let connection = product["projection"]["edges"]
        .as_array()
        .unwrap()
        .iter()
        .find(|edge| edge["origin"] != edge["source"] && edge["origin"] != edge["target"])
        .expect("a declared connection edge");
    let declared_by =
        nodes[connection["origin"].as_u64().unwrap() as usize]["presentationKey"].clone();
    let affordances = session.request(
        "spec42/modelEditAffordances",
        json!({ "projectUri": uri, "modelDigest": digest, "viewHandle": handle }),
    );
    let delete = json!({ "kind": "deleteNode", "node": declared_by });
    assert!(
        affordances["result"]["targets"]
            .as_array()
            .unwrap()
            .contains(&delete),
        "{affordances}"
    );
    let (response, edit) = session.request_with_workspace_edit(
        "spec42/modelEdit",
        json!({
            "projectUri": uri, "modelDigest": digest, "viewHandle": handle,
            "target": delete, "value": "",
        }),
    );
    assert_eq!(response["result"]["state"], "applied", "{response}");
    assert_eq!(
        edit.expect("workspace edit")["documentChanges"][0]["edits"],
        json!([{
            "range": { "start": { "line": 7, "character": 0 }, "end": { "line": 8, "character": 0 } },
            "newText": ""
        }])
    );
}

#[test]
fn view_layouts_are_filed_under_the_project_root_and_moved_nodes_are_drawn_there() {
    use serde_json::json;
    let stdlib = tempfile::tempdir().expect("standard-library fixture");
    standard_library_fixture(stdlib.path());
    let root = tempfile::tempdir().expect("model workspace");
    std::fs::create_dir_all(root.path().join("structure")).unwrap();
    let path = root.path().join("structure/Vehicle.sysml");
    let text = concat!(
        "package Vehicle {\n",
        "    part def Car {\n",
        "        part engine;\n",
        "    }\n",
        "    part def Spare;\n",
        "    view structure : StandardViewDefinitions::GeneralView {\n",
        "        expose Vehicle::*;\n",
        "    }\n",
        "}\n",
    );
    std::fs::write(&path, text).unwrap();
    std::fs::write(
        root.path().join(".project.json"),
        r#"{"name":"vehicle","version":"0.1.0","usage":[]}"#,
    )
    .unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let mut session = TestSession::new_with_env(&[("SPEC42_LSP_TEST_STDLIB", stdlib.path())]);
    session.request("initialize", json!({
        "processId": null, "rootUri": url::Url::from_directory_path(root.path()).unwrap(),
        "capabilities": { "workspace": { "applyEdit": true, "workspaceEdit": { "documentChanges": true } } }
    }));
    session.notify("initialized", json!({}));
    session.did_open(&uri, text, 1);
    session.wait_for_publications(&[&uri]);
    let catalog = session.request("spec42/diagramViews", json!({ "modelUri": uri }));
    let digest = catalog["result"]["modelDigest"].clone();
    let handle = catalog["result"]["views"]
        .as_array()
        .unwrap()
        .iter()
        .find(|view| view["name"] == "structure")
        .unwrap_or_else(|| panic!("structure view in {catalog}"))["handle"]
        .clone();
    let projection = session.request(
        "spec42/diagram",
        json!({ "modelUri": uri, "handle": handle, "expectedModelDigest": digest }),
    );
    let product: serde_json::Value =
        serde_json::from_str(projection["result"]["productJson"].as_str().unwrap()).unwrap();
    let layout = session.request(
        "spec42/viewLayout",
        json!({ "projectUri": uri, "modelDigest": digest, "viewHandle": handle }),
    );
    let layout = &layout["result"];
    let expected = url::Url::from_file_path(
        root.path()
            .canonicalize()
            .unwrap()
            .join(".spec42/layout/structure/Vehicle.sysml.json"),
    )
    .unwrap();
    assert_eq!(layout["file"], json!(expected), "{layout}");
    assert_eq!(layout["hasManifest"], true);
    assert_eq!(layout["viewKey"], "Vehicle::structure");
    let key = |name: &str| {
        product["projection"]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|node| node["name"] == name)
            .unwrap_or_else(|| panic!("node {name}"))["presentationKey"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    assert_eq!(layout["keys"][key("Car")], "Vehicle::Car");
    assert_eq!(layout["keys"][key("Spare")], "Vehicle::Spare");

    let draw = |session: &mut TestSession, positions: serde_json::Value| {
        session.request(
            "spec42/draw",
            json!({
                "modelDigest": digest, "viewHandle": handle, "presentationRevision": 1,
                "product": product, "positions": positions,
            }),
        )["result"]["frames"]
            .clone()
    };
    let before = draw(&mut session, json!({}));
    let spare = key("Spare");
    let after = draw(
        &mut session,
        json!({ spare.clone(): { "x": 700.0, "y": 40.0 } }),
    );
    assert_eq!(
        (after[&spare]["x"].clone(), after[&spare]["y"].clone()),
        (json!(700.0), json!(40.0)),
        "{after}"
    );
    assert_eq!(after[key("Car")], before[key("Car")]);
}

#[test]
fn ports_are_connected_by_a_chosen_interface_definition() {
    use serde_json::json;
    let stdlib = tempfile::tempdir().expect("standard-library fixture");
    standard_library_fixture(stdlib.path());
    let root = tempfile::tempdir().expect("model workspace");
    let path = root.path().join("Plant.sysml");
    let text = concat!(
        "package Plant {\n",
        "    port def Shaft;\n",
        "    interface def ShaftLink;\n",
        "    part def Engine { port output : Shaft; }\n",
        "    part def Gearbox { port input : Shaft; }\n",
        "    part drive {\n",
        "        part engine : Engine;\n",
        "        part gearbox : Gearbox;\n",
        "    }\n",
        "    view wiring : StandardViewDefinitions::InterconnectionView {\n",
        "        expose drive;\n",
        "    }\n",
        "}\n",
    );
    let (mut session, uri) = open_table_session(stdlib.path(), &path, text, 1);
    let catalog = session.request("spec42/diagramViews", json!({ "modelUri": uri }));
    let digest = catalog["result"]["modelDigest"].clone();
    let handle = catalog["result"]["views"]
        .as_array()
        .unwrap()
        .iter()
        .find(|view| view["name"] == "wiring")
        .expect("wiring view")["handle"]
        .clone();
    let projection = session.request(
        "spec42/diagram",
        json!({ "modelUri": uri, "handle": handle, "expectedModelDigest": digest }),
    );
    let product: serde_json::Value =
        serde_json::from_str(projection["result"]["productJson"].as_str().unwrap()).unwrap();
    let key = |name: &str| {
        product["projection"]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|node| node["name"] == name)
            .unwrap_or_else(|| panic!("node {name}"))["presentationKey"]
            .clone()
    };
    let types = session.request(
        "spec42/modelEditTypes",
        json!({ "projectUri": uri, "modelDigest": digest, "viewHandle": handle, "usage": "interface" }),
    );
    assert_eq!(
        types["result"]["types"],
        json!(["Plant::ShaftLink"]),
        "{types}"
    );
    let connect = |typed_by: &str| {
        json!({
            "projectUri": uri, "modelDigest": digest, "viewHandle": handle, "value": "",
            "target": { "kind": "connect", "from": key("output"), "to": key("input"), "typedBy": typed_by },
        })
    };
    let (response, edit) =
        session.request_with_workspace_edit("spec42/modelEdit", connect("Plant::ShaftLink"));
    assert_eq!(response["result"]["state"], "applied", "{response}");
    assert_eq!(
        edit.unwrap()["documentChanges"][0]["edits"][0]["newText"],
        "        interface : ShaftLink connect engine.output to gearbox.input;\n"
    );
    let (response, edit) =
        session.request_with_workspace_edit("spec42/modelEdit", connect("Plant::Shaft"));
    assert!(edit.is_none());
    assert_eq!(refusal_code(&response), "wrong-type");
    // An interface connects ports, not parts.
    let parts = json!({
        "projectUri": uri, "modelDigest": digest, "viewHandle": handle, "value": "",
        "target": { "kind": "connect", "from": key("engine"), "to": key("gearbox"), "typedBy": "Plant::ShaftLink" },
    });
    let (response, edit) = session.request_with_workspace_edit("spec42/modelEdit", parts);
    assert!(edit.is_none());
    assert_eq!(refusal_code(&response), "not-connectable");
}

fn standard_library_fixture(root: &Path) {
    let systems = root.join("SysML_Systems_Library-2.0.0");
    std::fs::create_dir_all(&systems).expect("standard-library root");
    std::fs::write(
        systems.join("StandardViewDefinitions.sysml"),
        concat!(
            "standard library package StandardViewDefinitions { ",
            "view def GeneralView; ",
            "view def InterconnectionView; ",
            "view def SequenceView; ",
            "view def StateTransitionView; ",
            "view def ActionFlowView; ",
            "view def GridView; ",
            "}\n",
        ),
    )
    .expect("standard view definitions");
}

fn open_workspace_models(session: &mut TestSession, root: &Path) -> Vec<(String, String)> {
    let mut models = std::fs::read_dir(root)
        .expect("webshop fixture directory")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "sysml")
        })
        .map(|path| {
            let uri = url::Url::from_file_path(&path)
                .expect("model URI")
                .to_string();
            let text = std::fs::read_to_string(&path).expect("model source");
            (uri, text)
        })
        .collect::<Vec<_>>();
    models.sort_by(|left, right| left.0.cmp(&right.0));
    for (uri, text) in &models {
        session.did_open(uri, text, 1);
    }
    models
}

#[test]
fn diagram_views_returns_the_webshop_catalog_over_the_lsp() {
    let stdlib = tempfile::tempdir().expect("standard-library fixture");
    standard_library_fixture(stdlib.path());
    let webshop = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/webshop")
        .canonicalize()
        .expect("webshop fixture root");
    let views_uri = url::Url::from_file_path(webshop.join("Views.sysml"))
        .expect("Views.sysml URI")
        .to_string();

    let mut session = TestSession::new_with_env(&[("SPEC42_LSP_TEST_STDLIB", stdlib.path())]);
    let root_uri = url::Url::from_directory_path(&webshop).expect("workspace root URI");
    session.initialize_with_root("diagram-views-test", &root_uri);
    let models = open_workspace_models(&mut session, &webshop);
    session.wait_for_publications(
        &models
            .iter()
            .map(|(uri, _)| uri.as_str())
            .collect::<Vec<_>>(),
    );

    let definition = session.request(
        "textDocument/definition",
        serde_json::json!({
            "textDocument": { "uri": views_uri },
            "position": { "line": 7, "character": 24 }
        }),
    );
    assert!(
        !definition["result"].is_null(),
        "GeneralView must resolve through the LSP publication: {definition}"
    );

    let response = session.request(
        "spec42/diagramViews",
        serde_json::json!({ "modelUri": views_uri }),
    );
    assert!(response.get("error").is_none(), "LSP response: {response}");
    assert_eq!(
        response["result"]["semanticStatus"]["available"], true,
        "LSP response: {response}"
    );
    let (defaults, views): (Vec<_>, Vec<_>) = response["result"]["views"]
        .as_array()
        .unwrap_or_else(|| panic!("diagram views array: {response}"))
        .iter()
        .partition(|view| view["reference"]["kind"] == "default-view");
    assert_eq!(views.len(), 7, "LSP response: {response}");
    // One default view for each of the five documents, after the authored views.
    assert_eq!(defaults.len(), 5, "LSP response: {response}");
    assert!(defaults.iter().all(|view| view["namespace"].is_null()));

    let mut names = views
        .iter()
        .filter_map(|view| view["name"].as_str())
        .collect::<Vec<_>>();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "checkoutFlow",
            "checkoutPipeline",
            "connections",
            "orderEventFanout",
            "orderLifecycle",
            "requirements",
            "structure",
        ]
    );

    for view in &views {
        assert_eq!(view["namespace"], "WebShopViews", "canonical owner: {view}");
        let range = &view["source"]["range"];
        assert!(
            range["startLine"].is_u64() && range["endLine"].is_u64(),
            "definition range: {view}"
        );
    }

    // A catalog handle yields the natively built diagram product on the same publication.
    let pipeline = views
        .iter()
        .find(|view| view["name"] == "checkoutPipeline")
        .unwrap_or_else(|| panic!("checkoutPipeline view: {response}"));
    let diagram = session.request(
        "spec42/diagram",
        serde_json::json!({
            "modelUri": views_uri,
            "handle": pipeline["handle"],
            "expectedModelDigest": response["result"]["modelDigest"],
        }),
    );
    assert!(diagram.get("error").is_none(), "LSP response: {diagram}");
    assert_eq!(
        diagram["result"]["modelDigest"], response["result"]["modelDigest"],
        "LSP response: {diagram}"
    );
    let product_json = diagram["result"]["productJson"]
        .as_str()
        .unwrap_or_else(|| panic!("product JSON: {diagram}"));
    // Indentation was about 40% of every product the editor received.
    assert!(
        !product_json.contains('\n'),
        "the editor receives the compact product"
    );
    let product: serde_json::Value =
        serde_json::from_str(product_json).expect("the product is JSON");
    assert_eq!(product["schemaVersion"], diagram_product::SCHEMA_VERSION);
    assert_eq!(product["selectedView"]["name"], "checkoutPipeline");
    assert_eq!(product["modelDigest"], response["result"]["modelDigest"]);

    let stale = session.request(
        "spec42/diagram",
        serde_json::json!({
            "modelUri": views_uri,
            "handle": pipeline["handle"],
            "expectedModelDigest": "blake3:stale",
        }),
    );
    assert!(
        stale.get("error").is_some(),
        "a stale selection is refused: {stale}"
    );

    assert_eq!(
        models.len(),
        5,
        "the regression must exercise the whole webshop model"
    );
}

#[test]
fn diagram_presentation_keys_survive_range_changes_and_fresh_session() {
    use diagram_product::wire::{DiagramProduct, Projection};
    let stdlib = tempfile::tempdir().unwrap();
    standard_library_fixture(stdlib.path());
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/webshop")
        .canonicalize()
        .unwrap();
    let root_uri = url::Url::from_directory_path(&root).unwrap();
    let uri = url::Url::from_file_path(root.join("Views.sysml"))
        .unwrap()
        .to_string();
    let read_keys = |session: &mut TestSession| {
        let catalog = session.request("spec42/diagramViews", serde_json::json!({"modelUri":uri}));
        let view = catalog["result"]["views"]
            .as_array()
            .unwrap()
            .iter()
            .find(|view| view["name"] == "structure")
            .unwrap();
        let response = session.request(
            "spec42/diagram",
            serde_json::json!({"modelUri":uri,
            "handle":view["handle"],"expectedModelDigest":catalog["result"]["modelDigest"]}),
        );
        assert!(response.get("error").is_none(), "{response}");
        let product: DiagramProduct =
            serde_json::from_str(response["result"]["productJson"].as_str().unwrap()).unwrap();
        let Projection::General { nodes, .. } = product.projection else {
            panic!("expected GeneralView");
        };
        assert!(!nodes.is_empty());
        let mut keys = nodes
            .into_iter()
            .map(|node| node.presentation_key)
            .collect::<Vec<_>>();
        let count = keys.len();
        keys.sort();
        keys.dedup();
        assert_eq!(
            keys.len(),
            count,
            "every contextual occurrence has a unique presentation key"
        );
        assert!(keys.iter().all(|key| !key.is_empty()));
        (product.model_digest, keys)
    };
    let mut session = TestSession::new_with_env(&[("SPEC42_LSP_TEST_STDLIB", stdlib.path())]);
    session.initialize_with_root("presentation-range", &root_uri);
    let models = open_workspace_models(&mut session, &root);
    let uris = models
        .iter()
        .map(|(uri, _)| uri.as_str())
        .collect::<Vec<_>>();
    session.wait_for_publications(&uris);
    let baseline = read_keys(&mut session);
    let original = &models
        .iter()
        .find(|(model_uri, _)| model_uri == &uri)
        .unwrap()
        .1;
    let changed = format!("// Move source ranges without changing the view.\n{original}");
    session.did_change_full(&uri, &changed, 2);
    session.wait_for_diagnostics_version(&uri, 2);
    session.barrier();
    let edited = read_keys(&mut session);
    assert_ne!(
        edited.0, baseline.0,
        "changed sources have a new publication identity"
    );
    assert_eq!(
        edited.1, baseline.1,
        "presentation keys do not depend on source ranges or publication identity"
    );
    drop(session);

    let mut fresh = TestSession::new_with_env(&[("SPEC42_LSP_TEST_STDLIB", stdlib.path())]);
    fresh.initialize_with_root("presentation-fresh", &root_uri);
    for (model_uri, text) in &models {
        fresh.did_open(
            model_uri,
            if model_uri == &uri { &changed } else { text },
            1,
        );
    }
    fresh.wait_for_diagnostics_version(&uri, 1);
    fresh.barrier();
    assert_eq!(
        read_keys(&mut fresh),
        edited,
        "a fresh host agrees on model and presentation identities"
    );
}

#[test]
fn sequence_products_survive_live_anonymous_nested_and_recovery_edits() {
    use diagram_product::wire::{CompletenessStatus, DiagramProduct, Projection};
    let stdlib = tempfile::tempdir().unwrap();
    standard_library_fixture(stdlib.path());
    let workspace = tempfile::tempdir().unwrap();
    let path = workspace.path().join("Model.sysml");
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let mut session = TestSession::new_with_env(&[("SPEC42_LSP_TEST_STDLIB", stdlib.path())]);
    session.initialize_with_root(
        "sequence-live-edits",
        &url::Url::from_directory_path(workspace.path()).unwrap(),
    );
    let fixtures = [
        include_str!("../../../../tests/snapshots/generation/sequence_shared_part_endpoints.md"),
        include_str!("../../../../tests/snapshots/generation/sequence_anonymous_messages.md"),
        include_str!("../../../../tests/snapshots/generation/sequence_omitted_nested.md"),
        include_str!("../../../../tests/snapshots/generation/sequence_recovery.md"),
        include_str!("../../../../tests/snapshots/generation/sequence_recovery_repaired.md"),
    ];
    let mut previous_digest = None;
    for (stage, fixture) in fixtures.iter().enumerate() {
        let fixture = fixture.replace("\r\n", "\n");
        let source = fixture
            .split_once("## model.sysml\n~~~sysml\n")
            .unwrap()
            .1
            .split_once("\n~~~")
            .unwrap()
            .0;
        if stage == 0 {
            session.did_open(&uri, source, 1);
        } else {
            session.did_change_full(&uri, source, stage as i32 + 1);
        }
        session.wait_for_publications(&[&uri]);
        session.barrier();
        let catalog = session.request("spec42/diagramViews", serde_json::json!({"modelUri": uri}));
        let view = catalog["result"]["views"]
            .as_array()
            .unwrap()
            .iter()
            .find(|view| view["name"] == "selected")
            .expect("selected view survives the edit");
        let digest = catalog["result"]["modelDigest"].clone();
        let response = session.request(
            "spec42/diagram",
            serde_json::json!({
                "modelUri": uri, "handle": view["handle"], "expectedModelDigest": digest,
            }),
        );
        assert!(response.get("error").is_none(), "stage {stage}: {response}");
        let product: DiagramProduct =
            serde_json::from_str(response["result"]["productJson"].as_str().unwrap()).unwrap();
        assert_eq!(product.schema_version, diagram_product::SCHEMA_VERSION);
        assert_eq!(product.model_digest, digest.as_str().unwrap());
        let golden: DiagramProduct = serde_json::from_str(
            fixture
                .split_once("## diagram.json\n~~~json\n")
                .unwrap()
                .1
                .split_once("\n~~~")
                .unwrap()
                .0,
        )
        .unwrap();
        assert_eq!(
            matches!(product.completeness.status, CompletenessStatus::Complete),
            matches!(golden.completeness.status, CompletenessStatus::Complete)
        );
        let labels = |projection: &Projection| match projection {
            Projection::Sequence { scene, .. } => scene
                .messages
                .iter()
                .map(|message| message.label.clone())
                .collect::<Vec<_>>(),
            _ => panic!("expected sequence product"),
        };
        assert_eq!(labels(&product.projection), labels(&golden.projection));
        if let Some(previous) = previous_digest {
            assert_ne!(digest, previous, "each edit publishes a new identity");
            let stale = session.request(
                "spec42/diagram",
                serde_json::json!({
                    "modelUri": uri, "handle": view["handle"], "expectedModelDigest": previous,
                }),
            );
            assert!(
                stale.get("error").is_some(),
                "superseded selection: {stale}"
            );
        }
        previous_digest = Some(digest);
    }
}

#[test]
fn diagram_presentation_selects_and_draws_closed_sources_on_one_publication() {
    let stdlib = tempfile::tempdir().unwrap();
    standard_library_fixture(stdlib.path());
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/webshop")
        .canonicalize()
        .unwrap();
    let uri = url::Url::from_file_path(root.join("Views.sysml"))
        .unwrap()
        .to_string();
    let mut session = TestSession::new_with_env(&[("SPEC42_LSP_TEST_STDLIB", stdlib.path())]);
    session.initialize_with_root(
        "diagram-presentation-test",
        &url::Url::from_directory_path(&root).unwrap(),
    );
    // Discovery supplies closed files. Rendering never requires didOpen or creates new inputs.
    let context_uri = url::Url::from_file_path(root.join("not-admitted.sysml"))
        .unwrap()
        .to_string();
    let request = |selection: serde_json::Value,
                   known: serde_json::Value,
                   expanded: serde_json::Value| {
        serde_json::json!({
            "projectUri":context_uri,"selection":selection,"preferredDocumentUri":uri,"expanded":expanded,"knownProduct":known
        })
    };
    let first = session.diagram_presentation_when_ready(request(
        serde_json::Value::Null,
        serde_json::Value::Null,
        serde_json::json!([]),
    ));
    assert!(first.get("error").is_none(), "{first}");
    let result = &first["result"];
    assert_eq!(result["state"], "ready", "{first}");
    assert!(result["semanticStateVersion"].is_string());
    let product: serde_json::Value =
        serde_json::from_str(result["productJson"].as_str().unwrap()).unwrap();
    assert_eq!(product["modelDigest"], result["modelDigest"]);
    let selected = result["views"]
        .as_array()
        .unwrap()
        .iter()
        .find(|view| view["handle"] == result["selectedHandle"])
        .unwrap();
    assert_eq!(selected["reference"], result["selection"]["reference"]);
    assert_eq!(product["selectedView"]["kind"], selected["kind"]);
    let known = serde_json::json!({"modelDigest":result["modelDigest"],"selection":result["selection"],"expanded":[]});
    let unchanged = session.request_once(
        "spec42/diagramPresentation",
        request(
            result["selection"].clone(),
            known.clone(),
            serde_json::json!([]),
        ),
    );
    assert_eq!(unchanged["result"]["state"], "unchanged", "{unchanged}");
    assert_eq!(
        unchanged["result"]["semanticStateVersion"],
        result["semanticStateVersion"]
    );
    let other = result["views"]
        .as_array()
        .unwrap()
        .iter()
        .find(|view| view["handle"] != result["selectedHandle"])
        .unwrap();
    let selection = serde_json::json!({"kind":other["kind"],"reference":other["reference"]});
    let switched = session.request_once(
        "spec42/diagramPresentation",
        request(selection, known.clone(), serde_json::json!([])),
    );
    assert_eq!(switched["result"]["state"], "ready", "{switched}");
    assert_eq!(switched["result"]["selectedHandle"], other["handle"]);
    let expanded = session.request_once(
        "spec42/diagramPresentation",
        request(
            result["selection"].clone(),
            known.clone(),
            serde_json::json!(["unopened"]),
        ),
    );
    assert_ne!(
        expanded["result"]["state"], "unchanged",
        "query options are prerequisites: {expanded}"
    );
    let mut removed = result["selection"].clone();
    removed["reference"]["qualifiedName"] = "NoLongerAuthored".into();
    let fallback = session.request_once(
        "spec42/diagramPresentation",
        request(removed, known.clone(), serde_json::json!(["old-view-row"])),
    );
    assert_eq!(fallback["result"]["state"], "ready", "{fallback}");
    assert_eq!(fallback["result"]["expanded"], serde_json::json!([]));
    // A deliberate editor change invalidates the retained product. The protocol waits on
    // backend wakes, not elapsed time, and never accepts the old identity as an unchanged view.
    let changed_source =
        std::fs::read_to_string(root.join("Views.sysml")).unwrap() + "\n// edited revision\n";
    session.did_open(&uri, &changed_source, 1);
    let changed = session.diagram_presentation_when_ready(request(
        result["selection"].clone(),
        known,
        serde_json::json!([]),
    ));
    assert_eq!(changed["result"]["state"], "ready", "{changed}");
    assert_ne!(changed["result"]["modelDigest"], result["modelDigest"]);
    let updated_product: serde_json::Value =
        serde_json::from_str(changed["result"]["productJson"].as_str().unwrap()).unwrap();
    assert_eq!(
        updated_product["modelDigest"],
        changed["result"]["modelDigest"]
    );
}

#[test]
fn diagram_presentation_offers_the_default_view_of_a_document_without_views() {
    let stdlib = tempfile::tempdir().unwrap();
    standard_library_fixture(stdlib.path());
    let workspace = tempfile::tempdir().unwrap();
    let root = workspace.path().canonicalize().unwrap();
    std::fs::write(
        root.join("model.sysml"),
        "package Garage { part def Car; package Tools { part def Jack; } }\n",
    )
    .unwrap();
    std::fs::write(
        root.join("views.sysml"),
        concat!(
            "package Views { private import StandardViewDefinitions::*; ",
            "view tools : GeneralView { expose Garage::Tools; } }\n",
        ),
    )
    .unwrap();
    let uri = |file: &str| {
        url::Url::from_file_path(root.join(file))
            .unwrap()
            .to_string()
    };
    let mut session = TestSession::new_with_env(&[("SPEC42_LSP_TEST_STDLIB", stdlib.path())]);
    session.initialize_with_root(
        "diagram-default-view-test",
        &url::Url::from_directory_path(&root).unwrap(),
    );
    let request = |preferred: &str, selection: serde_json::Value, known: serde_json::Value| {
        serde_json::json!({
            "projectUri": uri("model.sysml"),
            "selection": selection,
            "preferredDocumentUri": uri(preferred),
            "expanded": [],
            "knownProduct": known,
        })
    };

    // A document that authors no view opens on its default view.
    let first = session.diagram_presentation_when_ready(request(
        "model.sysml",
        serde_json::Value::Null,
        serde_json::Value::Null,
    ));
    let result = &first["result"];
    assert_eq!(result["state"], "ready", "{first}");
    assert_eq!(
        result["selection"]["reference"],
        serde_json::json!({"kind": "default-view", "document": uri("model.sysml")}),
        "{first}"
    );
    assert_eq!(result["selection"]["kind"], "general-view");
    let views = result["views"].as_array().unwrap();
    let kinds = views
        .iter()
        .map(|view| view["reference"]["kind"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        kinds,
        ["qualified-name", "default-view", "default-view"],
        "authored views first, then one default view per document: {first}"
    );
    let product: serde_json::Value =
        serde_json::from_str(result["productJson"].as_str().unwrap()).unwrap();
    assert_eq!(
        product["references"][product["selectedView"]["reference"].as_u64().unwrap() as usize]
            ["kind"],
        "default-view"
    );

    // The selection names the default view across requests, as an authored view's does.
    let known = serde_json::json!({
        "modelDigest": result["modelDigest"],
        "selection": result["selection"],
        "expanded": [],
    });
    let unchanged = session.request_once(
        "spec42/diagramPresentation",
        request("model.sysml", result["selection"].clone(), known),
    );
    assert_eq!(unchanged["result"]["state"], "unchanged", "{unchanged}");

    // A document that authors a view opens on it, not on its default view.
    let authored = session.diagram_presentation_when_ready(request(
        "views.sysml",
        serde_json::Value::Null,
        serde_json::Value::Null,
    ));
    assert_eq!(
        authored["result"]["selection"]["reference"]["kind"], "qualified-name",
        "{authored}"
    );
}

#[test]
fn adding_the_default_view_to_the_model_declares_an_equivalent_authored_view() {
    let stdlib = tempfile::tempdir().unwrap();
    standard_library_fixture(stdlib.path());
    let workspace = tempfile::tempdir().unwrap();
    let root = workspace.path().canonicalize().unwrap();
    let source = "package Garage {\n    part def Car;\n    package Tools { part def Jack; }\n}\npart def 'Tow bar';\n";
    std::fs::write(root.join("model.sysml"), source).unwrap();
    let uri = url::Url::from_file_path(root.join("model.sysml"))
        .unwrap()
        .to_string();
    let mut session = TestSession::new_with_env(&[("SPEC42_LSP_TEST_STDLIB", stdlib.path())]);
    // The action is a versioned document edit, which the client must support.
    session.initialize_with_root_and_capabilities(
        "diagram-add-default-view-test",
        &url::Url::from_directory_path(&root).unwrap(),
        serde_json::json!({"workspace": {"workspaceEdit": {"documentChanges": true}}}),
    );
    session.did_open(&uri, source, 1);
    let present = |session: &mut TestSession| {
        let response = session.diagram_presentation_when_ready(serde_json::json!({
            "projectUri": uri, "selection": null, "preferredDocumentUri": uri,
            "expanded": [], "knownProduct": null,
        }));
        assert_eq!(response["result"]["state"], "ready", "{response}");
        let product: serde_json::Value =
            serde_json::from_str(response["result"]["productJson"].as_str().unwrap()).unwrap();
        (response["result"].clone(), product)
    };
    let (before, default_product) = present(&mut session);
    assert_eq!(before["selection"]["reference"]["kind"], "default-view");

    let actions = session.request(
        "textDocument/codeAction",
        serde_json::json!({"textDocument":{"uri":uri},
            "range":{"start":{"line":0,"character":0},"end":{"line":0,"character":0}},
            "context":{"diagnostics":[],"only":["source.spec42.addDefaultView"]}}),
    );
    let actions = actions["result"].as_array().expect("code actions");
    let [action] = actions.as_slice() else {
        panic!("one add-default-view action: {actions:?}");
    };
    assert_eq!(action["kind"], "source.spec42.addDefaultView");
    let document = &action["edit"]["documentChanges"][0];
    assert_eq!(document["textDocument"]["version"], 1);
    let [edit] = document["edits"].as_array().unwrap().as_slice() else {
        panic!("one insertion: {document}");
    };
    assert_eq!(edit["range"]["start"], edit["range"]["end"]);
    assert_eq!(
        edit["range"]["start"]["line"], 5,
        "appended at the end: {edit}"
    );
    let added = edit["newText"].as_str().unwrap();
    assert_eq!(
        added,
        "\nview overview : StandardViewDefinitions::GeneralView {\n    expose Garage;\n    expose 'Tow bar';\n}\n"
    );

    let edited = format!("{source}{added}");
    session.did_change_full(&uri, &edited, 2);
    let (after, authored_product) = present(&mut session);
    assert_eq!(
        after["selection"]["reference"]["kind"], "qualified-name",
        "the document now opens on its authored view: {after}"
    );
    assert_eq!(after["selection"]["reference"]["qualifiedName"], "overview");
    // Every expose of the added view resolves: an unresolved one would mark it incomplete.
    assert_eq!(
        authored_product["completeness"]["status"], "complete",
        "{authored_product}"
    );
    // The authored view draws what the default view drew: the same nodes, labels and edges.
    let drawn = |product: &serde_json::Value| {
        let nodes = product["projection"]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|node| node["name"].clone())
            .collect::<Vec<_>>();
        (
            nodes,
            product["projection"]["edges"].as_array().unwrap().len(),
        )
    };
    let (default_nodes, default_edges) = drawn(&default_product);
    let (mut authored_nodes, authored_edges) = drawn(&authored_product);
    // The authored view is itself a top-level member now, so the default view would expose it;
    // the authored view does not draw itself.
    authored_nodes.retain(|name| name != "overview");
    assert_eq!(authored_nodes, default_nodes);
    assert_eq!(authored_edges, default_edges);
}

#[test]
fn diagram_presentation_reports_a_view_no_standard_view_definition_types() {
    let stdlib = tempfile::tempdir().unwrap();
    standard_library_fixture(stdlib.path());
    let workspace = tempfile::tempdir().unwrap();
    let root = workspace.path().canonicalize().unwrap();
    std::fs::write(
        root.join("model.sysml"),
        concat!(
            "package Views { part def Car; view def TreeView; ",
            "view def PartsTreeView :> TreeView; view tree : PartsTreeView { expose Car; } }\n",
        ),
    )
    .unwrap();
    let uri = url::Url::from_file_path(root.join("model.sysml"))
        .unwrap()
        .to_string();
    let mut session = TestSession::new_with_env(&[("SPEC42_LSP_TEST_STDLIB", stdlib.path())]);
    session.initialize_with_root(
        "diagram-nonstandard-view-test",
        &url::Url::from_directory_path(&root).unwrap(),
    );
    let response = session.diagram_presentation_when_ready(serde_json::json!({
        "projectUri": uri, "selection": null, "preferredDocumentUri": uri,
        "expanded": [], "knownProduct": null,
    }));
    let result = &response["result"];
    // The authored view is not drawn, so the document opens on its default view ...
    assert_eq!(result["state"], "ready", "{response}");
    assert_eq!(
        result["selection"]["reference"]["kind"], "default-view",
        "{response}"
    );
    // ... and the authored view is reported with the definition that types it.
    assert_eq!(
        result["nonstandardViews"],
        serde_json::json!([{
            "reference": {
                "kind": "qualified-name", "document": uri,
                "qualifiedName": "Views::tree", "sourceDomain": "workspace",
            },
            "name": "tree",
            "namespace": "Views",
            "source": result["nonstandardViews"][0]["source"],
            "definitions": ["Views::PartsTreeView"],
        }]),
        "{response}"
    );
}
