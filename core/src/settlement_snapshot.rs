//! DME3 is a checksummed DME2 lab plus exactly one bounded camp checkpoint.
//! Worlds without a camp keep writing their original DME1 or DME2 format.
use crate::{
    lab_snapshot::{self, LabSnapshotError, RestoredLab, MAX_LAB_SNAPSHOT_BYTES},
    settlement::{Settlement, SettlementCheckpointError, SETTLEMENT_CHECKPOINT_BYTES},
    surface_region::SurfaceRegion,
    terrain_edits::{TerrainEdits, terrain_edit_snapshot::crc32},
    wildlife_grid::WildlifeGrid,
};

const MAGIC: &[u8; 4] = b"DME3";
const HEADER: usize = 8; // magic + DME2 byte count
const CRC: usize = 4;
pub const MAX_WORLD_SNAPSHOT_BYTES: usize =
    HEADER + MAX_LAB_SNAPSHOT_BYTES + SETTLEMENT_CHECKPOINT_BYTES + CRC;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum WorldSnapshotError {
    Envelope,
    Integrity,
    Lab(LabSnapshotError),
    Camp(SettlementCheckpointError),
}

pub struct RestoredWorld {
    pub lab: RestoredLab,
    pub camp: Option<Settlement>,
}

pub fn snapshot(
    terrain: &TerrainEdits,
    region: &SurfaceRegion,
    wildlife: &WildlifeGrid,
    camp: &Settlement,
) -> Result<Vec<u8>, WorldSnapshotError> {
    use WorldSnapshotError as E;
    let camp_bytes = camp.checkpoint_bytes();
    // Reject mismatched camp/region state before writing an unreadable file.
    Settlement::from_checkpoint_bytes(region, &camp_bytes).map_err(E::Camp)?;
    let lab = lab_snapshot::snapshot(terrain, region, wildlife).map_err(E::Lab)?;
    let mut bytes = Vec::with_capacity(HEADER + lab.len() + camp_bytes.len() + CRC);
    bytes.extend_from_slice(MAGIC);
    bytes.extend_from_slice(&(lab.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&lab);
    bytes.extend_from_slice(&camp_bytes);
    bytes.extend_from_slice(&crc32(&bytes).to_le_bytes());
    Ok(bytes)
}

pub fn restore(bytes: &[u8]) -> Result<RestoredWorld, WorldSnapshotError> {
    use WorldSnapshotError as E;
    if !bytes.starts_with(MAGIC) {
        return Ok(RestoredWorld {
            lab: lab_snapshot::restore(bytes).map_err(E::Lab)?,
            camp: None,
        });
    }
    if !(HEADER + 4 + SETTLEMENT_CHECKPOINT_BYTES + CRC..=MAX_WORLD_SNAPSHOT_BYTES)
        .contains(&bytes.len())
    {
        return Err(E::Envelope);
    }
    let end = bytes.len() - CRC;
    let lab_len = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    let lab_end = end - SETTLEMENT_CHECKPOINT_BYTES;
    if lab_len != lab_end - HEADER || !bytes[HEADER..lab_end].starts_with(b"DME2") {
        return Err(E::Envelope);
    }
    if crc32(&bytes[..end]) != u32::from_le_bytes(bytes[end..].try_into().unwrap()) {
        return Err(E::Integrity);
    }
    let lab = lab_snapshot::restore(&bytes[HEADER..lab_end]).map_err(E::Lab)?;
    let (region, _) = lab.experiment.as_ref().ok_or(E::Envelope)?;
    let camp = Settlement::from_checkpoint_bytes(region, &bytes[lab_end..end]).map_err(E::Camp)?;
    Ok(RestoredWorld { lab, camp: Some(camp) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        biome_field::Biome,
        surface_dynamics::Weather,
        surface_region::REGION_SIDE,
        wildlife_grid::Species,
    };

    #[test]
    fn legacy_saves_and_camp_round_trip_keep_the_same_future() {
        let mut terrain = TerrainEdits::new(4507);
        terrain.paint((75..=85).flat_map(|y| (75..=85).map(move |x| (x, y))), Biome::Forest).unwrap();
        let mut region = SurfaceRegion::new(&terrain, 80, 80).unwrap();
        let mut wildlife = WildlifeGrid::new(terrain.seed(), REGION_SIDE, REGION_SIDE,
            vec![30; usize::from(REGION_SIDE).pow(2)]).unwrap();
        wildlife.spawn(Species::Grazer, 5, 5, 80, |_, _| true).unwrap();
        let mut camp = Settlement::found(&region, 80, 80).unwrap();
        let advance = |r: &mut SurfaceRegion, w: &mut WildlifeGrid, c: &mut Settlement| {
            r.step(Weather::default()).unwrap();
            w.step(|_, _| true).unwrap();
            c.step(r).unwrap();
        };
        for _ in 0..9 { advance(&mut region, &mut wildlife, &mut camp); }
        assert!(camp.houses() > 0);
        assert!(restore(&terrain.snapshot()).unwrap().camp.is_none());
        assert!(restore(&lab_snapshot::snapshot(&terrain, &region, &wildlife).unwrap()).unwrap().camp.is_none());

        let bytes = snapshot(&terrain, &region, &wildlife, &camp).unwrap();
        let RestoredWorld { lab, camp: next } = restore(&bytes).unwrap();
        let (mut next_region, mut next_wild) = lab.experiment.unwrap();
        let mut next = next.unwrap();
        assert_eq!(camp, next);
        assert_eq!(bytes, snapshot(&lab.terrain, &next_region, &next_wild, &next).unwrap());
        for _ in 0..32 {
            advance(&mut region, &mut wildlife, &mut camp);
            advance(&mut next_region, &mut next_wild, &mut next);
            assert_eq!(camp, next);
        }
        assert_eq!(snapshot(&terrain, &region, &wildlife, &camp).unwrap(),
            snapshot(&lab.terrain, &next_region, &next_wild, &next).unwrap());

        let end = bytes.len() - CRC;
        let mut corrupted = bytes.clone();
        corrupted[end - 1] ^= 1;
        assert!(matches!(restore(&corrupted), Err(WorldSnapshotError::Integrity)));
        for length in 0..bytes.len() {
            if length <= HEADER || length >= bytes.len()-4 { assert!(restore(&bytes[..length]).is_err()); }
        }
        let mut forged = bytes.clone();
        forged[HEADER] = b'X';
        forged[end..].copy_from_slice(&crc32(&bytes[..end]).to_le_bytes());
        assert!(matches!(restore(&forged), Err(WorldSnapshotError::Envelope)));
        assert!(snapshot(&terrain, &region, &wildlife, &restore(&bytes).unwrap().camp.unwrap()).is_err());
    }
}
