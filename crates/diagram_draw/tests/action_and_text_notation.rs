//! Drawings of generated products that carry bindings, action texts, steps inside steps and
//! documentation. The snapshot corpus verifies the products; these verify what is drawn of them.

use diagram_draw::pipeline::draw_input_from_payload_with_presentation;
use diagram_draw::{render_svg_from_json, LayoutDirection, Nesting, Presentation};
use serde_json::Value;

macro_rules! product {
    ($name:literal) => {
        generated_diagram(include_str!(concat!(
            "../../../tests/snapshots/generation/",
            $name,
            ".md"
        )))
    };
}

fn generated_diagram(snapshot: &str) -> Value {
    let snapshot = snapshot.replace("\r\n", "\n");
    let json = snapshot
        .split_once("## diagram.json\n~~~json\n")
        .expect("snapshot contains diagram.json")
        .1;
    let json = json.split_once("\n~~~").expect("closed JSON fence").0;
    serde_json::from_str(json).expect("valid generated diagram")
}

fn scene(product: &Value, presentation: &Presentation<'_>) -> Value {
    draw_input_from_payload_with_presentation(product, presentation).expect("layout")
}

fn svg(scene: &Value) -> String {
    let svg = render_svg_from_json(scene, 1280.0, 900.0).expect("drawing");
    assert!(!svg.contains("NaN"), "finite geometry");
    svg
}

fn labels(scene: &Value) -> Vec<&str> {
    let mut labels = scene["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|node| node["label"].as_str().unwrap())
        .collect::<Vec<_>>();
    labels.sort_unstable();
    labels
}

fn node<'a>(scene: &'a Value, label: &str) -> &'a Value {
    scene["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|node| node["label"] == label)
        .unwrap_or_else(|| panic!("no node `{label}`: {:?}", labels(scene)))
}

fn number(value: &Value) -> f64 {
    value.as_f64().expect("a number")
}

#[test]
fn bindings_have_a_style_of_their_own_and_no_arrow() {
    let drawing = svg(&scene(
        &product!("diagram_action_flow_bindings"),
        &Presentation::default(),
    ));
    let bindings = drawing
        .split("<path")
        .filter(|path| path.contains("data-flow-kind=\"binding\""))
        .collect::<Vec<_>>();
    // Two connectors and two feature values; a default and a computed value bind nothing.
    assert_eq!(bindings.len(), 4);
    for binding in bindings {
        let binding = binding.split('>').next().unwrap();
        assert!(binding.contains("stroke-dasharray: 2,3"), "{binding}");
        assert!(binding.contains("marker-end: none"), "{binding}");
    }
}

#[test]
fn steps_inside_steps_are_drawn_closed_beyond_the_depth() {
    let product = product!("diagram_action_flow_steps_with_steps");
    let all = scene(&product, &Presentation::default());
    assert_eq!(
        labels(&all).iter().filter(|label| **label == "a1").count(),
        3
    );

    let one = scene(
        &product,
        &Presentation {
            nesting: Nesting::Levels(1),
            ..Default::default()
        },
    );
    assert_eq!(labels(&one), ["Chain", "s1", "s2", "s3"]);
    let step = node(&one, "s1");
    assert_eq!(step["attributes"]["closedParts"], 2);
    assert_eq!(step["attributes"]["inputs"][0]["name"], "input");
    // The two successions, the flow between parameters, and the flow from inside `s1`, which
    // now leaves the closed step; the flows inside the steps are gone.
    let edges = one["edges"].as_array().unwrap();
    assert_eq!(edges.len(), 4);
    let from_inside = edges
        .iter()
        .find(|edge| {
            edge["attributes"]["streamingFlow"] == true
                && edge["attributes"]["sourceParameter"].is_null()
        })
        .expect("the flow out of the closed step");
    assert_eq!(from_inside["source"], step["id"]);
    let drawing = svg(&one);
    assert_eq!(drawing.matches("class=\"elided-content\"").count(), 3);
    assert!(drawing.contains("2 inner actions not shown"));

    let none = scene(
        &product,
        &Presentation {
            nesting: Nesting::Levels(0),
            ..Default::default()
        },
    );
    assert_eq!(labels(&none), ["Chain"]);
    assert!(none["edges"].as_array().unwrap().is_empty());
}

