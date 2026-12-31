use std::collections::{BTreeMap, HashMap};

use crate::edge_kind::{CASE_ACTOR, CASE_SUBJECT};
use serde_json::Value;

use crate::ibd_node::render_ibd_node;
use crate::node_notation::{notation_role_from_attributes, resolve_node_chrome, ChromeOptions};
use crate::svg::{format_number as n, Element};
use crate::sysml_node::{
    collect_compartments, node_chrome_state_from_attributes, render_node, wrap_element_name,
    Compartments, RenderNodeOptions,
};
use crate::theme::{stroke_color_for_node, Theme};
use crate::types::{
    attr_bool, InterconnectionLayoutNodeDto, LaidOutNode, Point, IBD_NODE_HEIGHT, IBD_NODE_WIDTH,
};

const ACTOR_HEAD_TOP: f64 = 5.0;
const ACTOR_ARM_Y: f64 = 21.0;
const ACTOR_ARM_HALF_SPAN: f64 = 9.0;

pub(crate) fn is_case_actor(attributes: &BTreeMap<String, Value>) -> bool {
    attributes.get("caseParameter").and_then(Value::as_str) == Some(CASE_ACTOR)
}

/// Continue from the layout bounds to the actor figure while avoiding its label.
pub(crate) fn actor_attachment(node: &LaidOutNode, contact: Point) -> Vec<Point> {
    let center = node.x + node.width / 2.0;
    let arm_y = node.y + ACTOR_ARM_Y;
    let side_delta = contact.x - center;
    if side_delta.abs() >= node.width / 2.0 - 1.0 {
        return vec![
            Point {
                x: center + ACTOR_ARM_HALF_SPAN.copysign(side_delta),
                y: arm_y,
            },
            Point {
                x: contact.x,
                y: arm_y,
            },
        ];
    }
    if contact.y < node.y + node.height / 2.0 {
        return vec![
            Point {
                x: center,
                y: node.y + ACTOR_HEAD_TOP,
            },
            Point {
                x: center,
                y: contact.y,
            },
        ];
    }
    let margin = node.x + node.width - 3.0;
    vec![
        Point {
            x: center + ACTOR_ARM_HALF_SPAN,
            y: arm_y,
        },
        Point {
            x: margin,
            y: arm_y,
        },
        Point {
            x: margin,
            y: contact.y,
        },
    ]
}

/// A straight line from an actor's arm to the side of `case` facing it, where the case spans the
/// arm's height beside the actor: how a use case diagram links an actor.
pub(crate) fn actor_straight_link(actor: &LaidOutNode, case: &LaidOutNode) -> Option<Vec<Point>> {
    let arm_y = actor.y + ACTOR_ARM_Y;
    if arm_y < case.y || arm_y > case.y + case.height {
        return None;
    }
    let center = actor.x + actor.width / 2.0;
    let (arm_x, side_x) = if case.x >= actor.x + actor.width {
        (center + ACTOR_ARM_HALF_SPAN, case.x)
    } else if case.x + case.width <= actor.x {
        (center - ACTOR_ARM_HALF_SPAN, case.x + case.width)
    } else {
        return None;
    };
    Some(vec![
        Point { x: arm_x, y: arm_y },
        Point {
            x: side_x,
            y: arm_y,
        },
    ])
}

fn is_case_subject(attributes: &BTreeMap<String, Value>) -> bool {
    attributes.get("caseParameter").and_then(Value::as_str) == Some(CASE_SUBJECT)
}

pub(crate) fn general_compartments(
    mut compartments: Compartments,
    attributes: &BTreeMap<String, Value>,
) -> Compartments {
    if is_case_subject(attributes) {
        compartments.stereotype = "subject".to_owned();
    }
    compartments
}

