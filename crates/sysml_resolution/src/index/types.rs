//! Published type facts: the specialization closure this publication settled.
//!
//! KerML makes `Subclassification`, `Subsetting`, `Redefinition` and `FeatureTyping` all subkinds
//! of `Specialization`, and the OMG Pilot's `Type::supertypes` is exactly `ownedSpecialization
//! .general`, so one closure spans all four. The sibling compiler instead walks subclassification
//! alone and answers feature-level conformance through separate rules; both readings are served
//! here from one index by tagging each entry with the scopes whose paths reach it, rather than by
//! building a second closure store or making a consumer re-traverse.
//!
//! The closure is eager. It is a barrier product computed once from settled outcomes, so a query
//! is a lookup rather than a traversal, an answer cannot depend on the order queries arrive in,
//! and the publication keeps its "the only interior mutation is source line indexing" invariant.

use crate::lower::facts::OwnedEndFeature;
use crate::lower::storage::SemanticModelStorage;
use crate::model::AuthoredReferenceId;
use crate::model::DeclarationId;
use crate::model::MembershipKind;
use crate::model::ReferenceKind;
use crate::resolve::components::visit_components_targets_first;
use crate::resolve::effective_types::derive_effective_types;
pub(crate) use crate::resolve::effective_types::EffectiveTypeSource;
use crate::resolve::implied::{resolve_library_specialization_anchor, LibrarySpecializationAnchor};
use crate::resolve::results::ResolutionError;
use crate::resolve::results::ResolutionResults;
use crate::resolve::results::ResolutionStatus;

/// Which specialization edges a path may use, as the bitset the closure tags each edge and path
/// with.
///
/// Published query scopes plus the internal redefinition scope used for effective bodies.
/// Named for the bits so it does not shadow `sysml_contract::SpecializationScope`; callers
/// cannot assemble arbitrary edge filters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScopeBits {
    /// Every `Specialization` subkind, as the Pilot's `Type::supertypes` does.
    AnySpecialization,
    /// `Subclassification` alone: generalization between classifiers, ignoring the feature-level
    /// subkinds and typing.
    Subclassification,
    /// `Subsetting` and `Redefinition`: how one feature specializes another, ignoring typing.
    ///
    /// This is the chain an untyped feature inherits its type along, so it is the scope effective
    /// typing walks. Following a `FeatureTyping` edge instead would cross from the feature to its
    /// type and start collecting the type's own supertypes as if they were the feature's types.
    FeatureSpecialization,
    /// Redefinition alone: subsetting does not replace an inherited expression binding.
    Redefinition,
}

impl ScopeBits {
    /// Every published scope, widest first, so rendered output has one fixed order.
    pub(crate) const ALL: [Self; 3] = [
        Self::AnySpecialization,
        Self::Subclassification,
        Self::FeatureSpecialization,
    ];

    pub(crate) fn bit(self) -> u8 {
        match self {
            Self::AnySpecialization => 1 << 0,
            Self::Subclassification => 1 << 1,
            Self::FeatureSpecialization => 1 << 2,
            Self::Redefinition => 1 << 3,
        }
    }
}

/// The scopes one edge participates in.
///
/// Every specialization edge is in `AnySpecialization`; only a `Subclassification` edge is also in
/// the narrower scope. A path's scopes are the intersection of its edges' scopes, which is what
/// makes one tagged closure answer both readings: a path through a `Subsetting` edge stops being
/// a subclassification path at that edge and never regains it.
pub(crate) fn edge_scopes(kind: ReferenceKind) -> Option<u8> {
    if !kind.is_specialization() {
        return None;
    }
    Some(match kind {
        ReferenceKind::Subclassification => {
            ScopeBits::AnySpecialization.bit() | ScopeBits::Subclassification.bit()
        }
        ReferenceKind::Redefinition => {
            ScopeBits::AnySpecialization.bit()
                | ScopeBits::FeatureSpecialization.bit()
                | ScopeBits::Redefinition.bit()
        }
        ReferenceKind::FeatureTyping => ScopeBits::AnySpecialization.bit(),
        // Subsetting, ReferenceSubsetting and CrossSubsetting.
        _ => ScopeBits::AnySpecialization.bit() | ScopeBits::FeatureSpecialization.bit(),
    })
}

/// Whether a fact was authored or synthesized by the resolver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum FactProvenance {
    Authored,
    Implied,
}

/// Contiguous per-declaration rows over one shared entry table.
///
/// The same shape the element-fact index uses: a per-declaration question reads one slice instead
/// of scanning a whole table.
#[derive(Debug)]
#[cfg_attr(test, derive(PartialEq))]
pub(crate) struct Rows<T> {
    /// `starts[i]..starts[i + 1]` is declaration `i`'s row; empty when no rows were built.
    pub(crate) starts: Box<[u32]>,
    pub(crate) entries: Box<[T]>,
}

impl<T> Default for Rows<T> {
    fn default() -> Self {
        Self {
            starts: Box::default(),
            entries: Box::default(),
        }
    }
}

impl<T: Ord> Rows<T> {
    /// Builds rows from `(owner, entry)` pairs. Entries are sorted and deduplicated within each
    /// row, so output never depends on the order facts were discovered in.
    fn build(count: usize, mut pairs: Vec<(DeclarationId, T)>) -> Result<Self, ResolutionError> {
        pairs.sort();
        pairs.dedup();
        let mut starts = Vec::with_capacity(count.saturating_add(1));
        let mut entries = Vec::with_capacity(pairs.len());
        let mut remaining = pairs.into_iter().peekable();
        for index in 0..count {
            starts.push(u32::try_from(entries.len()).map_err(|_| ResolutionError::Capacity)?);
            while remaining
                .peek()
                .is_some_and(|(owner, _)| owner.index() == index)
            {
                let (_, entry) = remaining.next().ok_or(ResolutionError::InvalidStorage)?;
                entries.push(entry);
            }
        }
        starts.push(u32::try_from(entries.len()).map_err(|_| ResolutionError::Capacity)?);
        // A pair whose owner is outside the declaration domain would otherwise be dropped without
        // a trace, leaving a fact that exists but can never be read.
        if remaining.next().is_some() {
            return Err(ResolutionError::InvalidStorage);
        }
        Ok(Self {
            starts: starts.into_boxed_slice(),
            entries: entries.into_boxed_slice(),
        })
    }

