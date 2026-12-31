//! Phase 3: the name and scope indexes the solver looks names up in.

use std::collections::HashMap;
use std::collections::HashSet;

use crate::index::documents::record_visited_index_entries;
use crate::lower::facts::Declaration;
use crate::lower::facts::DeclarationFacts;
use crate::lower::facts::MembershipRecord;
use crate::model::DeclarationId;
use crate::model::DeclarationKind;
use crate::model::MembershipKind;
use crate::model::NameId;
use crate::model::ReferenceKind;
use crate::model::Visibility;
use crate::resolve::record_lookup;
use crate::resolve::results::EffectiveNameFacts;
use crate::resolve::results::EffectiveNameOutcome;
use crate::resolve::results::ResolutionError;
use crate::resolve::results::ResolutionStatus;
use crate::resolve::results::ResolutionWork;
use crate::resolve::DeclarationDomain;
use crate::resolve::ResolutionIndexes;
use crate::resolve::ResolutionReferenceFact;
use crate::MembershipRole;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct NameKey {
    pub(crate) owner: Option<DeclarationId>,
    pub(crate) name: NameId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CandidateRange {
    pub(crate) start: u32,
    pub(crate) len: u32,
}

impl CandidateRange {
    pub(crate) fn from_bounds(start: usize, end: usize) -> Result<Self, ResolutionError> {
        let start = u32::try_from(start).map_err(|_| ResolutionError::Capacity)?;
        let len = u32::try_from(
            end.checked_sub(start as usize)
                .ok_or(ResolutionError::InvalidStorage)?,
        )
        .map_err(|_| ResolutionError::Capacity)?;
        start.checked_add(len).ok_or(ResolutionError::Capacity)?;
        Ok(Self { start, len })
    }

    pub(crate) fn slice<'a, T>(&self, values: &'a [T]) -> Option<&'a [T]> {
        let end = self.start.checked_add(self.len)?;
        values.get(self.start as usize..end as usize)
    }
}

/// `(owner, name) -> candidates`, stored owner-major in compressed-row form.
///
/// Owner slot 0 is the root scope and slot `i + 1` is declaration `i`. `owner_starts[slot]..
/// owner_starts[slot + 1]` are that owner's keys, whose `names` are ascending, and
/// `candidate_starts[key]..candidate_starts[key + 1]` are the key's ascending candidates. This is
/// the canonical `(owner, name, candidate)` order without repeating the owner per key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NameIndex {
    owner_starts: Box<[u32]>,
    names: Box<[NameId]>,
    candidate_starts: Box<[u32]>,
    pub(crate) candidates: Box<[DeclarationId]>,
}

/// Effective member enumeration for any lexical scope, including the root scope.
///
/// Owned, imported and inherited candidates are merged per scope when enumerated, from the
/// published origin-specific indexes, rather than materialised for every scope at publication.
/// Lookup by a particular name continues to use the canonical origin-specific indexes so
/// shadowing and ambiguity retain their semantic meaning.
#[derive(Debug, Clone, Copy)]
pub(crate) struct EffectiveScopes<'a> {
    direct: &'a NameIndex,
    imported: &'a NameIndex,
    inherited: &'a InheritedNameIndex,
}

impl<'a> EffectiveScopes<'a> {
    pub(crate) fn new(
        direct: &'a NameIndex,
        imported: &'a NameIndex,
        inherited: &'a InheritedNameIndex,
    ) -> Self {
        Self {
            direct,
            imported,
            inherited,
        }
    }

    /// Whether any effective member of `owner` satisfies `predicate`, without materialising them.
    pub(crate) fn any_member(
        &self,
        owner: Option<DeclarationId>,
        mut predicate: impl FnMut(DeclarationId) -> bool,
    ) -> bool {
        for index in [self.direct, self.imported] {
            for (_, candidates) in index.entries_for_owner(owner) {
                if candidates.iter().any(|&member| predicate(member)) {
                    return true;
                }
            }
        }
        self.inherited
            .entries_for_owner(owner)
            .any(|(_, candidates)| candidates.iter().any(|&member| predicate(member)))
    }

    /// Replaces `members` with the sorted, deduplicated effective members of `owner`.
    pub(crate) fn members_into(
        &self,
        owner: Option<DeclarationId>,
        members: &mut Vec<DeclarationId>,
    ) {
        members.clear();
        self.append_members(owner, members);
        members.sort_unstable();
        members.dedup();
    }

