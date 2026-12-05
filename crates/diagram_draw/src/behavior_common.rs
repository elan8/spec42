//! Port of the drawing-relevant half of `views/behavior-common.ts`, shared by `action_flow.rs`,
//! `state_transition.rs`, and (for `PreparedView`/`PreparedNode`/`PreparedEdge` only) `sequence.rs`.
//! Layout (`buildBehaviorElkGraphInput`/`layoutBehaviorGraph`) lives in the crate's private
//! `layout` module.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

use crate::svg::format_number as n;
use crate::types::{EdgeSection, Point};

#[derive(Debug, Deserialize)]
pub struct PreparedNode {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub attributes: BTreeMap<String, Value>,
}

#[derive(Debug, Deserialize)]
pub struct PreparedEdge {
    pub id: String,
    pub source: String,
    pub target: String,
    pub label: String,
    #[serde(rename = "edgeKind", default)]
    pub edge_kind: Option<String>,
    #[serde(default)]
    pub attributes: BTreeMap<String, Value>,
}

#[derive(Debug, Deserialize)]
pub struct PreparedView {
    pub title: String,
    pub view: String,
    pub nodes: Vec<PreparedNode>,
    pub edges: Vec<PreparedEdge>,
    #[serde(default)]
    pub meta: Value,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct LaidOutRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Deserialize)]
pub struct ElkLabelBox {
    #[allow(dead_code)]
    pub id: String,
    #[allow(dead_code)]
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Deserialize)]
pub struct BehaviorLayoutResult {
    pub positions: BTreeMap<String, LaidOutRect>,
    #[serde(rename = "edgeSectionsById", default)]
    pub edge_sections_by_id: BTreeMap<String, Vec<EdgeSection>>,
    #[serde(rename = "edgeLabelsById", default)]
    pub edge_labels_by_id: BTreeMap<String, Vec<ElkLabelBox>>,
    /// Edges that run into a line shared with other edges of the same label and target; the
    /// label is written once, on the edge of the group that is not listed here.
    #[serde(rename = "sharedLabelEdgeIds", default)]
    pub shared_label_edge_ids: std::collections::BTreeSet<String>,
}

/// The prepared view and the id-keyed layout lookups the action-flow and state-transition
/// drawing reads, derived from a laid-out scene: the scene is the one source of their geometry.
pub(crate) fn behavior_parts(
    scene: &crate::types::LaidOutScene,
) -> (PreparedView, BehaviorLayoutResult) {
    let prepared = PreparedView {
        title: scene.title.clone(),
        view: scene.view.clone(),
        nodes: scene
            .nodes
            .iter()
            .map(|node| PreparedNode {
                id: node.id.clone(),
                label: node.label.clone(),
                kind: node.kind.clone(),
                attributes: node.attributes.clone(),
            })
            .collect(),
        edges: scene
            .edges
            .iter()
            .map(|edge| PreparedEdge {
                id: edge.id.clone(),
                source: edge.source.clone(),
                target: edge.target.clone(),
                label: edge.label.clone(),
                edge_kind: edge.edge_kind.clone(),
                attributes: edge.attributes.clone(),
            })
            .collect(),
        meta: scene.meta.clone(),
    };
    let layout = BehaviorLayoutResult {
        positions: scene
            .nodes
            .iter()
            .map(|node| {
                (
                    node.id.clone(),
                    LaidOutRect {
                        x: node.x,
                        y: node.y,
                        width: node.width,
                        height: node.height,
                    },
                )
            })
            .collect(),
        edge_sections_by_id: scene
            .edges
            .iter()
            .filter_map(|edge| {
                let sections = &edge.layout.as_ref()?.sections;
                (!sections.is_empty()).then(|| (edge.id.clone(), sections.clone()))
            })
            .collect(),
        edge_labels_by_id: scene
            .edges
            .iter()
            .filter_map(|edge| {
                let labels = &edge.layout.as_ref()?.labels;
                (!labels.is_empty()).then(|| {
                    let boxes = labels
                        .iter()
                        .map(|label| ElkLabelBox {
                            id: String::new(),
                            text: String::new(),
                            x: label.x,
                            y: label.y,
                            width: label.width,
                            height: label.height,
                        })
                        .collect();
                    (edge.id.clone(), boxes)
                })
            })
            .collect(),
        shared_label_edge_ids: scene
            .edges
            .iter()
            .filter(|edge| edge.label_shared)
            .map(|edge| edge.id.clone())
            .collect(),
    };
    (prepared, layout)
}

impl BehaviorLayoutResult {
    pub(crate) fn occupied_edge_labels(&self) -> Vec<LaidOutRect> {
        self.edge_labels_by_id
            .values()
            .filter_map(|labels| labels.first())
            .map(|label| LaidOutRect {
                x: label.x,
                y: label.y,
                width: label.width,
                height: label.height,
            })
            .collect()
    }
}