    fn row(&self, declaration: DeclarationId) -> &[T] {
        crate::resolve::names::row_bounds(&self.starts, declaration.index())
            .and_then(|row| self.entries.get(row))
            .unwrap_or_default()
    }
}

/// Per-declaration transitive specialization ancestors.
///
/// Strict: a declaration is never its own ancestor here. Reflexivity belongs to the query contract
/// (the Pilot's `allSupertypes` is `OrderedSet{self}->closure(...)`), and keeping it out of storage
/// is what lets a cyclic declaration be reported as cyclic instead of as conforming to itself
/// through its cycle.
#[derive(Debug, Default)]
#[cfg_attr(test, derive(PartialEq))]
pub(crate) struct SpecializationClosure {
    /// `starts[i]..starts[i + 1]` is declaration `i`'s range into `ancestors`.
    pub(crate) starts: Box<[u32]>,
    /// `(ancestor, scopes)` sorted by ancestor within each declaration's range, so a conformance
    /// question is a binary search rather than a scan.
    pub(crate) ancestors: Box<[(DeclarationId, u8)]>,
    /// Declarations that reach themselves through specialization. Their ancestor sets are still
    /// published. KerML 7.3.2.3 treats a cycle as shared extent; only an entirely closed cycle
    /// that does not include `Base::Anything` is a modelling error (`invalid_closed_cycle`).
    pub(crate) cyclic: Box<[bool]>,
    /// Graph-theoretic cycles that never escape their strongly connected component and do not
    /// include `Base::Anything`. These are the only specialization cycles the diagnostic and
    /// conformance obstacle report.
    pub(crate) invalid_closed_cycle: Box<[bool]>,
}

impl SpecializationClosure {
    pub(crate) fn build(
        storage: &SemanticModelStorage,
        resolution: &ResolutionResults,
    ) -> Result<Self, ResolutionError> {
        let count = storage.declarations.len();
        let mut direct: Vec<Vec<(DeclarationId, u8)>> = vec![Vec::new(); count];
        let mut record = |source: DeclarationId,
                          target: DeclarationId,
                          scopes: u8|
         -> Result<(), ResolutionError> {
            direct
                .get_mut(source.index())
                .ok_or(ResolutionError::InvalidStorage)?
                .push((target, scopes));
            Ok(())
        };

        for (index, reference) in storage.references.iter().enumerate() {
            let Some(scopes) = edge_scopes(reference.kind) else {
                continue;
            };
            let id =
                AuthoredReferenceId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
            // Only a settled single target contributes an edge. An ambiguous outcome deliberately
            // contributes none: picking one of its candidates here would publish a conformance
            // answer the resolver refused to publish as a relationship.
            if let Some(ResolutionStatus::Resolved(target)) = resolution.outcome(id) {
                record(reference.source, target, scopes)?;
            }
        }
        // Implied edges count too: the Pilot's `supertypes(excludeImplied = false)` is what
        // `allSupertypes` is defined over.
        for relationship in resolution.implied_relationships.iter() {
            let Some(scopes) = edge_scopes(relationship.kind) else {
                continue;
            };
            record(relationship.source, relationship.target, scopes)?;
        }

        for row in &mut direct {
            merge_scopes(row);
        }
        let closure = saturate(&direct, count)?;
        let anything = match resolve_library_specialization_anchor(storage, "Base::Anything") {
            LibrarySpecializationAnchor::Resolved(id) => Some(id),
            _ => None,
        };
        let invalid_closed_cycle = closed_cycles_without_anything(&direct, &closure, anything)?;

        let mut starts = Vec::with_capacity(count.saturating_add(1));
        let mut ancestors = Vec::new();
        let mut cyclic = vec![false; count];
        for (index, entry) in closure.into_iter().enumerate() {
            let id = DeclarationId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
            starts.push(u32::try_from(ancestors.len()).map_err(|_| ResolutionError::Capacity)?);
            for (ancestor, scopes) in entry {
                if ancestor == id {
                    cyclic[index] = true;
                    continue;
                }
                ancestors.push((ancestor, scopes));
            }
        }
        starts.push(u32::try_from(ancestors.len()).map_err(|_| ResolutionError::Capacity)?);

        Ok(Self {
            starts: starts.into_boxed_slice(),
            ancestors: ancestors.into_boxed_slice(),
            cyclic: cyclic.into_boxed_slice(),
            invalid_closed_cycle,
        })
    }

    /// Every strict ancestor reached within one canonical specialization scope.
    pub(crate) fn ancestors_in_scope(
        &self,
        declaration: DeclarationId,
        scope: ScopeBits,
    ) -> impl Iterator<Item = DeclarationId> + '_ {
        self.entries(declaration)
            .iter()
            .filter(move |(_, scopes)| scopes & scope.bit() != 0)
            .map(|(ancestor, _)| *ancestor)
    }

    /// Every strict ancestor of `declaration` with the scopes that reach it.
    pub(crate) fn scoped_ancestors(
        &self,
        declaration: DeclarationId,
    ) -> impl Iterator<Item = (DeclarationId, Vec<ScopeBits>)> + '_ {
        self.entries(declaration)
            .iter()
            .map(|(ancestor, scopes)| (*ancestor, scopes_of(*scopes).collect()))
    }

    /// Whether `specific` reaches `general` through specialization within `scope`.
    ///
    /// Strict: the transitive relation only. Reflexivity is applied by the query service, which
    /// owns the published conformance contract.
    pub(crate) fn reaches(
        &self,
        specific: DeclarationId,
        general: DeclarationId,
        scope: ScopeBits,
    ) -> bool {
        let entries = self.entries(specific);
        entries
            .binary_search_by_key(&general, |(ancestor, _)| *ancestor)
            .is_ok_and(|found| entries[found].1 & scope.bit() != 0)
    }

    /// Whether `declaration` reaches itself through specialization.
    pub(crate) fn is_cyclic(&self, declaration: DeclarationId) -> bool {
        self.cyclic
            .get(declaration.index())
            .copied()
            .unwrap_or(false)
    }

    /// Whether `declaration` is in an entirely closed specialization cycle that does not include
    /// `Base::Anything`. KerML 7.3.2.3 allows other cycles as shared extent.
    pub(crate) fn is_invalid_closed_cycle(&self, declaration: DeclarationId) -> bool {
        self.invalid_closed_cycle
            .get(declaration.index())
            .copied()
            .unwrap_or(false)
    }

    pub(crate) fn entries(&self, declaration: DeclarationId) -> &[(DeclarationId, u8)] {
        crate::resolve::names::row_bounds(&self.starts, declaration.index())
            .and_then(|row| self.ancestors.get(row))
            .unwrap_or_default()
    }
}

