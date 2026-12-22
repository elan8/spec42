//! Phase 6: settled references indexed by the declaration they name.

use crate::model::AuthoredReferenceId;
use crate::model::DeclarationId;
use crate::resolve::results::ResolutionError;
use crate::resolve::results::ResolutionResults;
use crate::resolve::results::ResolutionStatus;

/// Publication-owned reverse edges from a resolved target to its authored reference sites.
///
/// The declaration occurrence is deliberately not stored here: it has different provenance and
/// remains an explicit `include_declaration` policy in the query API. Reference ids within each
/// target range stay in authored canonical order because the CSR is filled in ascending id order.
///
/// Two kinds of edge are kept apart. `references` are the references that *resolve to* a target:
/// the relationship they author (typing, subsetting, an `expose`) is with that target. `hops` are
/// references that merely *pass through* a target on the way to another: `P` in `P::Foo`, or
/// `controller` in `controller.sensor`. A hop is a use of the name, not a relationship with the
/// element, so only rename and find-references read it.
#[derive(Debug)]
pub(crate) struct ReverseReferenceIndex {
    references: Csr,
    hops: Csr,
}

#[derive(Debug)]
struct Csr {
    /// `starts[i]..starts[i + 1]` is target `i`'s run in `entries`.
    starts: Box<[u32]>,
    entries: Box<[AuthoredReferenceId]>,
}

impl Csr {
    fn build(
        declarations: usize,
        for_each: impl Fn(&mut dyn FnMut(DeclarationId, AuthoredReferenceId)),
    ) -> Result<Self, ResolutionError> {
        let mut counts = vec![0u32; declarations];
        let mut failure = None;
        for_each(&mut |target, _| match counts.get_mut(target.index()) {
            Some(count) => match count.checked_add(1) {
                Some(next) => *count = next,
                None => failure = Some(ResolutionError::Capacity),
            },
            None => failure = Some(ResolutionError::InvalidStorage),
        });
        if let Some(error) = failure {
            return Err(error);
        }

        let mut starts = Vec::with_capacity(declarations + 1);
        let mut cursors = Vec::with_capacity(declarations);
        let mut end = 0u32;
        starts.push(end);
        for count in counts {
            cursors.push(end);
            end = end.checked_add(count).ok_or(ResolutionError::Capacity)?;
            starts.push(end);
        }
        let total = usize::try_from(end).map_err(|_| ResolutionError::Capacity)?;
        let mut entries = vec![AuthoredReferenceId(0); total];
        for_each(&mut |target, reference| {
            let Some(cursor) = cursors.get_mut(target.index()) else {
                failure = Some(ResolutionError::InvalidStorage);
                return;
            };
            let Some(slot) = entries.get_mut(*cursor as usize) else {
                failure = Some(ResolutionError::InvalidStorage);
                return;
            };
            *slot = reference;
            *cursor += 1;
        });
        if let Some(error) = failure {
            return Err(error);
        }
        Ok(Self {
            starts: starts.into_boxed_slice(),
            entries: entries.into_boxed_slice(),
        })
    }

    fn get(&self, target: DeclarationId) -> &[AuthoredReferenceId] {
        crate::resolve::names::row_bounds(&self.starts, target.index())
            .and_then(|row| self.entries.get(row))
            .unwrap_or_default()
    }
}

impl ReverseReferenceIndex {
    pub(crate) fn build(
        declarations: usize,
        resolution: &ResolutionResults,
    ) -> Result<Self, ResolutionError> {
        Ok(Self {
            references: Csr::build(declarations, |emit| {
                for_each_edge(resolution, EdgeKind::Resolved, emit)
            })?,
            hops: Csr::build(declarations, |emit| {
                for_each_edge(resolution, EdgeKind::Hop, emit)
            })?,
        })
    }

    /// The references that resolve to `target`.
    pub(crate) fn references(&self, target: DeclarationId) -> &[AuthoredReferenceId] {
        self.references.get(target)
    }

    /// The references that pass through `target` without resolving to it.
    pub(crate) fn hops(&self, target: DeclarationId) -> &[AuthoredReferenceId] {
        self.hops.get(target)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EdgeKind {
    Resolved,
    Hop,
}

/// The `(target, reference)` edges of one `kind`, in ascending reference order.
///
/// A reference names its resolved target, and a dotted feature chain also names each earlier hop:
/// `controller` in `connect controller.sensor to ...` is a use of `controller` even though the
/// reference as a whole resolves to `sensor`. Without the hops, renaming or finding the uses of a
/// part would miss every chain that goes through it. A hop that repeats a target the reference
/// already resolves to or passed through (`a.a`) is skipped, so a reference appears once per target.
fn for_each_edge(
    resolution: &ResolutionResults,
    kind: EdgeKind,
    emit: &mut dyn FnMut(DeclarationId, AuthoredReferenceId),
) {
    let mut chains = resolution.member_access_paths.iter().peekable();
    let mut qualifiers = resolution.qualifier_paths.iter().peekable();
    let mut emitted: Vec<DeclarationId> = Vec::new();
    for (index, outcome) in resolution.outcomes.iter().copied().enumerate() {
        let Ok(reference) = AuthoredReferenceId::from_index(index) else {
            return;
        };
        emitted.clear();
        if let ResolutionStatus::Resolved(target) = outcome {
            emitted.push(target);
            if kind == EdgeKind::Resolved {
                emit(target, reference);
            }
        }
        for hops in [
            next_hops(&mut chains, index),
            next_hops(&mut qualifiers, index),
        ]
        .into_iter()
        .flatten()
        {
            let intermediate = hops.len().saturating_sub(1);
            for hop in hops[..intermediate].iter().copied() {
                if let ResolutionStatus::Resolved(target) = hop {
                    if !emitted.contains(&target) {
                        emitted.push(target);
                        if kind == EdgeKind::Hop {
                            emit(target, reference);
                        }
                    }
                }
            }
        }
    }
}

/// The hops recorded for reference `index`, advancing `paths` (ascending by reference) past it.
fn next_hops<'a>(
    paths: &mut std::iter::Peekable<
        std::collections::btree_map::Iter<'a, AuthoredReferenceId, Box<[ResolutionStatus]>>,
    >,
    index: usize,
) -> Option<&'a [ResolutionStatus]> {
    while paths.next_if(|(id, _)| id.index() < index).is_some() {}
    paths
        .next_if(|(id, _)| id.index() == index)
        .map(|(_, hops)| &hops[..])
}