/// Port of `nodeKind`: `String(node.kind || "action").toLowerCase()`.
pub fn node_kind(node: &PreparedNode) -> String {
    if node.kind.is_empty() {
        "action".to_string()
    } else {
        node.kind.to_lowercase()
    }
}

pub(crate) fn section_points(section: &EdgeSection) -> Vec<Point> {
    let mut points = Vec::new();
    if let Some(start) = section.start_point {
        points.push(start);
    }
    points.extend(section.bend_points.iter().copied());
    if let Some(end) = section.end_point {
        points.push(end);
    }
    points
}

/// The extent of what a laid-out behaviour graph draws: its nodes, its routed edges and their
/// labels. `{min_x, min_y, max_x, max_y}`; zero when nothing is laid out.
pub fn content_extent(layout: &BehaviorLayoutResult) -> (f64, f64, f64, f64) {
    let mut extent: Option<(f64, f64, f64, f64)> = None;
    let mut include = |x: f64, y: f64| {
        extent = Some(match extent {
            Some(extent) => (
                extent.0.min(x),
                extent.1.min(y),
                extent.2.max(x),
                extent.3.max(y),
            ),
            None => (x, y, x, y),
        });
    };
    for rect in layout.positions.values() {
        include(rect.x, rect.y);
        include(rect.x + rect.width, rect.y + rect.height);
    }
    for point in layout
        .edge_sections_by_id
        .values()
        .flatten()
        .flat_map(section_points)
    {
        include(point.x, point.y);
    }
    for label in layout.edge_labels_by_id.values().flatten() {
        include(label.x, label.y);
        include(label.x + label.width, label.y + label.height);
    }
    extent.unwrap_or_default()
}

// Kept as a public re-export for callers of the original behavior helper.
pub use crate::view_frame::view_frame;

/// Port of `pathFromSections`.
pub fn path_from_sections(sections: Option<&[EdgeSection]>) -> Option<String> {
    let sections = sections?;
    if sections.is_empty() {
        return None;
    }
    let mut parts = Vec::new();
    for section in sections {
        let (Some(start), Some(end)) = (section.start_point, section.end_point) else {
            continue;
        };
        parts.push(format!("M{},{}", n(start.x), n(start.y)));
        for point in &section.bend_points {
            parts.push(format!("L{},{}", n(point.x), n(point.y)));
        }
        parts.push(format!("L{},{}", n(end.x), n(end.y)));
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" "))
    }
}

pub struct FallbackPath {
    pub path: String,
    pub label_x: f64,
    pub label_y: f64,
}

/// Port of `buildSelfLoopPath`.
pub fn build_self_loop_path(node: &LaidOutRect) -> FallbackPath {
    let start_x = node.x + node.width;
    let start_y = node.y + node.height / 2.0 - 8.0;
    let loop_radius = 28.0;
    FallbackPath {
        path: format!(
            "M{},{} C{},{} {},{} {},{}",
            n(start_x),
            n(start_y),
            n(start_x + loop_radius),
            n(start_y - loop_radius),
            n(start_x + loop_radius),
            n(start_y + loop_radius),
            n(start_x),
            n(start_y + 18.0)
        ),
        label_x: start_x + loop_radius + 8.0,
        label_y: start_y,
    }
}

/// Port of `fallbackEdgePath`.
pub fn fallback_edge_path(
    source: &LaidOutRect,
    target: &LaidOutRect,
    horizontal: bool,
) -> FallbackPath {
    if source.x == target.x
        && source.y == target.y
        && source.width == target.width
        && source.height == target.height
    {
        return build_self_loop_path(source);
    }
    if horizontal {
        let start_x = source.x + source.width;
        let start_y = source.y + source.height / 2.0;
        let end_x = target.x;
        let end_y = target.y + target.height / 2.0;
        let mid_x = (start_x + end_x) / 2.0;
        return FallbackPath {
            path: format!(
                "M{},{} L{},{} L{},{} L{},{}",
                n(start_x),
                n(start_y),
                n(mid_x),
                n(start_y),
                n(mid_x),
                n(end_y),
                n(end_x),
                n(end_y)
            ),
            label_x: mid_x,
            label_y: (start_y + end_y) / 2.0 - 6.0,
        };
    }
    let start_x = source.x + source.width / 2.0;
    let start_y = source.y + source.height;
    let end_x = target.x + target.width / 2.0;
    let end_y = target.y;
    let mid_y = (start_y + end_y) / 2.0;
    FallbackPath {
        path: format!(
            "M{},{} L{},{} L{},{} L{},{}",
            n(start_x),
            n(start_y),
            n(start_x),
            n(mid_y),
            n(end_x),
            n(mid_y),
            n(end_x),
            n(end_y)
        ),
        label_x: (start_x + end_x) / 2.0,
        label_y: mid_y - 6.0,
    }
}