fn draw_case_actor(compartments: &Compartments, width: f64, theme: &Theme) -> Element {
    let x = width / 2.0;
    let stroke = stroke_color_for_node(theme);
    let mut actor = Element::new("g")
        .attr("class", "case-actor-symbol")
        .child(
            Element::new("circle")
                .attr_f("cx", x)
                .attr_f("cy", ACTOR_HEAD_TOP * 2.0)
                .attr("r", "5")
                .style("fill", "none")
                .style("stroke", stroke),
        )
        .child(
            Element::new("path")
                .attr("transform", format!("translate({x},0)"))
                .attr("d", format!(
                    "M0,15V32 M-{ACTOR_ARM_HALF_SPAN},{ACTOR_ARM_Y}H{ACTOR_ARM_HALF_SPAN} M-8,43L0,32L8,43"
                ))
                .style("fill", "none")
                .style("stroke", stroke),
        );
    let name = match compartments.typing_line() {
        Some(typing) => format!("{} {typing}", compartments.name),
        None => compartments.name.clone(),
    };
    let limit = ((width - 12.0) / 6.0).max(8.0) as usize;
    for (index, line) in wrap_element_name(&name, limit, 2).into_iter().enumerate() {
        actor = actor.child(
            Element::new("text")
                .attr_f("x", x)
                .attr_f("y", 59.0 + index as f64 * 13.0)
                .attr("text-anchor", "middle")
                .attr("font-size", "11")
                .style("fill", theme.text_primary)
                .text(line),
        );
    }
    actor
}
/// Port of the non-interconnection branch of `drawNodes` in `render/drawing.ts`. The
/// interconnection/IBD branch (`renderIbdNode`) is out of scope for this spike.
pub fn draw_nodes(nodes: &[LaidOutNode], theme: &Theme) -> Element {
    let mut layer = Element::new("g").attr("class", "viz-nodes");
    for node in nodes {
        let is_layout_container = node
            .attributes
            .get("isSyntheticContainer")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
            || node
                .attributes
                .get("isPackageContainer")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
            || node
                .attributes
                .get("_isLayoutContainer")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
        let is_package_container = node
            .attributes
            .get("isPackageContainer")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let outer_chrome = resolve_node_chrome(
            notation_role_from_attributes(&node.attributes),
            ChromeOptions {
                is_container: Some(is_layout_container),
                is_package_container,
                is_package: false,
            },
        );
        let outer_class = format!("general-node viz-node {}", outer_chrome.structure_class);

        let compartments = node
            .compartments
            .clone()
            .unwrap_or_else(|| collect_compartments(&node.label, &node.kind, &node.attributes));
        let compartments = general_compartments(compartments, &node.attributes);
        let role = if is_case_subject(&node.attributes) {
            crate::node_notation::NotationRole::Definition
        } else {
            notation_role_from_attributes(&node.attributes)
        };
        let chrome = resolve_node_chrome(
            role,
            ChromeOptions {
                is_package: crate::node_notation::is_package_metaclass(&node.kind),
                ..ChromeOptions::default()
            },
        );
        let state = node_chrome_state_from_attributes(&node.attributes);
        let width = if node.width > 0.0 { node.width } else { 200.0 };
        let height = if node.height > 0.0 { node.height } else { 70.0 };

        let mut outer = Element::new("g")
            .attr("class", outer_class.trim().to_string())
            .attr(
                "transform",
                format!("translate({},{})", n(node.x), n(node.y)),
            )
            .attr("data-node-id", node.id.clone())
            .attr("data-element-name", node.label.clone())
            .attr(
                "data-bounds",
                format!("{},{},{},{}", n(node.x), n(node.y), n(width), n(height)),
            );
        let header_height = node
            .attributes
            .get("generalContainerHeaderHeight")
            .and_then(|value| value.as_f64());
        if is_case_actor(&node.attributes) {
            layer = layer.child(outer.child(draw_case_actor(&compartments, width, theme)));
            continue;
        }
        outer = outer.child(render_node(
            &compartments,
            RenderNodeOptions {
                x: 0.0,
                y: 0.0,
                width,
                height: header_height.unwrap_or(height),
                node_class: String::new(),
                data_element_name: &node.label,
                heading: is_case_subject(&node.attributes).then_some("«subject»"),
                stroke_color: stroke_color_for_node(theme),
                selected: false,
                chrome,
                theme,
                state,
            },
        ));
        layer = layer.child(outer);
    }
    layer
}

