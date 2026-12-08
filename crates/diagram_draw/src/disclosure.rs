//! Renderer-owned disclosure projection (spec42 #176 / #181).
//!
//! General View: port of the former TypeScript `visibleProjection` — which nested nodes are
//! visible, which memberships stay listed as compartments, and the `disclosure` /
//! `compartmentSectionState` attributes drawing reads.
//!
//! Interconnection View: `expanded_node_ids` names the parts below the exposed roots that show
//! the parts inside them; the roots are always open. `nesting` closes the others.
//!
//! Browser View: `expanded_node_ids` is the set of **collapsed** row ids (the toggle set the
//! client already mutates). Empty means every row is expanded, matching the former TypeScript
//! local `collapsed` Set. Drawing reads `meta.collapsedRowIds`.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::json_util::{as_array, as_object, as_string, field};

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DisclosureState {
    #[serde(default)]
    pub expanded_node_ids: Vec<String>,
    #[serde(default)]
    pub section_states: Vec<SectionState>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SectionState {
    pub node_id: String,
    pub section_key: String,
    pub expanded: bool,
}

pub(crate) fn owner_of(node: &Value) -> Option<String> {
    match field(field(node, "attributes"), "owner") {
        Value::Number(number) => number
            .as_u64()
            .map(|index| format!("n:{index}"))
            .or_else(|| number.as_i64().map(|index| format!("n:{index}"))),
        Value::String(value) if !value.is_empty() => Some(value.clone()),
        _ => None,
    }
}

/// Applies renderer-owned expansion/compartment state onto a prepared view.
/// No-op for views that have no disclosure.
pub fn apply_general_disclosure(prepared: &mut Value, state: &DisclosureState) {
    match as_string(field(prepared, "view"), "").as_str() {
        "general-view" => apply_general_view_disclosure(prepared, state),
        "browser-view" => apply_browser_disclosure(prepared, state),
        "interconnection-view" => crate::nesting::apply_interconnection_disclosure(
            prepared,
            &state.expanded_node_ids.iter().cloned().collect(),
        ),
        _ => {}
    }
}

fn apply_browser_disclosure(prepared: &mut Value, state: &DisclosureState) {
    let mut meta = as_object(field(prepared, "meta"));
    meta.insert(
        "collapsedRowIds".into(),
        json!(state.expanded_node_ids.clone()),
    );
    prepared["meta"] = Value::Object(meta);
}

fn apply_general_view_disclosure(prepared: &mut Value, state: &DisclosureState) {
    let expanded: HashSet<String> = state.expanded_node_ids.iter().cloned().collect();
    let mut section_state: HashMap<(String, String), bool> = HashMap::new();
    for section in &state.section_states {
        section_state.insert(
            (section.node_id.clone(), section.section_key.clone()),
            section.expanded,
        );
    }

    let nodes: Vec<Value> = as_array(field(prepared, "nodes")).to_vec();
    let roots: HashSet<String> = as_array(field(field(prepared, "meta"), "exposedRoots"))
        .iter()
        .map(|value| as_string(value, ""))
        .filter(|value| !value.is_empty())
        .collect();
    let owners: HashSet<String> = nodes.iter().filter_map(owner_of).collect();

    let mut visible = HashSet::new();
    let mut visiting = HashSet::new();
    fn visit(
        node: &Value,
        nodes: &[Value],
        by_id: &HashMap<String, usize>,
        roots: &HashSet<String>,
        expanded: &HashSet<String>,
        visible: &mut HashSet<String>,
        visiting: &mut HashSet<String>,
    ) -> bool {
        let id = as_string(field(node, "id"), "");
        if visible.contains(&id) {
            return true;
        }
        if !visiting.insert(id.clone()) {
            return false;
        }
        let Some(owner) = owner_of(node) else {
            if roots.is_empty() || roots.contains(&id) {
                visible.insert(id);
                return true;
            }
            return false;
        };
        let Some(parent) = by_id.get(&owner).map(|&index| &nodes[index]) else {
            return false;
        };
        if !visit(parent, nodes, by_id, roots, expanded, visible, visiting)
            || !expanded.contains(&owner)
        {
            return false;
        }
        visible.insert(id);
        true
    }
    // The first node with each id, which the owner lookup used to find by scanning.
    let mut by_id = HashMap::new();
    for (index, node) in nodes.iter().enumerate() {
        by_id
            .entry(as_string(field(node, "id"), ""))
            .or_insert(index);
    }
    for node in &nodes {
        visit(
            node,
            &nodes,
            &by_id,
            &roots,
            &expanded,
            &mut visible,
            &mut visiting,
        );
    }

    // A relationship usage drawn as an edge (a satisfy, a connection) has a node only so the edge
    // can name it. While an end of its edge is folded away the edge is not drawn, and the node
    // would show as a loose, usually unnamed box; it stays hidden with its edge.
    let edges = as_array(field(prepared, "edges"));
    let drawn = |edge: &&Value| {
        visible.contains(&as_string(field(edge, "source"), ""))
            && visible.contains(&as_string(field(edge, "target"), ""))
    };
    let relationship_origin = |edge: &&Value| {
        let origin = as_string(field(field(edge, "attributes"), "originNodeId"), "");
        (!origin.is_empty()
            && origin != as_string(field(edge, "source"), "")
            && origin != as_string(field(edge, "target"), ""))
        .then_some(origin)
    };
    let drawn_origins: HashSet<String> = edges
        .iter()
        .filter(drawn)
        .filter_map(|edge| relationship_origin(&edge))
        .collect();
    let folded_origins: Vec<String> = edges
        .iter()
        .filter(|edge| !drawn(edge))
        .filter_map(|edge| relationship_origin(&edge))
        .filter(|origin| !drawn_origins.contains(origin))
        .collect();
    for origin in folded_origins {
        visible.remove(&origin);
    }

    let projected_nodes: Vec<Value> = nodes
        .iter()
        .filter(|node| visible.contains(&as_string(field(node, "id"), "")))
        .map(|node| {
            let id = as_string(field(node, "id"), "");
            let is_expanded = expanded.contains(&id);
            let mut attributes = as_object(field(node, "attributes"));
            if owners.contains(&id) {
                attributes.insert(
                    "disclosure".into(),
                    Value::String(if is_expanded {
                        "expanded".into()
                    } else {
                        "collapsed".into()
                    }),
                );
            }
            if is_expanded {
                let typed = as_array(attributes.get("typedCompartments").unwrap_or(&Value::Null));
                let filtered: Vec<Value> = typed
                    .iter()
                    .filter_map(|compartment| {
                        let members: Vec<Value> = as_array(field(compartment, "members"))
                            .iter()
                            .filter(|member| {
                                let member_id = as_string(field(member, "id"), "");
                                member_id.is_empty() || !visible.contains(&member_id)
                            })
                            .cloned()
                            .collect();
                        if members.is_empty() {
                            return None;
                        }
                        let mut next = as_object(compartment);
                        next.insert("members".into(), Value::Array(members));
                        Some(Value::Object(next))
                    })
                    .collect();
                attributes.insert("typedCompartments".into(), Value::Array(filtered));
            }
            let mut sections = Map::new();
            for ((node_id, key), value) in &section_state {
                if node_id == &id {
                    sections.insert(key.clone(), json!(value));
                }
            }
            if !sections.is_empty() {
                attributes.insert("compartmentSectionState".into(), Value::Object(sections));
            }
            let mut next = node.clone();
            next["attributes"] = Value::Object(attributes);
            next
        })
        .collect();

    let projected_edges: Vec<Value> = as_array(field(prepared, "edges"))
        .iter()
        .filter(|edge| {
            visible.contains(&as_string(field(edge, "source"), ""))
                && visible.contains(&as_string(field(edge, "target"), ""))
        })
        .cloned()
        .collect();

    prepared["nodes"] = Value::Array(projected_nodes);
    prepared["edges"] = Value::Array(projected_edges);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Value {
        json!({
            "view": "general-view",
            "nodes": [
                { "id": "n:0", "label": "root", "attributes": {} },
                { "id": "n:1", "label": "child", "attributes": { "owner": 0 } }
            ],
            "edges": [{ "id": "e", "source": "n:0", "target": "n:1" }],
            "meta": {}
        })
    }

    #[test]
    fn nested_child_is_hidden_until_the_owner_is_expanded() {
        let mut collapsed = sample();
        apply_general_disclosure(&mut collapsed, &DisclosureState::default());
        assert_eq!(as_array(field(&collapsed, "nodes")).len(), 1);
        assert_eq!(as_array(field(&collapsed, "edges")).len(), 0);
        assert_eq!(
            as_string(
                field(
                    field(&as_array(field(&collapsed, "nodes"))[0], "attributes"),
                    "disclosure"
                ),
                ""
            ),
            "collapsed"
        );

        let mut expanded = sample();
        apply_general_disclosure(
            &mut expanded,
            &DisclosureState {
                expanded_node_ids: vec!["n:0".into()],
                section_states: vec![],
            },
        );
        assert_eq!(as_array(field(&expanded, "nodes")).len(), 2);
        assert_eq!(as_array(field(&expanded, "edges")).len(), 1);
        assert_eq!(
            as_string(
                field(
                    field(&as_array(field(&expanded, "nodes"))[0], "attributes"),
                    "disclosure"
                ),
                ""
            ),
            "expanded"
        );
    }

    #[test]
    fn a_relationship_node_stays_hidden_while_its_edge_is_folded_away() {
        let prepared = || {
            json!({
                "view": "general-view",
                "nodes": [
                    { "id": "n:0", "label": "Pkg", "attributes": {} },
                    { "id": "n:1", "label": "need", "attributes": { "owner": 0 } },
                    { "id": "n:2", "label": "system", "attributes": {} },
                    { "id": "n:3", "label": "", "attributes": {} }
                ],
                "edges": [{
                    "id": "e:0", "source": "n:2", "target": "n:1",
                    "attributes": { "originNodeId": "n:3" }
                }],
                "meta": {}
            })
        };
        let ids = |view: &Value| {
            as_array(field(view, "nodes"))
                .iter()
                .map(|node| as_string(field(node, "id"), ""))
                .collect::<Vec<_>>()
        };
        let mut collapsed = prepared();
        apply_general_disclosure(&mut collapsed, &DisclosureState::default());
        assert_eq!(ids(&collapsed), ["n:0", "n:2"]);
        assert!(as_array(field(&collapsed, "edges")).is_empty());

        let mut expanded = prepared();
        apply_general_disclosure(
            &mut expanded,
            &DisclosureState {
                expanded_node_ids: vec!["n:0".into()],
                section_states: vec![],
            },
        );
        assert_eq!(ids(&expanded), ["n:0", "n:1", "n:2", "n:3"]);
        assert_eq!(as_array(field(&expanded, "edges")).len(), 1);
    }

    #[test]
    fn browser_collapsed_row_ids_are_the_toggle_set() {
        let mut prepared = json!({
            "view": "browser-view",
            "nodes": [],
            "edges": [],
            "meta": { "rows": [], "hierarchyLayout": true }
        });
        apply_general_disclosure(
            &mut prepared,
            &DisclosureState {
                expanded_node_ids: vec!["root".into()],
                section_states: vec![],
            },
        );
        assert_eq!(
            as_array(field(field(&prepared, "meta"), "collapsedRowIds")),
            &[json!("root")]
        );
    }
}