    /// Appends the effective members of `owner`, unsorted and possibly repeated.
    pub(crate) fn append_members(
        &self,
        owner: Option<DeclarationId>,
        members: &mut Vec<DeclarationId>,
    ) {
        let before = members.len();
        for index in [self.direct, self.imported] {
            for (_, candidates) in index.entries_for_owner(owner) {
                members.extend_from_slice(candidates);
            }
        }
        for (_, candidates) in self.inherited.entries_for_owner(owner) {
            members.extend_from_slice(candidates);
        }
        record_visited_index_entries(members.len() - before);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EffectiveVisibility {
    Public,
    Private,
    Protected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EffectiveMembership {
    pub(crate) visibility: EffectiveVisibility,
    /// The authored membership kind, retained so inspection need not rescan the record table.
    pub(crate) kind: MembershipKind,
    /// Whether the visibility above was written or defaulted.
    pub(crate) authored: bool,
    pub(crate) role: Option<MembershipRole>,
}

/// Dense, declaration-aligned membership facts used by resolution. Authored `Default` is settled
/// once here, with its owning declaration context, rather than being reinterpreted by each lookup.
#[derive(Debug)]
pub(crate) struct MembershipIndex {
    pub(crate) by_declaration: Box<[EffectiveMembership]>,
}

impl MembershipIndex {
    pub(crate) fn build(
        declarations: &[Declaration],
        memberships: &[MembershipRecord],
    ) -> Result<Self, ResolutionError> {
        let mut by_declaration = vec![None; declarations.len()];
        for membership in memberships {
            let declaration = declarations
                .get(membership.member.index())
                .ok_or(ResolutionError::InvalidStorage)?;
            let slot = by_declaration
                .get_mut(membership.member.index())
                .ok_or(ResolutionError::InvalidStorage)?;
            if slot.is_some()
                || matches!(declaration.kind, DeclarationKind::Import)
                    != matches!(membership.kind, MembershipKind::Import)
            {
                return Err(ResolutionError::InvalidStorage);
            }
            let visibility = match membership.visibility {
                Visibility::Public => EffectiveVisibility::Public,
                Visibility::Private => EffectiveVisibility::Private,
                Visibility::Protected => EffectiveVisibility::Protected,
                // KerML/SysML: a membership without authored visibility is public, whatever kind
                // of namespace owns it; only an import defaults to private (spec42 issue #231).
                Visibility::Default if membership.kind == MembershipKind::Import => {
                    EffectiveVisibility::Private
                }
                Visibility::Default => EffectiveVisibility::Public,
            };
            *slot = Some(EffectiveMembership {
                visibility,
                kind: membership.kind,
                authored: membership.visibility != Visibility::Default,
                role: membership.role,
            });
        }
        let by_declaration = by_declaration
            .into_iter()
            .collect::<Option<Vec<_>>>()
            .ok_or(ResolutionError::InvalidStorage)?;
        Ok(Self {
            by_declaration: by_declaration.into_boxed_slice(),
        })
    }

    pub(crate) fn get(&self, declaration: DeclarationId) -> Option<EffectiveMembership> {
        self.by_declaration.get(declaration.index()).copied()
    }

    pub(crate) fn is_public(&self, declaration: DeclarationId) -> bool {
        self.get(declaration)
            .is_some_and(|membership| membership.visibility == EffectiveVisibility::Public)
    }
}

impl NameIndex {
    /// Merge ephemeral private memberships without changing the exported import index.
    pub(crate) fn with_additional(
        self,
        additional: &[(NameKey, DeclarationId)],
    ) -> Result<Self, ResolutionError> {
        if additional.is_empty() {
            return Ok(self);
        }
        let mut entries = additional.to_vec();
        entries
            .try_reserve(self.candidates.len())
            .map_err(|_| ResolutionError::Capacity)?;
        for slot in 0..self.owner_starts.len().saturating_sub(1) {
            let owner = owner_for_slot(slot)?;
            for (name, candidates) in self.entries_for_slot(slot) {
                for candidate in candidates {
                    entries.push((NameKey { owner, name }, *candidate));
                }
            }
        }
        Self::build(entries)
    }

    pub(crate) fn build(
        mut entries: Vec<(NameKey, DeclarationId)>,
    ) -> Result<Self, ResolutionError> {
        entries.sort_by_key(name_entry_sort_key);
        entries.dedup();

        let slots = entries
            .last()
            .map_or(0, |(key, _)| owner_slot(key.owner).saturating_add(1));
        let mut rows = NameRowWriter::new();
        rows.reserve(slots, entries.len(), entries.len())?;
        for row in entries.chunk_by(|left, right| left.0 == right.0) {
            let key = row[0].0;
            rows.begin_key(owner_slot(key.owner), key.name)?;
            for &(_, candidate) in row {
                rows.push_candidate(candidate)?;
            }
        }
        rows.finish()
    }

    fn keys_for_slot(&self, slot: usize) -> std::ops::Range<usize> {
        row_bounds(&self.owner_starts, slot).unwrap_or_default()
    }

    fn candidates_for_key(&self, key: usize) -> &[DeclarationId] {
        row_bounds(&self.candidate_starts, key)
            .and_then(|row| self.candidates.get(row))
            .unwrap_or_default()
    }

    fn entries_for_slot(&self, slot: usize) -> impl Iterator<Item = (NameId, &[DeclarationId])> {
        let keys = self.keys_for_slot(slot);
        let names = self.names.get(keys.clone()).unwrap_or_default();
        keys.zip(names)
            .map(|(key, &name)| (name, self.candidates_for_key(key)))
    }

    pub(crate) fn candidates(
        &self,
        owner: Option<DeclarationId>,
        name: NameId,
    ) -> &[DeclarationId] {
        let keys = self.keys_for_slot(owner_slot(owner));
        let names = self.names.get(keys.clone()).unwrap_or_default();
        let Ok(offset) = names.binary_search(&name) else {
            return &[];
        };
        let candidates = self.candidates_for_key(keys.start + offset);
        record_visited_index_entries(candidates.len());
        candidates
    }

    pub(crate) fn entries_for_owner(
        &self,
        owner: Option<DeclarationId>,
    ) -> impl Iterator<Item = (NameId, &[DeclarationId])> {
        self.entries_for_slot(owner_slot(owner))
    }
}

/// Row `row` of a compressed-row table: `starts[row]..starts[row + 1]`, or `None` past the last.
pub(crate) fn row_bounds(starts: &[u32], row: usize) -> Option<std::ops::Range<usize>> {
    let &[start, end] = starts.get(row..)?.first_chunk::<2>()?;
    Some(start as usize..end as usize)
}

fn owner_slot(owner: Option<DeclarationId>) -> usize {
    owner.map_or(0, |owner| owner.index().saturating_add(1))
}

/// Writes a [`NameIndex`]'s compressed rows from keys given in the index's own order.
///
/// Every growth is fallible, so an index too large for memory or for its `u32` offsets is a
/// [`ResolutionError::Capacity`], and a key out of order is [`ResolutionError::InvalidStorage`]
/// rather than a malformed index.
#[derive(Debug)]
struct NameRowWriter {
    owner_starts: Vec<u32>,
    names: Vec<NameId>,
    candidate_starts: Vec<u32>,
    candidates: Vec<DeclarationId>,
    last: Option<(usize, NameId)>,
    /// The largest row offset the index may store: `u32::MAX`, lowered only by tests.
    limit: u32,
}

impl NameRowWriter {
    fn new() -> Self {
        Self {
            owner_starts: Vec::new(),
            names: Vec::new(),
            candidate_starts: Vec::new(),
            candidates: Vec::new(),
            last: None,
            limit: u32::MAX,
        }
    }

    fn reserve(
        &mut self,
        slots: usize,
        keys: usize,
        candidates: usize,
    ) -> Result<(), ResolutionError> {
        let capacity = |_| ResolutionError::Capacity;
        self.owner_starts
            .try_reserve(slots.saturating_add(1))
            .map_err(capacity)?;
        self.names.try_reserve(keys).map_err(capacity)?;
        self.candidate_starts
            .try_reserve(keys.saturating_add(1))
            .map_err(capacity)?;
        self.candidates.try_reserve(candidates).map_err(capacity)
    }

    fn offset(&self, len: usize) -> Result<u32, ResolutionError> {
        u32::try_from(len)
            .ok()
            .filter(|&offset| offset <= self.limit)
            .ok_or(ResolutionError::Capacity)
    }

    /// Starts the row of `name` under owner `slot`; keys must strictly ascend.
    fn begin_key(&mut self, slot: usize, name: NameId) -> Result<(), ResolutionError> {
        if self.last.is_some_and(|last| last >= (slot, name)) {
            return Err(ResolutionError::InvalidStorage);
        }
        let key = self.offset(self.names.len())?;
        let start = self.offset(self.candidates.len())?;
        let rows = slot.checked_add(1).ok_or(ResolutionError::Capacity)?;
        if let Some(gap) = rows.checked_sub(self.owner_starts.len()) {
            self.owner_starts
                .try_reserve(gap)
                .map_err(|_| ResolutionError::Capacity)?;
            self.owner_starts.resize(rows, key);
        }
        self.names
            .try_reserve(1)
            .map_err(|_| ResolutionError::Capacity)?;
        self.candidate_starts
            .try_reserve(1)
            .map_err(|_| ResolutionError::Capacity)?;
        self.names.push(name);
        self.candidate_starts.push(start);
        self.last = Some((slot, name));
        Ok(())
    }

    fn push_candidate(&mut self, candidate: DeclarationId) -> Result<(), ResolutionError> {
        if self.last.is_none() {
            return Err(ResolutionError::InvalidStorage);
        }
        self.candidates
            .try_reserve(1)
            .map_err(|_| ResolutionError::Capacity)?;
        self.candidates.push(candidate);
        Ok(())
    }

    fn finish(mut self) -> Result<NameIndex, ResolutionError> {
        let keys = self.offset(self.names.len())?;
        let candidates = self.offset(self.candidates.len())?;
        self.owner_starts
            .try_reserve(1)
            .map_err(|_| ResolutionError::Capacity)?;
        self.candidate_starts
            .try_reserve(1)
            .map_err(|_| ResolutionError::Capacity)?;
        self.owner_starts.push(keys);
        self.candidate_starts.push(candidates);
        Ok(NameIndex {
            owner_starts: self.owner_starts.into_boxed_slice(),
            names: self.names.into_boxed_slice(),
            candidate_starts: self.candidate_starts.into_boxed_slice(),
            candidates: self.candidates.into_boxed_slice(),
        })
    }
}

fn owner_for_slot(slot: usize) -> Result<Option<DeclarationId>, ResolutionError> {
    match slot.checked_sub(1) {
        None => Ok(None),
        Some(index) => DeclarationId::from_index(index)
            .map(Some)
            .map_err(|_| ResolutionError::Capacity),
    }
}

/// The tuple's canonical `Ord` encoded as one integer comparison.
///
/// `None` sorts before every owner and `Some(u32::MAX)` still fits because the owner occupies 33
/// bits above the two complete 32-bit name/candidate fields. The encoding is injective, so this is
/// purely a cheaper sorting representation rather than a hash or a competing identity policy.
pub(crate) fn name_entry_sort_key((key, candidate): &(NameKey, DeclarationId)) -> u128 {
    let owner = key.owner.map_or(0, |owner| u128::from(owner.0) + 1);
    (owner << 64) | (u128::from(key.name.0) << 32) | u128::from(candidate.0)
}

/// Ancestor-scoped inherited-member lookup, keyed by `(child declaration, name)`.
///
/// Every child with a non-empty ancestor closure maps to the representative child that shares its
/// closure; the entries are stored once per distinct closure. Lookups are observably identical to
/// a per-child materialization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InheritedNameIndex {
    representative: Box<[Option<DeclarationId>]>,
    names: NameIndex,
}

impl InheritedNameIndex {
    pub(crate) fn empty() -> Result<Self, ResolutionError> {
        Ok(Self {
            representative: Box::default(),
            names: NameIndex::build(Vec::new())?,
        })
    }

    fn representative(&self, owner: Option<DeclarationId>) -> Option<DeclarationId> {
        owner.and_then(|owner| self.representative.get(owner.index()).copied().flatten())
    }

    pub(crate) fn candidates(
        &self,
        owner: Option<DeclarationId>,
        name: NameId,
    ) -> &[DeclarationId] {
        match self.representative(owner) {
            Some(representative) => self.names.candidates(Some(representative), name),
            None => &[],
        }
    }

    pub(crate) fn entries_for_owner(
        &self,
        owner: Option<DeclarationId>,
    ) -> impl Iterator<Item = (NameId, &[DeclarationId])> {
        let representative = self.representative(owner);
        representative
            .into_iter()
            .flat_map(move |representative| self.names.entries_for_owner(Some(representative)))
    }
}

/// Builds the ancestor-scoped inherited-member lookup index: for each non-cyclic declaration with
/// a non-empty ancestor closure, every name directly owned by any ancestor becomes a candidate for
/// that declaration. Each declaration's `(name, candidate)` pairs are sorted and deduplicated, so a
/// member reached through two different ancestor paths to the same target (the diamond case)
/// collapses to one candidate. When multiple ancestors contribute same-named members, the member
/// owned by the most-specific ancestor shadows members owned by its ancestors; members from
/// incomparable ancestors remain distinct candidates and therefore resolve as ambiguous.
pub(crate) fn build_inherited_name_index(
    declarations: &[Declaration],
    direct_names: &NameIndex,
    ancestor_closures: &[Box<[DeclarationId]>],
) -> Result<InheritedNameIndex, ResolutionError> {
    build_inherited_name_index_for_scopes(declarations, direct_names, ancestor_closures, None)
}

pub(crate) fn build_inherited_name_index_for_scopes(
    declarations: &[Declaration],
    direct_names: &NameIndex,
    ancestor_closures: &[Box<[DeclarationId]>],
    scope_filter: Option<&std::collections::BTreeSet<DeclarationId>>,
) -> Result<InheritedNameIndex, ResolutionError> {
    // The visible inherited members of a child are a function of its ancestor closure alone: the
    // candidates come from `direct_names` of the closure's members, and shadowing compares only
    // the candidates' owners against *their* ancestor closures. Children with identical closures
    // (for example the many anonymous MultiplicityRanges and bound Expressions that all
    // specialize the same library types) therefore share one entry set, materialized once under
    // the lowest-indexed such child as its representative.
    //
    // Children are visited in ascending order and each child's names are sorted on their own, so
    // the visible entries arrive in the index's own key order. They are written straight into the
    // compressed rows -- exactly what `NameIndex::build` would make of them -- without collecting
    // or re-sorting every representative's entries at once.
    let mut representative = vec![None; ancestor_closures.len()];
    let mut representatives: HashMap<&[DeclarationId], DeclarationId> = HashMap::new();
    let mut rows = NameRowWriter::new();
    let mut inherited = Vec::new();
    let mut visible = Vec::new();
    for (index, ancestors) in ancestor_closures.iter().enumerate() {
        if ancestors.is_empty() {
            continue;
        }
        let child = DeclarationId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
        if scope_filter.is_some_and(|filter| !filter.contains(&child)) {
            continue;
        }
        match representatives.entry(&ancestors[..]) {
            std::collections::hash_map::Entry::Occupied(shared) => {
                representative[index] = Some(*shared.get());
                continue;
            }
            std::collections::hash_map::Entry::Vacant(slot) => {
                slot.insert(child);
                representative[index] = Some(child);
            }
        }
        inherited.clear();
        for &ancestor in ancestors.iter() {
            for (name, candidates) in direct_names.entries_for_owner(Some(ancestor)) {
                inherited.extend(candidates.iter().map(|&candidate| (name, candidate)));
            }
        }
        inherited.sort_unstable();
        inherited.dedup();
        let slot = owner_slot(Some(child));
        for candidates in inherited.chunk_by(|left, right| left.0 == right.0) {
            visible.clear();
            for &(_, candidate) in candidates {
                let candidate_owner = declarations
                    .get(candidate.index())
                    .ok_or(ResolutionError::InvalidStorage)?
                    .owner;
                let shadowed_by_more_specific_owner =
                    candidates.iter().any(|&(_, other_candidate)| {
                        let other_owner = declarations
                            .get(other_candidate.index())
                            .and_then(|declaration| declaration.owner);
                        match (candidate_owner, other_owner) {
                            (Some(candidate_owner), Some(other_owner))
                                if candidate_owner != other_owner =>
                            {
                                ancestor_closures.get(other_owner.index()).is_some_and(
                                    |ancestors| ancestors.binary_search(&candidate_owner).is_ok(),
                                )
                            }
                            _ => false,
                        }
                    });
                if !shadowed_by_more_specific_owner {
                    visible.push(candidate);
                }
            }
            if visible.is_empty() {
                continue;
            }
            rows.begin_key(slot, candidates[0].0)?;
            for &candidate in &visible {
                rows.push_candidate(candidate)?;
            }
        }
    }
    Ok(InheritedNameIndex {
        representative: representative.into_boxed_slice(),
        names: rows.finish()?,
    })
}

pub(crate) fn build_direct_name_index(
    declarations: &[Declaration],
    declaration_facts: Option<&[DeclarationFacts]>,
    effective_names: Option<&[EffectiveNameFacts]>,
    public_only: Option<&MembershipIndex>,
    // Standard-library root declarations a workspace root of the same name shadows: kept in storage
    // for role-filtered library-anchor resolution, but excluded here so a bare `import <Name>::*`
    // over the workspace package does not resolve to both and report ambiguous. Sorted ascending.
    excluded: &[DeclarationId],
) -> Result<NameIndex, ResolutionError> {
    let mut entries = Vec::new();
    entries
        .try_reserve(declarations.len())
        .map_err(|_| ResolutionError::Capacity)?;
    for (index, declaration) in declarations.iter().enumerate() {
        let declaration_id =
            DeclarationId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
        if public_only.is_some_and(|memberships| !memberships.is_public(declaration_id)) {
            continue;
        }
        if excluded.binary_search(&declaration_id).is_ok() {
            continue;
        }
        if let Some(name) = declaration.name.resolved() {
            entries.push((
                NameKey {
                    owner: declaration.owner,
                    name,
                },
                declaration_id,
            ));
        }
        if let Some(short_name) = declaration_facts
            .and_then(|facts| facts.get(index))
            .and_then(|facts| facts.short_name.resolved())
        {
            entries.push((
                NameKey {
                    owner: declaration.owner,
                    name: short_name,
                },
                declaration_id,
            ));
        }
        if let Some(facts) = effective_names.and_then(|facts| facts.get(index)) {
            for name in [facts.name, facts.short_name]
                .into_iter()
                .filter_map(|outcome| {
                    let EffectiveNameOutcome::Resolved(name) = outcome else {
                        return None;
                    };
                    Some(name)
                })
            {
                entries.push((
                    NameKey {
                        owner: declaration.owner,
                        name,
                    },
                    declaration_id,
                ));
            }
        }
    }
    NameIndex::build(entries)
}

/// The names an import can reach, from the previous fixed-point iteration. An ordinary import
/// reads the exported pair, which holds public memberships only. `import all` reads the direct
/// and effective pair, which hold all of them (KerML 8.3.2.4 `isImportAll`).
/// Inherited scopes come from the preceding construction pass and obey the same visibility
/// and owned-name precedence as ordinary namespace lookup.
pub(crate) struct ImportNameSources<'a> {
    pub(crate) direct_names: &'a NameIndex,
    pub(crate) exported_names: &'a NameIndex,
    pub(crate) effective_imports: &'a NameIndex,
    pub(crate) exported_imports: &'a NameIndex,
    pub(crate) inherited_names: Option<&'a InheritedNameIndex>,
}

/// Importable memberships of one namespace. Owned memberships shadow inherited ones;
/// visibility applies to the member identity, including members reached by inheritance.
#[derive(Clone, Copy)]
struct NamespaceImportSources<'a> {
    owned: &'a NameIndex,
    direct: &'a NameIndex,
    imported: &'a NameIndex,
    inherited: Option<&'a InheritedNameIndex>,
    memberships: &'a MembershipIndex,
    import_all: bool,
}

