//! Phase 0/1 scheduling policy: how admitted sources are ordered and how the build is run.

use std::time::Duration;

use source_identity::SourceRole;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BuildSchedule {
    Sequential,
    Parallel,
}

impl BuildSchedule {
    /// Runs two independent computations; the results do not depend on the schedule.
    pub(crate) fn join<A: Send, B: Send>(
        self,
        a: impl FnOnce() -> A + Send,
        b: impl FnOnce() -> B + Send,
    ) -> (A, B) {
        match self {
            Self::Sequential => (a(), b()),
            Self::Parallel => rayon::join(a, b),
        }
    }

    /// Maps every item with per-worker scratch state, returning the results in item order.
    pub(crate) fn map_init<I, S, R>(
        self,
        items: I,
        init: impl Fn() -> S + Send + Sync,
        map: impl Fn(&mut S, <I as IntoIterator>::Item) -> R + Send + Sync,
    ) -> Vec<R>
    where
        I: IntoIterator + rayon::iter::IntoParallelIterator<Item = <I as IntoIterator>::Item>,
        R: Send,
    {
        use rayon::iter::ParallelIterator;
        match self {
            Self::Sequential => {
                let mut state = init();
                items
                    .into_iter()
                    .map(|item| map(&mut state, item))
                    .collect()
            }
            Self::Parallel => items.into_par_iter().map_init(init, map).collect(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BuildPhaseDurations {
    pub(crate) parse: Duration,
    pub(crate) lowering: Duration,
    pub(crate) resolution: Duration,
    pub(crate) semantic: super::phase::SemanticPhaseDurations,
    /// How many admitted sources the build parsed itself. A source admitted as a parsed handle
    /// is not counted: it enters the build as the tree the syntax authority already produced.
    pub(crate) sources_parsed: usize,
    /// How many admitted documents this build lowered itself.
    pub(crate) documents_lowered: usize,
    /// How many admitted documents this build took from the lowering memo unchanged.
    pub(crate) documents_reused: usize,
}

/// Storage order for admitted sources: every library role precedes workspace sources.
///
/// This is a construction-order policy, not a semantic one. It exists so a library-only build and
/// a workspace-plus-library build assign the same declaration ids to the same library
/// declarations, which is the precondition for reusing a solved library stratum.
pub(crate) fn source_admission_rank(role: SourceRole) -> u8 {
    match role {
        SourceRole::StandardLibrary => 0,
        SourceRole::Library => 1,
        SourceRole::External => 2,
        SourceRole::Workspace => 3,
    }
}

#[cfg(test)]
mod tests {
    use super::BuildSchedule;

    #[test]
    fn map_init_returns_results_in_item_order_under_both_schedules() {
        let items: Vec<usize> = (0..1_000).collect();
        let expected: Vec<usize> = items.iter().map(|&item| item * 3 + item % 5).collect();
        let map = |scratch: &mut Vec<usize>, item: usize| {
            // Scratch is per-worker reuse space: the result may depend only on the item.
            scratch.clear();
            scratch.extend(0..item % 5);
            item * 3 + scratch.len()
        };
        assert_eq!(
            BuildSchedule::Sequential.map_init(items.clone(), Vec::new, map),
            expected
        );
        assert_eq!(
            BuildSchedule::Parallel.map_init(items, Vec::new, map),
            expected
        );
    }

    #[test]
    fn join_returns_both_results_under_both_schedules() {
        assert_eq!(BuildSchedule::Sequential.join(|| 1, || "two"), (1, "two"));
        assert_eq!(BuildSchedule::Parallel.join(|| 1, || "two"), (1, "two"));
    }
}
