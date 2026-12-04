//! Positions a reader chose for nodes of a laid-out scene.
//!
//! Layout places every node; a reader may then move some. A moved node keeps its saved position
//! relative to the node it is drawn inside (the canvas for a top-level node), so moving a
//! container keeps the arrangement of what it holds. Nodes no one moved keep the layout's
//! place, so an element added to the model is still placed automatically. Only the lines that
//! touch a moved node are routed again.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::ortho_route::{self, Rect};
use crate::types::{EdgeLayout, EdgeSection, LaidOutScene, Point};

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

/// Apply `positions`, keyed by node id, to a laid-out scene in place.
pub fn apply_manual_positions(
    scene: &mut LaidOutScene,
    positions: &HashMap<String, ManualPosition>,
) {
    if positions.is_empty() {
        return;
    }
    let parents = parents(scene);
    let mut boxes = scene
        .nodes
        .iter()
        .map(|node| (node.id.clone(), (node.x, node.y, node.width, node.height)))
        .collect::<BTreeMap<_, _>>();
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
        let (Some(position), Some(current)) = (positions.get(&id), boxes.get(&id).copied()) else {
            continue;
        };
        let origin = parents
            .get(&id)
            .and_then(|parent| boxes.get(parent))
            .map_or((0.0, 0.0), |parent| (parent.0, parent.1));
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
        let (Some(kids), Some(mut rect)) = (children.get(id), boxes.get(id).copied()) else {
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
    for node in &mut scene.nodes {
        if let Some(&(x, y, width, height)) = boxes.get(&node.id) {
            (node.x, node.y, node.width, node.height) = (x, y, width, height);
        }
    }
    reroute(scene, &boxes, &parents, &moved);
}

/// Every laid-out node's frame, keyed by node id.
pub fn node_frames(scene: &LaidOutScene) -> BTreeMap<String, NodeFrame> {
    scene
        .nodes
        .iter()
        .map(|node| {
            (
                node.id.clone(),
                NodeFrame {
                    x: node.x,
                    y: node.y,
                    width: node.width,
                    height: node.height,
                    parent: node.parent.clone(),
                },
            )
        })
        .collect()
}

fn parents(scene: &LaidOutScene) -> HashMap<String, String> {
    scene
        .nodes
        .iter()
        .filter_map(|node| Some((node.id.clone(), node.parent.clone()?)))
        .collect()
}

/// Route again every line that touches a moved node.
fn reroute(
    scene: &mut LaidOutScene,
    boxes: &BTreeMap<String, Rect>,
    parents: &HashMap<String, String>,
    moved: &[String],
) {
    let ancestors = |id: &str| {
        std::iter::successors(parents.get(id).cloned(), |id| parents.get(id).cloned())
            .collect::<Vec<_>>()
    };
    for edge in &mut scene.edges {
        let (source, target) = (&edge.source, &edge.target);
        if !(moved.contains(source) || moved.contains(target)) {
            continue;
        }
        let (Some(&from), Some(&to)) = (boxes.get(source), boxes.get(target)) else {
            continue;
        };
        // The containers of either end may be crossed; every other box is avoided.
        let around = [ancestors(source), ancestors(target)].concat();
        let obstacles = boxes
            .iter()
            .filter(|(id, _)| *id != source && *id != target && !around.contains(id))
            .map(|(_, rect)| *rect)
            .collect::<Vec<_>>();
        let borders = around
            .iter()
            .filter_map(|id| boxes.get(id).map(|rect| (*rect, 0.0)))
            .collect::<Vec<_>>();
        let points = ortho_route::route_across(from, to, &obstacles, &borders, ROUTE_CLEARANCE)
            .unwrap_or_else(|| ortho_route::direct(from, to));
        let point = |(x, y): (f64, f64)| Point { x, y };
        let (Some(&first), Some(&last)) = (points.first(), points.last()) else {
            continue;
        };
        edge.layout = Some(EdgeLayout {
            sections: vec![EdgeSection {
                start_point: Some(point(first)),
                bend_points: points[1..points.len() - 1]
                    .iter()
                    .copied()
                    .map(point)
                    .collect(),
                end_point: Some(point(last)),
            }],
            ..EdgeLayout::default()
        });
    }
}