impl NamespaceImportSources<'_> {
    fn inherited_entries(&self, namespace: DeclarationId) -> Vec<(NameId, Vec<DeclarationId>)> {
        let Some(inherited) = self.inherited else {
            return Vec::new();
        };
        inherited
            .entries_for_owner(Some(namespace))
            .filter(|(name, _)| self.direct.candidates(Some(namespace), *name).is_empty())
            .filter_map(|(name, candidates)| {
                let candidates = candidates
                    .iter()
                    .copied()
                    .filter(|candidate| self.import_all || self.memberships.is_public(*candidate))
                    .collect::<Vec<_>>();
                (!candidates.is_empty()).then_some((name, candidates))
            })
            .collect()
    }

    fn for_each_entry(
        &self,
        namespace: DeclarationId,
        mut visit: impl FnMut(NameId, &[DeclarationId]),
    ) {
        for (name, candidates) in self.owned.entries_for_owner(Some(namespace)) {
            visit(name, candidates);
        }
        for (name, candidates) in self.inherited_entries(namespace) {
            visit(name, &candidates);
        }
        for (name, candidates) in self.imported.entries_for_owner(Some(namespace)) {
            visit(name, candidates);
        }
    }
}

pub(crate) fn build_effective_import_indexes<R: ResolutionReferenceFact>(
    declarations: &[Declaration],
    declaration_facts: Option<&[DeclarationFacts]>,
    memberships: &MembershipIndex,
    references: &[R],
    import_slots: &[usize],
    sources: ImportNameSources<'_>,
    outcomes: &[ResolutionStatus],
) -> Result<(NameIndex, NameIndex), ResolutionError> {
    let mut entries = Vec::new();
    let mut exported_entries = Vec::new();
    // A recursive import (`::**`) re-exports the importable members of the target namespace's whole
    // subtree, so it needs the owner -> nested-namespace map. Built once, and only when at least
    // one authored import is recursive. `import all` also descends through non-public namespaces.
    let is_recursive = |all: bool| {
        import_slots.iter().copied().any(|index| {
            references.get(index).is_some_and(|reference| {
                reference.flags().recursive && reference.flags().import_all == all
            })
        })
    };
    let public_sources = NamespaceImportSources {
        owned: sources.exported_names,
        direct: sources.direct_names,
        imported: sources.exported_imports,
        inherited: sources.inherited_names,
        memberships,
        import_all: false,
    };
    let all_sources = NamespaceImportSources {
        owned: sources.direct_names,
        imported: sources.effective_imports,
        import_all: true,
        ..public_sources
    };
    let public_children =
        is_recursive(false).then(|| namespace_children(declarations, public_sources));
    let all_children = is_recursive(true).then(|| namespace_children(declarations, all_sources));
    for index in import_slots.iter().copied() {
        let reference = references
            .get(index)
            .ok_or(ResolutionError::InvalidStorage)?;
        let ResolutionStatus::Resolved(target) = outcomes[index] else {
            continue;
        };
        let import_owner = declarations
            .get(reference.source().index())
            .ok_or(ResolutionError::InvalidStorage)?
            .owner;
        let import_is_public = memberships.is_public(reference.source());
        let import_all = reference.flags().import_all;
        let (namespace_sources, recursive_children) = if import_all {
            (all_sources, &all_children)
        } else {
            (public_sources, &public_children)
        };
        match reference.kind() {
            ReferenceKind::NamespaceImport => {
                // `::*` re-exports the target's own members; `::*::**` additionally re-exports the
                // members of every namespace nested under it.
                if reference.flags().recursive {
                    extend_from_recursive_namespaces(
                        &mut entries,
                        &mut exported_entries,
                        namespace_sources,
                        import_owner,
                        &recursive_import_owners(
                            recursive_children.as_deref().unwrap_or(&[]),
                            target,
                        ),
                        import_is_public,
                    );
                } else {
                    extend_from_namespace(
                        &mut entries,
                        &mut exported_entries,
                        namespace_sources,
                        import_owner,
                        target,
                        import_is_public,
                    );
                }
            }
            ReferenceKind::MembershipImport => {
                let declaration = declarations
                    .get(target.index())
                    .ok_or(ResolutionError::InvalidStorage)?;
                if import_all || memberships.is_public(target) {
                    // A membership resolves by its short name as well as its name (KerML
                    // 8.2.3.5.1), so `import SI::ampere` brings in `A` too.
                    let short_name = declaration_facts
                        .and_then(|facts| facts.get(target.index()))
                        .and_then(|facts| facts.short_name.resolved());
                    for name in declaration.name.resolved().into_iter().chain(short_name) {
                        extend_import_entries(
                            &mut entries,
                            &mut exported_entries,
                            import_owner,
                            name,
                            std::slice::from_ref(&target),
                            import_is_public,
                        );
                    }
                }
                // `::**` also re-exports the members of the target namespace and of every namespace
                // nested under it. The named membership itself is added above.
                if reference.flags().recursive {
                    extend_from_recursive_namespaces(
                        &mut entries,
                        &mut exported_entries,
                        namespace_sources,
                        import_owner,
                        &recursive_import_owners(
                            recursive_children.as_deref().unwrap_or(&[]),
                            target,
                        ),
                        import_is_public,
                    );
                }
            }
            ReferenceKind::FilterImport
            | ReferenceKind::ExplicitRelationshipEndpoint
            | ReferenceKind::FeatureTyping
            | ReferenceKind::TypeFeaturing
            | ReferenceKind::FeatureChaining
            | ReferenceKind::Subclassification
            | ReferenceKind::Conjugation
            | ReferenceKind::FeatureInverting
            | ReferenceKind::Subsetting
            | ReferenceKind::Redefinition
            | ReferenceKind::References
            | ReferenceKind::Crosses
            | ReferenceKind::Intersects
            | ReferenceKind::Unioning
            | ReferenceKind::Intersecting
            | ReferenceKind::Differencing
            | ReferenceKind::Disjoining
            | ReferenceKind::AliasBinding
            | ReferenceKind::ConnectorEnd
            | ReferenceKind::Succession
            | ReferenceKind::EntryActionBinding
            | ReferenceKind::DoActionBinding
            | ReferenceKind::ExitActionBinding
            | ReferenceKind::InitialState
            | ReferenceKind::ExpressionOperand
            | ReferenceKind::QuantityUnit
            | ReferenceKind::TransitionSource
            | ReferenceKind::TransitionTarget
            | ReferenceKind::TransitionTrigger
            | ReferenceKind::TransitionEffect
            | ReferenceKind::MetadataAnnotation
            | ReferenceKind::FilterMetadataTest
            | ReferenceKind::SatisfySource
            | ReferenceKind::SatisfyTarget
            | ReferenceKind::AllocateSource
            | ReferenceKind::AllocateTarget
            | ReferenceKind::BindSource
            | ReferenceKind::BindTarget
            | ReferenceKind::IncludeUseCase
            | ReferenceKind::ViewExpose
            | ReferenceKind::MemberAccessOperand
            | ReferenceKind::InvocationCallee
            | ReferenceKind::ThenTarget
            | ReferenceKind::AcceptVia
            | ReferenceKind::SendTarget
            | ReferenceKind::AcceptPayloadType
            | ReferenceKind::TerminateTarget
            | ReferenceKind::FlowSource
            | ReferenceKind::FlowTarget
            | ReferenceKind::TypeCheckTarget
            | ReferenceKind::MetaCastTarget
            | ReferenceKind::MetadataAccessTarget
            | ReferenceKind::StakeholderTarget
            | ReferenceKind::PurposeTarget
            | ReferenceKind::VerifyRequirementTarget
            | ReferenceKind::AssignTarget
            | ReferenceKind::DependencyClient
            | ReferenceKind::DependencySupplier
            | ReferenceKind::PerformParameterTarget
            | ReferenceKind::MetadataAnnotationAbout
            | ReferenceKind::Annotation
            | ReferenceKind::FlowPayloadType => {}
        }
    }
    Ok((
        NameIndex::build(entries)?,
        NameIndex::build(exported_entries)?,
    ))
}

