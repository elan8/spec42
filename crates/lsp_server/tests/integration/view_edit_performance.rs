//! Timings of a large view's diagram, edit affordances and code actions, measured on request:
//!
//! ```text
//! cargo test --release -p lsp_server --test lsp_integration view_edit_costs -- --ignored --nocapture
//! ```
//!
//! `VIEW_EDIT_PACKAGES` and `VIEW_EDIT_DEFINITIONS` size the generated model (10 and 30). Its parts
//! are typed by a two-port cell, so a view of it is wide; with `VIEW_EDIT_DEEP` set they are typed
//! by later definitions instead, which nests them combinatorially (2 and 10 give 26,000 nodes).

use std::time::Instant;

use serde_json::json;

use super::harness::TestSession;

fn model(packages: usize, defs: usize, deep: bool) -> String {
    let mut text = String::from("package Plant {\n    port def Flow;\n");
    for package in 0..packages {
        text.push_str(&format!("    package Area{package} {{\n"));
        text.push_str("        requirement r0;\n        requirement r1;\n");
        text.push_str(&format!("        part def Cell{package} {{\n            port a : Flow;\n            port b : Flow;\n        }}\n"));
        for def in 0..defs {
            text.push_str(&format!("        part def Unit{package}_{def} {{\n"));
            for port in 0..4 {
                text.push_str(&format!("            port p{port} : Flow;\n"));
            }
            for attribute in 0..3 {
                text.push_str(&format!(
                    "            attribute a{attribute} = {attribute};\n"
                ));
            }
            for part in 0..6 {
                let other = def + part + 1;
                if deep && other < defs {
                    text.push_str(&format!(
                        "            part u{part} : Unit{package}_{other};\n"
                    ));
                } else if deep {
                    text.push_str(&format!("            part u{part};\n"));
                } else {
                    text.push_str(&format!("            part u{part} : Cell{package};\n"));
                }
            }
            text.push_str("        }\n");
        }
        text.push_str("    }\n");
    }
    text.push_str("    view everything : StandardViewDefinitions::GeneralView {\n        expose Plant::**;\n    }\n");
    text.push_str("}\n");
    text
}

