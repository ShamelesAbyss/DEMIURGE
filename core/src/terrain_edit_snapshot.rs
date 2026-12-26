//! Canonical, bounded sparse terrain snapshots, independent of platform I/O.
//!
//! Portable `DME1` wire format, with little-endian integers throughout:
//!
//! Offset | Size | Contents
//! ------ | ---- | --------
//! 0      | 4    | ASCII magic and schema version: `DME1`
//! 4      | 2    | Base climate generator version, currently 1
//! 6      | 2    | Reserved flags (must be zero)
//! 8      | 8    | World seed
//! 16     | 8    | Count of committed effective brush strokes (revision)
//! 24     | 4    | Live sparse edit count (0 through 16,384)
//! 28     | 5*N  | Sorted (x:u16, y:u16, biome:u8) records, without duplicates
//! 28+5*N | 4    | CRC-32/ISO-HDLC of all preceding bytes
//!
//! Coordinates are in the 512 by 512 base field; each record must override,
//! not restate, its seed's base biome. Record order is lexicographic (x,y),
//! independent of paint order. The biome codes are pinned by explicit mapping
//! below rather than enum representation. This is not compatible with `DMR1`.
//! The checksum is for accidental damage, not authentication. Bump the base
//! climate version (and add a decoder/migration as needed) if procedural
//! generation changes so that overrides are not reinterpreted silently.

use super::{MAX_EDITED_TILES, TerrainEdits};
use crate::biome_field::{self, Biome, MAX_COORD};
use std::collections::BTreeMap;

const MAGIC: &[u8; 4] = b"DME1";
const CLIMATE_VERSION: u16 = 1;
const HEADER: usize = 28;
const RECORD: usize = 5;
const TRAILER: usize = 4;

/// Upper bound for this format before opening or reading platform files.
pub const MAX_TERRAIN_EDIT_SNAPSHOT_BYTES: usize =
    HEADER + RECORD * MAX_EDITED_TILES + TRAILER;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum TerrainEditSnapshotError {
    Envelope,
    Checksum,
    UnsupportedClimateVersion,
    InvalidRevision,
    OutOfBounds,
    UnknownBiome,
    UnsortedOrDuplicate,
    RedundantOverride,
}

impl TerrainEdits {
    /// Encode validated in-memory state. The caller owns the bytes and is
    /// responsible for atomic disk writes, if any.
    pub fn snapshot(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(HEADER + self.overlay.len() * RECORD + TRAILER);
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&CLIMATE_VERSION.to_le_bytes());
        bytes.extend_from_slice(&0u16.to_le_bytes());
        bytes.extend_from_slice(&self.seed.to_le_bytes());
        bytes.extend_from_slice(&self.revision.to_le_bytes());
        bytes.extend_from_slice(&(self.overlay.len() as u32).to_le_bytes());
        for (&(x, y), &biome) in &self.overlay {
            bytes.extend_from_slice(&x.to_le_bytes());
            bytes.extend_from_slice(&y.to_le_bytes());
            bytes.push(encode_biome(biome));
        }
        bytes.extend_from_slice(&crc32(&bytes).to_le_bytes());
        bytes
    }

    /// Validate exact length, integrity, and every record before returning a
    /// fresh overlay. A failed decode cannot mutate existing in-memory state.
    pub fn from_snapshot(bytes: &[u8]) -> Result<Self, TerrainEditSnapshotError> {
        use TerrainEditSnapshotError as Error;
        if !(HEADER + TRAILER..=MAX_TERRAIN_EDIT_SNAPSHOT_BYTES).contains(&bytes.len())
            || !bytes.starts_with(MAGIC)
        {
            return Err(Error::Envelope);
        }
        let count = u32::from_le_bytes(bytes[24..28].try_into().expect("fixed header"));
        if count > MAX_EDITED_TILES as u32 {
            return Err(Error::Envelope);
        }
        let count = count as usize;
        let body_end = HEADER + count * RECORD;
        if bytes.len() != body_end + TRAILER {
            return Err(Error::Envelope);
        }
        let expected = u32::from_le_bytes(bytes[body_end..].try_into().expect("fixed trailer"));
        if crc32(&bytes[..body_end]) != expected {
            return Err(Error::Checksum);
        }
        if u16::from_le_bytes(bytes[4..6].try_into().expect("fixed header")) != CLIMATE_VERSION {
            return Err(Error::UnsupportedClimateVersion);
        }
        if bytes[6..8] != [0, 0] {
            return Err(Error::Envelope);
        }
        let seed = u64::from_le_bytes(bytes[8..16].try_into().expect("fixed header"));
        let revision = u64::from_le_bytes(bytes[16..24].try_into().expect("fixed header"));
        if revision == 0 && count != 0 {
            return Err(Error::InvalidRevision);
        }

        let mut overlay = BTreeMap::new();
        let mut previous = None;
        for record in bytes[HEADER..body_end].chunks_exact(RECORD) {
            let x = u16::from_le_bytes([record[0], record[1]]);
            let y = u16::from_le_bytes([record[2], record[3]]);
            let key = (x, y);
            if x > MAX_COORD || y > MAX_COORD {
                return Err(Error::OutOfBounds);
            }
            if previous.is_some_and(|prior| prior >= key) {
                return Err(Error::UnsortedOrDuplicate);
            }
            let biome = decode_biome(record[4]).ok_or(Error::UnknownBiome)?;
            let base = biome_field::sample(seed, x, y).ok_or(Error::OutOfBounds)?;
            if biome == base.biome {
                return Err(Error::RedundantOverride);
            }
            overlay.insert(key, biome);
            previous = Some(key);
        }
        Ok(Self {
            seed,
            revision,
            overlay,
            budget: MAX_EDITED_TILES,
        })
    }
}

