//! CLI coverage for agent surfaces (`explain-diagnostic`, `model-export`).

use std::path::PathBuf;
use std::process::Command;

use crate::common::with_isolated_data_dir;
use serde_json::Value;

fn kitchen_timer_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/timer/KitchenTimer.sysml")
}

#[test]
fn cli_model_export_preserves_authored_item_abstractness() {
    with_isolated_data_dir(|| {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("items.sysml");
        std::fs::write(
            &path,
            "package Pilot { abstract item def AbstractItem; item def ConcreteItem; }",
        )
        .unwrap();
        let output = run_spec42_json(&["model-export", path.to_str().unwrap(), "--format", "json"]);
        assert_eq!(output["projection"]["envelope"]["complete"], true);
        let elements = output["projection"]["elements"].as_array().unwrap();
        for (name, modifiers) in [
            ("AbstractItem", serde_json::json!(["abstract"])),
            ("ConcreteItem", serde_json::json!([])),
        ] {
            let item = elements
                .iter()
                .find(|element| element["name"] == name && element["kind"] == "ItemDefinition")
                .unwrap_or_else(|| panic!("missing item definition {name}"));
            assert_eq!(item["modifiers"], modifiers, "{name}");
        }
    });
}

#[test]
fn cli_model_export_serializes_contextual_unbound_input_names_and_tokens() {
    with_isolated_data_dir(|| {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("rollup.sysml");
        std::fs::write(
            &path,
            "package P {
                part def Component { attribute mass; }
                part def Architecture {
                    part left : Component;
                    part right : Component;
                    attribute total = left.mass + right.mass;
                }
                part candidate : Architecture;
            }",
        )
        .unwrap();
        let output = run_spec42_json(&["model-export", path.to_str().unwrap(), "--format", "json"]);
        let elements = output["projection"]["elements"].as_array().unwrap();
        let element = |name: &str| {
            elements
                .iter()
                .find(|element| element["qualified_name"] == name)
                .unwrap_or_else(|| panic!("missing projected element {name}"))
        };
        let total = &element("P::Architecture::total")["token"];
        let mass = &element("P::Component::mass")["token"];
        let evaluation = element("P::candidate")["contextual_evaluations"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["element"] == *total)
            .unwrap();
        assert_eq!(
            evaluation["outcome"]["evaluation"],
            serde_json::json!({
                "status": "non-constant",
                "value": null,
                "unbound_inputs": [
                    { "authored": "left.mass", "feature": mass },
                    { "authored": "right.mass", "feature": mass }
                ]
            }),
        );
    });
}

#[test]
fn cli_model_export_serializes_complete_connector_paths() {
    with_isolated_data_dir(|| {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("paths.sysml");
        std::fs::write(
            &path,
            "package P {
            port def Port;
            part def Pump { port outlet : Port; }
            part def Plant { part pump : Pump; }
            part left : Plant;
            part right : Plant;
            connect left.pump.outlet to right.pump.outlet;
        }",
        )
        .unwrap();
        let output = run_spec42_json(&["model-export", path.to_str().unwrap(), "--format", "json"]);
        let connectors = output["projection"]["connectors"].as_array().unwrap();
        assert_eq!(connectors.len(), 1);
        for end in connectors[0]["ends"].as_array().unwrap() {
            let endpoint = &end["endpoint"];
            assert_eq!(endpoint["kind"], "feature-chain");
            let hops = endpoint["path"].as_array().unwrap();
            assert_eq!(hops.len(), 3);
            assert_eq!(hops.first().unwrap(), &endpoint["root"]);
            assert_eq!(hops.last().unwrap(), &endpoint["terminal"]);
            for hop in hops {
                assert_eq!(hop["status"], "resolved");
                assert!(hop["token"].as_str().is_some());
            }
        }
    });
}

#[test]
fn cli_model_export_distinguishes_connections_between_shared_port_definitions() {
    with_isolated_data_dir(|| {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("connections.sysml");
        std::fs::write(
            &path,
            "package Repro32 {
            port def P { out attribute x : ScalarValues::Boolean; }
            part def S { port p : P; }
            part def C { port q : ~P; }
            part def Sys {
                part a : S; part b : S; part c : C; part d : C;
                connect c.q to a.p;
                connect d.q to b.p;
            }
        }",
        )
        .unwrap();
        let output = run_spec42_json(&["model-export", path.to_str().unwrap(), "--format", "json"]);
        let connectors = output["projection"]["connectors"].as_array().unwrap();
        assert_eq!(connectors.len(), 2);
        for (connector, names) in connectors.iter().zip([["c", "a"], ["d", "b"]]) {
            let ends = connector["ends"].as_array().unwrap();
            assert_eq!(ends.len(), 2);
            for (end, name) in ends.iter().zip(names) {
                let endpoint = &end["endpoint"];
                assert_eq!(endpoint["kind"], "feature-chain");
                assert_eq!(
                    endpoint["root"]["qualified_name"],
                    format!("Repro32::Sys::{name}")
                );
                let hops = endpoint["path"].as_array().unwrap();
                assert_eq!(hops.len(), 2);
                assert_eq!(hops.first().unwrap(), &endpoint["root"]);
                assert_eq!(hops.last().unwrap(), &endpoint["terminal"]);
            }
        }
    });
}