#[test]
#[ignore = "measures; run on request"]
fn view_edit_costs() {
    let stdlib = tempfile::tempdir().unwrap();
    let systems = stdlib.path().join("SysML_Systems_Library-2.0.0");
    std::fs::create_dir_all(&systems).unwrap();
    std::fs::write(
        systems.join("StandardViewDefinitions.sysml"),
        "standard library package StandardViewDefinitions { view def GeneralView; view def InterconnectionView; view def StateTransitionView; view def ActionFlowView; view def GridView; view def SequenceView; }",
    )
    .unwrap();
    std::fs::write(
        systems.join("Views.sysml"),
        "standard library package Views { abstract rendering renderings; rendering asElementTable :> renderings; }",
    )
    .unwrap();
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("Plant.sysml");
    let size = |name: &str, default: usize| {
        std::env::var(name)
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(default)
    };
    let text = model(
        size("VIEW_EDIT_PACKAGES", 10),
        size("VIEW_EDIT_DEFINITIONS", 30),
        std::env::var("VIEW_EDIT_DEEP").is_ok(),
    );
    std::fs::write(&path, &text).unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let root_uri = url::Url::from_directory_path(root.path()).unwrap();
    let mut session = TestSession::new_with_env(&[("SPEC42_LSP_TEST_STDLIB", stdlib.path())]);
    session.request("initialize", json!({
        "processId": null, "rootUri": root_uri,
        "capabilities": { "workspace": { "applyEdit": true, "workspaceEdit": { "documentChanges": true } } }
    }));
    session.notify("initialized", json!({}));
    session.did_open(&uri, &text, 1);
    session.wait_for_publications(&[&uri]);
    let catalog = session.request("spec42/diagramViews", json!({ "modelUri": uri }));
    let digest = catalog["result"]["modelDigest"].clone();
    let handle = catalog["result"]["views"]
        .as_array()
        .unwrap()
        .iter()
        .find(|view| view["name"] == "everything")
        .unwrap_or_else(|| panic!("{catalog}"))["handle"]
        .clone();
    let started = Instant::now();
    let projection = session.request(
        "spec42/diagram",
        json!({ "modelUri": uri, "handle": handle, "expectedModelDigest": digest }),
    );
    let diagram = started.elapsed();
    let product: serde_json::Value =
        serde_json::from_str(projection["result"]["productJson"].as_str().unwrap()).unwrap();
    let nodes = product["projection"]["nodes"].as_array().unwrap().len();
    let product_bytes = projection["result"]["productJson"].as_str().unwrap().len();
    // The webview hands the product back to be laid out and drawn.
    let started = Instant::now();
    let drawn = session.request(
        "spec42/draw",
        json!({
            "modelDigest": digest, "viewHandle": handle, "presentationRevision": 1,
            "product": product, "width": 1200, "height": 800,
        }),
    );
    let draw = started.elapsed();
    // Every node opened, so the whole view is laid out and drawn.
    let all: Vec<String> = (0..nodes).map(|index| format!("n:{index}")).collect();
    let started = Instant::now();
    let opened = session.request(
        "spec42/draw",
        json!({
            "modelDigest": digest, "viewHandle": handle, "presentationRevision": 2,
            "product": product, "width": 1200, "height": 800,
            "disclosure": { "expandedNodeIds": all, "sectionStates": [] },
        }),
    );
    let expanded_draw = started.elapsed();
    let expanded_svg = opened["result"]["svg"]
        .as_str()
        .unwrap_or_else(|| panic!("{opened}"))
        .len();
    let svg_bytes = drawn["result"]["svg"]
        .as_str()
        .unwrap_or_else(|| panic!("{drawn}"))
        .len();
    let mut affordances = Vec::new();
    let mut targets = 0;
    for _ in 0..3 {
        let started = Instant::now();
        let response = session.request(
            "spec42/modelEditAffordances",
            json!({ "projectUri": uri, "modelDigest": digest, "viewHandle": handle }),
        );
        affordances.push(started.elapsed());
        targets = response["result"]["targets"].as_array().map_or(0, Vec::len);
    }
    let mut actions = Vec::new();
    for (line, content) in text
        .lines()
        .enumerate()
        .filter(|(_, l)| l.contains("part def Unit"))
        .take(20)
    {
        let character = content.find("Unit").unwrap();
        let position = json!({ "line": line, "character": character + 1 });
        let started = Instant::now();
        let response = session.request(
            "textDocument/codeAction",
            json!({
                "textDocument": { "uri": uri },
                "range": { "start": position, "end": position },
                "context": { "diagnostics": [] },
            }),
        );
        actions.push(started.elapsed());
        assert!(
            response["result"].as_array().is_some_and(|a| !a.is_empty()),
            "{response}"
        );
    }
    actions.sort();
    eprintln!(
        "bytes={} nodes={nodes} product={product_bytes} svg={svg_bytes} targets={targets} diagram={diagram:?} draw={draw:?} expandedDraw={expanded_draw:?} expandedSvg={expanded_svg} affordances={affordances:?} codeAction median={:?} max={:?}",
        text.len(),
        actions[actions.len() / 2],
        actions.last().unwrap()
    );
}

fn sequence_model(lifelines: usize, messages: usize) -> String {
    let mut text = String::from("package Seq {\n    item def Payload;\n    port def Flow;\n");
    text.push_str("    part def Cell {\n        port a : Flow;\n        port b : Flow;\n    }\n");
    // `SEQ_DEPTH` levels of definitions, each with `SEQ_FANOUT` parts typed by the next level.
    let depth: usize = std::env::var("SEQ_DEPTH")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1);
    let fanout: usize = std::env::var("SEQ_FANOUT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(6);
    for level in (0..depth).rev() {
        let name = if level == 0 {
            "Unit".to_string()
        } else {
            format!("Unit{level}")
        };
        text.push_str(&format!("    part def {name} {{\n"));
        for port in 0..4 {
            text.push_str(&format!("        port p{port} : Flow;\n"));
        }
        for attribute in 0..3 {
            text.push_str(&format!("        attribute a{attribute} = {attribute};\n"));
        }
        for part in 0..fanout {
            let ty = if level + 1 < depth {
                format!("Unit{}", level + 1)
            } else {
                "Cell".to_string()
            };
            text.push_str(&format!("        part u{part} : {ty};\n"));
        }
        text.push_str("    }\n");
    }
    text.push_str("    occurrence def Scenario {\n");
    let per = messages * 2 / lifelines + 2;
    for lifeline in 0..lifelines {
        text.push_str(&format!("        part l{lifeline} : Unit {{\n"));
        text.push_str("            event occurrence e0;\n");
        for event in 1..per {
            text.push_str(&format!("            then event occurrence e{event};\n"));
        }
        text.push_str("        }\n");
    }
    let mut used = vec![0; lifelines];
    for message in 0..messages {
        let from = message % lifelines;
        let to = (message + 1) % lifelines;
        text.push_str(&format!(
            "        message m{message} of Payload from l{from}.e{} to l{to}.e{};\n",
            used[from], used[to]
        ));
        used[from] += 1;
        used[to] += 1;
    }
    text.push_str("    }\n    view seq : StandardViewDefinitions::SequenceView { expose Seq::Scenario; }\n}\n");
    text
}

