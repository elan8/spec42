//! Phase 6: stable element identity, encoded once per publication.

use crate::lower::storage::SemanticModelStorage;
use crate::model::render as writer;
use crate::model::DeclarationId;
use crate::model::DeclarationKind;
use crate::model::DocumentIdx;
use crate::model::NameId;
use crate::pipeline::schedule::BuildSchedule;
use crate::resolve::results::ResolutionError;
use hashbrown::HashTable;
use std::collections::hash_map::RandomState;
use std::collections::BTreeMap;
use std::collections::HashMap;
use std::hash::BuildHasher;

/// Version tag on the canonical structural identity encoding.
///
/// The encoding is opaque to consumers, but it is compared for equality across builds of the same
/// sources, so a change to its shape has to be a deliberate, visible one.
pub(crate) const IDENTITY_ENCODING_VERSION: &str = "element/v1";

/// Canonical structural identity for every declaration, plus the lookup index over it.
///
/// An identity is the owning document followed by the ordered scope path from that document's
/// root. Every segment carries the declaration's kind, plus either its authored name -- with an
/// occurrence ordinal distinguishing identically named siblings -- or, when the declaration is
/// anonymous, its owner-local ordinal.
///
/// The shape follows the two reference implementations, which converged on it independently:
///
/// - The OMG Pilot's `Element::path()` (`Element_path_InvocationDelegate`) returns the qualified
///   name when there is one and otherwise the owner's path plus a positional index; its
///   `qualifiedName` derivation (`Element_qualifiedName_SettingDelegate`) yields null for an
///   unnamed element, for any element under an unnamed ancestor, and for every same-named sibling
///   after the first. The occurrence ordinal below is that last clause.
/// - The sibling `sysml-compiler`'s `buildStablePath` writes `[tag][name | '#' + sibling_index]`
///   per level from the root, hashing the result into a UUIDv5. The kind on every segment is that
///   tag.
///
/// Both are needed, and each covers a case the other does not. Without the kind, a `metadata def
/// SafetyFeature` and the `metadata SafetyFeature about ...` annotating it collide. Without the
/// occurrence ordinal, a source that authors two identically named siblings leaves the second one
/// unaddressable. Together they make the identity total: every declaration has one, and no two
/// share one.
///
/// The spec calls for exactly this much and no more -- `Element::elementId` is "set by tooling",
/// and `Element::path()` is "a unique location description in containment structure".
///
/// The encoding is *derived*, not stored. An element's identity is its owner's identity plus one
/// more segment, so keeping a string per declaration meant keeping a full copy of the owner's --
/// with the document URI repeated inside every element of the publication, and a construction cost
/// of O(declarations x depth) bytes. The index therefore keeps only the per-declaration facts the
/// encoding cannot recover on its own (the occurrence ordinal) and walks the owner chain that
/// `storage` already holds when a string is actually asked for. Materialising an identity is a
/// boundary operation: `write_identity` for one, and nothing resident per element.
pub(crate) struct IdentityIndex {
    /// Each declaration's ordinal among its identically named, same-kind siblings.
    pub(crate) occurrences: Box<[u32]>,
    /// Whether this declaration's identity is recoverable from its qualified name alone, so the
    /// writer may use the readable shorthand: every segment named, every occurrence ordinal zero,
    /// and no other declaration in the publication sharing the same document and name path.
    pub(crate) shorthand: Box<[bool]>,
    /// Head of each distinct identity's declaration chain.
    ///
    /// Retained even though the identity is total, so a storage invariant broken elsewhere
    /// surfaces as an explicit ambiguous outcome rather than an arbitrary pick.
    pub(crate) heads: HashTable<DeclarationId>,
    pub(crate) hash_builder: RandomState,
    /// Next declaration sharing this one's identity, in ascending `DeclarationId` order.
    pub(crate) next: Box<[Option<DeclarationId>]>,
    /// The byte length each declaration's identity encodes to.
    ///
    /// Four bytes per element instead of the encoding itself, so materialising an identity is one
    /// walk into an exactly sized buffer rather than a measuring walk followed by a writing one --
    /// and the `Box<str>` handed to the boundary is never reallocated to shrink it.
    pub(crate) lengths: Box<[u32]>,
    /// Declarations in ascending canonical-identity order: `order[rank]` is the declaration whose
    /// identity sorts at `rank`.
    ///
    /// This is what makes the publication's element handle orderable. A handle is a rank in this
    /// permutation rather than a raw storage ordinal, so comparing two handles is an integer
    /// compare that answers exactly what comparing their canonical identity strings answered --
    /// every sorted result the authority publishes keeps its order without materialising a byte.
    pub(crate) order: Box<[DeclarationId]>,
    /// The inverse permutation: each declaration's rank in `order`.
    pub(crate) rank: Box<[u32]>,
}

