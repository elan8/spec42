//! Phase 2b: interning. Dense symbol ids and interned semantic paths.

use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;

use hashbrown::HashTable;

use crate::model::{ConstructionError, NameId, SymbolPathId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SymbolPath {
    pub(crate) start: u32,
    pub(crate) len: u32,
    pub(crate) rooted: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct SymbolPathArena {
    pub(crate) paths: Box<[SymbolPath]>,
    pub(crate) segments: Box<[NameId]>,
}

impl SymbolPathArena {
    /// How many distinct paths this arena interned.
    pub(crate) fn len(&self) -> usize {
        self.paths.len()
    }

    pub(crate) fn get(&self, id: SymbolPathId) -> Option<(&[NameId], bool)> {
        let path = self.paths.get(id.index())?;
        if path.len == 0 {
            return None;
        }
        let end = path.start.checked_add(path.len)?;
        let segments = self.segments.get(path.start as usize..end as usize)?;
        Some((segments, path.rooted))
    }
}

#[derive(Debug, Default)]
pub(crate) struct SymbolPathArenaBuilder {
    pub(crate) paths: Vec<SymbolPath>,
    pub(crate) segments: Vec<NameId>,
    pub(crate) index: HashTable<SymbolPathId>,
    pub(crate) hash_builder: RandomState,
}

impl SymbolPathArenaBuilder {
    pub(crate) fn push(
        &mut self,
        segments: &[NameId],
        rooted: bool,
    ) -> Result<SymbolPathId, ConstructionError> {
        if segments.is_empty() {
            return Err(ConstructionError::InvalidParserReference);
        }
        let hash = self.hash_builder.hash_one((rooted, segments));
        if let Some(existing) = self.index.find(hash, |candidate| {
            let path = self.paths[candidate.index()];
            let end = (path.start + path.len) as usize;
            path.rooted == rooted && self.segments[path.start as usize..end] == *segments
        }) {
            return Ok(*existing);
        }
        let id = SymbolPathId::from_index(self.paths.len())?;
        let start = u32::try_from(self.segments.len()).map_err(|_| ConstructionError::Capacity)?;
        let len = u32::try_from(segments.len()).map_err(|_| ConstructionError::Capacity)?;
        start.checked_add(len).ok_or(ConstructionError::Capacity)?;
        self.paths
            .try_reserve(1)
            .map_err(|_| ConstructionError::Capacity)?;
        self.segments
            .try_reserve(segments.len())
            .map_err(|_| ConstructionError::Capacity)?;
        let paths = &self.paths;
        let stored_segments = &self.segments;
        let hash_builder = &self.hash_builder;
        self.index
            .try_reserve(1, |candidate| {
                let path = paths[candidate.index()];
                let end = (path.start + path.len) as usize;
                hash_builder.hash_one((path.rooted, &stored_segments[path.start as usize..end]))
            })
            .map_err(|_| ConstructionError::Capacity)?;
        self.segments.extend_from_slice(segments);
        self.paths.push(SymbolPath { start, len, rooted });
        let paths = &self.paths;
        let stored_segments = &self.segments;
        let hash_builder = &self.hash_builder;
        self.index.insert_unique(hash, id, |candidate| {
            let path = paths[candidate.index()];
            let end = (path.start + path.len) as usize;
            hash_builder.hash_one((path.rooted, &stored_segments[path.start as usize..end]))
        });
        Ok(id)
    }

    pub(crate) fn freeze(self) -> SymbolPathArena {
        SymbolPathArena {
            paths: self.paths.into_boxed_slice(),
            segments: self.segments.into_boxed_slice(),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct SymbolTable {
    pub(crate) bytes: Box<str>,
    pub(crate) spans: Box<[(u32, u32)]>,
    index: HashTable<NameId>,
    hash_builder: RandomState,
}

impl SymbolTable {
    /// How many distinct names this table interned.
    pub(crate) fn len(&self) -> usize {
        self.spans.len()
    }

    pub(crate) fn get(&self, id: NameId) -> Option<&str> {
        let (start, len) = *self.spans.get(id.index())?;
        let end = start.checked_add(len)?;
        self.bytes.get(start as usize..end as usize)
    }

    pub(crate) fn find(&self, value: &str) -> Option<NameId> {
        let hash = self.hash_builder.hash_one(value);
        self.index
            .find(hash, |id| self.get(*id) == Some(value))
            .copied()
    }
}

#[derive(Debug, Default)]
pub(crate) struct SymbolTableBuilder {
    pub(crate) bytes: String,
    pub(crate) spans: Vec<(u32, u32)>,
    pub(crate) index: HashTable<NameId>,
    pub(crate) hash_builder: RandomState,
}

impl SymbolTableBuilder {
    pub(crate) fn len(&self) -> usize {
        self.spans.len()
    }

    pub(crate) fn get(&self, id: NameId) -> &str {
        let (start, len) = self.spans[id.index()];
        &self.bytes[start as usize..(start + len) as usize]
    }

    pub(crate) fn intern(&mut self, value: &str) -> Result<NameId, ConstructionError> {
        let hash = self.hash_builder.hash_one(value);
        if let Some(existing) = self.index.find(hash, |id| self.get(*id) == value) {
            return Ok(*existing);
        }

        let id = NameId::from_index(self.spans.len())?;
        let start = u32::try_from(self.bytes.len()).map_err(|_| ConstructionError::Capacity)?;
        let len = u32::try_from(value.len()).map_err(|_| ConstructionError::Capacity)?;
        start.checked_add(len).ok_or(ConstructionError::Capacity)?;
        self.bytes
            .try_reserve(value.len())
            .map_err(|_| ConstructionError::Capacity)?;
        self.spans
            .try_reserve(1)
            .map_err(|_| ConstructionError::Capacity)?;
        let bytes = &self.bytes;
        let spans = &self.spans;
        let hash_builder = &self.hash_builder;
        self.index
            .try_reserve(1, |candidate| {
                let (candidate_start, candidate_len) = spans[candidate.index()];
                hash_builder.hash_one(
                    &bytes[candidate_start as usize..(candidate_start + candidate_len) as usize],
                )
            })
            .map_err(|_| ConstructionError::Capacity)?;

        self.bytes.push_str(value);
        self.spans.push((start, len));
        let bytes = &self.bytes;
        let spans = &self.spans;
        let hash_builder = &self.hash_builder;
        self.index.insert_unique(hash, id, |candidate| {
            let (candidate_start, candidate_len) = spans[candidate.index()];
            hash_builder.hash_one(
                &bytes[candidate_start as usize..(candidate_start + candidate_len) as usize],
            )
        });
        Ok(id)
    }

    pub(crate) fn freeze(self) -> SymbolTable {
        SymbolTable {
            bytes: self.bytes.into_boxed_str(),
            spans: self.spans.into_boxed_slice(),
            index: self.index,
            hash_builder: self.hash_builder,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbol_interning_survives_hash_table_growth() {
        let mut symbols = SymbolTableBuilder::default();
        let vehicle = symbols.intern("Vehicle").unwrap();
        for index in 0..256 {
            symbols.intern(&format!("Name{index}")).unwrap();
        }

        assert_eq!(symbols.intern("Vehicle").unwrap(), vehicle);
        assert_eq!(symbols.len(), 257);
    }

    #[test]
    fn frozen_symbol_table_finds_every_interned_name_and_rejects_others() {
        let mut symbols = SymbolTableBuilder::default();
        let interned = (0..512)
            .map(|index| {
                let name = format!("Name{index}");
                let id = symbols.intern(&name).unwrap();
                (name, id)
            })
            .collect::<Vec<_>>();
        let table = symbols.freeze();

        for (name, id) in &interned {
            assert_eq!(table.find(name), Some(*id));
        }
        assert_eq!(table.find("Missing"), None);
        assert_eq!(table.find(""), None);
    }

    #[test]
    fn semantic_paths_are_interned_across_arena_growth() {
        let mut paths = SymbolPathArenaBuilder::default();
        let vehicle = paths.push(&[NameId(1), NameId(2)], false).unwrap();
        for index in 0..256 {
            paths
                .push(&[NameId(index), NameId(index + 1)], true)
                .unwrap();
        }

        assert_eq!(paths.push(&[NameId(1), NameId(2)], false).unwrap(), vehicle);
        assert_ne!(paths.push(&[NameId(1), NameId(2)], true).unwrap(), vehicle);
    }
}
