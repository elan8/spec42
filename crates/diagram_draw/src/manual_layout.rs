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
    /// The drawn node's id, as the drawing's `data-node-id` carries it.
    pub id: String,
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
/// Half the side of a port's square: a connector ends this far outside its part.
const PORT_HALF_SIZE: f64 = 5.0;
/// How far a re-routed connector runs straight out of a port before it turns, beyond the
/// clearance kept from its part.
const PORT_STUB: f64 = 20.0;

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
    // Where layout started each container's content, relative to the container. A moved child is
    // kept at or past it, so a container only ever grows right and down: its top-left corner, which
    // the saved positions of what it holds are relative to, stays put.
    let mut content = BTreeMap::<String, (f64, f64)>::new();
    for (child, parent) in &parents {
        if let (Some(child), Some(parent_box)) = (boxes.get(child), boxes.get(parent)) {
            let start = content
                .entry(parent.clone())
                .or_insert((f64::INFINITY, f64::INFINITY));
            *start = (
                start.0.min(child.0 - parent_box.0),
                start.1.min(child.1 - parent_box.1),
            );
        }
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
        let parent = parents.get(&id);
        let origin = parent
            .and_then(|parent| boxes.get(parent))
            .map_or((0.0, 0.0), |parent| (parent.0, parent.1));
        let start = parent
            .and_then(|parent| content.get(parent))
            .copied()
            .unwrap_or((f64::NEG_INFINITY, f64::NEG_INFINITY));
        let delta = (
            origin.0 + position.x.max(start.0) - current.0,
            origin.1 + position.y.max(start.1) - current.1,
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
    // Bottom-up, so a container holds what moved inside it, growing right and down.
    for id in order.iter().rev() {
        let (Some(kids), Some(mut rect)) = (children.get(id), boxes.get(id).copied()) else {
            continue;
        };
        for kid in kids {
            if let Some(&(x, y, width, height)) = boxes.get(kid) {
                rect.2 = rect.2.max(x + width + CONTAINER_PADDING - rect.0);
                rect.3 = rect.3.max(y + height + CONTAINER_PADDING - rect.1);
            }
        }
        if boxes.get(id) != Some(&rect) {
            moved.push(id.clone());
            boxes.insert(id.clone(), rect);
        }
    }
    // A grown part keeps its east and south ports, and their labels, on its sides.
    for port in &mut scene.ports {
        let (Some(node), Some(anchor)) = (
            scene.nodes.iter().find(|node| node.id == port.node),
            port.anchor.as_mut(),
        ) else {
            continue;
        };
        let Some(&(_, _, width, height)) = boxes.get(&port.node) else {
            continue;
        };
        let (dx, dy) = match anchor.side.as_str() {
            "EAST" => (width - node.width, 0.0),
            "SOUTH" => (0.0, height - node.height),
            _ => (0.0, 0.0),
        };
        anchor.x += dx;
        anchor.y += dy;
        if let Some(label) = anchor.label.as_mut() {
            label.x += dx;
            label.y += dy;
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
                    id: node.id.clone(),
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

/// Route again every line that touches a moved node. A connector between ports leaves each port
/// straight out of its side, or into its part when the other end lies inside that part, and runs
/// around the other parts in between; any other line runs between node boxes.
fn reroute(
    scene: &mut LaidOutScene,
    boxes: &BTreeMap<String, Rect>,
    parents: &HashMap<String, String>,
    moved: &[String],
) {
    // Bounded, so a cycle of parents cannot run on.
    let ancestors = |id: &str| {
        std::iter::successors(parents.get(id).cloned(), |id| parents.get(id).cloned())
            .take(parents.len())
            .collect::<Vec<_>>()
    };
    let ports = scene
        .ports
        .iter()
        .filter_map(|port| {
            Some((
                port.id.as_str(),
                (port.node.as_str(), port.anchor.as_ref()?),
            ))
        })
        .collect::<HashMap<_, _>>();
    // A port end: its node, the centre of its square, and the direction its side faces.
    let port = |edge: &crate::types::LaidOutEdge, key: &str| {
        let (node, anchor) = ports.get(crate::types::attr_str(&edge.attributes, key)?.as_str())?;
        let &(x, y, ..) = boxes.get(*node)?;
        let facing = match anchor.side.as_str() {
            "WEST" => (-1.0, 0.0),
            "EAST" => (1.0, 0.0),
            "NORTH" => (0.0, -1.0),
            _ => (0.0, 1.0),
        };
        Some(((*node).to_owned(), (x + anchor.x, y + anchor.y), facing))
    };
    for edge in &mut scene.edges {
        let ports = port(edge, "sourcePortId").zip(port(edge, "targetPortId"));
        let (source, target) = match &ports {
            Some(((source, ..), (target, ..))) => (source.clone(), target.clone()),
            None => (edge.source.clone(), edge.target.clone()),
        };
        if !(moved.contains(&source) || moved.contains(&target)) {
            continue;
        }
        let (source_ancestors, target_ancestors) = (ancestors(&source), ancestors(&target));
        // Containers of either end may be crossed. A port connector avoids its own parts too,
        // unless one holds the other end; a line between boxes may cross its ends.
        let mut crossable = [source_ancestors.clone(), target_ancestors.clone()].concat();
        if ports.is_none() {
            crossable.extend([source.clone(), target.clone()]);
        }
        let obstacles = boxes
            .iter()
            .filter(|(id, _)| !crossable.contains(id))
            .map(|(_, rect)| *rect)
            .collect::<Vec<_>>();
        let borders = crossable
            .iter()
            .filter(|id| **id != source && **id != target)
            .filter_map(|id| boxes.get(id).map(|rect| (*rect, 0.0)))
            .collect::<Vec<_>>();
        let route = |from: Rect, to: Rect| {
            ortho_route::route_across(from, to, &obstacles, &borders, ROUTE_CLEARANCE)
                .unwrap_or_else(|| ortho_route::direct(from, to))
        };
        let point = |(x, y): (f64, f64)| Point { x, y };
        match ports {
            Some(((_, source_centre, source_facing), (_, target_centre, target_facing))) => {
                // The end on the side of the port's square the line leaves by, and the turn straight
                // out from it: inward when the other end lies inside the port's part.
                let stub = |centre: (f64, f64), facing: (f64, f64), inward: bool| {
                    let sign = if inward { -1.0 } else { 1.0 };
                    let (dx, dy) = (facing.0 * sign, facing.1 * sign);
                    // On the outer side either way, as layout ends connectors on ports.
                    let side = (
                        centre.0 + facing.0 * PORT_HALF_SIZE,
                        centre.1 + facing.1 * PORT_HALF_SIZE,
                    );
                    (side, (side.0 + dx * PORT_STUB, side.1 + dy * PORT_STUB))
                };
                let (source_side, source_turn) = stub(
                    source_centre,
                    source_facing,
                    target_ancestors.contains(&source),
                );
                let (target_side, target_turn) = stub(
                    target_centre,
                    target_facing,
                    source_ancestors.contains(&target),
                );
                let at = |(x, y): (f64, f64)| (x, y, 0.0, 0.0);
                edge.route = std::iter::once(source_side)
                    .chain(route(at(source_turn), at(target_turn)))
                    .chain(std::iter::once(target_side))
                    .map(point)
                    .collect();
            }
            None => {
                let (Some(&from), Some(&to)) = (boxes.get(&source), boxes.get(&target)) else {
                    continue;
                };
                let points = route(from, to);
                let (Some(&first), Some(&last)) = (points.first(), points.last()) else {
                    continue;
                };
                // The label boxes layout reserved move with the line, centred on its middle run.
                let middle = points.len() / 2;
                let centre = (
                    (points[middle.saturating_sub(1)].0 + points[middle].0) / 2.0,
                    (points[middle.saturating_sub(1)].1 + points[middle].1) / 2.0,
                );
                let labels = edge
                    .layout
                    .take()
                    .map(|layout| layout.labels)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|label| crate::types::EdgeLabelBox {
                        x: centre.0 - label.width / 2.0,
                        y: centre.1 - label.height / 2.0,
                        ..label
                    })
                    .collect();
                // A line layout gave a route is drawn from that route.
                if !edge.route.is_empty() {
                    edge.route = points.iter().copied().map(point).collect();
                }
                edge.layout = Some(EdgeLayout {
                    labels,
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
    }
}
