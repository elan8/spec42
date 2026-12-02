//! Every view kind, from SysML source to SVG: the generated diagram products in
//! `tests/snapshots/generation` go through preparation, layout and drawing, and the result must
//! match the SVG checked in under `tests/fixtures/views`. The hand-written fixtures in
//! `draw_input.rs` start after layout; these catch a change to layout or preparation in any view.

use std::path::Path;

use diagram_draw::{render_svg_from_payload, xml};

/// At least one realistic case per view kind, and the cases each view handles differently.
const VIEWS: &[&str] = &[
    "diagram_general_complete",
    "diagram_general_specialization_tree",
    "diagram_general_multiplicity",
    "diagram_general_packages",
    "diagram_default_view",
    "diagram_required_constraint_text",
    "diagram_use_cases",
    "diagram_use_cases_exposure",
    "diagram_occurrence_presentation",
    "diagram_interconnection_complete",
    "diagram_port_families",
    "diagram_connector_labels",
    "diagram_action_flow_complete",
    "diagram_action_control_structures",
    "diagram_composite_action_flow",
    "diagram_action_flow_nested_start_done",
    "diagram_state_transition_complete",
    "diagram_state_transition_guard_effect",
    "diagram_composite_state",
    "diagram_state_accepting_features",
    "diagram_sequence_complete",
    "diagram_sequence_unsupported_details",
    "diagram_browser_complete",
    "diagram_grid_relationship_matrix",
    "diagram_timer_geometry",
    "diagram_filtered_empty",
];

fn generated_diagram(name: &str) -> serde_json::Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/snapshots/generation");
    let snapshot = std::fs::read_to_string(root.join(format!("{name}.md")))
        .unwrap_or_else(|err| panic!("failed to read {name}: {err}"));
    let json = snapshot
        .replace("\r\n", "\n")
        .split_once("## diagram.json\n~~~json\n")
        .unwrap_or_else(|| panic!("{name} contains no diagram.json"))
        .1
        .split_once("\n~~~")
        .expect("closed JSON fence")
        .0
        .to_owned();
    serde_json::from_str(&json).unwrap_or_else(|err| panic!("{name}: {err}"))
}

#[test]
fn every_view_kind_renders_its_golden_from_source() {
    let goldens = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/views");
    // After an intended change, `DIAGRAM_DRAW_UPDATE_FIXTURES=1 cargo test -p diagram_draw --test
    // view_goldens` rewrites the goldens. Rasterize the changed ones and look at them.
    let update = std::env::var_os("DIAGRAM_DRAW_UPDATE_FIXTURES").is_some();
    let mut changed = Vec::new();
    for name in VIEWS {
        let svg = render_svg_from_payload(&generated_diagram(name), 1280.0, 900.0)
            .unwrap_or_else(|err| panic!("{name} did not render: {err}"));
        let path = goldens.join(format!("{name}.svg"));
        if update {
            std::fs::create_dir_all(&goldens).unwrap();
            std::fs::write(&path, &svg).unwrap();
        }
        let golden = std::fs::read_to_string(&path)
            .unwrap_or_else(|err| panic!("no golden for {name}: {err}"));
        if xml::parse(&svg) != xml::parse(&golden) {
            changed.push(*name);
        }
    }
    assert!(changed.is_empty(), "rendering changed for {changed:?}");
}

#[test]
fn rendering_from_source_is_deterministic() {
    for name in VIEWS {
        let payload = generated_diagram(name);
        let first = render_svg_from_payload(&payload, 1280.0, 900.0).unwrap();
        let second = render_svg_from_payload(&payload, 1280.0, 900.0).unwrap();
        assert_eq!(first, second, "{name} rendered differently twice");
    }
}

#[test]
fn a_general_view_lays_out_from_the_specific_to_the_general_left_to_right() {
    let svg = render_svg_from_payload(
        &generated_diagram("diagram_general_specialization_tree"),
        1280.0,
        900.0,
    )
    .unwrap();
    // Each drawn node's left edge, from its `data-bounds`.
    let left = |name: &str| -> f64 {
        let marker = format!("data-element-name=\"{name}\" data-bounds=\"");
        let start = svg
            .find(&marker)
            .unwrap_or_else(|| panic!("{name} is drawn"))
            + marker.len();
        svg[start..].split(',').next().unwrap().parse().unwrap()
    };
    // Each specialization stands left of its general type, one layer per level.
    for (specific, general) in [
        ("ElectricCar", "Car"),
        ("Car", "RoadVehicle"),
        ("Truck", "RoadVehicle"),
        ("RoadVehicle", "Vehicle"),
        ("Tram", "RailVehicle"),
        ("RailVehicle", "Vehicle"),
    ] {
        assert!(
            left(specific) < left(general),
            "{specific} is left of {general}"
        );
    }
}

#[test]
fn case_actor_glyph_uses_the_projected_role_for_an_item_metaclass() {
    let mut payload = generated_diagram("diagram_use_cases");
    let projection = &mut payload["projection"];
    let actor = projection["edges"]
        .as_array()
        .unwrap()
        .iter()
        .find(|edge| edge["kind"] == diagram_draw::edge_kind::CASE_ACTOR)
        .unwrap()["source"]
        .as_u64()
        .unwrap() as usize;
    projection["nodes"][actor]["metaclass"] = serde_json::json!("ItemUsage");
    let svg = render_svg_from_payload(&payload, 1280.0, 900.0).unwrap();
    assert_eq!(svg.matches("class=\"case-actor-symbol\"").count(), 2);
}

#[test]
fn general_use_case_view_only_draws_projected_parameters_and_include_ends() {
    use diagram_draw::edge_kind::{CASE_ACTOR, CASE_SUBJECT, INCLUDE_USE_CASE};

    for (name, expected_actors, expected_targets) in [
        (
            "diagram_use_cases",
            2,
            &["authorizePayment", "issueTicket"][..],
        ),
        ("diagram_use_cases_exposure", 0, &["issueTicket"][..]),
    ] {
        let payload = generated_diagram(name);
        let projection = &payload["projection"];
        let edges = projection["edges"].as_array().unwrap();
        let nodes = projection["nodes"].as_array().unwrap();
        let node_name = |node: &serde_json::Value| {
            nodes[node.as_u64().unwrap() as usize]["name"]
                .as_str()
                .unwrap()
        };
        assert_eq!(
            edges
                .iter()
                .filter(|edge| edge["kind"] == CASE_ACTOR)
                .count(),
            expected_actors
        );
        assert_eq!(
            edges
                .iter()
                .filter(|edge| edge["kind"] == CASE_SUBJECT)
                .count(),
            1
        );
        let mut targets = Vec::new();
        for edge in edges.iter().filter(|edge| edge["kind"] == INCLUDE_USE_CASE) {
            assert_eq!(node_name(&edge["source"]), "buyTicket");
            targets.push(node_name(&edge["target"]));
        }
        targets.sort_unstable();
        assert_eq!(targets, expected_targets);
    }
}