#[test]
fn a_requested_direction_is_the_direction_of_the_flow() {
    let product = product!("diagram_action_flow_steps_with_steps");
    for (direction, along, across) in [
        (LayoutDirection::Right, "x", "y"),
        (LayoutDirection::Down, "y", "x"),
    ] {
        let scene = scene(
            &product,
            &Presentation {
                nesting: Nesting::Levels(1),
                direction: Some(direction),
                ..Default::default()
            },
        );
        let at = |label: &str, axis: &str| number(&node(&scene, label)[axis]);
        for (before, after) in [("s1", "s2"), ("s2", "s3")] {
            assert!(
                at(before, along) + 40.0 < at(after, along),
                "{direction:?}: {before} comes before {after}"
            );
            assert!((at(before, across) - at(after, across)).abs() < 200.0);
        }
    }
    let states = product!("diagram_state_unnamed_actions");
    for (direction, axis) in [(LayoutDirection::Right, "x"), (LayoutDirection::Down, "y")] {
        let scene = scene(
            &states,
            &Presentation {
                direction: Some(direction),
                ..Default::default()
            },
        );
        let at = |label: &str| number(&node(&scene, label)[axis]);
        assert!(at("off") < at("dim") && at("dim") < at("on"));
    }
}

#[test]
fn a_state_step_and_unnamed_actions_say_what_they_are() {
    let drawing = svg(&scene(
        &product!("diagram_action_flow_state_step"),
        &Presentation::default(),
    ));
    for text in [
        ">«state»<",
        ">lamp<",
        ">accept answer : Release<",
        ">assign last := measured<",
        ">send new Press() to self<",
        // A named action keeps its name and says what it does below it.
        ">trigger<",
        ">accept Press<",
    ] {
        assert!(drawing.contains(text), "{text}");
    }
    // Nothing of the state definition that types `lamp`.
    assert!(!drawing.contains("lit := true"));
}

#[test]
fn a_state_lists_its_unnamed_actions_by_what_they_do() {
    let drawing = svg(&scene(
        &product!("diagram_state_unnamed_actions"),
        &Presentation::default(),
    ));
    for line in [
        ">entry assign level := 0<",
        ">entry assign level := 1; assign ready := true<",
        ">entry switchOn<",
        ">exit assign ready := false<",
    ] {
        assert!(drawing.contains(line), "{line}");
    }
}

#[test]
fn requirement_text_is_wrapped_and_whole_in_the_tooltip() {
    let drawing = svg(&scene(
        &product!("diagram_general_requirement_text"),
        &Presentation {
            nesting: Nesting::Levels(1),
            ..Default::default()
        },
    ));
    assert!(drawing.contains(">The total mass of the vehicle, its payload and<"));
    assert!(drawing.contains(
        "<title>The total mass of the vehicle, its payload and its passengers included, shall \
         not exceed 1500 kg.</title>"
    ));
    assert!(drawing.contains(">Applies to the base variant.<"));
}

#[test]
fn use_case_steps_stand_in_order_without_succession_boxes() {
    let scene = scene(
        &product!("diagram_general_use_case_steps"),
        &Presentation {
            nesting: Nesting::Levels(1),
            ..Default::default()
        },
    );
    let (press, light) = (node(&scene, "pressPedal"), node(&scene, "lightLamps"));
    let before = |axis: &str| number(&press[axis]) < number(&light[axis]);
    assert!(before("y") || (press["y"] == light["y"] && before("x")));
    assert!(scene["edges"].as_array().unwrap().iter().any(|edge| {
        edge["edgeKind"] == "succession"
            && edge["source"] == press["id"]
            && edge["target"] == light["id"]
    }));
    let drawing = svg(&scene);
    assert!(!drawing.contains("SuccessionAsUsage") && !drawing.contains("Unnamed"));
    assert!(drawing.contains(">The driver presses the pedal.<"));
    // The objective is wrapped, not cut.
    assert!(drawing.contains("distance to the car in front.<"));
    assert!(!drawing.contains('…'));
}

#[test]
fn a_use_case_without_messages_still_shows_who_takes_part() {
    let drawing = svg(&scene(
        &product!("diagram_sequence_use_case"),
        &Presentation::default(),
    ));
    assert_eq!(drawing.matches("class=\"sequence-lifeline\"").count(), 2);
    assert!(drawing.contains(">car<") && drawing.contains(">driver<"));
    assert!(drawing.contains("sequence-content-omitted"));
}