/// Re-exports one namespace's own members and the members it already re-exports by import into
/// the importing scope. Shared by plain `::*` and by each namespace a recursive import reaches.
fn extend_from_namespace(
    entries: &mut Vec<(NameKey, DeclarationId)>,
    exported_entries: &mut Vec<(NameKey, DeclarationId)>,
    sources: NamespaceImportSources<'_>,
    import_owner: Option<DeclarationId>,
    namespace: DeclarationId,
    import_is_public: bool,
) {
    sources.for_each_entry(namespace, |name, candidates| {
        extend_import_entries(
            entries,
            exported_entries,
            import_owner,
            name,
            candidates,
            import_is_public,
        );
    });
}

/// Re-exports the namespaces a recursive import reaches, in recursion order, giving each name
/// only the candidates of the *first* reached namespace that has it.
///
/// KerML 8.3.2.4 (and the Pilot's `KerMLScope.resolveIfUnvisited`/`resolveRecursive`): a
/// recursive NamespaceImport resolves a name in the imported namespace first and only otherwise
/// descends, depth first and in ownership order, into its public owned Namespaces, stopping at
/// the first one that has a visible membership of that name. A deeper same-named member is
/// therefore hidden by a shallower or earlier one rather than ambiguous with it.
#[allow(clippy::too_many_arguments)]
fn extend_from_recursive_namespaces(
    entries: &mut Vec<(NameKey, DeclarationId)>,
    exported_entries: &mut Vec<(NameKey, DeclarationId)>,
    sources: NamespaceImportSources<'_>,
    import_owner: Option<DeclarationId>,
    namespaces: &[DeclarationId],
    import_is_public: bool,
) {
    let mut taken = HashSet::new();
    let mut reached = Vec::new();
    for namespace in namespaces.iter().copied() {
        reached.clear();
        sources.for_each_entry(namespace, |name, candidates| {
            if taken.contains(&name) {
                return;
            }
            reached.push(name);
            extend_import_entries(
                entries,
                exported_entries,
                import_owner,
                name,
                candidates,
                import_is_public,
            );
        });
        taken.extend(reached.iter().copied());
    }
}

