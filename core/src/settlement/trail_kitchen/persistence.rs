//! Explicit experimental persistence: DMTK wraps canonical DME3, never
//! replacing a production save. An unbuilt wrapper emits original DME3.
use super::{Biome, BuiltKitchen, CampTrailKitchen, Settlement, KITCHEN_COST};
use crate::{
    lab_snapshot::RestoredLab,
    settlement_snapshot::{self, MAX_WORLD_SNAPSHOT_BYTES, WorldSnapshotError},
    surface_region::SurfaceRegion,
    terrain_edits::{TerrainEdits, terrain_edit_snapshot::crc32},
    wildlife_grid::WildlifeGrid,
};

const MAGIC: &[u8; 4] = b"DMTK";
const VERSION: u16 = 1;
const HEADER: usize = 12;
const SITE: usize = 16;
const CRC: usize = 4;
pub const MAX_TRAIL_KITCHEN_SNAPSHOT_BYTES: usize = HEADER + MAX_WORLD_SNAPSHOT_BYTES + SITE + CRC;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrialSnapshotError { Envelope, UnsupportedVersion, Integrity, World(WorldSnapshotError), Worksite }

pub struct RestoredTrial {
    pub lab: RestoredLab,
    pub camp: Option<CampTrailKitchen>,
}

