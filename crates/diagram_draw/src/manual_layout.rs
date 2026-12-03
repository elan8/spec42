//! Positions a reader chose for nodes of a laid-out general or interconnection view.
//!
//! Layout places every node; a reader may then move some. A moved node keeps its saved position
//! relative to the node it is drawn inside (the canvas for a top-level node), so moving a
//! container keeps the arrangement of what it holds. Nodes no one moved keep the layout's
//! place, so an element added to the model is still placed automatically. Only the lines that
//! touch a moved node are routed again.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::json_util::{as_array, as_string, field};
use crate::ortho_route::{self, Rect};

/// Where a reader put a node, relative to the top-left corner of the node it is drawn inside.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ManualPosition {
    pub x: f64,
    pub y: f64,
}

/// A laid-out node's box in diagram coordinates, and the node it is drawn inside.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NodeFrame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// The node id of the drawn parent; `None` for a top-level node.
    pub parent: Option<String>,
}

/// Room kept between a grown container's side and the nodes inside it.
const CONTAINER_PADDING: f64 = 16.0;
/// How far a re-routed line keeps from the boxes it passes.
const ROUTE_CLEARANCE: f64 = 12.0;

/// Apply `positions`, keyed by node id, to a laid-out general view in place.
pub fn apply_manual_positions(draw_input: &mut Value, positions: &HashMap<String, ManualPosition>) {
    if positions.is_empty() {
        return;
    }
    let parents = drawn_parents(draw_input);
    let mut boxes = node_boxes(draw_input);
    let mut children = BTreeMap::<String, Vec<String>>::new();
    for (child, parent) in &parents {
        children
            .entry(parent.clone())
            .or_default()
            .push(child.clone());
    }
    // Top-down, so a node's position is taken relative to where its parent ended up.
    let mut order = boxes
        .keys()
        .filter(|id| !parents.contains_key(*id))
        .cloned()
        .collect::<Vec<_>>();
    let mut moved = Vec::new();
    let mut index = 0;
    while index < order.len() {
        let id = order[index].clone();
        index += 1;
        order.extend(children.get(&id).into_iter().flatten().cloned());
        let Some(position) = positions.get(&id) else {
            continue;
        };
        let origin = parents
            .get(&id)
            .and_then(|parent| boxes.get(parent))
            .map_or((0.0, 0.0), |parent| (parent.0, parent.1));
        let Some(current) = boxes.get(&id).copied() else {
            continue;
        };
        let delta = (
            origin.0 + position.x - current.0,
            origin.1 + position.y - current.1,
        );
        let mut subtree = vec![id.clone()];
        while let Some(node) = subtree.pop() {
            if let Some(rect) = boxes.get_mut(&node) {
                rect.0 += delta.0;
                rect.1 += delta.1;
            }
            moved.push(node.clone());
            subtree.extend(children.get(&node).into_iter().flatten().cloned());
        }
    }
    // Bottom-up, so a container holds what moved inside it.
    for id in order.iter().rev() {
        let Some(kids) = children.get(id) else {
            continue;
        };
        let Some(mut rect) = boxes.get(id).copied() else {
            continue;
        };
        for kid in kids {
            if let Some(&(x, y, width, height)) = boxes.get(kid) {
                let right = (x + width + CONTAINER_PADDING).max(rect.0 + rect.2);
                let bottom = (y + height + CONTAINER_PADDING).max(rect.1 + rect.3);
                rect.0 = rect.0.min(x - CONTAINER_PADDING);
                rect.1 = rect.1.min(y - CONTAINER_PADDING);
                rect.2 = right - rect.0;
                rect.3 = bottom - rect.1;
            }
        }
        if boxes.get(id) != Some(&rect) {
            moved.push(id.clone());
            boxes.insert(id.clone(), rect);
        }
    }
    write_boxes(draw_input, &boxes);
    if draw_input.get("interconnectionLayout").is_some() {
        reroute_connectors(draw_input, &boxes, &parents, &moved);
    } else {
        reroute(draw_input, &boxes, &parents, &moved);
    }
}

/// Every laid-out node's frame, keyed by node id.
pub fn node_frames(draw_input: &Value) -> BTreeMap<String, NodeFrame> {
    let parents = drawn_parents(draw_input);
    node_boxes(draw_input)
        .into_iter()
        .map(|(id, (x, y, width, height))| {
            let parent = parents.get(&id).cloned();
            (
                id,
                NodeFrame {
                    x,
                    y,
                    width,
                    height,
                    parent,
                },
            )
        })
        .collect()
}

/// Each nested node's drawn container, when that node is drawn: the part an interconnection
/// view draws it inside (`containerId`), or in a general view the node its `owner` names.
fn drawn_parents(draw_input: &Value) -> HashMap<String, String> {
    let nodes = as_array(field(draw_input, "nodes"));
    let drawn = nodes
        .iter()
        .map(|node| as_string(field(node, "id"), ""))
        .collect::<std::collections::HashSet<_>>();
    nodes
        .iter()
        .filter_map(|node| {
            let attributes = field(node, "attributes");
            let parent = match field(attributes, "containerId") {
                Value::String(container) if !container.is_empty() => container.clone(),
                _ => format!("n:{}", field(attributes, "owner").as_u64()?),
            };
            drawn
                .contains(&parent)
                .then(|| (as_string(field(node, "id"), ""), parent))
        })
        .collect()
}