/// #625: a `bind` is listed in `projection.connectors` as a `binding` connector, with the
/// resolved feature chain of its far end, so binds to the same port of different sub-parts differ.
#[test]
fn cli_model_export_lists_binding_connectors_with_their_feature_chains() {
    with_isolated_data_dir(|| {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("binds.sysml");
        std::fs::write(
            &path,
            "package Repro {
            port def P;
            part def Source { port o : P; }
            part def Box {
                port o1 : P;
                port o2 : P;
                part s1 : Source;
                part s2 : Source;
                bind o1 = s1.o;
                bind o2 = s2.o;
                connect s1.o to s2.o;
            }
        }",
        )
        .unwrap();
        let output = run_spec42_json(&["model-export", path.to_str().unwrap(), "--format", "json"]);
        let connectors = output["projection"]["connectors"].as_array().unwrap();
        let bindings: Vec<_> = connectors
            .iter()
            .filter(|connector| connector["kind"] == "binding")
            .collect();
        assert_eq!(bindings.len(), 2, "{connectors:#?}");
        assert_eq!(connectors.len(), 3);
        for (binding, (near, far)) in bindings.iter().zip([("o1", "s1"), ("o2", "s2")]) {
            let ends = binding["ends"].as_array().unwrap();
            assert_eq!(ends.len(), 2);
            assert_eq!(ends[0]["endpoint"]["kind"], "feature");
            assert_eq!(
                ends[0]["endpoint"]["target"]["qualified_name"],
                format!("Repro::Box::{near}")
            );
            let chain = &ends[1]["endpoint"];
            assert_eq!(chain["kind"], "feature-chain");
            assert_eq!(chain["authored"], format!("{far}::o"));
            assert_eq!(
                chain["root"]["qualified_name"],
                format!("Repro::Box::{far}")
            );
            assert_eq!(chain["terminal"]["qualified_name"], "Repro::Source::o");
            assert_eq!(chain["path"].as_array().unwrap().len(), 2);
        }
    });
}

#[test]
fn cli_diagram_warns_when_a_filter_excludes_the_exposed_root() {
    with_isolated_data_dir(|| {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("empty.sysml");
        for (filter, empty) in [("PartUsage", true), ("PartDefinition", false)] {
            std::fs::write(
                &path,
                format!(
                    "package Repro17 {{
                private import StandardViewDefinitions::*;
                part def Sys;
                view empty : InterconnectionView {{
                    expose Sys;
                    filter @SysML::{filter};
                }}
            }}"
                ),
            )
            .unwrap();
            let output = Command::new(spec42_bin())
                .args([
                    "diagram",
                    path.to_str().unwrap(),
                    "--view",
                    "Repro17::empty",
                    "--format",
                    "json",
                ])
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            let product: Value = serde_json::from_slice(&output.stdout).unwrap();
            assert_eq!(product["completeness"]["status"], "complete");
            assert_eq!(
                product["projection"]["nodes"]
                    .as_array()
                    .unwrap()
                    .is_empty(),
                empty
            );
            let stderr = String::from_utf8(output.stderr).unwrap();
            assert_eq!(stderr.contains("warning[empty_diagram]"), empty);
        }
    });
}

fn spec42_bin() -> PathBuf {
    std::env::var_os("CARGO_BIN_EXE_spec42")
        .map(PathBuf::from)
        .expect("CARGO_BIN_EXE_spec42 (run via cargo test)")
}

#[test]
fn cli_model_export_serializes_state_membership_and_trigger_kind() {
    with_isolated_data_dir(|| {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state.sysml");
        // Semantic ownership and expression trees are pinned in state_ports_and_trigger_exports.md.
        // This check protects the JSON boundary's additional optional vocabulary fields.
        std::fs::write(&path, "package P { state def Controller { attribute enabled : ScalarValues::Boolean; entry; then idle; state idle { entry action start; do action run; exit action stop; } state active; transition change first idle accept when enabled then active; } }").unwrap();
        let output = run_spec42_json(&["model-export", path.to_str().unwrap(), "--format", "json"]);
        let elements = output["projection"]["elements"].as_array().unwrap();
        for (name, role) in [("start", "entry"), ("run", "do"), ("stop", "exit")] {
            let element = elements
                .iter()
                .find(|element| element["name"] == name)
                .unwrap();
            assert_eq!(element["membership"]["role"], role);
            assert_eq!(element["kind"], "PerformActionUsage");
        }
        let trigger = elements
            .iter()
            .find(|element| element["trigger_kind"] == "when")
            .unwrap();
        assert_eq!(trigger["expression"]["outcome"], "resolved");
        assert!(!trigger["expression"]["nodes"]
            .as_array()
            .unwrap()
            .is_empty());
    });
}