pub fn snapshot(terrain: &TerrainEdits, region: &SurfaceRegion, wildlife: &WildlifeGrid,
                built: &CampTrailKitchen) -> Result<Vec<u8>, TrialSnapshotError> {
    use TrialSnapshotError as E;
    let world = settlement_snapshot::snapshot(terrain, region, wildlife, &built.camp).map_err(E::World)?;
    let Some(site) = built.kitchen else { return Ok(world) };
    let (x,y) = built.site().ok_or(E::Worksite)?;
    if validate(&built.camp, (x,y), site.tick, site.paid_food_used)? != site {
        return Err(E::Worksite);
    }
    let mut out = Vec::with_capacity(HEADER + world.len() + SITE + CRC);
    out.extend(MAGIC);
    out.extend(VERSION.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out.extend((world.len() as u32).to_le_bytes());
    out.extend(world);
    out.extend(x.to_le_bytes());
    out.extend(y.to_le_bytes());
    out.extend(site.tick.to_le_bytes());
    out.extend(site.paid_food_used.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out.extend(crc32(&out).to_le_bytes());
    Ok(out)
}

pub fn restore(bytes: &[u8]) -> Result<RestoredTrial, TrialSnapshotError> {
    use TrialSnapshotError as E;
    if !bytes.starts_with(MAGIC) {
        let old = settlement_snapshot::restore(bytes).map_err(E::World)?;
        return Ok(RestoredTrial { lab: old.lab, camp: old.camp.map(|camp| CampTrailKitchen { camp, kitchen: None }) });
    }
    if !(HEADER + SITE + CRC..=MAX_TRAIL_KITCHEN_SNAPSHOT_BYTES).contains(&bytes.len()) {
        return Err(E::Envelope);
    }
    let checksum = bytes.len()-CRC;
    if crc32(&bytes[..checksum]) != u32::from_le_bytes(bytes[checksum..].try_into().expect("fixed checksum")) {
        return Err(E::Integrity);
    }
    let u16_at = |i| u16::from_le_bytes(bytes[i..i+2].try_into().expect("bounded header or site"));
    if u16_at(4) != VERSION { return Err(E::UnsupportedVersion); }
    let end = checksum-SITE;
    let world_len = u32::from_le_bytes(bytes[8..12].try_into().expect("fixed length"));
    if usize::try_from(world_len).ok() != Some(end-HEADER) || u16_at(6) != 0 ||
        u16_at(end+14) != 0 || !bytes[HEADER..end].starts_with(b"DME3")
    { return Err(E::Envelope); }
    let old = settlement_snapshot::restore(&bytes[HEADER..end]).map_err(E::World)?;
    let camp = old.camp.ok_or(E::Envelope)?;
    let tick = u64::from_le_bytes(bytes[end+4..end+12].try_into().expect("fixed tick"));
    let kitchen = validate(&camp, (u16_at(end),u16_at(end+2)), tick, u16_at(end+12))?;
    Ok(RestoredTrial { lab: old.lab, camp: Some(CampTrailKitchen { camp, kitchen: Some(kitchen) }) })
}

/// Observable invariants only. A depleted, flooded or deserted worksite is
/// a legitimate restorable previous build. CRC is not evidence of history.
fn validate(camp: &Settlement, (x,y):(u16,u16), tick: u64, paid_food_used: u16)
    -> Result<BuiltKitchen, TrialSnapshotError>
{
    let err = TrialSnapshotError::Worksite;
    let (cx,cy)=camp.site();
    if x.abs_diff(cx).saturating_add(y.abs_diff(cy)) < 2 || camp.houses == 0 ||
        tick == 0 || tick > camp.tick || paid_food_used < KITCHEN_COST ||
        paid_food_used > camp.food_used || (tick == camp.tick && paid_food_used != camp.food_used)
    { return Err(err); }
    let cell = camp.cells.iter().position(|c| c.is_some_and(|c|
        c.x == x && c.y == y && c.biome == Biome::Grass && c.food.initial > 0)).ok_or(err)?;
    Ok(BuiltKitchen { cell, tick, paid_food_used })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{lab_snapshot, surface_dynamics::Weather, surface_region::{REGION_SIDE, REGION_TILES, SurfaceInput}};
    use std::{fs::{self, OpenOptions}, io::Write, path::PathBuf};

    fn fixture(seed: u64) -> (TerrainEdits, SurfaceRegion, WildlifeGrid, CampTrailKitchen) {
        let mut t = TerrainEdits::new(seed);
        t.paint((76..=84).flat_map(|y|(76..=84).map(move|x|(x,y))), Biome::Forest).unwrap();
        t.paint([(82,80)],Biome::Grass).unwrap();
        let r = SurfaceRegion::new(&t,80,80).unwrap();
        let w = WildlifeGrid::new(seed,REGION_SIDE,REGION_SIDE,vec![30;REGION_TILES]).unwrap();
        let c = CampTrailKitchen::found(&r,80,80).unwrap();
        (t,r,w,c)
    }
    fn advance(r:&mut SurfaceRegion,w:&mut WildlifeGrid,c:&mut CampTrailKitchen) -> super::super::KitchenReport {
        r.step(Weather::default()).unwrap(); w.step(|_,_|true).unwrap(); c.step(r).unwrap()
    }
    fn checksum(bytes:&mut [u8]) {
        let end=bytes.len()-CRC; let crc=crc32(&bytes[..end]).to_le_bytes();
        bytes[end..].copy_from_slice(&crc);
    }
    struct Temp(PathBuf);
    impl Drop for Temp { fn drop(&mut self) { let _=fs::remove_file(&self.0); } }

    #[test]
    fn unchanged_unbuilt_world_and_explicit_legacy_open_paths_are_byte_exact() {
        let (t,mut r,mut w,mut c)=fixture(14);
        let mut legacy=Settlement::found(&r,80,80).unwrap();
        assert!(restore(&t.snapshot()).unwrap().camp.is_none());
        assert!(restore(&lab_snapshot::snapshot(&t,&r,&w).unwrap()).unwrap().camp.is_none());
        for _ in 0..12 {
            let result=advance(&mut r,&mut w,&mut c);
            assert_eq!(result.extra_food,0);
            assert_eq!(result.camp,legacy.step(&r).unwrap());
            let original=settlement_snapshot::snapshot(&t,&r,&w,&legacy).unwrap();
            let trial=snapshot(&t,&r,&w,&c).unwrap();
            assert_eq!(trial,original);
            assert_eq!(restore(&trial).unwrap().camp.unwrap(),c);
        }
    }

    #[test]
    fn disk_reopen_preserves_real_worksite_and_twelve_future_ticks() {
        let (t,mut r,mut w,mut c)=fixture(14);
        for _ in 0..3 { advance(&mut r,&mut w,&mut c); }
        c.establish(&r,82,80).unwrap();
        let initial=c.remaining_site_forage().unwrap();
        assert!(advance(&mut r,&mut w,&mut c).extra_food>0);
        let unspent=c.remaining_site_forage().unwrap();
        assert!(unspent>0 && unspent<initial);
        let bytes=snapshot(&t,&r,&w,&c).unwrap();
        assert!(bytes.starts_with(MAGIC));
        assert!(settlement_snapshot::restore(&bytes).is_err());
        let path=std::env::temp_dir().join(format!("demiurge-dmtk-test-{}.bin",std::process::id()));
        let mut file=OpenOptions::new().create_new(true).write(true).open(&path).unwrap();
        let cleanup=Temp(path);
        file.write_all(&bytes).unwrap(); file.sync_all().unwrap(); drop(file);
        let readback=fs::read(&cleanup.0).unwrap();
        assert_eq!(bytes,readback);
        let RestoredTrial{lab,camp}=restore(&readback).unwrap();
        let (mut rr,mut rw)=lab.experiment.unwrap();
        let mut rc=camp.unwrap();
        assert_eq!((rc.site(),rc.remaining_site_forage()),(Some((82,80)),Some(unspent)));
        assert_eq!(snapshot(&lab.terrain,&rr,&rw,&rc).unwrap(),bytes);
        for _ in 0..12 {
            assert_eq!(advance(&mut rr,&mut rw,&mut rc),advance(&mut r,&mut w,&mut c));
            assert_eq!(snapshot(&lab.terrain,&rr,&rw,&rc).unwrap(),snapshot(&t,&r,&w,&c).unwrap());
        }
        assert_eq!(rc.remaining_site_forage(),Some(0));
        assert_eq!(advance(&mut rr,&mut rw,&mut rc).extra_food,0);
        assert_eq!(restore(&snapshot(&lab.terrain,&rr,&rw,&rc).unwrap()).unwrap().camp.unwrap(),rc);
    }

    #[test]
    fn malformed_envelopes_and_impossible_site_are_rejected_even_with_valid_crc() {
        let (t,mut r,mut w,mut c)=fixture(14);
        for _ in 0..3 { advance(&mut r,&mut w,&mut c); }
        c.establish(&r,82,80).unwrap();
        let good=snapshot(&t,&r,&w,&c).unwrap();
        assert!(snapshot(&t,&{let mut wrong=r.clone();wrong.step(Weather::default()).unwrap();wrong},&w,&c).is_err());
        let site=good.len()-CRC-SITE;
        for n in [0,4,HEADER,site,good.len()-1] { assert!(restore(&good[..n]).is_err()); }
        let mut bad=good.clone(); bad.push(0); assert!(restore(&bad).is_err());
        let mut bad=good.clone(); bad[site]^=1; assert!(matches!(restore(&bad),Err(TrialSnapshotError::Integrity)));
        for (at,value,e) in [
            (4,2,TrialSnapshotError::UnsupportedVersion),
            (6,1,TrialSnapshotError::Envelope),
            (8,255,TrialSnapshotError::Envelope),
            (HEADER,b'X',TrialSnapshotError::Envelope),
            (site,80,TrialSnapshotError::Worksite), // Camp, no remote site.
            (site,83,TrialSnapshotError::Worksite), // Forest, not grass.
            (site+4,0,TrialSnapshotError::Worksite),
            (site+4,255,TrialSnapshotError::Worksite),
            (site+12,0,TrialSnapshotError::Worksite),
            (site+12,255,TrialSnapshotError::Worksite),
            (site+14,1,TrialSnapshotError::Envelope),
        ] {
            let mut bad=good.clone(); bad[at]=value; checksum(&mut bad);
            assert!(matches!(restore(&bad),Err(actual) if actual==e),"offset {at}");
        }
        let mut flooded=r.clone();
        flooded.inject(82,80,SurfaceInput::Water,64).unwrap();
        let bytes=snapshot(&t,&flooded,&w,&c).unwrap();
        assert_eq!(restore(&bytes).unwrap().camp.unwrap().site(),Some((82,80)));
    }
}
