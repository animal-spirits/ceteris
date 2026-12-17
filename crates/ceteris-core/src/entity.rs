//! Stable entity IDs (Sections 4.2, 19.4).
//!
//! A run's entities are the rows of fixed-shape tables built from the pack, so an entity's ID is
//! its row. No 1.0 table adds or removes rows at run time; the allocator and row compaction that
//! such a table would need live with the P0 fixture (`toy`, feature `test-support`) until one does
//! (RFC 0507 D5).

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntityId(pub u32);

/// Entity kind tag; separates random streams of kinds that share numeric IDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kind(pub u16);