fn run_spec42_json(args: &[&str]) -> Value {
    let output = Command::new(spec42_bin())
        .args(args)
        .output()
        .expect("spec42 subprocess");
    assert!(
        output.status.success(),
        "spec42 failed: status={} stderr={}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("stdout JSON")
}

#[test]
fn cli_explain_diagnostic_returns_catalog_entry() {
    with_isolated_data_dir(|| {
        let cli = run_spec42_json(&[
            "explain-diagnostic",
            "--code",
            "unresolved_type_reference",
            "--format",
            "json",
        ]);
        assert_eq!(
            cli.get("code").and_then(|v| v.as_str()),
            Some("unresolved_type_reference")
        );
        assert_eq!(
            cli.get("catalog")
                .and_then(|c| c.get("code"))
                .and_then(|v| v.as_str()),
            Some("unresolved_type_reference")
        );
    });
}

#[test]
fn cli_model_export_admits_operator_signatures_without_function_imports() {
    with_isolated_data_dir(|| {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("operators.sysml");
        // Scalar value semantics are pinned in static_value_result_types.md. This
        // artifact test exercises the normal bundled-library admission path and
        // serialization, where function packages are not explicitly imported.
        std::fs::write(&path, "package P { private import ScalarValues::*; attribute n : Natural = 11 - 1; attribute valid : Natural = 11 + 1; }").unwrap();
        let exported =
            run_spec42_json(&["model-export", path.to_str().unwrap(), "--format", "json"]);
        // Integer -> Natural is related narrowing that the static checker cannot prove,
        // so it is reported as a warning; `11 + 1` stays Natural and is clean.
        assert_eq!(exported["summary"]["error_count"], 0);
        assert_eq!(exported["summary"]["warning_count"], 1);
        let elements = exported["projection"]["elements"].as_array().unwrap();
        let n = elements
            .iter()
            .find(|element| element["effective_qualified_name"] == "P::n")
            .unwrap();
        assert_eq!(n["expression"]["result_typing"]["status"], "resolved");
        assert!(!n["expression"]["result_typing"]["types"]
            .as_array()
            .unwrap()
            .is_empty());
    });
}

#[test]
fn cli_model_export_emits_the_typed_projection() {
    with_isolated_data_dir(|| {
        let path = kitchen_timer_path();
        let path = path.canonicalize().unwrap_or(path);
        let path_str = path.display().to_string();

        // No `--max-nodes`: the default is unbounded, so this is the whole workspace.
        let full = run_spec42_json(&["model-export", &path_str, "--format", "json"]);

        assert_eq!(
            full.get("summary")
                .and_then(|s| s.get("error_count"))
                .and_then(|v| v.as_u64()),
            Some(0),
            "expected no errors in KitchenTimer example"
        );

        let projection = full.get("projection").expect("projection object");
        assert_eq!(
            projection.get("schema_version").and_then(|v| v.as_u64()),
            Some(2)
        );
        let envelope = projection.get("envelope").expect("envelope object");
        assert_eq!(
            envelope.get("phase").and_then(|v| v.as_str()),
            Some("resolved")
        );
        assert_eq!(
            envelope.get("complete").and_then(|v| v.as_bool()),
            Some(true)
        );
        assert!(
            envelope
                .get("admitted")
                .and_then(|a| a.get("standard_library"))
                .and_then(|v| v.as_u64())
                .is_some_and(|count| count > 0),
            "the KitchenTimer example resolves against the bundled standard library"
        );

        let elements = projection
            .get("elements")
            .and_then(|v| v.as_array())
            .expect("elements array");
        assert!(!elements.is_empty(), "KitchenTimer has workspace elements");
        assert!(
            elements
                .iter()
                .all(|element| element.get("token").and_then(|v| v.as_str()).is_some()),
            "every projected element carries a stable token"
        );
        let truncation = projection.get("truncation").expect("truncation object");
        let elements_total = truncation
            .get("elements_total")
            .and_then(|v| v.as_u64())
            .expect("elements_total");
        assert_eq!(elements_total, elements.len() as u64);
        assert_eq!(
            truncation
                .get("elements_incomplete")
                .and_then(|v| v.as_u64()),
            Some(0)
        );

        // `--max-nodes` bounds the element list and records the truncation.
        let bounded = run_spec42_json(&[
            "model-export",
            &path_str,
            "--max-nodes",
            "1",
            "--format",
            "json",
        ]);
        let bounded_truncation = bounded
            .get("projection")
            .and_then(|p| p.get("truncation"))
            .expect("truncation object");
        assert_eq!(
            bounded_truncation
                .get("elements_returned")
                .and_then(|v| v.as_u64()),
            Some(1)
        );
        assert_eq!(
            bounded_truncation
                .get("elements_total")
                .and_then(|v| v.as_u64()),
            Some(elements_total),
            "the total is unbounded even when the returned list is truncated"
        );
        assert_eq!(
            bounded
                .get("projection")
                .and_then(|p| p.get("elements"))
                .and_then(|v| v.as_array())
                .map(Vec::len),
            Some(1)
        );
    });
}
