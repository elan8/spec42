use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

use crate::sysml_node::Compartments;

#[derive(Debug, Clone, Copy, Deserialize, serde::Serialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Default, Clone, Deserialize)]
pub struct EdgeSection {
    #[serde(rename = "startPoint")]
    pub start_point: Option<Point>,
    #[serde(rename = "bendPoints", default)]
    pub bend_points: Vec<Point>,
    #[serde(rename = "endPoint")]
    pub end_point: Option<Point>,
}

#[derive(Debug, Default, Clone, Deserialize)]
pub struct EdgeLayout {
    #[serde(default)]
    pub sections: Vec<EdgeSection>,
    #[serde(rename = "edgeOwnerOffset", default)]
    pub edge_owner_offset: Option<Point>,
    #[serde(rename = "lcaOffset", default)]
    pub lca_offset: Option<Point>,
    /// Where layout placed the edge's labels.
    #[serde(default)]
    pub labels: Vec<EdgeLabelBox>,
}

/// A laid-out edge label: its box in the same coordinates as the edge's sections.
#[derive(Debug, Default, Clone, Deserialize)]
pub struct EdgeLabelBox {
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    #[serde(default)]
    pub width: f64,
    #[serde(default)]
    pub height: f64,
}

pub const IBD_NODE_WIDTH: f64 = 280.0;
pub const IBD_NODE_HEIGHT: f64 = 140.0;