/// `owner index -> its owned Namespaces`, in source order. Every Package, Type and Feature is a
/// Namespace. An ordinary recursive import passes `public_only` and descends only through public
/// ones; `import all` passes `None` and descends through all of them.
fn namespace_children(
    declarations: &[Declaration],
    sources: NamespaceImportSources<'_>,
) -> Vec<Vec<DeclarationId>> {
    let mut children = vec![Vec::new(); declarations.len()];
    for (index, declaration) in declarations.iter().enumerate() {
        if !DeclarationDomain::Namespace.accepts(declaration.kind) {
            continue;
        }
        let Ok(child) = DeclarationId::from_index(index) else {
            continue;
        };
        if !sources.import_all && !sources.memberships.is_public(child) {
            continue;
        }
        if let Some(slot) = declaration
            .owner
            .and_then(|owner| children.get_mut(owner.index()))
        {
            slot.push(child);
        }
    }
    for slot in &mut children {
        slot.sort_by_key(|child| {
            declarations
                .get(child.index())
                .map(|declaration| (declaration.document, declaration.span.offset, *child))
        });
    }
    children
}

/// `target` followed by every namespace nested under it in recursion order: depth first, each
/// namespace before its owned namespaces, siblings in source order, following only the visible
/// owned-namespace edges in `children`.
///
/// KerML 8.3.2.4.5 `Namespace::visibleMemberships` recurses through `ownedMember` namespaces
/// only. Each reached Type contributes its inherited memberships as names
/// (`Type::visibleMemberships`, 8.3.3.1.10, via `NamespaceImportSources::for_each_entry`), but an
/// inherited namespace is not itself descended into: otherwise `P::**` would reach every library
/// namespace an occurrence inherits, such as the parameters of `Clocks::Clock`'s invariant through
/// `Occurrence::localClock`. Ownership is a tree; the visited guard is defensive.
fn recursive_import_owners(
    children: &[Vec<DeclarationId>],
    target: DeclarationId,
) -> Vec<DeclarationId> {
    if children.is_empty() {
        return vec![target];
    }
    let mut visited = vec![false; children.len()];
    let mut owners = Vec::new();
    let mut stack = vec![target];
    while let Some(current) = stack.pop() {
        match visited.get_mut(current.index()) {
            Some(seen) if !*seen => *seen = true,
            _ => continue,
        }
        owners.push(current);
        if let Some(next) = children.get(current.index()) {
            stack.extend(next.iter().rev().copied());
        }
    }
    owners
}

