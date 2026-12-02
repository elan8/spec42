use std::path::{Path, PathBuf};

use super::harness::TestSession;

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