/// Container bodies go below edges; headers and member boxes go above them. Otherwise
/// an opaque parent painted after its cross-boundary relationships erases those lines.
pub fn draw_general_containers(nodes: &[LaidOutNode], theme: &Theme) -> Element {
    let mut layer = Element::new("g").attr("class", "general-containers");
    for node in nodes {
        if !node.attributes.contains_key("generalContainerHeaderHeight") {
            continue;
        }
        let role = notation_role_from_attributes(&node.attributes);
        // A definition and a package (SysML 8.2.3.5) have square corners.
        let definition = role == crate::node_notation::NotationRole::Definition
            || crate::node_notation::is_package_metaclass(&node.kind);
        let mut body = Element::new("rect")
            .attr("x", n(node.x))
            .attr("y", n(node.y))
            .attr("width", n(node.width))
            .attr("height", n(node.height))
            .attr("rx", if definition { "0" } else { "8" })
            .style("fill", theme.node_fill)
            .style("stroke", stroke_color_for_node(theme));
        // A reference that shows its members keeps the dashed outline of a reference.
        if role == crate::node_notation::NotationRole::ReferenceUsage {
            body = body.style("stroke-dasharray", "2,4");
        }
        layer = layer.child(body);
    }
    layer
}

fn is_ibd_layout_container(node: &LaidOutNode) -> bool {
    attr_bool(&node.attributes, "isSyntheticContainer")
        || attr_bool(&node.attributes, "isPackageContainer")
        || attr_bool(&node.attributes, "_isLayoutContainer")
}

fn layout_depth(node: &LaidOutNode) -> f64 {
    node.attributes
        .get("_layoutDepth")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0)
}

/// Port of `orderIbdNodesForPaint`: containers first, then by `_layoutDepth` ascending within
/// each group, with original array position as the final tiebreak (this comparator already
/// covers every case explicitly, so a stable sort isn't load-bearing here the way it is in the
/// original -- but `sort_by` is stable regardless).
fn order_ibd_nodes_for_paint(nodes: &[LaidOutNode]) -> Vec<&LaidOutNode> {
    let mut indexed: Vec<(usize, &LaidOutNode)> = nodes.iter().enumerate().collect();
    indexed.sort_by(|(a_index, a), (b_index, b)| {
        let a_container = is_ibd_layout_container(a);
        let b_container = is_ibd_layout_container(b);
        if a_container != b_container {
            return if a_container {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Greater
            };
        }
        let a_depth = layout_depth(a);
        let b_depth = layout_depth(b);
        a_depth.total_cmp(&b_depth).then(a_index.cmp(b_index))
    });
    indexed.into_iter().map(|(_, node)| node).collect()
}