pub(crate) fn extend_import_entries(
    local: &mut Vec<(NameKey, DeclarationId)>,
    exported: &mut Vec<(NameKey, DeclarationId)>,
    owner: Option<DeclarationId>,
    name: NameId,
    candidates: &[DeclarationId],
    import_is_public: bool,
) {
    let key = NameKey { owner, name };
    local.extend(candidates.iter().copied().map(|candidate| (key, candidate)));
    if import_is_public {
        exported.extend(candidates.iter().copied().map(|candidate| (key, candidate)));
    }
}

/// Walks the enclosing-namespace chain from `owner` outward. At each level, owned members take
/// precedence over inherited (ancestor-scoped) members, which take precedence over imports, per
/// the canonical scope-origin precedence ("owned members, then
/// inherited/general members, then imports"). `inherited_names` is `None` for reference kinds that
/// do not read inherited scope (for example Subclassification itself).
///
/// `domain` is the broad metamodel-domain filter for the reference's final target (section 6 step
/// 8). Per section 11.1 ("an incompatible inner `Type` still shadows a compatible outer type,
/// followed by validation"), domain compatibility never changes *which* precedence tier wins: at
/// each tier, a domain-compatible candidate is preferred when one exists, but a tier that has any
/// same-name binding still shadows lower-precedence tiers even if every candidate at that tier is
/// domain-incompatible. Passing `DeclarationDomain::Any` disables this preference entirely (every
/// candidate matches), which is what callers use when this lookup does not produce the reference's
/// final target (an interior segment of a qualified name).
/// What a lexical lookup is looking for, as opposed to where it looks.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LookupTarget {
    /// The broad metamodel-domain filter for the reference's final target.
    pub(crate) domain: DeclarationDomain,
    /// A declaration that is not in its own scope for this reference, if any.
    pub(crate) excluded: Option<DeclarationId>,
    /// Anonymous perform usages are not in scope for this reference. See
    /// [`is_anonymous_perform`].
    pub(crate) excludes_anonymous_performs: bool,
    /// An owned Redefinition is scoped from the general Types of its owning Type, excluding
    /// that Type's owned memberships. Other reference kinds use owned-before-inherited lookup.
    pub(crate) first_scope: FirstScopePolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FirstScopePolicy {
    OwnedThenInherited,
    InheritedOnly,
}