/// Every published type fact of one publication.
#[derive(Debug, Default)]
#[cfg_attr(test, derive(PartialEq))]
pub(crate) struct TypeIndex {
    pub(crate) specialization: SpecializationClosure,
    /// Resolved `FeatureTyping` targets per feature, with provenance.
    pub(crate) direct_types: Rows<(DeclarationId, FactProvenance)>,
    /// Direct supertypes per declaration: the specialization edges it declares, tagged with the
    /// scopes each edge belongs to. The transitive answer lives in the closure; this is the one
    /// hop a type hierarchy view expands at a time.
    pub(crate) supertypes: Rows<(DeclarationId, u8)>,
    /// The same direct supertypes in KerML `ownedSpecialization` order (authored edges in
    /// reference order, then implied ones), deduplicated
    /// ([`crate::resolve::end_features::ordered_direct_generals`]). The positional derivations
    /// (`Type::endFeature`, parameter positions) read this order; `supertypes` is identity-ordered.
    pub(crate) ordered_generals: Box<[Box<[DeclarationId]>]>,
    /// Direct specializers per declaration: the reverse of the direct specialization edges, tagged
    /// with the scopes each edge belongs to.
    ///
    /// Reverse rather than derived on demand: without it, "what specializes this?" is a scan of
    /// every reference in the model, which is the shape of query a publication is supposed to
    /// index away.
    pub(crate) subtypes: Rows<(DeclarationId, u8)>,
    /// The types a feature has, directly or inherited along its subsetting/redefinition chain.
    pub(crate) effective_types: Rows<(DeclarationId, EffectiveTypeSource)>,
    /// Effective featuring types, derived solely from settled TypeFeaturing and FeatureChaining
    /// relationships. This replaces the former ownership-only shortcut so authored and implied
    /// facts have one canonical representation.
    pub(crate) featuring: Rows<(DeclarationId, FactProvenance)>,
    /// A `var` FeatureMembership requires the owner's canonical `snapshots` feature. Lowering
    /// does not publish that prerequisite yet, so callers receive an explicit incomplete outcome
    /// instead of the ordinary non-variable owning-type implication.
    pub(crate) variable_featuring_requires_snapshots: Box<[bool]>,
    /// The KerML type-relationship operands each type owns, in authored order.
    ///
    /// Deliberately outside [`SpecializationClosure`]. `Unioning`, `Intersecting`, `Differencing`
    /// and `Disjoining` are direct kinds of `Relationship`, not of `Specialization`, so folding
    /// their targets into the closure would put a union's operands into its `supertypes` and make
    /// a set-membership statement answer a generalization question. The set semantics they do
    /// entail are derived by the conformance query from this table, with their own provenance.
    pub(crate) set_operands: Rows<(u32, SetOperator, DeclarationId)>,
    /// How many positional connector ends each declaration authors, indexed by ordinal.
    pub(crate) authored_ends: Box<[u32]>,
    /// How many positional ends each declaration effectively has.
    ///
    /// A connection-like declaration that specializes another inherits its ends, and ends it
    /// authors itself redefine the inherited ones positionally rather than adding to them. The
    /// effective count is therefore the larger of what it authors and the most any of its
    /// specialization ancestors authors -- read straight off the transitive closure, so no separate
    /// fixed point is needed.
    ///
    /// Kept beside `authored_ends` rather than replacing it: a rule that asks "did the author write
    /// one end" and a rule that asks "does this declaration have two ends" are different questions,
    /// and the legacy check could only answer the first, which is why it fell silent whenever an
    /// ancestor declared any end at all.
    pub(crate) effective_ends: Box<[u32]>,
    /// KerML `Type::endFeature` per declaration, each entry keyed by its position.
    ///
    /// Derived by [`crate::resolve::end_features::derive_end_features`] over the published direct
    /// supertypes, visited in `ownedSpecialization` order (`ordered_generals`): the owned ends in authored order, then each direct
    /// supertype's ends past the owned count (the owned ends redefine those at their positions,
    /// `checkFeatureEndRedefinition`).
    pub(crate) end_features: Rows<(u32, OwnedEndFeature)>,
    /// The resolved `Links::BinaryLink` anchor that `validateAssociationBinarySpecialization` and
    /// `validateConnectorBinarySpecialization` test conformance against.
    binary_link: BinaryLinkAnchor,
    /// `Base::Anything`, which every Type specializes (`checkTypeSpecialization`) whether or not
    /// that implied edge is in the closure: the root metaclasses' implied specializations are
    /// deferred.
    anything: Option<DeclarationId>,
    /// Source-role-verified anchors used together by the exact `Usage::mayTimeVary` derivation.
    /// Keeping the family here makes every consumer use the same anchor identities and settled
    /// specialization closure rather than reinterpreting rendered names or direct edges.
    usage_time_variation_anchors: UsageTimeVariationAnchors,
    /// Whether each declaration is owned through a VariantMembership (authored, or implied by its
    /// metaclass as for an enumeration literal): the input of `getExpectedFeaturingTypeOf`.
    variant_members: Box<[bool]>,
}

#[derive(Debug)]
#[cfg_attr(test, derive(PartialEq))]
struct BinaryLinkAnchor(LibrarySpecializationAnchor);

impl Default for BinaryLinkAnchor {
    fn default() -> Self {
        Self(LibrarySpecializationAnchor::Missing)
    }
}

#[derive(Debug)]
#[cfg_attr(test, derive(PartialEq))]
struct UsageTimeVariationAnchors {
    occurrence: LibrarySpecializationAnchor,
    self_link: LibrarySpecializationAnchor,
    happens_link: LibrarySpecializationAnchor,
    action: LibrarySpecializationAnchor,
}