/// Port of the Interconnection-View branch of `drawNodes`, plus `drawInterconnectionPortOverlays`
/// folded in as a same-pass split (see `ibd_node.rs`'s module docs) instead of a DOM-move
/// post-pass. Returns `g.viz-nodes` and, when any node has ports, `g.viz-port-overlays`.
pub fn draw_ibd_nodes(
    nodes: &[LaidOutNode],
    theme: &Theme,
    port_index: &[InterconnectionLayoutNodeDto],
) -> (Element, Option<Element>) {
    let ordered = order_ibd_nodes_for_paint(nodes);
    let layout_nodes_by_id: HashMap<&str, &InterconnectionLayoutNodeDto> =
        port_index.iter().map(|n| (n.id.as_str(), n)).collect();

    let mut viz_nodes = Element::new("g").attr("class", "viz-nodes");
    let mut overlay_layer = Element::new("g")
        .attr("class", "viz-port-overlays")
        .style("pointer-events", "none");
    let mut overlay_count = 0;

    for node in ordered {
        let is_layout_container = is_ibd_layout_container(node);
        let is_package_container = attr_bool(&node.attributes, "isPackageContainer");
        let outer_chrome = resolve_node_chrome(
            notation_role_from_attributes(&node.attributes),
            ChromeOptions {
                is_container: Some(is_layout_container),
                is_package_container,
                is_package: false,
            },
        );
        let base_class = format!("ibd-part viz-node {}", outer_chrome.structure_class);
        let outer_class = if is_layout_container {
            format!("{base_class} ibd-container")
        } else {
            base_class
        };

        let width = if node.width > 0.0 {
            node.width
        } else {
            IBD_NODE_WIDTH
        };
        let height = if node.height > 0.0 {
            node.height
        } else {
            IBD_NODE_HEIGHT
        };
        let layout_node = layout_nodes_by_id.get(node.id.as_str()).copied();
        let rendered = render_ibd_node(node, false, theme, layout_node);

        let mut outer = Element::new("g")
            .attr("class", outer_class.trim().to_string())
            .attr(
                "transform",
                format!("translate({},{})", n(node.x), n(node.y)),
            )
            .attr("data-node-id", node.id.clone())
            .attr("data-element-name", node.label.clone())
            .attr(
                "data-bounds",
                format!("{},{},{},{}", n(node.x), n(node.y), n(width), n(height)),
            );
        for child in rendered.children {
            outer = outer.child(child);
        }
        viz_nodes = viz_nodes.child(outer);

        if !rendered.ports.is_empty() {
            let mut overlay = Element::new("g")
                .attr("class", "viz-port-overlay")
                .attr("data-node-id", node.id.clone())
                .attr(
                    "transform",
                    format!("translate({},{})", n(node.x), n(node.y)),
                );
            for port in rendered.ports {
                overlay = overlay.child(port);
                overlay_count += 1;
            }
            overlay_layer = overlay_layer.child(overlay);
        }
    }

    (viz_nodes, (overlay_count > 0).then_some(overlay_layer))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysml_node::{Compartments, DetailItem, Section};
    use crate::theme::LIGHT;
    use serde_json::json;
    use std::collections::BTreeMap;

    /// No production-shaped fixture can exercise "prefer the precomputed `compartments` field"
    /// versus "always recompute from `attributes`" as distinct behaviors, because a real fixture's
    /// `compartments` blob and its `attributes` always agree (both were produced from the same
    /// state at the same instant by `reshapeGeneralLayoutResult`). This test manufactures the
    /// divergence directly -- attributes that would recompute to a *collapsed*, different-content
    /// section, alongside a precomputed `compartments` snapshot that is already resolved
    /// *expanded* with different items -- and asserts the drawn SVG reflects the precomputed
    /// snapshot, matching `d.compartments ?? collectCompartments(d)` in `drawing.ts`.
    #[test]
    fn prefers_precomputed_compartments_over_recomputing_from_attributes() {
        let mut attributes = BTreeMap::new();
        attributes.insert(
            "generalViewInheritedAttributes".to_string(),
            json!(["a", "b"]),
        );

        let precomputed = Compartments {
            stereotype: "part def".to_string(),
            name: "Node".to_string(),
            typed_by_name: None,
            multiplicity: None,
            attributes: Vec::new(),
            parts: Vec::new(),
            ports: Vec::new(),
            collapsible_sections: vec![Section {
                key: "inherited-attributes".to_string(),
                title: "Attributes".to_string(),
                items: vec![
                    DetailItem {
                        display_text: "x".to_string(),
                        declared_in: None,
                        full_text: None,
                    },
                    DetailItem {
                        display_text: "y".to_string(),
                        declared_in: None,
                        full_text: None,
                    },
                ],
                collapsed: false,
            }],
        };

        let node = LaidOutNode {
            id: "n".to_string(),
            label: "Node".to_string(),
            kind: "part def".to_string(),
            attributes,
            x: 0.0,
            y: 0.0,
            width: 200.0,
            height: 100.0,
            compartments: Some(precomputed),
            parent: None,
        };

        let svg = draw_nodes(std::slice::from_ref(&node), &LIGHT).to_string();
        assert!(
            svg.contains(">x<") && svg.contains(">y<"),
            "expected precomputed items in output:\n{svg}"
        );
        assert!(
            !svg.contains(">a<") && !svg.contains(">b<"),
            "attributes-recomputed items must not appear when compartments is precomputed:\n{svg}"
        );
    }
}