impl std::fmt::Debug for IdentityIndex {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // A disposable lookup accelerator; its bucket layout is not semantic content and printing
        // it would only add noise to a published model's debug output.
        formatter
            .debug_struct("IdentityIndex")
            .field("declarations", &self.occurrences.len())
            .finish_non_exhaustive()
    }
}

impl IdentityIndex {
    /// Builds the index as independent partitions, one per formatted document prefix.
    ///
    /// Every identity begins with `IDENTITY_ENCODING_VERSION` and the length-prefixed document
    /// identity. That prefix is prefix-free -- the decimal length ends at the first `:`, so one
    /// prefix can only begin another by being equal to it -- so identities with different prefixes
    /// compare as their prefixes do, and identities with the same prefix compare as the rest of
    /// their encodings. The canonical order is therefore the partitions in prefix order, each
    /// sorted by suffix, and equal identities, which share a prefix, chain within one partition.
    ///
    /// No corpus-wide blob of encodings is materialised, so its size is no longer bounded by a
    /// `u32` offset: the byte limits are per partition, and each partition is built from its own
    /// declarations alone, so the result does not depend on `schedule`.
    ///
    /// For valid storage the order, ranks and chains are exactly those of one stable sort of every
    /// full encoding. Equal encodings, which only broken storage produces (two documents with one
    /// identity), keep `DeclarationId` order, as that sort would. What changed is where limits
    /// apply and which failure is reported: positions and suffix bytes must fit a `u32` per
    /// partition rather than per corpus, the owner checks run over every declaration before any
    /// partition is built, and a partition's own failure is reported for the first failing
    /// partition in prefix order.
    pub(crate) fn build(
        storage: &SemanticModelStorage,
        schedule: BuildSchedule,
    ) -> Result<Self, ResolutionError> {
        let declarations = storage.declarations.len();
        // Grouping by the formatted prefix rather than the document keeps two documents that share
        // an identity -- a storage invariant broken elsewhere -- in one partition, so their equal
        // identities still chain together.
        let mut partition_of_prefix: BTreeMap<String, usize> = BTreeMap::new();
        let mut partition_of_document = Vec::with_capacity(storage.documents.len());
        for document in storage.documents.iter() {
            let mut prefix = String::from(IDENTITY_ENCODING_VERSION);
            push_identity_field(&mut prefix, &document.identity);
            let fresh = partition_of_prefix.len();
            partition_of_document.push(*partition_of_prefix.entry(prefix).or_insert(fresh));
        }
        let mut members: Vec<Vec<DeclarationId>> = vec![Vec::new(); partition_of_prefix.len()];
        // Each declaration's position within its partition; an owner shares its member's
        // document, so it is always found in the same partition.
        let mut local: Vec<u32> = Vec::with_capacity(declarations);
        for index in 0..declarations {
            let id = DeclarationId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
            let declaration = storage
                .declaration(id)
                .ok_or(ResolutionError::InvalidStorage)?;
            // The derivation walks owners, so the chain has to be acyclic and document-local; that
            // is checked once here rather than assumed by every later materialisation.
            if let Some(owner) = declaration.owner {
                let owner_declaration = storage
                    .declaration(owner)
                    .ok_or(ResolutionError::InvalidStorage)?;
                if owner.index() >= index || owner_declaration.document != declaration.document {
                    return Err(ResolutionError::InvalidStorage);
                }
            }
            let partition = partition_of_document
                .get(declaration.document.index())
                .copied()
                .ok_or(ResolutionError::InvalidStorage)?;
            local.push(
                u32::try_from(members[partition].len()).map_err(|_| ResolutionError::Capacity)?,
            );
            members[partition].push(id);
        }
        let partitions: Vec<(&str, &[DeclarationId])> = partition_of_prefix
            .iter()
            .map(|(prefix, partition)| (prefix.as_str(), members[*partition].as_slice()))
            .collect();
        let hash_builder = RandomState::default();
        let built = schedule.map_init(partitions, PartitionScratch::default, |scratch, part| {
            build_partition(storage, &local, &hash_builder, scratch, part.0, part.1)
        });
        let mut occurrences = vec![0u32; declarations];
        let mut shorthand = vec![false; declarations];
        let mut lengths = vec![0u32; declarations];
        let mut next = vec![None; declarations];
        let mut order: Vec<DeclarationId> = Vec::with_capacity(declarations);
        let mut chain_heads: Vec<(u64, DeclarationId)> = Vec::new();
        // Partitions are visited in prefix order, so the error reported is the first in that
        // order whichever worker met it first.
        for (partition, result) in partition_of_prefix.values().zip(built) {
            let result = result?;
            for (position, id) in members[*partition].iter().enumerate() {
                occurrences[id.index()] = result.occurrences[position];
                shorthand[id.index()] = result.shorthand[position];
                lengths[id.index()] = result.lengths[position];
                next[id.index()] = result.next[position];
            }
            order.extend(result.order);
            chain_heads.extend(result.heads);
        }
        // Every hash was taken over the full identity, the same string `declarations` hashes for a
        // lookup. The reservation is exact, so the rehash below is never called; it is correct
        // anyway because every array it reads is complete by now.
        let mut heads: HashTable<DeclarationId> = HashTable::new();
        let rehash = |candidate: &DeclarationId| {
            let mut scratch = String::with_capacity(lengths[candidate.index()] as usize);
            let _ = write_identity(storage, &occurrences, *candidate, &mut scratch);
            hash_builder.hash_one(scratch.as_str())
        };
        heads
            .try_reserve(chain_heads.len(), rehash)
            .map_err(|_| ResolutionError::Capacity)?;
        for (hash, head) in chain_heads {
            heads.insert_unique(hash, head, rehash);
        }
        let mut rank = vec![0u32; declarations];
        for (position, id) in order.iter().enumerate() {
            rank[id.index()] = u32::try_from(position).map_err(|_| ResolutionError::Capacity)?;
        }
        Ok(Self {
            occurrences: occurrences.into_boxed_slice(),
            shorthand: shorthand.into_boxed_slice(),
            heads,
            hash_builder,
            next: next.into_boxed_slice(),
            lengths: lengths.into_boxed_slice(),
            order: order.into_boxed_slice(),
            rank: rank.into_boxed_slice(),
        })
    }