impl Default for UsageTimeVariationAnchors {
    fn default() -> Self {
        Self {
            occurrence: LibrarySpecializationAnchor::Missing,
            self_link: LibrarySpecializationAnchor::Missing,
            happens_link: LibrarySpecializationAnchor::Missing,
            action: LibrarySpecializationAnchor::Missing,
        }
    }
}

/// The exact result of the canonical effective fact family behind `Usage::mayTimeVary`.
pub(crate) enum UsageTimeVariationOutcome {
    Resolved(bool),
    Unresolved,
    Ambiguous,
}

/// A KerML type-relationship operator, as a set operation over what its operands classify.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum SetOperator {
    /// The owner classifies exactly what any operand classifies.
    Union,
    /// The owner classifies exactly what every operand classifies.
    Intersection,
    /// The owner classifies what the first operand classifies, less everything the rest classify.
    Difference,
    /// The owner and its operands share no instances. Carries no inclusion entailment.
    Disjoint,
}

impl TypeIndex {
    /// This index after `resolution` gained implied TypeFeaturing relationships and nothing else.
    ///
    /// TypeFeaturing is not a specialization, so it reaches neither the closure nor effective
    /// typing nor end features: `featuring` is the only fact it can change.
    pub(crate) fn with_settled_featuring(
        self,
        storage: &SemanticModelStorage,
        resolution: &ResolutionResults,
    ) -> Result<Self, ResolutionError> {
        Ok(Self {
            featuring: Self::derive_featuring(storage, resolution)?,
            ..self
        })
    }

    fn derive_featuring(
        storage: &SemanticModelStorage,
        resolution: &ResolutionResults,
    ) -> Result<Rows<(DeclarationId, FactProvenance)>, ResolutionError> {
        let count = storage.declarations.len();
        let mut direct_featuring = Vec::new();
        let mut chaining = Vec::new();
        let mut edge = |source: DeclarationId,
                        target: DeclarationId,
                        kind: ReferenceKind,
                        provenance: FactProvenance| match kind {
            ReferenceKind::TypeFeaturing => direct_featuring.push((source, (target, provenance))),
            ReferenceKind::FeatureChaining => chaining.push((source, (target, provenance))),
            _ => {}
        };
        for (index, reference) in storage.references.iter().enumerate() {
            let id =
                AuthoredReferenceId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
            if let Some(ResolutionStatus::Resolved(target)) = resolution.outcome(id) {
                edge(
                    reference.source,
                    target,
                    reference.kind,
                    FactProvenance::Authored,
                );
            }
        }
        for relationship in resolution.implied_relationships.iter() {
            edge(
                relationship.source,
                relationship.target,
                relationship.kind,
                FactProvenance::Implied,
            );
        }
        let direct_featuring = Rows::build(count, direct_featuring)?;
        let chaining = Rows::build(count, chaining)?;

        // `deriveFeatureFeaturingType` is an owner-side fixed point over canonical facts: direct
        // TypeFeaturing targets are retained with their provenance, while a chaining feature
        // contributes the already-derived featuring types of its first/only resolved target. Each
        // pass reads only the prior vector and applies its changes after the pass completes, so
        // traversal order cannot affect the answer. A path adds at most one declaration per hop;
        // `count` passes therefore cover every simple path, including cycles with a reachable
        // direct fact.
        let mut featuring_rows = Vec::with_capacity(count);
        for index in 0..count {
            let declaration =
                DeclarationId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
            featuring_rows.push(
                direct_featuring
                    .row(declaration)
                    .iter()
                    .copied()
                    .collect::<std::collections::BTreeSet<_>>(),
            );
        }
        let mut chained = Vec::new();
        for index in 0..count {
            let source = DeclarationId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
            if !chaining.row(source).is_empty() {
                chained.push(source);
            }
        }
        for _ in 0..count {
            let mut updates = Vec::new();
            for source in chained.iter().copied() {
                let mut next_row = featuring_rows[source.index()].clone();
                for (target, _) in chaining.row(source) {
                    let Some(target_row) = featuring_rows.get(target.index()) else {
                        return Err(ResolutionError::InvalidStorage);
                    };
                    next_row.extend(
                        target_row
                            .iter()
                            .map(|(featuring, _)| (*featuring, FactProvenance::Implied)),
                    );
                }
                if next_row != featuring_rows[source.index()] {
                    updates.push((source, next_row));
                }
            }
            if updates.is_empty() {
                break;
            }
            for (source, next_row) in updates {
                featuring_rows[source.index()] = next_row;
            }
        }
        let mut featuring = Vec::new();
        for (index, targets) in featuring_rows.into_iter().enumerate() {
            let source = DeclarationId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
            featuring.extend(targets.into_iter().map(|target| (source, target)));
        }
        Rows::build(count, featuring)
    }