/// Port of `truncateLabel`. JS `String.length`/`slice` are UTF-16 code units, not Unicode scalar
/// values -- match with `encode_utf16` rather than `chars()` (unlike General View's
/// `truncate_to_chars`, which never needed non-BMP parity).
pub fn truncate_label(text: &str, max: usize) -> String {
    let trimmed = text.trim();
    let units: Vec<u16> = trimmed.encode_utf16().collect();
    if units.len() > max {
        let truncated = String::from_utf16_lossy(&units[..max.saturating_sub(2)]);
        format!("{truncated}..")
    } else {
        trimmed.to_string()
    }
}

fn ranked_edge_label_positions(sections: Option<&[EdgeSection]>) -> Vec<(f64, f64)> {
    let mut runs = Vec::new();
    for section in sections.into_iter().flatten() {
        if section.start_point.is_none() || section.end_point.is_none() {
            continue;
        }
        for pair in section_points(section).windows(2) {
            let (start, end) = (pair[0], pair[1]);
            let (dx, dy) = (end.x - start.x, end.y - start.y);
            let length = dx.hypot(dy);
            if length > 0.0 {
                runs.push((
                    dy.abs() < 1e-6 && length >= 24.0,
                    length,
                    ((start.x + end.x) / 2.0, (start.y + end.y) / 2.0 - 6.0),
                ));
            }
        }
    }
    // Stable sorting keeps the authored route's first run on a tie.
    runs.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.total_cmp(&a.1)));
    runs.into_iter().map(|(_, _, position)| position).collect()
}

/// The position beside the preferred run of a routed behavior edge.
pub fn edge_label_position_from_sections(sections: Option<&[EdgeSection]>) -> Option<(f64, f64)> {
    ranked_edge_label_positions(sections).into_iter().next()
}

/// Place a behavior label for which layout supplied only the route. Try the preferred run first,
/// then other runs when its midpoint is occupied by an existing label.
pub(crate) fn place_unpositioned_edge_label(
    sections: Option<&[EdgeSection]>,
    fallback: &FallbackPath,
    text: &str,
    occupied: &mut Vec<LaidOutRect>,
) -> (f64, f64) {
    const GAP: f64 = 2.0;
    let width = (text.encode_utf16().count() as f64 * 6.0 + 10.0).max(42.0);
    let bounds = |(x, y)| LaidOutRect {
        x: x - width / 2.0,
        y: y - 10.0,
        width,
        height: 18.0,
    };
    let overlaps = |a: LaidOutRect, b: LaidOutRect| {
        a.x < b.x + b.width + GAP
            && b.x < a.x + a.width + GAP
            && a.y < b.y + b.height + GAP
            && b.y < a.y + a.height + GAP
    };
    let positions = ranked_edge_label_positions(sections);
    let mut label = positions
        .iter()
        .copied()
        .map(bounds)
        .find(|&rect| !occupied.iter().any(|&other| overlaps(rect, other)))
        .unwrap_or_else(|| {
            bounds(
                positions
                    .first()
                    .copied()
                    .unwrap_or((fallback.label_x, fallback.label_y)),
            )
        });
    // If every routed midpoint is occupied, move just far enough above the obstructing label.
    while let Some(blocker) = occupied.iter().find(|&&other| overlaps(label, other)) {
        label.y = blocker.y - label.height - GAP;
    }
    occupied.push(label);
    (label.x + label.width / 2.0, label.y + 10.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routed_label_prefers_the_long_run_and_avoids_an_occupied_midpoint() {
        let section: EdgeSection = serde_json::from_value(serde_json::json!({
            "startPoint": { "x": 746, "y": 189 },
            "bendPoints": [
                { "x": 746, "y": 99 },
                { "x": 218, "y": 99 },
                { "x": 218, "y": 108 }
            ],
            "endPoint": { "x": 200, "y": 108 }
        }))
        .unwrap();
        let sections = Some(std::slice::from_ref(&section));
        let fallback = FallbackPath {
            path: String::new(),
            label_x: 0.0,
            label_y: 0.0,
        };
        let mut occupied = Vec::new();
        assert_eq!(
            place_unpositioned_edge_label(sections, &fallback, "Fault", &mut occupied),
            (482.0, 93.0)
        );
        assert_eq!(
            place_unpositioned_edge_label(sections, &fallback, "Reset", &mut occupied),
            (746.0, 138.0)
        );
    }
}