    /// The rank of a declaration in canonical-identity order.
    pub(crate) fn rank_of(&self, id: DeclarationId) -> Option<usize> {
        self.rank.get(id.index()).map(|rank| *rank as usize)
    }

    /// The declaration at one rank of the canonical-identity order.
    pub(crate) fn at_rank(&self, rank: usize) -> Option<DeclarationId> {
        self.order.get(rank).copied()
    }

    /// Whether the writer may identify this declaration by qualified name alone.
    pub(crate) fn allows_qualified_name_shorthand(&self, id: DeclarationId) -> bool {
        self.shorthand.get(id.index()).copied().unwrap_or(false)
    }

    /// This declaration's ordinal among its identically named, same-kind siblings.
    pub(crate) fn name_occurrence(&self, id: DeclarationId) -> Option<u32> {
        self.occurrences.get(id.index()).copied()
    }

    /// The canonical identity of one declaration, materialised.
    ///
    /// A boundary operation: the encoding is derived from the owner chain on demand, so a caller
    /// that only needs to compare or index elements should carry the `DeclarationId` instead.
    pub(crate) fn identity(
        &self,
        storage: &SemanticModelStorage,
        id: DeclarationId,
    ) -> Option<Box<str>> {
        if id.index() >= self.occurrences.len() {
            return None;
        }
        // The settled length gives the buffer its exact size, so materialising one identity is a
        // single walk and a single allocation -- and `into_boxed_str` below copies nothing.
        let length = *self.lengths.get(id.index())? as usize;
        let mut output = String::with_capacity(length);
        write_identity(storage, &self.occurrences, id, &mut output).ok()?;
        Some(output.into_boxed_str())
    }

    /// Every declaration carrying `identity`, in ascending `DeclarationId` order.
    pub(crate) fn declarations(
        &self,
        storage: &SemanticModelStorage,
        identity: &str,
    ) -> Vec<DeclarationId> {
        let hash = self.hash_builder.hash_one(identity);
        let mut scratch = String::new();
        let Some(head) = self
            .heads
            .find(hash, |candidate| {
                scratch.clear();
                write_identity(storage, &self.occurrences, *candidate, &mut scratch).is_ok()
                    && scratch == identity
            })
            .copied()
        else {
            return Vec::new();
        };
        let mut chain = vec![head];
        let mut cursor = self.next[head.index()];
        while let Some(current) = cursor {
            chain.push(current);
            cursor = self.next[current.index()];
        }
        chain
    }
}

/// Writes the canonical identity of `id` into `output`.
///
/// The encoding is the owner's encoding plus this declaration's own segment, so the derivation is
/// the owner chain: the document field is written once at the root and each segment follows in
/// root-to-leaf order. `IdentityIndex::build` checks that the chain strictly descends and stays
/// within one document, so this recursion is bounded by the authored nesting depth.
pub(crate) fn write_identity(
    storage: &SemanticModelStorage,
    occurrences: &[u32],
    id: DeclarationId,
    output: &mut String,
) -> Result<(), ResolutionError> {
    let declaration = storage
        .declaration(id)
        .ok_or(ResolutionError::InvalidStorage)?;
    match declaration.owner {
        Some(owner) => write_identity(storage, occurrences, owner, output)?,
        None => {
            let document = storage
                .document(declaration.document)
                .ok_or(ResolutionError::InvalidStorage)?;
            output.push_str(IDENTITY_ENCODING_VERSION);
            push_identity_field(output, &document.identity);
        }
    }
    push_identity_segment(storage, id, occurrences, output)
}

