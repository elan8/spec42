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
#[derive(Debug)]
pub(crate) struct ReverseReferenceIndex {
    pub(crate) ranges: Box<[(u32, u32)]>,
    pub(crate) references: Box<[AuthoredReferenceId]>,
}

impl ReverseReferenceIndex {
    pub(crate) fn build(
        declarations: usize,
        resolution: &ResolutionResults,
    ) -> Result<Self, ResolutionError> {
        let mut counts = vec![0u32; declarations];
        let mut failure = None;
        for_each_edge(resolution, |target, _| {
            match counts.get_mut(target.index()) {
                Some(count) => match count.checked_add(1) {
                    Some(next) => *count = next,
                    None => failure = Some(ResolutionError::Capacity),
                },
                None => failure = Some(ResolutionError::InvalidStorage),
            }
        });
        if let Some(error) = failure {
            return Err(error);
        }

        let mut ranges = Vec::with_capacity(declarations);
        let mut starts = Vec::with_capacity(declarations);
        let mut end = 0u32;
        for count in counts {
            let start = end;
            end = end.checked_add(count).ok_or(ResolutionError::Capacity)?;
            ranges.push((start, end));
            starts.push(start);
        }
        let reference_count = usize::try_from(end).map_err(|_| ResolutionError::Capacity)?;
        let mut references = vec![AuthoredReferenceId(0); reference_count];
        for_each_edge(resolution, |target, reference| {
            let Some(cursor) = starts.get_mut(target.index()) else {
                failure = Some(ResolutionError::InvalidStorage);
                return;
            };
            let Some(slot) = references.get_mut(*cursor as usize) else {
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
            ranges: ranges.into_boxed_slice(),
            references: references.into_boxed_slice(),
        })
    }

    pub(crate) fn references(&self, target: DeclarationId) -> &[AuthoredReferenceId] {
        let Some(&(start, end)) = self.ranges.get(target.index()) else {
            return &[];
        };
        self.references
            .get(start as usize..end as usize)
            .unwrap_or_default()
    }
}

/// Every `(target, reference)` edge, in ascending reference order.
///
/// A reference names its resolved target, and a dotted feature chain also names each earlier hop:
/// `controller` in `connect controller.sensor to ...` is a use of `controller` even though the
/// reference as a whole resolves to `sensor`. Without the hops, renaming or finding the uses of a
/// part would miss every chain that goes through it. A hop that repeats a target already emitted
/// for the same reference (`a.a`) is skipped, so a reference appears once per target.
fn for_each_edge(
    resolution: &ResolutionResults,
    mut emit: impl FnMut(DeclarationId, AuthoredReferenceId),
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
            emit(target, reference);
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
                        emit(target, reference);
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
