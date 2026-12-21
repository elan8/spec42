//! Canonical effective Feature typing derived from settled relationship facts.

use crate::lower::storage::SemanticModelStorage;
use crate::model::AuthoredReferenceId;
use crate::model::DeclarationId;
use crate::model::ReferenceKind;
use crate::resolve::results::ResolutionError;
use crate::resolve::results::ResolutionResults;
use crate::resolve::results::ResolutionStatus;

/// Where one of a Feature's effective types came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum EffectiveTypeSource {
    Direct,
    Inherited(DeclarationId),
}

type EffectiveTypeRow = Box<[(DeclarationId, EffectiveTypeSource)]>;

/// The canonical effective-type collection for every declaration in one settled resolution.
pub(crate) struct EffectiveTypes {
    rows: Box<[EffectiveTypeRow]>,
}

impl EffectiveTypes {
    pub(crate) fn row(
        &self,
        declaration: DeclarationId,
    ) -> &[(DeclarationId, EffectiveTypeSource)] {
        self.rows
            .get(declaration.index())
            .map(Box::as_ref)
            .unwrap_or_default()
    }
}

pub(crate) fn derive_effective_types_from_edges(
    count: usize,
    edges: impl IntoIterator<Item = (DeclarationId, DeclarationId, ReferenceKind)>,
    chain_targets: &[(DeclarationId, DeclarationId)],
) -> Result<EffectiveTypes, ResolutionError> {
    let mut direct: Vec<Vec<DeclarationId>> = vec![Vec::new(); count];
    let mut generals: Vec<Vec<DeclarationId>> = vec![Vec::new(); count];
    for (source, target, kind) in edges {
        if source.index() >= count {
            return Err(ResolutionError::InvalidStorage);
        }
        match kind {
            ReferenceKind::FeatureTyping => direct[source.index()].push(target),
            ReferenceKind::Subsetting
            | ReferenceKind::Redefinition
            | ReferenceKind::References
            | ReferenceKind::Crosses => generals[source.index()].push(target),
            _ => {}
        }
    }

    // KerML 8.3.3.3.4 deriveFeatureType includes the last chaining feature's types.
    // This is a typing dependency, not an authored or implied Subsetting relationship.
    for (chain, target) in chain_targets {
        generals
            .get_mut(chain.index())
            .ok_or(ResolutionError::InvalidStorage)?
            .push(*target);
    }
    for row in direct.iter_mut().chain(generals.iter_mut()) {
        row.sort_unstable();
        row.dedup();
    }
    if generals
        .iter()
        .flatten()
        .any(|general| general.index() >= count)
    {
        return Err(ResolutionError::InvalidStorage);
    }

    // A feature's row is its direct types plus `(type, Inherited(general))` for every general
    // reachable through one or more Subsetting/Redefinition hops that types directly. Components
    // are completed generals-first, so every row outside the current component is final when it
    // is read. All members of a component share what it reaches; a cyclic component also reaches
    // each of its own members.
    let mut shared = Vec::new();
    let mut rows: Vec<EffectiveTypeRow> = vec![Box::default(); count];
    crate::resolve::components::visit_components_targets_first(
        &generals,
        |component, component_of| {
            let cyclic = component.len() > 1
                || generals[component[0]]
                    .iter()
                    .any(|general| general.index() == component[0]);
            shared.clear();
            for member in component.iter().copied() {
                for general in &generals[member] {
                    if component_of[general.index()] == component_of[member] {
                        continue;
                    }
                    shared.extend(rows[general.index()].iter().map(|(target, origin)| {
                        (
                            *target,
                            EffectiveTypeSource::Inherited(match origin {
                                EffectiveTypeSource::Direct => *general,
                                EffectiveTypeSource::Inherited(from) => *from,
                            }),
                        )
                    }));
                }
                if cyclic {
                    let id =
                        DeclarationId::from_index(member).map_err(|_| ResolutionError::Capacity)?;
                    shared.extend(
                        direct[member]
                            .iter()
                            .map(|target| (*target, EffectiveTypeSource::Inherited(id))),
                    );
                }
            }
            shared.sort_unstable();
            shared.dedup();
            for member in component.iter().copied() {
                let mut row = Vec::with_capacity(direct[member].len() + shared.len());
                row.extend(
                    direct[member]
                        .iter()
                        .map(|target| (*target, EffectiveTypeSource::Direct)),
                );
                row.extend(shared.iter().copied());
                row.sort_unstable();
                rows[member] = row.into_boxed_slice();
            }
            Ok(())
        },
    )?;
    Ok(EffectiveTypes {
        rows: rows.into_boxed_slice(),
    })
}

/// Derives effective typing once from direct FeatureTyping and the transitive
/// Subsetting/Redefinition/References/Crosses closure.
///
/// The shared worklist derivation is also used while those relationships settle, so published and
/// intermediate member scopes cannot disagree about effective typing.
pub(crate) fn derive_effective_types(
    storage: &SemanticModelStorage,
    resolution: &ResolutionResults,
) -> Result<EffectiveTypes, ResolutionError> {
    let mut edges = Vec::new();
    for (index, reference) in storage.references.iter().enumerate() {
        let id = AuthoredReferenceId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
        if let Some(ResolutionStatus::Resolved(target)) = resolution.outcome(id) {
            edges.push((reference.source, target, reference.kind));
        }
    }
    for relationship in resolution.implied_relationships.iter() {
        edges.push((relationship.source, relationship.target, relationship.kind));
    }
    for relationship in resolution.authored_relationships.iter() {
        edges.push((relationship.source, relationship.target, relationship.kind));
    }
    derive_effective_types_from_edges(
        storage.declarations.len(),
        edges,
        &feature_chain_typing_dependencies(storage),
    )
}

/// The ordered expression-chain records identify the final chaining feature without relying
/// on declaration IDs or relationship sort order. Both lookup and published effective types
/// consume this dependency set. The source-target Features have no authored local members.
pub(crate) fn feature_chain_typing_dependencies(
    storage: &SemanticModelStorage,
) -> Vec<(DeclarationId, DeclarationId)> {
    storage
        .feature_chain_expressions
        .iter()
        .map(|chain| (chain.subsetting_chain, chain.source_target))
        .collect()
}