pub(crate) fn encode_biome(biome: Biome) -> u8 {
    match biome {
        Biome::DeepOcean => 0,
        Biome::Shallows => 1,
        Biome::Sand => 2,
        Biome::Grass => 3,
        Biome::Forest => 4,
        Biome::Hills => 5,
        Biome::Mountain => 6,
        Biome::Snow => 7,
        Biome::Lava => 8,
    }
}

pub(crate) fn decode_biome(code: u8) -> Option<Biome> {
    Some(match code {
        0 => Biome::DeepOcean,
        1 => Biome::Shallows,
        2 => Biome::Sand,
        3 => Biome::Grass,
        4 => Biome::Forest,
        5 => Biome::Hills,
        6 => Biome::Mountain,
        7 => Biome::Snow,
        8 => Biome::Lava,
        _ => return None,
    })
}

pub(crate) fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = 0u32.wrapping_sub(crc & 1);
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::{TerrainEditSnapshotError as E, *};
    use super::super::{EditError, MAX_BRUSH_TILES};

    const SEED: u64 = 4507;
    const CELLS: [(u16, u16); 3] = [(0, 1), (300, 21), (511, 511)];

    fn different(base: Biome) -> Biome {
        decode_biome((encode_biome(base) + 1) % 9).unwrap()
    }

    fn example(reverse: bool) -> TerrainEdits {
        let mut edits = TerrainEdits::new(SEED);
        let order = if reverse { [2, 1, 0] } else { [0, 1, 2] };
        for i in order {
            let (x, y) = CELLS[i];
            edits.paint([(x, y)], different(edits.biome_at(x, y).unwrap())).unwrap();
        }
        edits
    }

    fn recheck(bytes: &mut [u8]) {
        let end = bytes.len() - TRAILER;
        let checksum = crc32(&bytes[..end]).to_le_bytes();
        bytes[end..].copy_from_slice(&checksum);
    }

    fn reject_mutation(mutate: impl FnOnce(&mut [u8]), expected: E) {
        let mut original = example(false).snapshot();
        mutate(&mut original);
        recheck(&mut original);
        assert_eq!(TerrainEdits::from_snapshot(&original), Err(expected));
    }

    #[test]
    fn canonical_round_trip_and_public_edits_continue_after_load() {
        let a = example(false);
        let bytes = a.snapshot();
        assert_eq!(bytes, example(true).snapshot());
        assert_eq!(&bytes[..4], b"DME1");
        assert_eq!(&bytes[8..16], &SEED.to_le_bytes());
        let expected_revision = 3;
        let mut decoded = TerrainEdits::from_snapshot(&bytes).unwrap();
        assert_eq!(decoded, a);
        assert_eq!(decoded.snapshot(), bytes);
        assert_eq!(decoded.revision(), expected_revision);
        for (x, y) in CELLS {
            let base = TerrainEdits::new(SEED).biome_at(x, y).unwrap();
            assert_eq!(decoded.biome_at(x, y), Some(different(base)));
        }
        let (x, y) = CELLS[1];
        let base = TerrainEdits::new(SEED).biome_at(x, y).unwrap();
        assert_eq!(decoded.paint([(x, y)], base).unwrap().revision, expected_revision + 1);
        assert_eq!(decoded.edit_count(), 2);
        assert_eq!(TerrainEdits::from_snapshot(&decoded.snapshot()).unwrap(), decoded);
    }

    #[test]
    fn empty_pristine_and_empty_reverted_states_are_preserved() {
        let mut e = TerrainEdits::new(u64::MAX);
        assert_eq!(TerrainEdits::from_snapshot(&e.snapshot()).unwrap(), e);
        let base = e.biome_at(511, 0).unwrap();
        e.paint([(511, 0)], different(base)).unwrap();
        e.paint([(511, 0)], base).unwrap();
        assert_eq!(e.edit_count(), 0);
        assert_eq!(e.revision(), 2);
        assert_eq!(TerrainEdits::from_snapshot(&e.snapshot()).unwrap(), e);
    }

    #[test]
    fn all_truncated_prefixes_trailing_bytes_and_bit_flips_are_rejected() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        let bytes = example(false).snapshot();
        for n in 0..bytes.len() {
            assert!(TerrainEdits::from_snapshot(&bytes[..n]).is_err(), "prefix length {n}");
        }
        let mut extended = bytes.clone();
        extended.push(0);
        assert_eq!(TerrainEdits::from_snapshot(&extended), Err(E::Envelope));
        for i in 0..bytes.len() {
            for bit in 0..8 {
                let mut altered = bytes.clone();
                altered[i] ^= 1 << bit;
                assert!(TerrainEdits::from_snapshot(&altered).is_err(), "byte {i} bit {bit}");
            }
        }
    }

    #[test]
    fn duplicate_unsorted_and_base_matching_records_fail_even_with_valid_crc() {
        reject_mutation(|bytes| bytes.copy_within(HEADER..HEADER + RECORD, HEADER + RECORD),
                        E::UnsortedOrDuplicate);
        reject_mutation(
            |bytes| {
                for i in 0..RECORD {
                    bytes.swap(HEADER + i, HEADER + RECORD + i);
                }
            },
            E::UnsortedOrDuplicate,
        );
        reject_mutation(
            |bytes| {
                let (x, y) = CELLS[0];
                bytes[HEADER + 4] = encode_biome(TerrainEdits::new(SEED).biome_at(x, y).unwrap());
            },
            E::RedundantOverride,
        );
    }

    #[test]
    fn bounds_biome_count_revision_and_format_checks_are_independent_of_crc() {
        reject_mutation(|bytes| bytes[HEADER..HEADER + 2].copy_from_slice(&512u16.to_le_bytes()),
                        E::OutOfBounds);
        reject_mutation(|bytes| bytes[HEADER + 2..HEADER + 4].copy_from_slice(&u16::MAX.to_le_bytes()),
                        E::OutOfBounds);
        reject_mutation(|bytes| bytes[HEADER + 4] = 9, E::UnknownBiome);
        reject_mutation(|bytes| bytes[4..6].copy_from_slice(&2u16.to_le_bytes()),
                        E::UnsupportedClimateVersion);
        reject_mutation(|bytes| bytes[6] = 1, E::Envelope);
        reject_mutation(|bytes| bytes[..4].copy_from_slice(b"DMR1"), E::Envelope);
        reject_mutation(|bytes| bytes[16..24].fill(0), E::InvalidRevision);
        reject_mutation(|bytes| bytes[24..28].copy_from_slice(&16_385u32.to_le_bytes()),
                        E::Envelope);
        for b in 0..=8 {
            assert_eq!(encode_biome(decode_biome(b).unwrap()), b);
        }
        assert!(decode_biome(255).is_none());
    }

    #[test]
    fn capacity_round_trip_and_revision_ceiling_are_respected() {
        let mut edits = TerrainEdits::new(SEED);
        let target = Biome::Lava;
        let cells: Vec<_> = (0..=MAX_COORD)
            .flat_map(|x| (0..=MAX_COORD).map(move |y| (x, y)))
            .filter(|&(x, y)| edits.biome_at(x, y) != Some(target))
            .take(MAX_EDITED_TILES + 1)
            .collect();
        assert_eq!(cells.len(), MAX_EDITED_TILES + 1);
        for stroke in cells[..MAX_EDITED_TILES].chunks(MAX_BRUSH_TILES) {
            edits.paint(stroke.iter().copied(), target).unwrap();
        }
        let bytes = edits.snapshot();
        assert_eq!(bytes.len(), MAX_TERRAIN_EDIT_SNAPSHOT_BYTES);
        let mut restored = TerrainEdits::from_snapshot(&bytes).unwrap();
        assert_eq!(restored, edits);
        assert_eq!(restored.paint([cells[MAX_EDITED_TILES]], target), Err(EditError::WorldEditBudget));
        assert_eq!(restored.snapshot(), bytes);

        let mut max_revision = example(false).snapshot();
        max_revision[16..24].copy_from_slice(&u64::MAX.to_le_bytes());
        recheck(&mut max_revision);
        let mut restored = TerrainEdits::from_snapshot(&max_revision).unwrap();
        let (x, y) = CELLS[0];
        let base = TerrainEdits::new(SEED).biome_at(x, y).unwrap();
        assert_eq!(restored.paint([(x, y)], base), Err(EditError::RevisionExhausted));
        assert_eq!(restored.snapshot(), max_revision);
    }
}