/// An anonymous perform usage is named by the action it performs (SysML
/// `PerformActionUsage::namingFeature`), so it carries that action's name in its own scope. The
/// reference that names the performed action must not find such a usage: it would find itself,
/// or a sibling `perform` of the same action, and the name would then depend on itself.
pub(crate) fn is_anonymous_perform(declarations: &[Declaration], entry: DeclarationId) -> bool {
    declarations.get(entry.index()).is_some_and(|declaration| {
        declaration.kind == DeclarationKind::PerformActionUsage
            && matches!(declaration.name, crate::lower::facts::DeclaredName::Absent)
    })
}

pub(crate) fn lookup_lexical_into(
    declarations: &[Declaration],
    indexes: &ResolutionIndexes<'_>,
    mut owner: Option<DeclarationId>,
    name: NameId,
    target: LookupTarget,
    candidates: &mut Vec<DeclarationId>,
    work: &mut ResolutionWork,
) -> Result<(), ResolutionError> {
    let LookupTarget {
        domain,
        excluded,
        excludes_anonymous_performs,
        first_scope,
    } = target;
    let select_tier = |raw: &[DeclarationId], out: &mut Vec<DeclarationId>| {
        let compatible = raw
            .iter()
            .copied()
            .filter(|candidate| {
                declarations
                    .get(candidate.index())
                    .is_some_and(|declaration| domain.accepts(declaration.kind))
            })
            .collect::<Vec<_>>();
        if compatible.is_empty() {
            out.extend_from_slice(raw);
        } else {
            out.extend(compatible);
        }
    };
    // Applied before the tier is tested for emptiness, so a tier whose only binding is the
    // excluded declaration does not shadow the tiers below it.
    let hidden = |entry: DeclarationId| {
        excluded == Some(entry)
            || (excludes_anonymous_performs && is_anonymous_perform(declarations, entry))
    };
    let visible = |raw: &[DeclarationId], scratch: &mut Vec<DeclarationId>| -> bool {
        if !raw.iter().copied().any(hidden) {
            return false;
        }
        scratch.clear();
        scratch.extend(raw.iter().copied().filter(|entry| !hidden(*entry)));
        true
    };
    let mut filtered = Vec::new();
    let mut is_first_scope = true;
    loop {
        record_lookup(work)?;
        if !is_first_scope || first_scope == FirstScopePolicy::OwnedThenInherited {
            let mut direct = indexes.direct_names.candidates(owner, name);
            if visible(direct, &mut filtered) {
                direct = &filtered;
            }
            if !direct.is_empty() {
                select_tier(direct, candidates);
                return Ok(());
            }
        }
        if let Some(inherited) = indexes.inherited_names {
            record_lookup(work)?;
            let mut inherited = inherited.candidates(owner, name);
            if excludes_anonymous_performs && visible(inherited, &mut filtered) {
                inherited = &filtered;
            }
            if !inherited.is_empty() {
                select_tier(inherited, candidates);
                return Ok(());
            }
        }
        if let Some(imports) = indexes.effective_imports {
            record_lookup(work)?;
            let mut imported = imports.candidates(owner, name);
            if excludes_anonymous_performs && visible(imported, &mut filtered) {
                imported = &filtered;
            }
            if !imported.is_empty() {
                select_tier(imported, candidates);
                return Ok(());
            }
        }
        let Some(current) = owner else {
            return Ok(());
        };
        owner = declarations
            .get(current.index())
            .ok_or(ResolutionError::InvalidStorage)?
            .owner;
        is_first_scope = false;
    }
}

#[cfg(test)]
mod tests {
    use super::{
        build_inherited_name_index, build_inherited_name_index_for_scopes, InheritedNameIndex,
        NameIndex, NameKey, NameRowWriter,
    };
    use crate::lower::facts::Declaration;
    use crate::model::{DeclarationId, DeclarationKind, DocumentIdx, NameId};
    use crate::resolve::results::ResolutionError;
    use sysml_v2_parser::ast::Span;

    fn key(owner: u32, name: u32) -> NameKey {
        NameKey {
            owner: Some(DeclarationId(owner)),
            name: NameId(name),
        }
    }

    fn declaration(owner: Option<u32>, name: Option<u32>) -> Declaration {
        Declaration {
            document: DocumentIdx(0),
            owner: owner.map(DeclarationId),
            name: name.map(NameId).into(),
            anonymous_ordinal: name.is_none().then_some(0),
            kind: DeclarationKind::PartDefinition,
            span: Span::dummy(),
        }
    }

