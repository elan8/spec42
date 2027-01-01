//! Positions a reader chose for nodes of a laid-out scene.
//!
//! Layout places every node; a reader may then move some. A moved node keeps its saved position
//! relative to the node it is drawn inside (the canvas for a top-level node), so moving a
//! container keeps the arrangement of what it holds. Nodes no one moved keep the layout's
//! place, so an element added to the model is still placed automatically; one that a placed node
//! would cover gives way to it. Only the lines that touch a moved node are routed again.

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

/// Room kept between a placed node and the nodes that give way to it.
const GIVE_WAY_GAP: f64 = 24.0;

/// Whether two boxes share some area; boxes that only touch do not.
fn overlap(a: Rect, b: Rect) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

/// The nearest place to the right of or below `rect` where it is clear of `others`.
fn clear_place(rect: Rect, others: &[Rect]) -> (f64, f64) {
    let grown = |other: &Rect| {
        (
            other.0 - GIVE_WAY_GAP,
            other.1 - GIVE_WAY_GAP,
            other.2 + 2.0 * GIVE_WAY_GAP,
            other.3 + 2.0 * GIVE_WAY_GAP,
        )
    };
    let blocked = others.iter().map(grown).collect::<Vec<_>>();
    let xs = std::iter::once(rect.0)
        .chain(blocked.iter().map(|b| b.0 + b.2))
        .filter(|x| *x >= rect.0)
        .collect::<Vec<_>>();
    let ys = std::iter::once(rect.1)
        .chain(blocked.iter().map(|b| b.1 + b.3))
        .filter(|y| *y >= rect.1)
        .collect::<Vec<_>>();
    // Right of every other box is always clear, so there is a place.
    xs.iter()
        .flat_map(|x| ys.iter().map(move |y| (*x, *y)))
        .filter(|(x, y)| {
            !blocked
                .iter()
                .any(|b| overlap((*x, *y, rect.2, rect.3), *b))
        })
        .min_by(|a, b| {
            let distance = |p: &(f64, f64)| (p.0 - rect.0) + (p.1 - rect.1);
            distance(a)
                .total_cmp(&distance(b))
                .then(a.1.total_cmp(&b.1))
        })
        .unwrap_or((rect.0, rect.1))
}

/// What a node no one placed gives way to, in the order the passes run.
#[derive(Clone, Copy)]
enum GiveWay {
    ToPlaced,
    ToGrown,
    GrownToGrown,
}

