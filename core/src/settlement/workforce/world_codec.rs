//! Detached whole-world workforce saves; never read by the live Android host.
use super::{Workforce, WorkforceBytesError, MAX_WORKFORCE_BYTES};
use crate::{
    lab_snapshot::{self, LabSnapshotError, RestoredLab, MAX_LAB_SNAPSHOT_BYTES},
    settlement_snapshot::{self, WorldSnapshotError, MAX_WORLD_SNAPSHOT_BYTES},
    surface_region::SurfaceRegion,
    terrain_edits::{TerrainEdits, terrain_edit_snapshot::crc32},
    wildlife_grid::WildlifeGrid,
};

const MAGIC: &[u8; 4] = b"DRW1";
const HEADER: usize = 12;
const CRC: usize = 4;
pub const MAX_RESIDENT_WORLD_BYTES: usize =
    HEADER + MAX_WORLD_SNAPSHOT_BYTES + MAX_WORKFORCE_BYTES + CRC;

const SEED_MAGIC: &[u8; 4] = b"DRS1";
pub const RESIDENT_SEED_BYTES: usize = 16;

/// Marker for an explicitly resident-enabled but still pristine world.
/// This contains no edits, lab or roster, and cannot represent such state.
pub fn encode_resident_seed(seed: u64) -> [u8; RESIDENT_SEED_BYTES] {
    let mut bytes = [0; RESIDENT_SEED_BYTES];
    bytes[..4].copy_from_slice(SEED_MAGIC);
    bytes[4..12].copy_from_slice(&seed.to_le_bytes());
    let crc = crc32(&bytes[..12]);
    bytes[12..].copy_from_slice(&crc.to_le_bytes());
    bytes
}

pub fn decode_resident_seed(bytes: &[u8]) -> Option<u64> {
    if bytes.len() != RESIDENT_SEED_BYTES || !bytes.starts_with(SEED_MAGIC) { return None; }
    let expected = u32::from_le_bytes(bytes[12..].try_into().ok()?);
    if crc32(&bytes[..12]) != expected { return None; }
    Some(u64::from_le_bytes(bytes[4..12].try_into().ok()?))
}

const UNOCCUPIED_MAGIC: &[u8; 4] = b"DRU1";
const UNOCCUPIED_HEADER: usize = 8;
pub const MAX_UNOCCUPIED_RESIDENT_BYTES: usize = UNOCCUPIED_HEADER + MAX_LAB_SNAPSHOT_BYTES + CRC;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnoccupiedResidentBytesError {
    Envelope,
    Integrity,
    Lab(LabSnapshotError),
}

fn unoccupied_lab(bytes: &[u8]) -> Result<RestoredLab, UnoccupiedResidentBytesError> {
    use UnoccupiedResidentBytesError as E;
    if !matches!(bytes.get(..4), Some(b"DME1" | b"DME2")) {
        return Err(E::Envelope);
    }
    lab_snapshot::restore(bytes).map_err(E::Lab)
}

/// Preserve exact, already-supported camp-absent checkpoint bytes.
pub fn encode_unoccupied_resident_world(bytes: &[u8]) -> Result<Vec<u8>, UnoccupiedResidentBytesError> {
    if bytes.len() > MAX_LAB_SNAPSHOT_BYTES { return Err(UnoccupiedResidentBytesError::Envelope); }
    unoccupied_lab(bytes)?;
    let mut out = Vec::with_capacity(UNOCCUPIED_HEADER + bytes.len() + CRC);
    out.extend_from_slice(UNOCCUPIED_MAGIC);
    out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(bytes);
    out.extend_from_slice(&crc32(&out).to_le_bytes());
    Ok(out)
}

pub fn decode_unoccupied_resident_world(bytes: &[u8]) -> Result<RestoredLab, UnoccupiedResidentBytesError> {
    use UnoccupiedResidentBytesError as E;
    if !(UNOCCUPIED_HEADER + 4 + CRC..=MAX_UNOCCUPIED_RESIDENT_BYTES).contains(&bytes.len())
        || !bytes.starts_with(UNOCCUPIED_MAGIC)
    {
        return Err(E::Envelope);
    }
    let end = bytes.len() - CRC;
    let payload_len = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    if payload_len != end - UNOCCUPIED_HEADER { return Err(E::Envelope); }
    if crc32(&bytes[..end]) != u32::from_le_bytes(bytes[end..].try_into().unwrap()) { return Err(E::Integrity); }
    unoccupied_lab(&bytes[UNOCCUPIED_HEADER..end])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResidentWorldBytesError {
    Envelope,
    Integrity,
    World(WorldSnapshotError),
    Roster(WorkforceBytesError),
    SettlementMismatch,
}

pub struct RestoredResidentWorld {
    pub terrain: TerrainEdits,
    pub region: SurfaceRegion,
    pub wildlife: WildlifeGrid,
    pub workforce: Workforce,
}

pub fn snapshot_resident_world(
    terrain: &TerrainEdits,
    region: &SurfaceRegion,
    wildlife: &WildlifeGrid,
    workforce: &Workforce,
) -> Result<Vec<u8>, ResidentWorldBytesError> {
    let world = settlement_snapshot::snapshot(terrain, region, wildlife, workforce.settlement())
        .map_err(ResidentWorldBytesError::World)?;
    let roster = workforce.snapshot_bytes();
    let mut out = Vec::with_capacity(HEADER + world.len() + roster.len() + CRC);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&(world.len() as u32).to_le_bytes());
    out.extend_from_slice(&(roster.len() as u32).to_le_bytes());
    out.extend_from_slice(&world);
    out.extend_from_slice(&roster);
    out.extend_from_slice(&crc32(&out).to_le_bytes());
    Ok(out)
}

pub fn restore_resident_world(bytes: &[u8]) -> Result<RestoredResidentWorld, ResidentWorldBytesError> {
    use ResidentWorldBytesError as E;
    if !(HEADER + 8 + CRC..=MAX_RESIDENT_WORLD_BYTES).contains(&bytes.len())
        || !bytes.starts_with(MAGIC)
    {
        return Err(E::Envelope);
    }
    let world_len = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    let roster_len = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
    let end = bytes.len() - CRC;
    if !(4..=MAX_WORLD_SNAPSHOT_BYTES).contains(&world_len)
        || !(4..=MAX_WORKFORCE_BYTES).contains(&roster_len)
        || world_len + roster_len != end - HEADER
    {
        return Err(E::Envelope);
    }
    let boundary = HEADER + world_len;
    let world = &bytes[HEADER..boundary];
    let roster = &bytes[boundary..end];
    if !world.starts_with(b"DME3") || !roster.starts_with(b"DWF1") {
        return Err(E::Envelope);
    }
    if crc32(&bytes[..end]) != u32::from_le_bytes(bytes[end..].try_into().unwrap()) {
        return Err(E::Integrity);
    }
    let restored = settlement_snapshot::restore(world).map_err(E::World)?;
    let (region, wildlife) = restored.lab.experiment.ok_or(E::Envelope)?;
    let camp = restored.camp.ok_or(E::Envelope)?;
    let workforce = Workforce::restore_bytes(&region, roster).map_err(E::Roster)?;
    if camp.checkpoint_bytes() != workforce.settlement().checkpoint_bytes() {
        return Err(E::SettlementMismatch);
    }
    Ok(RestoredResidentWorld { terrain: restored.lab.terrain, region, wildlife, workforce })
}