#[derive(Debug, Clone, Deserialize)]
pub struct LaidOutNode {
    pub id: String,
    pub label: String,
    pub kind: String,
    #[serde(default)]
    pub attributes: BTreeMap<String, Value>,
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    #[serde(default)]
    pub width: f64,
    #[serde(default)]
    pub height: f64,
    /// The layout pass's own `collectCompartments(node)` snapshot (`reshapeGeneralLayoutResult` in
    /// `render/layout.ts`). `drawNodes` prefers this over recomputing from `attributes` --
    /// `d.compartments ?? collectCompartments(d)` -- so this must be too.
    #[serde(default)]
    pub compartments: Option<Compartments>,
    /// The id of the laid-out node this one is drawn inside; `None` at the top level.
    #[serde(default)]
    pub parent: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LaidOutEdge {
    pub id: String,
    pub source: String,
    pub target: String,
    pub label: String,
    #[serde(rename = "edgeKind")]
    pub edge_kind: Option<String>,
    #[serde(default)]
    pub attributes: BTreeMap<String, Value>,
    pub layout: Option<EdgeLayout>,
    /// Whether the edge runs into a line shared with other edges of the same label and target,
    /// whose label is written once, on another edge of the group.
    #[serde(rename = "labelShared", default)]
    pub label_shared: bool,
    /// The route layout chose, as points from source to target; empty where the drawing
    /// resolves it from `layout`.
    #[serde(default)]
    pub route: Vec<Point>,
}

/// A laid-out view: its nodes with their boxes and drawn parents, and its edges with their
/// routes, and the ports on their boundaries. What layout produces and what drawing and manual
/// layout consume for general and interconnection views (#584).
#[derive(Debug, Deserialize)]
pub struct LaidOutScene {
    pub title: String,
    #[serde(default)]
    pub view: String,
    #[serde(default)]
    pub meta: Value,
    pub nodes: Vec<LaidOutNode>,
    pub edges: Vec<LaidOutEdge>,
    /// Ports on the boundaries of nodes, each once; ordered by node, then in draw order.
    #[serde(default)]
    pub ports: Vec<LaidOutPort>,
}

/// A port on the boundary of a laid-out node.
#[derive(Debug, Clone, Deserialize)]
pub struct LaidOutPort {
    /// The port's own id, as connectors name it.
    pub id: String,
    /// The node the port is on.
    pub node: String,
    pub name: String,
    /// `west` or `east`: the side whose draw order lists the port; empty when none does.
    #[serde(rename = "drawSide", default)]
    pub draw_side: String,
    /// Where the port sits, relative to its node.
    #[serde(default)]
    pub anchor: Option<InterconnectionLayoutPortAnchor>,
}

/// Port of `InterconnectionLayoutPortAnchor` (`prepare/types.ts:102-113`). `label` is node-relative
/// pre-measured text placement, present only when the layout pass resolved a label box for this
/// port.
#[derive(Debug, Clone, Deserialize)]
pub struct InterconnectionLayoutPortLabel {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub text: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct InterconnectionLayoutPortAnchor {
    pub x: f64,
    pub y: f64,
    pub side: String,
    #[serde(default)]
    pub label: Option<InterconnectionLayoutPortLabel>,
}

#[derive(Debug, Default, Deserialize)]
pub struct InterconnectionLayoutPortDrawOrder {
    #[serde(default)]
    pub west: Vec<String>,
    #[serde(default)]
    pub east: Vec<String>,
}

/// One node's ports as the interconnection drawing reads them, derived from a scene's ports by
/// [`interconnection_port_index`]: anchors by port name and the west/east draw order.
#[derive(Debug)]
pub struct InterconnectionLayoutNodeDto {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub port_anchors: BTreeMap<String, InterconnectionLayoutPortAnchor>,
    pub port_draw_order: Option<InterconnectionLayoutPortDrawOrder>,
}

pub fn attr_str(attributes: &BTreeMap<String, Value>, key: &str) -> Option<String> {
    match attributes.get(key) {
        Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
        Some(Value::Number(n)) => Some(n.to_string()),
        Some(Value::Bool(b)) => Some(b.to_string()),
        _ => None,
    }
}

/// Port of `text(value)` in `render/diagram-tooltip.ts`: `String(value ?? "").trim()`.
pub fn attr_text(attributes: &BTreeMap<String, Value>, key: &str) -> String {
    match attributes.get(key) {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

pub fn attr_bool(attributes: &BTreeMap<String, Value>, key: &str) -> bool {
    matches!(attributes.get(key), Some(Value::Bool(true)))
}

pub fn attr_u32(attributes: &BTreeMap<String, Value>, key: &str) -> Option<u32> {
    match attributes.get(key) {
        Some(Value::Number(n)) => n.as_u64().map(|value| value as u32),
        _ => None,
    }
}

/// The interconnection drawing's per-node index of `scene`'s ports, in the order the nodes' ports
/// first appear. Every node is present, with an empty draw order when it has no ports.
pub fn interconnection_port_index(scene: &LaidOutScene) -> Vec<InterconnectionLayoutNodeDto> {
    let mut order = Vec::<&str>::new();
    for port in &scene.ports {
        if !order.contains(&port.node.as_str()) {
            order.push(&port.node);
        }
    }
    for node in &scene.nodes {
        if !order.contains(&node.id.as_str()) {
            order.push(&node.id);
        }
    }
    let boxes = scene
        .nodes
        .iter()
        .map(|node| (node.id.as_str(), node))
        .collect::<std::collections::HashMap<_, _>>();
    order
        .into_iter()
        .map(|id| {
            let ports = scene.ports.iter().filter(move |port| port.node == id);
            let names = |side: &str| {
                ports
                    .clone()
                    .filter(|port| port.draw_side == side)
                    .map(|port| port.name.clone())
                    .collect()
            };
            let node = boxes.get(id);
            InterconnectionLayoutNodeDto {
                id: id.to_owned(),
                x: node.map_or(0.0, |node| node.x),
                y: node.map_or(0.0, |node| node.y),
                width: node.map_or(0.0, |node| node.width),
                height: node.map_or(0.0, |node| node.height),
                port_anchors: ports
                    .clone()
                    .filter_map(|port| Some((anchor_key(&port.name), port.anchor.clone()?)))
                    .collect(),
                port_draw_order: Some(InterconnectionLayoutPortDrawOrder {
                    west: names("west"),
                    east: names("east"),
                }),
            }
        })
        .collect()
}

/// The key a port's anchor is found under: its name with characters outside `[A-Za-z0-9_.-]`
/// replaced, as layout names its ports.
fn anchor_key(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-') {
                c
            } else {
                '_'
            }
        })
        .collect()
}