/// Appends one length-prefixed field, so a document identity or an authored name containing any
/// byte sequence -- including the encoding's own punctuation -- cannot forge a segment boundary.
/// Formatted straight into the output rather than through an intermediate `String`: an identity is
/// now materialised on demand, so a heap allocation per field would be a heap allocation per
/// element of every query result.
pub(crate) fn push_identity_field(output: &mut String, value: &str) {
    push_decimal(output, value.len() as u64);
    output.push(':');
    output.push_str(value);
}

/// A length-prefixed field whose value is itself a decimal number.
pub(crate) fn push_identity_number(output: &mut String, value: u32) {
    push_decimal(output, decimal_digits(u64::from(value)));
    output.push(':');
    push_decimal(output, u64::from(value));
}

fn decimal_digits(value: u64) -> u64 {
    if value == 0 {
        1
    } else {
        u64::from(value.ilog10()) + 1
    }
}

fn push_decimal(output: &mut String, value: u64) {
    let mut digits = [0u8; 20];
    let mut cursor = digits.len();
    let mut remaining = value;
    loop {
        cursor -= 1;
        digits[cursor] = b'0' + (remaining % 10) as u8;
        remaining /= 10;
        if remaining == 0 {
            break;
        }
    }
    // Every byte written above is an ASCII digit, so the slice is valid UTF-8.
    output.push_str(std::str::from_utf8(&digits[cursor..]).unwrap_or_default());
}

/// Per-worker scratch state for [`build_partition`], cleared and reused for every partition.
#[derive(Default)]
struct PartitionScratch {
    occurrence_slots: HashMap<(DocumentIdx, Option<DeclarationId>, DeclarationKind, NameId), u32>,
    name_path_ids: HashMap<(DocumentIdx, Option<u32>, NameId), u32>,
    name_path_counts: Vec<u32>,
    name_paths: Vec<Option<u32>>,
    suffixes: String,
    suffix_bounds: Vec<u32>,
    chains: HashTable<(u64, u32)>,
    identity: String,
}

/// The index facts of one partition, each per-declaration vector in partition order.
struct PartitionIndex {
    occurrences: Vec<u32>,
    shorthand: Vec<bool>,
    lengths: Vec<u32>,
    next: Vec<Option<DeclarationId>>,
    /// The head of every distinct identity's chain, with the hash of that identity.
    heads: Vec<(u64, DeclarationId)>,
    /// The partition's declarations in canonical-identity order.
    order: Vec<DeclarationId>,
}

