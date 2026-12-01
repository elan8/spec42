//! Port of `drawInterconnectionContainers`, `shouldDrawIbdViewFrame`, and `drawIbdViewFrame` in
//! `render/drawing.ts`. Note these use plain attributes (`.attr("stroke", ...)`) for styling,
//! unlike `drawGeneralPackageContainers`' `.style(...)` calls -- a real difference in the
//! original, not an inconsistency to "fix".

use std::collections::HashSet;

use crate::svg::Element;
use crate::theme::Theme;
use crate::types::{InterconnectionLayoutContainerDto, LaidOutNode};

/// Port of `drawInterconnectionContainers`: the containers the layout pass produced.
pub fn draw_interconnection_containers(
    nodes: &[LaidOutNode],
    theme: &Theme,
    layout_containers: &[InterconnectionLayoutContainerDto],
) -> Option<Element> {
    if !layout_containers.is_empty() {
        let node_ids: HashSet<&str> = nodes.iter().map(|node| node.id.as_str()).collect();
        let mut layer = Element::new("g").attr("class", "ibd-containers");
        let mut any = false;
        for container in layout_containers {
            // Layout also records container nodes here for routing and bounds. The node
            // layer owns their frame and label; only separate grouping frames belong here.
            if node_ids.contains(container.id.as_str()) {
                continue;
            }
            any = true;
            let group = Element::new("g")
                .attr("class", "ibd-part ibd-container")
                .attr(
                    "transform",
                    format!(
                        "translate({},{})",
                        crate::svg::format_number(container.x),
                        crate::svg::format_number(container.y)
                    ),
                )
                .attr("data-element-name", container.label.clone())
                .child(
                    Element::new("rect")
                        .attr_f("width", container.width)
                        .attr_f("height", container.height)
                        .attr("rx", "14")
                        .attr("fill", "none")
                        .attr("stroke", theme.node_border)
                        .attr("stroke-width", "1.4")
                        .attr("stroke-dasharray", "6,4")
                        .attr("opacity", "0.7"),
                )
                .child(
                    Element::new("text")
                        .attr_f("x", 12.0)
                        .attr_f("y", 20.0)
                        .attr("fill", theme.text_secondary)
                        .attr("font-size", "11")
                        .text(container.label.clone()),
                );
            layer = layer.child(group);
        }
        return any.then_some(layer);
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::LIGHT;

    #[test]
    fn container_nodes_are_painted_by_the_node_layer_only() {
        let node = LaidOutNode {
            id: "root".into(),
            label: "System".into(),
            kind: "PartDefinition".into(),
            attributes: Default::default(),
            x: 20.0,
            y: 20.0,
            width: 240.0,
            height: 160.0,
            compartments: None,
        };
        let container = |id: &str| InterconnectionLayoutContainerDto {
            id: id.into(),
            label: "System".into(),
            x: 20.0,
            y: 20.0,
            width: 240.0,
            height: 160.0,
        };
        // Identical label and geometry do not identify a duplicate; layout identity does.
        assert!(draw_interconnection_containers(
            std::slice::from_ref(&node),
            &LIGHT,
            &[container("root")],
        )
        .is_none());
        assert!(
            draw_interconnection_containers(&[node], &LIGHT, &[container("separate-group")],)
                .is_some()
        );
    }
}
