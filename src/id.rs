//! Stable identity for widgets between frames.

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, DefaultHasher, Hash, Hasher};

/// Identifies one widget across frames. Built by hashing a label or key together
/// with the id of the parent, so equal labels in different places do not clash.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id(pub u64);

impl Id {
    pub const ROOT: Id = Id(0x5359_4e45_585f_5549);

    pub fn new(key: impl Hash) -> Id {
        let mut h = DefaultHasher::new();
        key.hash(&mut h);
        Id(h.finish())
    }
    /// A child id: `id.with("thumb")`.
    pub fn with(self, key: impl Hash) -> Id {
        let mut h = DefaultHasher::new();
        self.0.hash(&mut h);
        key.hash(&mut h);
        Id(h.finish())
    }
}

/// Maps and sets by things that are asked for many times in every frame.
pub(crate) type QuickMap<K, V> = HashMap<K, V, BuildHasherDefault<QuickHasher>>;
pub(crate) type QuickSet<K> = HashSet<K, BuildHasherDefault<QuickHasher>>;

/// For keys made of a few numbers that nobody chooses to do harm: ids, which are hashes already,
/// and glyphs. Every number is mixed in once, so that ids counted by hand spread as well.
#[derive(Default)]
pub(crate) struct QuickHasher(u64);

impl Hasher for QuickHasher {
    fn write_u64(&mut self, v: u64) {
        // The upper half of the product depends on every bit, the lower one does not.
        let p = (self.0.rotate_left(23) ^ v ^ 0x9e37_79b9_7f4a_7c15) as u128 * 0xd6e8_feb8_6659_fd93;
        self.0 = (p >> 64) as u64 ^ p as u64;
    }
    fn write_u32(&mut self, v: u32) {
        self.write_u64(v as u64);
    }
    fn write_u16(&mut self, v: u16) {
        self.write_u64(v as u64);
    }
    fn write_u8(&mut self, v: u8) {
        self.write_u64(v as u64);
    }
    fn write_usize(&mut self, v: usize) {
        self.write_u64(v as u64);
    }
    fn write(&mut self, bytes: &[u8]) {
        for c in bytes.chunks(8) {
            let mut v = [0; 8];
            v[..c.len()].copy_from_slice(c);
            self.write_u64(u64::from_le_bytes(v));
        }
    }
    fn finish(&self) -> u64 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_and_distinct() {
        assert_eq!(Id::new("a").with(1), Id::new("a").with(1));
        assert_ne!(Id::new("a").with(1), Id::new("a").with(2));
        assert_ne!(Id::new("a").with(1), Id::new("b").with(1));
    }

    /// `HashMap` looks for a place by the lowest bits and tells keys apart by the highest seven.
    #[test]
    fn ids_made_by_hand_spread_over_a_map() {
        let hash = |id: Id| {
            let mut h = QuickHasher::default();
            id.hash(&mut h);
            h.finish()
        };
        let most = |place: &dyn Fn(u64) -> u64, ids: &dyn Fn(u64) -> u64| {
            let mut used = [0; 128];
            (0..12_800).for_each(|i| used[place(hash(Id(ids(i)))) as usize] += 1);
            used.into_iter().max().unwrap_or(0)
        };
        let ways: [fn(u64) -> u64; 6] = [|i| i, |i| i * 8, |i| i << 32, |i| i << 50, |i| !i, |i| Id::new(i).0];
        for ids in ways {
            assert!(most(&|h| h & 127, &ids) < 200 && most(&|h| h >> 57, &ids) < 200, "they pile up");
        }
    }
}