    pub(crate) fn build(
        storage: &SemanticModelStorage,
        resolution: &ResolutionResults,
    ) -> Result<Self, ResolutionError> {
        let count = storage.declarations.len();
        let specialization = SpecializationClosure::build(storage, resolution)?;

        let mut direct_types = Vec::new();
        let mut supertypes = Vec::new();
        let mut ordered_edges = Vec::new();
        let mut subtypes = Vec::new();
        let mut edge = |source: DeclarationId,
                        target: DeclarationId,
                        kind: ReferenceKind,
                        provenance: FactProvenance| {
            if let Some(scopes) = edge_scopes(kind) {
                supertypes.push((source, (target, scopes)));
                ordered_edges.push((source, target));
                subtypes.push((target, (source, scopes)));
            }
            if kind == ReferenceKind::FeatureTyping {
                direct_types.push((source, (target, provenance)));
            }
        };

        for (index, reference) in storage.references.iter().enumerate() {
            let id =
                AuthoredReferenceId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
            if let Some(ResolutionStatus::Resolved(target)) = resolution.outcome(id) {
                edge(
                    reference.source,
                    target,
                    reference.kind,
                    FactProvenance::Authored,
                );
            }
        }
        for relationship in resolution.implied_relationships.iter() {
            edge(
                relationship.source,
                relationship.target,
                relationship.kind,
                FactProvenance::Implied,
            );
        }

        let direct_types = Rows::build(count, direct_types)?;
        let supertypes = Rows::build(count, supertypes)?;
        let ordered_generals =
            crate::resolve::end_features::ordered_direct_generals(count, ordered_edges)?
                .into_iter()
                .map(Vec::into_boxed_slice)
                .collect::<Box<[_]>>();
        let subtypes = Rows::build(count, subtypes)?;

        // Effective typing walks the feature-specialization chain and collects what each feature
        // on it is typed by. A feature that declares no typing of its own is not untyped: KerML
        // gives it the typing of the feature it subsets or redefines, which is the rule the legacy
        // conformance check depended on and could only express as "an untyped feature always
        // conforms".
        let canonical_effective = derive_effective_types(storage, resolution)?;
        let mut effective = Vec::new();
        for index in 0..count {
            let declaration =
                DeclarationId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
            effective.extend(
                canonical_effective
                    .row(declaration)
                    .iter()
                    .map(|entry| (declaration, *entry)),
            );
        }
        let effective_types = Rows::build(count, effective)?;

        // Ordinals are per `(source, kind)` and assigned in authored order, so sorting the row by
        // `(ordinal, operator)` recovers the authored sequence -- which `Difference` needs, since
        // its first operand is the type being reduced and the rest are exclusions.
        let mut set_operands = Vec::new();
        for (index, reference) in storage.references.iter().enumerate() {
            let Some(operator) = set_operator(reference.kind) else {
                continue;
            };
            let id =
                AuthoredReferenceId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
            // Only a settled single target contributes an operand: an unresolved or ambiguous one
            // would make the operand set silently smaller than the author wrote, and a set
            // entailment computed over a short set is not a weaker answer but a wrong one.
            if let Some(ResolutionStatus::Resolved(target)) = resolution.outcome(id) {
                set_operands.push((reference.source, (reference.ordinal, operator, target)));
            }
        }
        let set_operands = Rows::build(count, set_operands)?;

        let mut authored_ends = vec![0u32; count];
        for (index, facts) in storage.declaration_facts.iter().enumerate() {
            if facts.positional_end.is_none() {
                continue;
            }
            let Some(owner) = storage
                .declarations
                .get(index)
                .and_then(|declaration| declaration.owner)
            else {
                continue;
            };
            let slot = authored_ends
                .get_mut(owner.index())
                .ok_or(ResolutionError::InvalidStorage)?;
            *slot = slot.checked_add(1).ok_or(ResolutionError::Capacity)?;
        }
        let mut effective_ends = authored_ends.clone();
        for index in 0..count {
            let declaration =
                DeclarationId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
            for (ancestor, _) in specialization.entries(declaration) {
                let inherited = authored_ends
                    .get(ancestor.index())
                    .copied()
                    .unwrap_or_default();
                let slot = effective_ends
                    .get_mut(index)
                    .ok_or(ResolutionError::InvalidStorage)?;
                *slot = (*slot).max(inherited);
            }
        }

        let featuring = Self::derive_featuring(storage, resolution)?;
        let mut variable_featuring_requires_snapshots = vec![false; count];
        for membership in storage.memberships.iter() {
            if membership.kind != MembershipKind::Feature {
                continue;
            }
            let Some(facts) = storage.declaration_facts(membership.member) else {
                return Err(ResolutionError::InvalidStorage);
            };
            if facts.modifiers.var {
                let slot = variable_featuring_requires_snapshots
                    .get_mut(membership.member.index())
                    .ok_or(ResolutionError::InvalidStorage)?;
                *slot = true;
            }
        }
        let variant_members = crate::resolve::usage_composition::variant_member_flags(storage)?;
        let end_features = derive_end_features(storage, &ordered_generals)?;

        Ok(Self {
            variant_members,
            specialization,
            direct_types,
            supertypes,
            ordered_generals,
            subtypes,
            effective_types,
            featuring,
            variable_featuring_requires_snapshots: variable_featuring_requires_snapshots
                .into_boxed_slice(),
            set_operands,
            authored_ends: authored_ends.into_boxed_slice(),
            effective_ends: effective_ends.into_boxed_slice(),
            end_features,
            anything: match resolve_library_specialization_anchor(storage, "Base::Anything") {
                LibrarySpecializationAnchor::Resolved(anchor) => Some(anchor),
                _ => None,
            },
            binary_link: BinaryLinkAnchor(resolve_library_specialization_anchor(
                storage,
                "Links::BinaryLink",
            )),
            usage_time_variation_anchors: UsageTimeVariationAnchors {
                occurrence: resolve_library_specialization_anchor(
                    storage,
                    "Occurrences::Occurrence",
                ),
                self_link: resolve_library_specialization_anchor(storage, "Links::SelfLink"),
                happens_link: resolve_library_specialization_anchor(
                    storage,
                    "Occurrences::HappensLink",
                ),
                action: resolve_library_specialization_anchor(storage, "Actions::Action"),
            },
        })
    }

    /// Derives SysML `Usage::mayTimeVary` from one dependency-complete effective fact family.
    ///
    /// The order preserves the normative conjunction's useful short circuits. In particular, a
    /// package-owned Usage has no `owningType` and is definitively false even in a publication
    /// that intentionally admitted no standard libraries.
    pub(crate) fn usage_may_time_vary(
        &self,
        storage: &SemanticModelStorage,
        usage: DeclarationId,
    ) -> UsageTimeVariationOutcome {
        if storage.declaration(usage).is_none() {
            return UsageTimeVariationOutcome::Unresolved;
        }
        let Some(owning_type) = Self::owning_type(storage, usage) else {
            return UsageTimeVariationOutcome::Resolved(false);
        };
        match self.specializes_occurrence(owning_type) {
            UsageTimeVariationOutcome::Resolved(true) => {}
            UsageTimeVariationOutcome::Resolved(false) => {
                return UsageTimeVariationOutcome::Resolved(false)
            }
            other => return other,
        }
        let Some(facts) = storage.declaration_facts(usage) else {
            return UsageTimeVariationOutcome::Unresolved;
        };
        if facts.modifiers.portion || facts.portion_kind.is_some() {
            return UsageTimeVariationOutcome::Resolved(false);
        }
        for anchor in [
            &self.usage_time_variation_anchors.self_link,
            &self.usage_time_variation_anchors.happens_link,
        ] {
            match self.specializes_library_anchor(usage, anchor) {
                UsageTimeVariationOutcome::Resolved(true) => {
                    return UsageTimeVariationOutcome::Resolved(false)
                }
                UsageTimeVariationOutcome::Resolved(false) => {}
                other => return other,
            }
        }
        // `Usage::isComposite` is the complement of the canonical effective reference fact.
        // Specialized ReferenceUsage productions carry their metaclass in the declaration kind,
        // while occurrence-shaped `ref part`/`ref action` forms carry the authored prefix fact.
        if !self.usage_is_reference(storage, usage).unwrap_or(false) {
            match self.specializes_library_anchor(usage, &self.usage_time_variation_anchors.action)
            {
                UsageTimeVariationOutcome::Resolved(true) => {
                    return UsageTimeVariationOutcome::Resolved(false)
                }
                UsageTimeVariationOutcome::Resolved(false) => {}
                other => return other,
            }
        }
        UsageTimeVariationOutcome::Resolved(true)
    }

