//! Strongly connected components of a dense declaration graph, visited targets-first.

use crate::model::DeclarationId;

/// Visits every strongly connected component of `edges` (row `i` lists the targets of `i`) after
/// every component it reaches (Tarjan, iterative). `visit` receives the component's members and
/// `component_of`, which is already set for the members and for every earlier component, so a
/// target whose component differs from its member's is final. Every target must index `edges`.
pub(crate) fn visit_components_targets_first<E>(
    edges: &[Vec<DeclarationId>],
    mut visit: impl FnMut(&[usize], &[usize]) -> Result<(), E>,
) -> Result<(), E> {
    const UNVISITED: usize = usize::MAX;
    let count = edges.len();
    let mut discovered = vec![UNVISITED; count];
    let mut low = vec![0usize; count];
    let mut on_stack = vec![false; count];
    let mut component_of = vec![UNVISITED; count];
    let mut stack = Vec::new();
    let mut calls: Vec<(usize, usize)> = Vec::new();
    let mut next_discovery = 0usize;
    let mut components = 0usize;
    let mut component = Vec::new();
    for root in 0..count {
        if discovered[root] != UNVISITED {
            continue;
        }
        discovered[root] = next_discovery;
        low[root] = next_discovery;
        next_discovery += 1;
        stack.push(root);
        on_stack[root] = true;
        calls.push((root, 0));
        while let Some(&(node, position)) = calls.last() {
            if let Some(target) = edges[node].get(position) {
                let target = target.index();
                if let Some(call) = calls.last_mut() {
                    call.1 += 1;
                }
                if discovered[target] == UNVISITED {
                    discovered[target] = next_discovery;
                    low[target] = next_discovery;
                    next_discovery += 1;
                    stack.push(target);
                    on_stack[target] = true;
                    calls.push((target, 0));
                } else if on_stack[target] {
                    low[node] = low[node].min(discovered[target]);
                }
                continue;
            }
            calls.pop();
            if let Some(&(parent, _)) = calls.last() {
                low[parent] = low[parent].min(low[node]);
            }
            if low[node] != discovered[node] {
                continue;
            }
            component.clear();
            while let Some(member) = stack.pop() {
                on_stack[member] = false;
                component_of[member] = components;
                component.push(member);
                if member == node {
                    break;
                }
            }
            visit(&component, &component_of)?;
            components += 1;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edges_from(rows: &[&[usize]]) -> Vec<Vec<DeclarationId>> {
        rows.iter()
            .map(|row| {
                row.iter()
                    .map(|&target| DeclarationId::from_index(target).unwrap())
                    .collect()
            })
            .collect()
    }

    /// Visits `rows`, asserting at every component that each target is either a member of the
    /// same component or belongs to an earlier one, and returns the members per component.
    fn visit_targets_first(rows: &[&[usize]]) -> Vec<Vec<usize>> {
        let edges = edges_from(rows);
        let mut components: Vec<Vec<usize>> = Vec::new();
        visit_components_targets_first::<()>(&edges, |members, component_of| {
            let current = components.len();
            for &member in members {
                for target in &edges[member] {
                    let target = target.index();
                    assert!(
                        component_of[target] <= current,
                        "component {current} visited before its target {target}"
                    );
                }
            }
            let mut members = members.to_vec();
            members.sort_unstable();
            components.push(members);
            Ok(())
        })
        .unwrap();
        components
    }

    #[test]
    fn chain_components_are_visited_tail_first() {
        assert_eq!(
            visit_targets_first(&[&[1], &[2], &[3], &[]]),
            vec![vec![3], vec![2], vec![1], vec![0]]
        );
    }

    #[test]
    fn a_cycle_is_one_component_visited_after_what_it_reaches() {
        // 0 and 1 form a cycle; 0 also reaches the sink 2; 3 reaches the cycle.
        assert_eq!(
            visit_targets_first(&[&[1, 2], &[0], &[], &[0]]),
            vec![vec![2], vec![0, 1], vec![3]]
        );
    }

    #[test]
    fn self_loops_and_isolated_nodes_are_their_own_components() {
        assert_eq!(
            visit_targets_first(&[&[0], &[], &[1]]),
            vec![vec![0], vec![1], vec![2]]
        );
    }

    #[test]
    fn deep_chains_are_visited_without_recursion() {
        let count = 50_000;
        let edges: Vec<Vec<DeclarationId>> = (0..count)
            .map(|index| {
                if index + 1 < count {
                    vec![DeclarationId::from_index(index + 1).unwrap()]
                } else {
                    Vec::new()
                }
            })
            .collect();
        let mut order = Vec::new();
        visit_components_targets_first::<()>(&edges, |members, _| {
            order.extend_from_slice(members);
            Ok(())
        })
        .unwrap();
        assert_eq!(order, (0..count).rev().collect::<Vec<_>>());
    }
}