    /// The streamed index must be the one the canonical builder makes from the visible entries:
    /// shared closures map to one representative, a more specific owner shadows, and owners past
    /// the last one with entries take no row.
    #[test]
    fn inherited_names_match_the_canonical_index_of_the_visible_entries() {
        let (x, y) = (1, 2);
        let declarations = vec![
            declaration(None, Some(10)),   // 0: A
            declaration(Some(0), Some(x)), // 1: A::x
            declaration(None, Some(11)),   // 2: B :> A
            declaration(Some(2), Some(x)), // 3: B::x
            declaration(None, Some(12)),   // 4: C :> A, B
            declaration(None, Some(13)),   // 5: D :> A, B
            declaration(None, Some(14)),   // 6: E :> A
            declaration(Some(0), Some(y)), // 7: A::y
            declaration(None, None),       // 8: no ancestors
        ];
        let key = |owner: u32, name: u32| NameKey {
            owner: Some(DeclarationId(owner)),
            name: NameId(name),
        };
        let direct_names = NameIndex::build(vec![
            (key(0, x), DeclarationId(1)),
            (key(0, y), DeclarationId(7)),
            (key(2, x), DeclarationId(3)),
        ])
        .unwrap();
        let closures: Vec<Box<[DeclarationId]>> =
            [&[][..], &[], &[0], &[], &[0, 2], &[0, 2], &[0], &[], &[]]
                .iter()
                .map(|ancestors| ancestors.iter().copied().map(DeclarationId).collect())
                .collect();

        let index = build_inherited_name_index(&declarations, &direct_names, &closures).unwrap();

        let expected = InheritedNameIndex {
            representative: [
                None,
                None,
                Some(2),
                None,
                Some(4),
                Some(4),
                Some(2),
                None,
                None,
            ]
            .map(|representative: Option<u32>| representative.map(DeclarationId))
            .into(),
            names: NameIndex::build(vec![
                (key(2, x), DeclarationId(1)),
                (key(2, y), DeclarationId(7)),
                (key(4, x), DeclarationId(3)),
                (key(4, y), DeclarationId(7)),
            ])
            .unwrap(),
        };
        assert_eq!(index, expected);
    }

    /// The rows of a known index, written out: one sparse high owner after the unowned slot,
    /// several candidates on one name.
    #[test]
    fn the_index_has_exact_rows_for_sparse_owners_and_shared_names() {
        let entries = vec![
            (
                NameKey {
                    owner: None,
                    name: NameId(4),
                },
                DeclarationId(0),
            ),
            (key(5, 2), DeclarationId(8)),
            (key(5, 2), DeclarationId(7)),
            (key(5, 3), DeclarationId(9)),
            (key(5, 2), DeclarationId(7)),
        ];
        let index = NameIndex::build(entries).unwrap();
        assert_eq!(index.owner_starts.as_ref(), [0, 1, 1, 1, 1, 1, 1, 3]);
        assert_eq!(index.names.as_ref(), [NameId(4), NameId(2), NameId(3)]);
        assert_eq!(index.candidate_starts.as_ref(), [0, 1, 3, 4]);
        assert_eq!(
            index.candidates(Some(DeclarationId(5)), NameId(2)),
            [DeclarationId(7), DeclarationId(8)]
        );
        assert!(index
            .candidates(Some(DeclarationId(6)), NameId(2))
            .is_empty());

        let empty = NameIndex::build(Vec::new()).unwrap();
        assert_eq!(empty.owner_starts.as_ref(), [0]);
        assert_eq!(empty.candidate_starts.as_ref(), [0]);
        assert!(empty.names.is_empty() && empty.candidates.is_empty());
    }

    /// Members of incomparable ancestors stay distinct candidates, and a scope filter only
    /// materializes the children it names, with a sparse owner row for the one that is kept.
    #[test]
    fn scoped_inherited_names_keep_incomparable_candidates() {
        let x = 1;
        let declarations = vec![
            declaration(None, Some(10)),   // 0: A
            declaration(Some(0), Some(x)), // 1: A::x
            declaration(None, Some(11)),   // 2: B
            declaration(Some(2), Some(x)), // 3: B::x
            declaration(None, Some(12)),   // 4: C :> A, B (filtered out)
            declaration(None, Some(13)),   // 5: D :> A, B, kept
        ];
        let direct_names = NameIndex::build(vec![
            (key(0, x), DeclarationId(1)),
            (key(2, x), DeclarationId(3)),
        ])
        .unwrap();
        let closures: Vec<Box<[DeclarationId]>> = [&[][..], &[], &[], &[], &[0, 2], &[0, 2]]
            .iter()
            .map(|ancestors| ancestors.iter().copied().map(DeclarationId).collect())
            .collect();
        let filter = std::collections::BTreeSet::from([DeclarationId(5)]);

        let index = build_inherited_name_index_for_scopes(
            &declarations,
            &direct_names,
            &closures,
            Some(&filter),
        )
        .unwrap();

        assert_eq!(
            index.representative.as_ref(),
            [None, None, None, None, None, Some(DeclarationId(5))]
        );
        assert_eq!(
            index.names,
            NameIndex::build(vec![
                (key(5, x), DeclarationId(1)),
                (key(5, x), DeclarationId(3)),
            ])
            .unwrap()
        );
        assert_eq!(
            index.candidates(Some(DeclarationId(5)), NameId(x)),
            [DeclarationId(1), DeclarationId(3)]
        );
        assert!(index
            .candidates(Some(DeclarationId(4)), NameId(x))
            .is_empty());
    }

    #[test]
    fn rows_past_the_offset_limit_or_out_of_order_fail_without_a_malformed_index() {
        let mut rows = NameRowWriter::new();
        rows.limit = 1;
        rows.begin_key(1, NameId(0)).unwrap();
        rows.push_candidate(DeclarationId(0)).unwrap();
        assert_eq!(
            rows.begin_key(1, NameId(1)),
            Ok(()),
            "offsets up to the limit fit"
        );
        rows.push_candidate(DeclarationId(1)).unwrap();
        assert_eq!(rows.begin_key(2, NameId(0)), Err(ResolutionError::Capacity));

        let mut rows = NameRowWriter::new();
        rows.limit = 1;
        rows.begin_key(0, NameId(0)).unwrap();
        rows.push_candidate(DeclarationId(0)).unwrap();
        rows.push_candidate(DeclarationId(1)).unwrap();
        assert_eq!(rows.finish(), Err(ResolutionError::Capacity));

        let mut rows = NameRowWriter::new();
        rows.begin_key(3, NameId(2)).unwrap();
        assert_eq!(
            rows.begin_key(3, NameId(2)),
            Err(ResolutionError::InvalidStorage)
        );
        assert_eq!(
            rows.begin_key(2, NameId(9)),
            Err(ResolutionError::InvalidStorage)
        );
        assert_eq!(
            NameRowWriter::new().push_candidate(DeclarationId(0)),
            Err(ResolutionError::InvalidStorage)
        );
    }
}
