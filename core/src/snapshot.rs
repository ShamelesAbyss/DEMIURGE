use super::{Cell, MAX_WATER, World};

const MAGIC: &[u8; 4] = b"DMR1";
const HEADER: usize = 24;
const MAX_BYTES: usize = HEADER + 128 * 128 * 3 + 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotError {
    Envelope,
    Checksum,
    InvalidCell,
}

impl World {
    /// Portable core payload. The host must write it atomically outside this module.
    /// This is a new schema; it is not a migration from original First Life saves.
    pub fn snapshot(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(HEADER + self.cells.len() * 3 + 4);
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&self.width.to_le_bytes());
        bytes.extend_from_slice(&self.height.to_le_bytes());
        bytes.extend_from_slice(&self.seed.to_le_bytes());
        bytes.extend_from_slice(&self.revision.to_le_bytes());
        for c in &self.cells {
            bytes.extend_from_slice(&[c.elevation, c.water, c.forage]);
        }
        bytes.extend_from_slice(&crc32(&bytes).to_le_bytes());
        bytes
    }

    pub fn from_snapshot(bytes: &[u8]) -> Result<Self, SnapshotError> {
        if !(HEADER + 4..=MAX_BYTES).contains(&bytes.len()) || &bytes[..4] != MAGIC {
            return Err(SnapshotError::Envelope);
        }
        let width = u16::from_le_bytes(bytes[4..6].try_into().unwrap());
        let height = u16::from_le_bytes(bytes[6..8].try_into().unwrap());
        if !(1..=128).contains(&width) || !(1..=128).contains(&height) {
            return Err(SnapshotError::Envelope);
        }
        let count = usize::from(width) * usize::from(height);
        let payload_end = HEADER + count * 3;
        if bytes.len() != payload_end + 4 {
            return Err(SnapshotError::Envelope);
        }
        let expected = u32::from_le_bytes(bytes[payload_end..].try_into().unwrap());
        if crc32(&bytes[..payload_end]) != expected {
            return Err(SnapshotError::Checksum);
        }
        let mut cells = Vec::with_capacity(count);
        for triplet in bytes[HEADER..payload_end].chunks_exact(3) {
            let [elevation, water, forage] = *triplet else { unreachable!() };
            if water > MAX_WATER {
                return Err(SnapshotError::InvalidCell);
            }
            cells.push(Cell { elevation, water, forage });
        }
        Ok(Self {
            seed: u64::from_le_bytes(bytes[8..16].try_into().unwrap()),
            width,
            height,
            revision: u64::from_le_bytes(bytes[16..24].try_into().unwrap()),
            cells,
        })
    }
}

fn crc32(bytes: &[u8]) -> u32 {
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
    use super::*;

    #[test]
    fn crc_matches_standard_accidental_corruption_vector() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
    }

    #[test]
    fn restores_edits_and_matches_replay_for_many_seeds() {
        for seed in 0..32 {
            let mut w = World::generate(seed, 48, 32).unwrap();
            w.edit_water(16, 6, 120).unwrap();
            w.edit_water(16, 6, -116).unwrap();
            let encoded = w.snapshot();
            let mut restored = World::from_snapshot(&encoded).unwrap();
            assert_eq!(restored, w);
            assert_eq!(restored.snapshot(), encoded);
            assert_eq!(restored.edit_water(16, 6, 1), w.edit_water(16, 6, 1));
            assert_eq!(restored.snapshot(), w.snapshot());
        }
    }

    #[test]
    fn rejects_truncation_trailing_data_and_every_single_bit_flip() {
        let data = World::generate(1, 4, 4).unwrap().snapshot();
        for len in 0..data.len() {
            assert!(World::from_snapshot(&data[..len]).is_err());
        }
        let mut extended = data.clone();
        extended.push(0);
        assert_eq!(World::from_snapshot(&extended), Err(SnapshotError::Envelope));
        for i in 0..data.len() {
            for bit in 0..8 {
                let mut modified = data.clone();
                modified[i] ^= 1 << bit;
                assert!(World::from_snapshot(&modified).is_err());
            }
        }
    }

    #[test]
    fn invalid_world_is_rejected_even_with_consistent_checksum() {
        let mut data = World::generate(1, 2, 2).unwrap().snapshot();
        let end = data.len() - 4;
        data[HEADER + 1] = 255;
        let updated = crc32(&data[..end]).to_le_bytes();
        data[end..].copy_from_slice(&updated);
        assert_eq!(World::from_snapshot(&data), Err(SnapshotError::InvalidCell));
    }
}