/// Apply `positions`, keyed by node id, to a laid-out scene in place. A node no one placed gives
/// way to a placed one it would overlap. Returns the pairs of placed nodes that overlap each
/// other, which stay where they were put.
pub fn apply_manual_positions(
    scene: &mut LaidOutScene,
    positions: &HashMap<String, ManualPosition>,
) -> Vec<(String, String)> {
    if positions.is_empty() {
        return Vec::new();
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
    // Bottom-up, so a container holds what moved inside it, growing right and down. The nodes
    // inside a container make room for each other first, when their own sizes are final.
    let mut overlaps = Vec::new();
    let laid_out_size = scene
        .nodes
        .iter()
        .map(|node| (node.id.as_str(), (node.width, node.height)))
        .collect::<HashMap<_, _>>();
    let mut make_room =
        |siblings: &[String], boxes: &mut BTreeMap<String, Rect>, moved: &mut Vec<String>| {
            let placed = |id: &String| positions.contains_key(id);
            for (index, first) in siblings.iter().enumerate().filter(|(_, id)| placed(id)) {
                for second in siblings[index + 1..].iter().filter(|id| placed(id)) {
                    if overlap(boxes[first], boxes[second]) {
                        overlaps.push((first.clone(), second.clone()));
                    }
                }
            }
            // First the nodes a placed one covers, then those a container grew over, and last
            // the containers that grew over each other.
            for pass in [GiveWay::ToPlaced, GiveWay::ToGrown, GiveWay::GrownToGrown] {
                for id in siblings.iter().filter(|id| !placed(id)) {
                    let grew = |id: &String| {
                        let (_, _, width, height) = boxes[id];
                        laid_out_size.get(id.as_str()) != Some(&(width, height))
                    };
                    // Of two containers that grew, the one further right and down gives way.
                    let after = |other: &String| {
                        let corner = |id: &String| boxes[id].0 + boxes[id].1;
                        (corner(other), other) < (corner(id), id)
                    };
                    let covered = siblings.iter().any(|other| {
                        other != id
                            && match pass {
                                GiveWay::ToPlaced => placed(other),
                                GiveWay::ToGrown => grew(other) && !grew(id),
                                GiveWay::GrownToGrown => grew(other) && grew(id) && after(other),
                            }
                            && overlap(boxes[id], boxes[other])
                    });
                    if !covered {
                        continue;
                    }
                    let others = siblings
                        .iter()
                        .filter(|other| *other != id)
                        .map(|other| boxes[other])
                        .collect::<Vec<_>>();
                    let current = boxes[id];
                    let (x, y) = clear_place(current, &others);
                    let mut subtree = vec![id.clone()];
                    while let Some(node) = subtree.pop() {
                        if let Some(rect) = boxes.get_mut(&node) {
                            rect.0 += x - current.0;
                            rect.1 += y - current.1;
                        }
                        subtree.extend(children.get(&node).into_iter().flatten().cloned());
                        moved.push(node);
                    }
                }
            }
        };
    for id in order.iter().rev() {
        if let Some(kids) = children.get(id) {
            make_room(kids, &mut boxes, &mut moved);
        }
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
    let roots = boxes
        .keys()
        .filter(|id| !parents.contains_key(*id))
        .cloned()
        .collect::<Vec<_>>();
    make_room(&roots, &mut boxes, &mut moved);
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
    overlaps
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn scene(nodes: &[(&str, Option<&str>, Rect)]) -> LaidOutScene {
        serde_json::from_value(json!({
            "title": "", "view": "general-view", "meta": {}, "edges": [],
            "nodes": nodes.iter().map(|(id, parent, (x, y, width, height))| json!({
                "id": id, "label": id, "kind": "part", "attributes": {}, "parent": parent,
                "x": x, "y": y, "width": width, "height": height,
            })).collect::<Vec<_>>(),
        }))
        .expect("scene")
    }

    fn place(scene: &mut LaidOutScene, at: &[(&str, f64, f64)]) -> Vec<(String, String)> {
        let positions = at
            .iter()
            .map(|&(id, x, y)| (id.to_owned(), ManualPosition { x, y }))
            .collect();
        apply_manual_positions(scene, &positions)
    }

    fn rect(scene: &LaidOutScene, id: &str) -> Rect {
        let node = scene.nodes.iter().find(|node| node.id == id).unwrap();
        (node.x, node.y, node.width, node.height)
    }

    #[test]
    fn a_node_no_one_placed_gives_way_to_a_placed_one() {
        let mut scene = scene(&[
            ("a", None, (0.0, 0.0, 100.0, 50.0)),
            ("b", None, (200.0, 0.0, 100.0, 50.0)),
            ("c", None, (400.0, 0.0, 100.0, 50.0)),
        ]);
        assert!(place(&mut scene, &[("a", 210.0, 10.0)]).is_empty());
        assert_eq!(rect(&scene, "a"), (210.0, 10.0, 100.0, 50.0));
        assert_eq!(rect(&scene, "c"), (400.0, 0.0, 100.0, 50.0));
        // Below `a` is nearer than right of `c`.
        assert_eq!(rect(&scene, "b"), (200.0, 60.0 + GIVE_WAY_GAP, 100.0, 50.0));
    }

    #[test]
    fn placed_nodes_that_cover_each_other_stay_and_are_reported() {
        let mut scene = scene(&[
            ("a", None, (0.0, 0.0, 100.0, 50.0)),
            ("b", None, (200.0, 0.0, 100.0, 50.0)),
            ("c", None, (400.0, 0.0, 100.0, 50.0)),
        ]);
        let overlaps = place(
            &mut scene,
            &[("a", 0.0, 0.0), ("b", 50.0, 20.0), ("c", 100.0, 70.0)],
        );
        // `c` only touches `b`.
        assert_eq!(overlaps, [("a".to_owned(), "b".to_owned())]);
        assert_eq!(rect(&scene, "b"), (50.0, 20.0, 100.0, 50.0));
    }

    #[test]
    fn a_container_that_grows_pushes_its_neighbour_with_what_it_holds() {
        let mut scene = scene(&[
            ("box", None, (0.0, 0.0, 200.0, 100.0)),
            ("kid", Some("box"), (20.0, 40.0, 60.0, 40.0)),
            ("next", None, (240.0, 0.0, 100.0, 100.0)),
            ("inner", Some("next"), (260.0, 40.0, 40.0, 40.0)),
        ]);
        place(&mut scene, &[("kid", 300.0, 40.0)]);
        let grown = rect(&scene, "box");
        let next = rect(&scene, "next");
        assert!(grown.2 >= 360.0);
        assert!(!overlap(grown, next), "{grown:?} {next:?}");
        let inner = rect(&scene, "inner");
        assert_eq!((inner.0 - next.0, inner.1 - next.1), (20.0, 40.0));
    }

    #[test]
    fn two_containers_that_both_grow_do_not_cover_each_other() {
        let mut scene = scene(&[
            ("left", None, (0.0, 0.0, 200.0, 100.0)),
            ("a", Some("left"), (20.0, 40.0, 60.0, 40.0)),
            ("right", None, (240.0, 0.0, 200.0, 100.0)),
            ("b", Some("right"), (260.0, 40.0, 60.0, 40.0)),
        ]);
        let overlaps = place(&mut scene, &[("a", 300.0, 40.0), ("b", 300.0, 40.0)]);
        assert!(overlaps.is_empty());
        let (left, right) = (rect(&scene, "left"), rect(&scene, "right"));
        assert!(!overlap(left, right), "{left:?} {right:?}");
        assert_eq!((left.0, left.1), (0.0, 0.0));
        let b = rect(&scene, "b");
        assert_eq!((b.0 - right.0, b.1 - right.1), (300.0, 40.0));
    }
}