    /// KerML `Feature::owningType`: the owner of `feature` when that owner is a Type rather than
    /// a package-like namespace (a package-owned feature has no owning type).
    pub(crate) fn owning_type(
        storage: &SemanticModelStorage,
        feature: DeclarationId,
    ) -> Option<DeclarationId> {
        crate::resolve::usage_composition::owning_type(storage, feature)
    }

    /// Whether `declaration` is or specializes the source-role-verified `Occurrences::Occurrence`
    /// anchor, or why that cannot be settled.
    pub(crate) fn specializes_occurrence(
        &self,
        declaration: DeclarationId,
    ) -> UsageTimeVariationOutcome {
        self.specializes_library_anchor(declaration, &self.usage_time_variation_anchors.occurrence)
    }

    /// KerML `Feature::isVariable` for one Feature, or `None` when the declaration is not a
    /// Feature and the property does not apply.
    ///
    /// SysML `Usage::mayTimeVary` redefines `isVariable` as a derived property, so a Usage answers
    /// through [`Self::usage_may_time_vary`]. Any other (KerML) Feature carries the authored fact:
    /// `var` sets it, and `const` sets it too because `isConstant implies isVariable`
    /// (`validateFeatureConstantIsVariable`; the Pilot's `FeatureAdapter.setIsVariableIfConstant`).
    pub(crate) fn feature_is_variable(
        &self,
        storage: &SemanticModelStorage,
        feature: DeclarationId,
    ) -> Option<UsageTimeVariationOutcome> {
        let declaration = storage.declaration(feature)?;
        if crate::resolve::is_usage_declaration(declaration.kind) {
            return Some(self.usage_may_time_vary(storage, feature));
        }
        if !crate::resolve::is_feature_declaration(declaration.kind) {
            return None;
        }
        let Some(facts) = storage.declaration_facts(feature) else {
            return Some(UsageTimeVariationOutcome::Unresolved);
        };
        Some(UsageTimeVariationOutcome::Resolved(
            facts.modifiers.var || facts.modifiers.constant,
        ))
    }

    /// The effective SysML `Usage::isReference` fact (`not isComposite`) shared by its own
    /// derivation and every predicate, such as `mayTimeVary`, that consumes the complementary
    /// `isComposite` value. `None` when `usage` is not a Usage.
    ///
    /// A Usage is composite unless one of these makes it referential, exactly as the Pilot sets
    /// `isComposite`:
    /// - an authored `ref` prefix;
    /// - a metaclass that is never composite (`AttributeUsage`, `ReferenceUsage`,
    ///   `PerformActionUsage`, `SuccessionAsUsage`, `BindingConnectorAsUsage`, and an `event`
    ///   occurrence, whose constructors clear `isComposite`);
    /// - SysML 8.3.6.4 `validateUsageIsReferential`, which the Pilot's `UsageAdapter.postProcess`
    ///   satisfies by construction: a direction, an end feature, or no expected featuring type
    ///   (`UsageUtil.getExpectedFeaturingTypeOf`: the owning type of a FeatureMembership, or, for
    ///   a variant of a variation usage, that usage's own expected featuring type);
    /// - `validatePortUsageIsReference`: a port usage whose expected featuring type is not a port
    ///   definition or port usage (`PortUsageAdapter.postProcess`).
    pub(crate) fn usage_is_reference(
        &self,
        storage: &SemanticModelStorage,
        usage: DeclarationId,
    ) -> Option<bool> {
        crate::resolve::usage_composition::usage_is_reference(storage, &self.variant_members, usage)
    }

    fn specializes_library_anchor(
        &self,
        declaration: DeclarationId,
        anchor: &LibrarySpecializationAnchor,
    ) -> UsageTimeVariationOutcome {
        match anchor {
            LibrarySpecializationAnchor::Resolved(anchor) => UsageTimeVariationOutcome::Resolved(
                declaration == *anchor
                    || self.specialization.reaches(
                        declaration,
                        *anchor,
                        ScopeBits::AnySpecialization,
                    ),
            ),
            LibrarySpecializationAnchor::Missing => UsageTimeVariationOutcome::Unresolved,
            LibrarySpecializationAnchor::Ambiguous(candidates) => {
                let reaches = candidates
                    .iter()
                    .filter(|anchor| {
                        declaration == **anchor
                            || self.specialization.reaches(
                                declaration,
                                **anchor,
                                ScopeBits::AnySpecialization,
                            )
                    })
                    .count();
                if reaches == 0 {
                    UsageTimeVariationOutcome::Resolved(false)
                } else if reaches == candidates.len() {
                    UsageTimeVariationOutcome::Resolved(true)
                } else {
                    UsageTimeVariationOutcome::Ambiguous
                }
            }
        }
    }

    /// The single featuring type of `declaration`, if its canonical fact row has one target.
    /// Call [`Self::featuring_types`] when a consumer can represent every authored/derived target.
    pub(crate) fn featuring_type(&self, declaration: DeclarationId) -> Option<DeclarationId> {
        let row = self.featuring.row(declaration);
        (row.len() == 1).then(|| row[0].0)
    }

