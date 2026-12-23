//! Which metadata annotations bind to an element: the reverse of the annotation records.

use crate::model::resolver::SemanticModel;
use crate::model::DeclarationId;
use crate::resolve::results::ResolutionStatus;

/// Positions in `SemanticModelStorage::metadata_annotations`, grouped by annotated element.
///
/// Both tables are sorted by element and then by position, so the annotations of one element come
/// out in the order lowering recorded them.
#[derive(Debug)]
pub(crate) struct MetadataAnnotationIndex {
    /// By the element that owns the annotation, whatever its `about` clause says.
    by_owner: Box<[(DeclarationId, u32)]>,
    /// By the element the annotation binds to: every resolved `about` target, or the owner when
    /// there is none. An annotation whose `about` clause resolves to nothing stays with its owner,
    /// so it is never dropped from the published set.
    by_bound: Box<[(DeclarationId, u32)]>,
}

impl MetadataAnnotationIndex {
    pub(crate) fn build<D>(model: &SemanticModel<D>) -> Self {
        let records = &model.storage.metadata_annotations;
        let mut by_owner = Vec::with_capacity(records.len());
        let mut by_bound = Vec::with_capacity(records.len());
        for (position, record) in (0u32..).zip(records.iter()) {
            by_owner.push((record.annotated_element, position));
            let before = by_bound.len();
            for reference in model.metadata_annotation_about_references(record.annotation) {
                if let Some(ResolutionStatus::Resolved(target)) =
                    model.resolution.outcome(reference)
                {
                    by_bound.push((target, position));
                }
            }
            if by_bound.len() == before {
                by_bound.push((record.annotated_element, position));
            }
        }
        by_owner.sort_unstable();
        by_bound.sort_unstable();
        // `about X, X` binds once.
        by_bound.dedup();
        Self {
            by_owner: by_owner.into_boxed_slice(),
            by_bound: by_bound.into_boxed_slice(),
        }
    }

    pub(crate) fn owned_by(&self, element: DeclarationId) -> impl Iterator<Item = usize> + '_ {
        positions(&self.by_owner, element)
    }

    pub(crate) fn bound_to(&self, element: DeclarationId) -> impl Iterator<Item = usize> + '_ {
        positions(&self.by_bound, element)
    }
}

fn positions(
    rows: &[(DeclarationId, u32)],
    element: DeclarationId,
) -> impl Iterator<Item = usize> + '_ {
    let start = rows.partition_point(|(candidate, _)| *candidate < element);
    rows[start..]
        .iter()
        .take_while(move |(candidate, _)| *candidate == element)
        .map(|(_, position)| *position as usize)
}