/// Builds one partition: the declarations whose identities start with `prefix`, in ascending
/// `DeclarationId` order, every owner earlier in the same partition.
fn build_partition(
    storage: &SemanticModelStorage,
    local: &[u32],
    hash_builder: &RandomState,
    scratch: &mut PartitionScratch,
    prefix: &str,
    ids: &[DeclarationId],
) -> Result<PartitionIndex, ResolutionError> {
    let count = ids.len();
    // Partition positions are stored as `u32`.
    let positions_end = u32::try_from(count).map_err(|_| ResolutionError::Capacity)?;
    let local_owner =
        |owner: Option<DeclarationId>| owner.map(|owner| local[owner.index()] as usize);
    scratch.occurrence_slots.clear();
    scratch.name_path_ids.clear();
    scratch.name_path_counts.clear();
    scratch.name_paths.clear();
    let capacity = |_| ResolutionError::Capacity;
    scratch
        .occurrence_slots
        .try_reserve(count)
        .map_err(capacity)?;
    scratch.name_path_ids.try_reserve(count).map_err(capacity)?;
    scratch
        .name_path_counts
        .try_reserve(count)
        .map_err(capacity)?;
    scratch.name_paths.try_reserve(count).map_err(capacity)?;
    let mut occurrences = Vec::new();
    occurrences.try_reserve_exact(count).map_err(capacity)?;
    for id in ids {
        let declaration = storage
            .declaration(*id)
            .ok_or(ResolutionError::InvalidStorage)?;
        let name = declaration.name.resolved();
        // The occurrence ordinal of a named declaration among its identically named siblings of
        // the same kind, in declaration order. Zero for the overwhelmingly common case of a name
        // that is unique in its scope, so a later duplicate never disturbs the identity of the
        // declaration that was already there. This mirrors the Pilot, whose `qualifiedName` stays
        // valid for the first same-named member and falls through to a positional path for the
        // rest. Siblings share an owner, so they are counted within one partition.
        occurrences.push(match name {
            Some(name) => {
                let slot = scratch
                    .occurrence_slots
                    .entry((
                        declaration.document,
                        declaration.owner,
                        declaration.kind,
                        name,
                    ))
                    .or_insert(0);
                let value = *slot;
                *slot = slot.checked_add(1).ok_or(ResolutionError::Capacity)?;
                value
            }
            None => 0,
        });
        let parent = local_owner(declaration.owner).map(|owner| scratch.name_paths[owner]);
        let name_path = match (parent, name) {
            (Some(None), _) | (_, None) => None,
            (parent, Some(name)) => {
                let key = (declaration.document, parent.flatten(), name);
                let fresh = u32::try_from(scratch.name_path_counts.len())
                    .map_err(|_| ResolutionError::Capacity)?;
                let path = *scratch.name_path_ids.entry(key).or_insert(fresh);
                if path == fresh {
                    scratch.name_path_counts.push(0);
                }
                let counter = &mut scratch.name_path_counts[path as usize];
                *counter = counter.checked_add(1).ok_or(ResolutionError::Capacity)?;
                Some(path)
            }
        };
        scratch.name_paths.push(name_path);
    }
    // A qualified name identifies a declaration only when nothing else in the publication renders
    // the same one -- two same-named siblings of different kinds otherwise share it. A name path
    // starts at its document, so the count within the partition is the count in the publication.
    let shorthand = scratch
        .name_paths
        .iter()
        .map(|path| path.is_some_and(|path| scratch.name_path_counts[path as usize] == 1))
        .collect();
    // Each encoding without the shared prefix, in one partition-local blob. Owners precede their
    // members, so a suffix is its owner's already-written suffix followed by its own segment:
    // copying that is exactly what `write_identity` would re-render by walking the owner chain.
    // The blob is scratch -- dropped into reuse once the chains and the order are settled.
    scratch.suffixes.clear();
    scratch.suffix_bounds.clear();
    scratch
        .suffix_bounds
        .try_reserve(count.checked_add(1).ok_or(ResolutionError::Capacity)?)
        .map_err(capacity)?;
    scratch.suffix_bounds.push(0);
    for (position, id) in ids.iter().enumerate() {
        let declaration = storage
            .declaration(*id)
            .ok_or(ResolutionError::InvalidStorage)?;
        let owner = local_owner(declaration.owner).map_or(0..0, |owner| {
            scratch.suffix_bounds[owner] as usize..scratch.suffix_bounds[owner + 1] as usize
        });
        // Reuse the hash buffer to measure the actual encoded segment before growing the blob.
        scratch.identity.clear();
        push_identity_segment_with_occurrence(
            storage,
            *id,
            occurrences[position],
            &mut scratch.identity,
        )?;
        let start = scratch.suffixes.len();
        let end = suffix_end(start, owner.len(), scratch.identity.len())?;
        scratch
            .suffixes
            .try_reserve(end as usize - start)
            .map_err(capacity)?;
        scratch.suffixes.extend_from_within(owner);
        scratch.suffixes.push_str(&scratch.identity);
        scratch.suffix_bounds.push(end);
    }
    let suffixes = &scratch.suffixes;
    let bounds = &scratch.suffix_bounds;
    let suffix_of =
        |position: usize| &suffixes[bounds[position] as usize..bounds[position + 1] as usize];
    let mut lengths = vec![0u32; count];
    let mut next = vec![None; count];
    scratch.chains.clear();
    scratch
        .chains
        .try_reserve(count, |entry| entry.0)
        .map_err(|_| ResolutionError::Capacity)?;
    scratch.identity.clear();
    scratch
        .identity
        .try_reserve(prefix.len())
        .map_err(capacity)?;
    scratch.identity.push_str(prefix);
    // Reverse order so each chain ends up in ascending `DeclarationId` order, which keeps an
    // ambiguous outcome's candidate list canonically ordered without a later sort.
    for local_position in (0..positions_end).rev() {
        let position = local_position as usize;
        let suffix = suffix_of(position);
        lengths[position] = prefix
            .len()
            .checked_add(suffix.len())
            .and_then(|length| u32::try_from(length).ok())
            .ok_or(ResolutionError::Capacity)?;
        scratch.identity.truncate(prefix.len());
        scratch
            .identity
            .try_reserve(suffix.len())
            .map_err(capacity)?;
        scratch.identity.push_str(suffix);
        let hash = hash_builder.hash_one(scratch.identity.as_str());
        match scratch
            .chains
            .find_mut(hash, |entry| suffix_of(entry.1 as usize) == suffix)
        {
            Some(existing) => {
                next[position] = Some(ids[existing.1 as usize]);
                existing.1 = local_position;
            }
            None => {
                scratch
                    .chains
                    .insert_unique(hash, (hash, local_position), |entry| entry.0);
            }
        }
    }
    let heads = scratch
        .chains
        .iter()
        .map(|(hash, position)| (*hash, ids[*position as usize]))
        .collect();
    let mut positions: Vec<u32> = (0..positions_end).collect();
    // Builder-made storage has no equal identities; if a broken invariant produced some, they
    // keep `DeclarationId` order, so the permutation never depends on the sort algorithm.
    positions.sort_unstable_by(|left, right| {
        suffix_of(*left as usize)
            .cmp(suffix_of(*right as usize))
            .then(left.cmp(right))
    });
    let order = positions
        .into_iter()
        .map(|position| ids[position as usize])
        .collect();
    Ok(PartitionIndex {
        occurrences,
        shorthand,
        lengths,
        next,
        heads,
        order,
    })
}