    /// Every canonical effective featuring type, with its provenance.
    pub(crate) fn featuring_types(
        &self,
        declaration: DeclarationId,
    ) -> &[(DeclarationId, FactProvenance)] {
        self.featuring.row(declaration)
    }

    pub(crate) fn featuring_requires_snapshots(&self, declaration: DeclarationId) -> bool {
        self.variable_featuring_requires_snapshots
            .get(declaration.index())
            .copied()
            .unwrap_or(false)
    }

    pub(crate) fn specialization(&self) -> &SpecializationClosure {
        &self.specialization
    }

    pub(crate) fn direct_types(
        &self,
        declaration: DeclarationId,
    ) -> &[(DeclarationId, FactProvenance)] {
        self.direct_types.row(declaration)
    }

    /// Declarations `declaration` directly specializes, with the scopes of each edge.
    pub(crate) fn supertypes(&self, declaration: DeclarationId) -> &[(DeclarationId, u8)] {
        self.supertypes.row(declaration)
    }

    /// `declaration`'s direct supertypes in `ownedSpecialization` order; see
    /// [`TypeIndex::ordered_generals`].
    pub(crate) fn ordered_generals(&self, declaration: DeclarationId) -> &[DeclarationId] {
        self.ordered_generals
            .get(declaration.index())
            .map(|row| &**row)
            .unwrap_or_default()
    }

    /// Declarations that directly specialize `declaration`, with the scopes of each edge.
    pub(crate) fn subtypes(&self, declaration: DeclarationId) -> &[(DeclarationId, u8)] {
        self.subtypes.row(declaration)
    }

    pub(crate) fn effective_types(
        &self,
        declaration: DeclarationId,
    ) -> &[(DeclarationId, EffectiveTypeSource)] {
        self.effective_types.row(declaration)
    }

    /// The type-relationship operands `declaration` owns, in authored order.
    pub(crate) fn set_operands(
        &self,
        declaration: DeclarationId,
    ) -> &[(u32, SetOperator, DeclarationId)] {
        self.set_operands.row(declaration)
    }

    /// The operands of one operator on `declaration`, in authored order.
    ///
    /// Authored order is the row order because ordinals are assigned in it; `Difference` reads the
    /// first entry as the reduced type and the remainder as exclusions, and a second `differences`
    /// clause continues that same list rather than starting a new one.
    pub(crate) fn operands_of(
        &self,
        declaration: DeclarationId,
        operator: SetOperator,
    ) -> impl Iterator<Item = DeclarationId> + '_ {
        self.set_operands(declaration)
            .iter()
            .filter(move |(_, candidate, _)| *candidate == operator)
            .map(|(_, _, target)| *target)
    }
}

impl TypeIndex {
    /// How many positional connector ends `declaration` authors itself.
    pub(crate) fn authored_ends(&self, declaration: DeclarationId) -> u32 {
        self.authored_ends
            .get(declaration.index())
            .copied()
            .unwrap_or_default()
    }

    /// KerML `Type::endFeature` of `declaration`: its owned ends in authored order, then the ends
    /// it inherits unredefined. See [`TypeIndex::end_features`] for the derivation.
    pub(crate) fn end_features(
        &self,
        declaration: DeclarationId,
    ) -> impl Iterator<Item = OwnedEndFeature> + '_ {
        self.end_features
            .row(declaration)
            .iter()
            .map(|(_, end)| *end)
    }

    /// KerML `Feature::type` of `declaration`: its effective types with redundant ones removed.
    ///
    /// A type is redundant when another of the feature's types specializes it (the Pilot's
    /// `FeatureAdapter.removeRedundantTypes`), so a feature typed `Thing` that also inherits
    /// `Anything` along a library subsetting has the one type `Thing`. Types that specialize each
    /// other through a cycle are both kept: neither is the more specific. Identity order.
    pub(crate) fn feature_types(&self, declaration: DeclarationId) -> Vec<DeclarationId> {
        let mut types = self
            .effective_types(declaration)
            .iter()
            .map(|(target, _)| *target)
            .collect::<Vec<_>>();
        types.sort_unstable();
        types.dedup();
        let redundant = |general: DeclarationId| {
            types.iter().any(|specific| {
                *specific != general && Some(general) == self.anything
                    || *specific != general
                        && self.specialization.reaches(
                            *specific,
                            general,
                            ScopeBits::AnySpecialization,
                        )
                        && !self.specialization.reaches(
                            general,
                            *specific,
                            ScopeBits::AnySpecialization,
                        )
            })
        };
        types
            .iter()
            .copied()
            .filter(|general| !redundant(*general))
            .collect()
    }

    /// Whether `declaration` is or specializes `Links::BinaryLink`, or `None` when this
    /// publication has no single resolved anchor to answer against.
    pub(crate) fn specializes_binary_link(&self, declaration: DeclarationId) -> Option<bool> {
        match self.specializes_library_anchor(declaration, &self.binary_link.0) {
            UsageTimeVariationOutcome::Resolved(conforms) => Some(conforms),
            UsageTimeVariationOutcome::Unresolved | UsageTimeVariationOutcome::Ambiguous => None,
        }
    }

    /// How many positional ends `declaration` has, counting those it inherits.
    pub(crate) fn effective_ends(&self, declaration: DeclarationId) -> u32 {
        self.effective_ends
            .get(declaration.index())
            .copied()
            .unwrap_or_default()
    }
}

/// Derives every declaration's KerML `Type::endFeature` row; see [`TypeIndex::end_features`].
fn derive_end_features(
    storage: &SemanticModelStorage,
    ordered_generals: &[Box<[DeclarationId]>],
) -> Result<Rows<(u32, OwnedEndFeature)>, ResolutionError> {
    let count = storage.declarations.len();
    let ends = crate::resolve::end_features::derive_end_features(
        count,
        &storage.owned_end_features,
        |declaration| {
            ordered_generals
                .get(declaration.index())
                .map(|row| &**row)
                .unwrap_or_default()
                .iter()
                .copied()
        },
    )?;
    let mut pairs = Vec::new();
    for (index, row) in ends.into_iter().enumerate() {
        let declaration =
            DeclarationId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
        for (position, end) in row.into_iter().enumerate() {
            let position = u32::try_from(position).map_err(|_| ResolutionError::Capacity)?;
            pairs.push((declaration, (position, end)));
        }
    }
    Rows::build(count, pairs)
}