#[test]
#[ignore = "measures; run on request"]
fn sequence_view_costs() {
    let stdlib = tempfile::tempdir().unwrap();
    let systems = stdlib.path().join("SysML_Systems_Library-2.0.0");
    std::fs::create_dir_all(&systems).unwrap();
    std::fs::write(
        systems.join("StandardViewDefinitions.sysml"),
        "standard library package StandardViewDefinitions { view def GeneralView; view def InterconnectionView; view def StateTransitionView; view def ActionFlowView; view def GridView; view def SequenceView; }",
    )
    .unwrap();
    std::fs::write(
        systems.join("Views.sysml"),
        "standard library package Views { abstract rendering renderings; rendering asElementTable :> renderings; }",
    )
    .unwrap();
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("Seq.sysml");
    let size = |name: &str, default: usize| {
        std::env::var(name)
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(default)
    };
    let lifelines = size("SEQ_LIFELINES", 12);
    let messages = size("SEQ_MESSAGES", 30);
    let text = sequence_model(lifelines, messages);
    std::fs::write(&path, &text).unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let root_uri = url::Url::from_directory_path(root.path()).unwrap();
    let mut session = TestSession::new_with_env(&[("SPEC42_LSP_TEST_STDLIB", stdlib.path())]);
    session.request(
        "initialize",
        json!({ "processId": null, "rootUri": root_uri, "capabilities": {} }),
    );
    session.notify("initialized", json!({}));
    session.did_open(&uri, &text, 1);
    session.wait_for_publications(&[&uri]);
    let catalog = session.request("spec42/diagramViews", json!({ "modelUri": uri }));
    let digest = catalog["result"]["modelDigest"].clone();
    let handle = catalog["result"]["views"]
        .as_array()
        .unwrap()
        .iter()
        .find(|view| view["name"] == "seq")
        .unwrap_or_else(|| panic!("{catalog}"))["handle"]
        .clone();
    let started = Instant::now();
    let projection = session.request(
        "spec42/diagram",
        json!({ "modelUri": uri, "handle": handle, "expectedModelDigest": digest }),
    );
    let diagram = started.elapsed();
    let product_text = projection["result"]["productJson"]
        .as_str()
        .unwrap_or_else(|| panic!("{projection}"));
    let product: serde_json::Value = serde_json::from_str(product_text).unwrap();
    let nodes = product["projection"]["nodes"].as_array().unwrap().len();
    if let Ok(dump) = std::env::var("SEQ_DUMP") {
        std::fs::write(dump, product_text).unwrap();
    }
    let started = Instant::now();
    let drawn = session.request(
        "spec42/draw",
        json!({
            "modelDigest": digest, "viewHandle": handle, "presentationRevision": 1,
            "product": product, "width": 1200, "height": 800,
        }),
    );
    let draw = started.elapsed();
    let svg = drawn["result"]["svg"]
        .as_str()
        .unwrap_or_else(|| panic!("{drawn}"))
        .len();
    eprintln!(
        "lifelines={lifelines} messages={messages} nodes={nodes} product={} svg={svg} diagram={diagram:?} draw={draw:?}",
        product_text.len()
    );
}