fn node_boxes(draw_input: &Value) -> BTreeMap<String, Rect> {
    as_array(field(draw_input, "nodes"))
        .iter()
        .map(|node| {
            let number = |key: &str| field(node, key).as_f64().unwrap_or(0.0);
            (
                as_string(field(node, "id"), ""),
                (number("x"), number("y"), number("width"), number("height")),
            )
        })
        .filter(|(id, _)| !id.is_empty())
        .collect()
}

fn write_boxes(draw_input: &mut Value, boxes: &BTreeMap<String, Rect>) {
    // An interconnection view keeps its parts' boxes, and its containers', in its layout too.
    for list in ["/nodes", "/interconnectionLayout/nodes", "/interconnectionLayout/containers"] {
        for node in draw_input
            .pointer_mut(list)
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            let id = as_string(field(node, "id"), "");
            if let Some(&(x, y, width, height)) = boxes.get(&id) {
                node["x"] = json!(x);
                node["y"] = json!(y);
                node["width"] = json!(width);
                node["height"] = json!(height);
            }
        }
    }
}

/// Route again every line, other than containment, that touches a moved node.
fn reroute(
    draw_input: &mut Value,
    boxes: &BTreeMap<String, Rect>,
    parents: &HashMap<String, String>,
    moved: &[String],
) {
    let ancestors = |id: &str| {
        std::iter::successors(parents.get(id).cloned(), |id| parents.get(id).cloned())
            .collect::<Vec<_>>()
    };
    let Some(edges) = draw_input.get_mut("edges").and_then(Value::as_array_mut) else {
        return;
    };
    for edge in edges {
        let (source, target) = (
            as_string(field(edge, "source"), ""),
            as_string(field(edge, "target"), ""),
        );
        if !(moved.contains(&source) || moved.contains(&target)) {
            continue;
        }
        let (Some(&from), Some(&to)) = (boxes.get(&source), boxes.get(&target)) else {
            continue;
        };
        // The containers of either end may be crossed; every other box is avoided.
        let around = [ancestors(&source), ancestors(&target)].concat();
        let obstacles = boxes
            .iter()
            .filter(|(id, _)| **id != source && **id != target && !around.contains(id))
            .map(|(_, rect)| *rect)
            .collect::<Vec<_>>();
        let borders = around
            .iter()
            .filter_map(|id| boxes.get(id).map(|rect| (*rect, 0.0)))
            .collect::<Vec<_>>();
        let points = ortho_route::route_across(from, to, &obstacles, &borders, ROUTE_CLEARANCE)
            .unwrap_or_else(|| ortho_route::direct(from, to));
        let point = |(x, y): (f64, f64)| json!({ "x": x, "y": y });
        let (Some(first), Some(last)) = (points.first(), points.last()) else {
            continue;
        };
        edge["layout"] = json!({
            "sections": [{
                "startPoint": point(*first),
                "bendPoints": points[1..points.len() - 1].iter().copied().map(point).collect::<Vec<_>>(),
                "endPoint": point(*last),
            }],
        });
    }
}

/// An interconnection view's connectors run between ports, which sit at anchors relative to
/// their part: route again each connector whose ports' parts moved.
fn reroute_connectors(
    draw_input: &mut Value,
    boxes: &BTreeMap<String, Rect>,
    parents: &HashMap<String, String>,
    moved: &[String],
) {
    let mut ports = HashMap::<String, (String, (f64, f64))>::new();
    for node in as_array(field(field(draw_input, "interconnectionLayout"), "nodes")) {
        let owner = as_string(field(node, "id"), "");
        for (port, anchor) in field(node, "portAnchors").as_object().into_iter().flatten() {
            let point = |key: &str| field(anchor, key).as_f64().unwrap_or(0.0);
            ports.insert(port.clone(), (owner.clone(), (point("x"), point("y"))));
        }
    }
    let ancestors = |id: &str| {
        std::iter::successors(parents.get(id).cloned(), |id| parents.get(id).cloned())
            .collect::<Vec<_>>()
    };
    let Some(edges) = draw_input
        .pointer_mut("/interconnectionLayout/edges")
        .and_then(Value::as_array_mut)
    else {
        return;
    };
    for edge in edges {
        let end = |key: &str| ports.get(&as_string(field(edge, key), "")).cloned();
        let (Some((source, from)), Some((target, to))) = (end("sourcePortId"), end("targetPortId"))
        else {
            continue;
        };
        if !(moved.contains(&source) || moved.contains(&target)) {
            continue;
        }
        let (Some(&source_box), Some(&target_box)) = (boxes.get(&source), boxes.get(&target)) else {
            continue;
        };
        let at = |(x, y, ..): Rect, (dx, dy): (f64, f64)| (x + dx, y + dy, 0.0, 0.0);
        let (from, to) = (at(source_box, from), at(target_box, to));
        // A connector may cross the parts it connects and their containers; it avoids the rest.
        let around = [
            vec![source.clone(), target.clone()],
            ancestors(&source),
            ancestors(&target),
        ]
        .concat();
        let obstacles = boxes
            .iter()
            .filter(|(id, _)| !around.contains(id))
            .map(|(_, rect)| *rect)
            .collect::<Vec<_>>();
        let borders = around
            .iter()
            .filter_map(|id| boxes.get(id).map(|rect| (*rect, 0.0)))
            .collect::<Vec<_>>();
        let points = ortho_route::route_across(from, to, &obstacles, &borders, ROUTE_CLEARANCE)
            .unwrap_or_else(|| vec![(from.0, from.1), (to.0, to.1)]);
        edge["routePoints"] = json!(points
            .iter()
            .map(|(x, y)| json!({ "x": x, "y": y }))
            .collect::<Vec<_>>());
    }
}