/// Check the partition offset before allocating or copying the owner's suffix.
fn suffix_end(start: usize, owner: usize, segment: usize) -> Result<u32, ResolutionError> {
    start
        .checked_add(owner)
        .and_then(|end| end.checked_add(segment))
        .and_then(|end| u32::try_from(end).ok())
        .ok_or(ResolutionError::Capacity)
}

pub(crate) fn push_identity_segment(
    storage: &SemanticModelStorage,
    id: DeclarationId,
    occurrences: &[u32],
    output: &mut String,
) -> Result<(), ResolutionError> {
    let occurrence = *occurrences
        .get(id.index())
        .ok_or(ResolutionError::InvalidStorage)?;
    push_identity_segment_with_occurrence(storage, id, occurrence, output)
}

fn push_identity_segment_with_occurrence(
    storage: &SemanticModelStorage,
    id: DeclarationId,
    occurrence: u32,
    output: &mut String,
) -> Result<(), ResolutionError> {
    let segment = storage
        .declaration(id)
        .ok_or(ResolutionError::InvalidStorage)?;
    push_identity_field(output, writer::declaration_kind(segment.kind));
    match segment.name {
        crate::lower::facts::DeclaredName::Resolved(name) => {
            output.push('n');
            push_identity_field(
                output,
                storage
                    .symbol(name)
                    .ok_or(ResolutionError::InvalidStorage)?,
            );
            push_identity_number(output, occurrence);
        }
        crate::lower::facts::DeclaredName::Absent
        | crate::lower::facts::DeclaredName::Malformed => {
            output.push(
                if segment.name == crate::lower::facts::DeclaredName::Malformed {
                    'm'
                } else {
                    'a'
                },
            );
            push_identity_number(
                output,
                segment
                    .anonymous_ordinal
                    .ok_or(ResolutionError::InvalidStorage)?,
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lower::facts::CanonicalDocument;
    use crate::lower::facts::Declaration;
    use crate::lower::facts::DeclaredName;
    use crate::lower::facts::LineIndex;
    use crate::lower::intern::SymbolPathArenaBuilder;
    use crate::lower::intern::SymbolTableBuilder;
    use source_identity::SourceRole;
    use sysml_v2_parser::ast::Span;

    struct Fixture {
        documents: Vec<&'static str>,
        names: SymbolTableBuilder,
        declarations: Vec<Declaration>,
    }

    impl Fixture {
        fn new(documents: Vec<&'static str>) -> Self {
            Self {
                documents,
                names: SymbolTableBuilder::default(),
                declarations: Vec::new(),
            }
        }

        fn add(
            &mut self,
            document: usize,
            owner: Option<DeclarationId>,
            kind: DeclarationKind,
            name: Result<&str, u32>,
        ) -> DeclarationId {
            let id = DeclarationId::from_index(self.declarations.len()).expect("declaration id");
            let (name, anonymous_ordinal) = match name {
                Ok(name) => (
                    DeclaredName::Resolved(self.names.intern(name).expect("intern")),
                    None,
                ),
                Err(ordinal) => (DeclaredName::Absent, Some(ordinal)),
            };
            self.declarations.push(Declaration {
                document: DocumentIdx::from_index(document).expect("document index"),
                owner,
                name,
                anonymous_ordinal,
                kind,
                span: Span::dummy(),
            });
            id
        }

        fn storage(self) -> SemanticModelStorage {
            SemanticModelStorage {
                documents: self
                    .documents
                    .iter()
                    .map(|identity| CanonicalDocument {
                        identity: (*identity).into(),
                        role: SourceRole::Workspace,
                        lines: LineIndex::build(""),
                    })
                    .collect(),
                declarations: self.declarations.into_boxed_slice(),
                declaration_facts: Box::new([]),
                memberships: Box::new([]),
                references: Box::new([]),
                relationship_declarations: Box::new([]),
                documentation: Box::new([]),
                feature_values: Box::new([]),
                operator_expressions: Box::new([]),
                expression_arguments: Box::new([]),
                constructor_expressions: Box::new([]),
                feature_chain_expressions: Box::new([]),
                feature_reference_expressions: Box::new([]),
                metadata_annotations: Box::new([]),
                unsupported: Box::new([]),
                recovery: Box::new([]),
                symbols: self.names.freeze(),
                paths: SymbolPathArenaBuilder::default().freeze(),
                evaluation_facts: Box::new([]),
                unit_tokens: Box::new([]),
                filter_conditions: Box::new([]),
                invocations: Box::new([]),
                assignments: Box::new([]),
                trigger_invocations: Box::new([]),
                unlowered_expressions: Box::new([]),
                owned_end_features: Box::new([]),
            }
        }
    }

    /// A storage that exercises every ordering and chaining edge of the partitioned build:
    /// document identities whose lengths differ in digit count (`10:` sorts before `9:`), two
    /// documents sharing an identity, long names, deep nesting, repeated names across kinds and
    /// owners, interleaved documents, and declarations with equal identities.
    fn mixed_storage() -> SemanticModelStorage {
        let long_document: &'static str = Box::leak("L".repeat(300).into_boxed_str());
        let mut fixture = Fixture::new(vec![
            "abcdefghi",
            "abcdefghij",
            long_document,
            "shared",
            "shared",
            "a",
        ]);
        let long_name = "n".repeat(500);
        let kinds = [
            DeclarationKind::Package,
            DeclarationKind::PartDefinition,
            DeclarationKind::PartUsage,
        ];
        let pool = ["x", "y", "Engine", long_name.as_str(), "x"];
        let mut per_document: Vec<Vec<DeclarationId>> = vec![Vec::new(); 6];
        let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut random = |bound: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % bound as u64) as usize
        };
        for _ in 0..600 {
            let document = random(6);
            let count = per_document[document].len();
            let owner = if count == 0 || random(5) == 0 {
                None
            } else {
                Some(per_document[document][random(count)])
            };
            let kind = kinds[random(kinds.len())];
            let name = if random(4) == 0 {
                Err(random(3) as u32)
            } else {
                Ok(pool[random(pool.len())])
            };
            let id = fixture.add(document, owner, kind, name);
            per_document[document].push(id);
        }
        // A 200-level chain.
        let mut owner = None;
        for depth in 0..200 {
            let name = if depth % 7 == 3 { Err(0) } else { Ok("level") };
            owner = Some(fixture.add(1, owner, DeclarationKind::Package, name));
        }
        // Equal identities: anonymous siblings with the same kind and ordinal, each with a named
        // member, and the same shape in both documents that share an identity.
        for document in [3, 4] {
            let root = fixture.add(document, None, DeclarationKind::Package, Ok("Root"));
            for _ in 0..2 {
                let twin = fixture.add(document, Some(root), DeclarationKind::PartUsage, Err(7));
                fixture.add(
                    document,
                    Some(twin),
                    DeclarationKind::PartUsage,
                    Ok("inner"),
                );
            }
        }
        fixture.storage()
    }

    fn reference_occurrences(storage: &SemanticModelStorage) -> Vec<u32> {
        let mut seen: BTreeMap<(DocumentIdx, Option<DeclarationId>, DeclarationKind, NameId), u32> =
            BTreeMap::new();
        storage
            .declarations
            .iter()
            .map(|declaration| match declaration.name.resolved() {
                Some(name) => {
                    let slot = seen
                        .entry((
                            declaration.document,
                            declaration.owner,
                            declaration.kind,
                            name,
                        ))
                        .or_insert(0);
                    *slot += 1;
                    *slot - 1
                }
                None => 0,
            })
            .collect()
    }

    fn reference_shorthand(storage: &SemanticModelStorage) -> Vec<bool> {
        let mut paths: Vec<Option<(DocumentIdx, Vec<NameId>)>> = Vec::new();
        for declaration in storage.declarations.iter() {
            let parent = match declaration.owner {
                Some(owner) => match &paths[owner.index()] {
                    Some((_, path)) => Some(path.clone()),
                    None => {
                        paths.push(None);
                        continue;
                    }
                },
                None => Some(Vec::new()),
            };
            paths.push(
                declaration
                    .name
                    .resolved()
                    .zip(parent)
                    .map(|(name, mut path)| {
                        path.push(name);
                        (declaration.document, path)
                    }),
            );
        }
        paths
            .iter()
            .map(|path| {
                path.as_ref().is_some_and(|path| {
                    paths
                        .iter()
                        .filter(|other| other.as_ref() == Some(path))
                        .count()
                        == 1
                })
            })
            .collect()
    }

    fn assert_matches_reference(storage: &SemanticModelStorage, schedule: BuildSchedule) {
        let index = IdentityIndex::build(storage, schedule).expect("identity index");
        let occurrences = reference_occurrences(storage);
        assert_eq!(index.occurrences.as_ref(), occurrences.as_slice());
        assert_eq!(
            index.shorthand.as_ref(),
            reference_shorthand(storage).as_slice()
        );
        let count = storage.declarations.len();
        let ids: Vec<DeclarationId> = (0..count)
            .map(|index| DeclarationId::from_index(index).expect("declaration id"))
            .collect();
        let identities: Vec<String> = ids
            .iter()
            .map(|id| {
                let mut output = String::new();
                write_identity(storage, &occurrences, *id, &mut output).expect("identity");
                output
            })
            .collect();
        for id in &ids {
            assert_eq!(
                index.lengths[id.index()] as usize,
                identities[id.index()].len()
            );
            assert_eq!(
                index.identity(storage, *id).as_deref(),
                Some(identities[id.index()].as_str())
            );
        }
        // A plain stable sort of the full identity strings: equal identities keep id order.
        let mut order = ids.clone();
        order.sort_by(|left, right| identities[left.index()].cmp(&identities[right.index()]));
        assert_eq!(index.order.as_ref(), order.as_slice());
        for (rank, id) in order.iter().enumerate() {
            assert_eq!(index.rank_of(*id), Some(rank));
        }
        let mut chains: BTreeMap<&str, Vec<DeclarationId>> = BTreeMap::new();
        for id in &ids {
            chains
                .entry(identities[id.index()].as_str())
                .or_default()
                .push(*id);
        }
        assert_eq!(index.heads.len(), chains.len());
        assert!(chains.values().any(|chain| chain.len() > 1));
        for (identity, chain) in &chains {
            assert_eq!(&index.declarations(storage, identity), chain);
            for pair in chain.windows(2) {
                assert_eq!(index.next[pair[0].index()], Some(pair[1]));
            }
            assert_eq!(index.next[chain[chain.len() - 1].index()], None);
        }
        assert!(index.declarations(storage, "element/v1").is_empty());
    }

    #[test]
    fn suffix_offsets_include_the_owner_and_segment_before_growth() {
        let max = u32::MAX as usize;
        assert_eq!(suffix_end(max - 3, 2, 1), Ok(u32::MAX));
        assert_eq!(suffix_end(max - 3, 2, 2), Err(ResolutionError::Capacity));
        assert_eq!(suffix_end(max, 1, 0), Err(ResolutionError::Capacity));
        assert_eq!(suffix_end(usize::MAX, 1, 1), Err(ResolutionError::Capacity));
    }

    #[test]
    fn partitioned_build_matches_the_global_encoding_order() {
        let storage = mixed_storage();
        assert_matches_reference(&storage, BuildSchedule::Sequential);
        assert_matches_reference(&storage, BuildSchedule::Parallel);
    }

    #[test]
    fn an_owner_in_another_document_is_rejected() {
        let mut fixture = Fixture::new(vec!["first", "second"]);
        let root = fixture.add(0, None, DeclarationKind::Package, Ok("Root"));
        fixture.add(1, Some(root), DeclarationKind::PartUsage, Ok("member"));
        let storage = fixture.storage();
        for schedule in [BuildSchedule::Sequential, BuildSchedule::Parallel] {
            assert!(matches!(
                IdentityIndex::build(&storage, schedule),
                Err(ResolutionError::InvalidStorage)
            ));
        }
    }

    /// The owner chain must strictly descend: a declaration owning itself or owned by a later one
    /// is rejected before any partition is built, under either schedule.
    #[test]
    fn a_self_or_forward_owner_is_rejected() {
        let mut self_owned = Fixture::new(vec!["first"]);
        self_owned.add(
            0,
            Some(DeclarationId::from_index(0).expect("declaration id")),
            DeclarationKind::Package,
            Ok("Root"),
        );
        let mut forward = Fixture::new(vec!["first"]);
        forward.add(
            0,
            Some(DeclarationId::from_index(1).expect("declaration id")),
            DeclarationKind::PartUsage,
            Ok("member"),
        );
        forward.add(0, None, DeclarationKind::Package, Ok("Root"));
        for storage in [self_owned.storage(), forward.storage()] {
            for schedule in [BuildSchedule::Sequential, BuildSchedule::Parallel] {
                assert!(matches!(
                    IdentityIndex::build(&storage, schedule),
                    Err(ResolutionError::InvalidStorage)
                ));
            }
        }
    }

    /// A name missing from the symbol table, or an anonymous declaration without its ordinal, is
    /// broken storage the partition reports rather than encodes.
    #[test]
    fn a_segment_without_its_symbol_or_ordinal_is_rejected() {
        let mut missing_symbol = Fixture::new(vec!["first"]);
        missing_symbol.add(0, None, DeclarationKind::Package, Ok("Root"));
        missing_symbol.declarations[0].name = DeclaredName::Resolved(NameId(999));
        let mut missing_ordinal = Fixture::new(vec!["first"]);
        missing_ordinal.add(0, None, DeclarationKind::Package, Err(0));
        missing_ordinal.declarations[0].anonymous_ordinal = None;
        for storage in [missing_symbol.storage(), missing_ordinal.storage()] {
            for schedule in [BuildSchedule::Sequential, BuildSchedule::Parallel] {
                assert!(matches!(
                    IdentityIndex::build(&storage, schedule),
                    Err(ResolutionError::InvalidStorage)
                ));
            }
        }
    }
}