/// The set operation one reference kind states, or `None` if it states none.
pub(crate) fn set_operator(kind: ReferenceKind) -> Option<SetOperator> {
    match kind {
        ReferenceKind::Unioning => Some(SetOperator::Union),
        ReferenceKind::Intersecting => Some(SetOperator::Intersection),
        ReferenceKind::Differencing => Some(SetOperator::Difference),
        ReferenceKind::Disjoining => Some(SetOperator::Disjoint),
        _ => None,
    }
}

/// The scopes a tagged edge or path belongs to, in the fixed published order.
pub(crate) fn scopes_of(bits: u8) -> impl Iterator<Item = ScopeBits> {
    ScopeBits::ALL
        .into_iter()
        .filter(move |scope| bits & scope.bit() != 0)
}

/// Marks each declaration whose strongly connected component is entirely closed and does not
/// contain `Base::Anything`.
///
/// KerML 7.3.2.3: specialization cycles mean shared extent; "no cycle of valid types can be
/// entirely closed, unless it includes the type Anything."
fn closed_cycles_without_anything(
    direct: &[Vec<(DeclarationId, u8)>],
    closure: &[Vec<(DeclarationId, u8)>],
    anything: Option<DeclarationId>,
) -> Result<Box<[bool]>, ResolutionError> {
    let count = closure.len();
    let mut invalid = vec![false; count];
    for index in 0..count {
        let id = DeclarationId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
        if !closure[index].iter().any(|(ancestor, _)| *ancestor == id) {
            continue;
        }
        let mut scc = vec![id];
        for (ancestor, _) in &closure[index] {
            if *ancestor == id {
                continue;
            }
            if closure[ancestor.index()]
                .iter()
                .any(|(back, _)| *back == id)
            {
                scc.push(*ancestor);
            }
        }
        scc.sort_unstable();
        scc.dedup();
        if anything.is_some_and(|anything| scc.binary_search(&anything).is_ok()) {
            continue;
        }
        let escaped = scc.iter().any(|member| {
            direct[member.index()]
                .iter()
                .any(|(target, _)| scc.binary_search(target).is_err())
        });
        if !escaped {
            invalid[index] = true;
        }
    }
    Ok(invalid.into_boxed_slice())
}

/// Saturates the direct edges into their transitive closure.
///
/// A path's scopes are the intersection of its edges' scopes, and an entry carries the union over
/// every path that reaches it. Strongly connected components are visited after every component
/// they reach, so the rows a component reads outside itself are already final: an acyclic
/// declaration is computed once, and a cycle is iterated to its least fixed point within the
/// component.
pub(crate) fn saturate(
    direct: &[Vec<(DeclarationId, u8)>],
    count: usize,
) -> Result<Vec<Vec<(DeclarationId, u8)>>, ResolutionError> {
    if direct.len() != count
        || direct
            .iter()
            .flatten()
            .any(|(parent, _)| parent.index() >= count)
    {
        return Err(ResolutionError::InvalidStorage);
    }
    let parents: Vec<Vec<DeclarationId>> = direct
        .iter()
        .map(|row| row.iter().map(|(parent, _)| *parent).collect())
        .collect();
    let mut closure: Vec<Vec<(DeclarationId, u8)>> = vec![Vec::new(); count];
    let mut row = Vec::new();
    visit_components_targets_first(&parents, |component, _| {
        let is_cyclic = component.len() > 1
            || parents[component[0]]
                .iter()
                .any(|parent| parent.index() == component[0]);
        // Rows only grow from empty over the finite `(DeclarationId, u8)` domain, so iteration
        // inside a cyclic component always converges.
        loop {
            let mut changed = false;
            for member in component.iter().copied() {
                row.clear();
                for (parent, parent_scopes) in &direct[member] {
                    row.push((*parent, *parent_scopes));
                    for (ancestor, ancestor_scopes) in &closure[parent.index()] {
                        let scopes = parent_scopes & ancestor_scopes;
                        if scopes != 0 {
                            row.push((*ancestor, scopes));
                        }
                    }
                }
                merge_scopes(&mut row);
                if row != closure[member] {
                    closure[member] = row.clone();
                    changed = true;
                }
            }
            if !is_cyclic || !changed {
                return Ok::<(), ResolutionError>(());
            }
        }
    })?;
    Ok(closure)
}

/// Sorts one row and folds repeated ancestors into a single entry carrying every scope that
/// reaches it.
pub(crate) fn merge_scopes(row: &mut Vec<(DeclarationId, u8)>) {
    row.sort_unstable();
    let mut written = 0usize;
    for read in 0..row.len() {
        if written > 0 && row[written - 1].0 == row[read].0 {
            row[written - 1].1 |= row[read].1;
            continue;
        }
        row[written] = row[read];
        written += 1;
    }
    row.truncate(written);
}

#[cfg(test)]
mod tests {
    use super::{edge_scopes, saturate, ScopeBits};
    use crate::model::{DeclarationId, ReferenceKind};

    #[test]
    fn transitive_redefinitions_preserve_scope_across_a_competing_typing_path() {
        let id = |index| DeclarationId::from_index(index).unwrap();
        let redefinition = edge_scopes(ReferenceKind::Redefinition).unwrap();
        let typing = edge_scopes(ReferenceKind::FeatureTyping).unwrap();
        let direct = vec![
            vec![(id(1), redefinition), (id(5), typing)],
            vec![(id(2), redefinition)],
            vec![(id(3), redefinition)],
            vec![(id(4), redefinition)],
            vec![],
            vec![(id(4), typing)],
        ];
        let closure = saturate(&direct, direct.len()).unwrap();
        let redefined: Vec<_> = closure[0]
            .iter()
            .filter(|(_, scopes)| scopes & ScopeBits::Redefinition.bit() != 0)
            .map(|(ancestor, _)| *ancestor)
            .collect();
        assert_eq!(redefined, vec![id(1), id(2), id(3), id(4)]);
        assert_eq!(closure[0].last(), Some(&(id(5), typing)));
    }
}
