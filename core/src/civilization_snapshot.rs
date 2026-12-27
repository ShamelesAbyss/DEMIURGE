//! DME4 — Versioned world snapshot wrapping an exact `DME2` Surface Lab +
//! wildlife payload alongside a `DMCV` v1 multi-settlement civilization state.
//!
//! `restore_any` transparently accepts `DME1`, `DME2`, `DME3` (migrating the
//! legacy v0.0.2 single camp into `CivilizationState` with zero resource
//! duplication), and `DME4`.

use crate::{
    civilization::{CivilizationState, codec::CodecError, surface_access::SingleRegionSurface},
    lab_snapshot::{self, LabSnapshotError, MAX_LAB_SNAPSHOT_BYTES, RestoredLab},
    settlement::Settlement,
    settlement_snapshot::{self, RestoredWorld, WorldSnapshotError},
    surface_region::SurfaceRegion,
    terrain_edits::{TerrainEdits, terrain_edit_snapshot::crc32},
    wildlife_grid::WildlifeGrid,
};

pub const DME4_MAGIC: &[u8; 4] = b"DME4";
pub const DME4_VERSION: u16 = 1;
const HEADER: usize = 16; // magic(4) + version(2) + flags(2) + dme2_len(4) + dmcv_len(4)
const CRC: usize = 4;
pub const MAX_WORLD_V4_BYTES: usize =
    HEADER + MAX_LAB_SNAPSHOT_BYTES + crate::civilization::codec::MAX_DMCV_BYTES + CRC;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum CivSnapshotError {
    Envelope,
    Version,
    Integrity,
    Legacy(WorldSnapshotError),
    Lab(LabSnapshotError),
    Civ(CodecError),
    Mismatch,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RestoredCivilizationWorld {
    pub terrain: TerrainEdits,
    pub experiment: Option<(SurfaceRegion, WildlifeGrid)>,
    pub civilization: Option<CivilizationState>,
    /// Preserves the legacy `Settlement` when migrating from `DME3` so callers
    /// can compare or inspect migration fidelity explicitly.
    pub legacy_camp: Option<Settlement>,
    pub migrated_from_legacy: bool,
}

pub fn snapshot(
    terrain: &TerrainEdits,
    region: &SurfaceRegion,
    wildlife: &WildlifeGrid,
    civ: &CivilizationState,
) -> Result<Vec<u8>, CivSnapshotError> {
    use CivSnapshotError as E;
    if civ.seed != terrain.seed() {
        return Err(E::Mismatch);
    }
    let lab = lab_snapshot::snapshot(terrain, region, wildlife).map_err(E::Lab)?;
    let dmcv = civ.to_bytes().map_err(E::Civ)?;
    let total = HEADER + lab.len() + dmcv.len() + CRC;
    if total > MAX_WORLD_V4_BYTES {
        return Err(E::Envelope);
    }
    let mut bytes = Vec::with_capacity(total);
    bytes.extend_from_slice(DME4_MAGIC);
    bytes.extend_from_slice(&DME4_VERSION.to_le_bytes());
    bytes.extend_from_slice(&0u16.to_le_bytes());
    bytes.extend_from_slice(&(lab.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&(dmcv.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&lab);
    bytes.extend_from_slice(&dmcv);
    let sum = crc32(&bytes);
    bytes.extend_from_slice(&sum.to_le_bytes());
    Ok(bytes)
}

/// Restores `DME1`, `DME2`, `DME3` (migrating the single camp losslessly into
/// `CivilizationState`), or `DME4`. Rejects malformed/corrupt bytes atomically.
pub fn restore_any(bytes: &[u8]) -> Result<RestoredCivilizationWorld, CivSnapshotError> {
    use CivSnapshotError as E;
    if !bytes.starts_with(DME4_MAGIC) {
        let RestoredWorld { lab: RestoredLab { terrain, experiment }, camp } =
            settlement_snapshot::restore(bytes).map_err(E::Legacy)?;
        let (civilization, migrated_from_legacy) = match (&experiment, &camp) {
            (Some((region, _)), Some(c)) => {
                (Some(CivilizationState::migrate_legacy_camp(terrain.seed(), region, c)), true)
            }
            _ => (None, false),
        };
        return Ok(RestoredCivilizationWorld {
            terrain,
            experiment,
            civilization,
            legacy_camp: camp,
            migrated_from_legacy,
        });
    }

    if !(HEADER + 32 + 48 + CRC..=MAX_WORLD_V4_BYTES).contains(&bytes.len()) {
        return Err(E::Envelope);
    }
    let end = bytes.len() - CRC;
    let stored_crc = u32::from_le_bytes(bytes[end..].try_into().unwrap());
    if crc32(&bytes[..end]) != stored_crc {
        return Err(E::Integrity);
    }
    let version = u16::from_le_bytes(bytes[4..6].try_into().unwrap());
    let flags = u16::from_le_bytes(bytes[6..8].try_into().unwrap());
    if version != DME4_VERSION {
        return Err(E::Version);
    }
    if flags != 0 {
        return Err(E::Envelope);
    }
    let lab_len = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
    let civ_len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    if HEADER.saturating_add(lab_len).saturating_add(civ_len) != end {
        return Err(E::Envelope);
    }
    let lab_slice = &bytes[HEADER..HEADER + lab_len];
    let civ_slice = &bytes[HEADER + lab_len..end];
    if !lab_slice.starts_with(b"DME2") {
        return Err(E::Envelope);
    }
    let RestoredLab { terrain, experiment } = lab_snapshot::restore(lab_slice).map_err(E::Lab)?;
    let (region, wildlife) = experiment.ok_or(E::Envelope)?;
    let mut civ = CivilizationState::from_bytes(civ_slice).map_err(E::Civ)?;
    if civ.seed != terrain.seed() {
        return Err(E::Mismatch);
    }
    if !civ.validate() {
        return Err(E::Civ(CodecError::InvalidState));
    }
    civ.refresh_territory(&SingleRegionSurface::new(terrain.seed(), &region));
    Ok(RestoredCivilizationWorld {
        terrain,
        experiment: Some((region, wildlife)),
        civilization: Some(civ),
        legacy_camp: None,
        migrated_from_legacy: false,
    })
}
