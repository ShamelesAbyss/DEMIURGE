//! DME2 stores one complete local experiment beside an unchanged DME1 snapshot.
//! None of these bytes are trusted as a rendering/input state or time source.
use crate::surface_region::{REGION_SIDE, SurfaceRegion, SurfaceRegionState, SurfaceCellState};
use crate::terrain_edits::{MAX_TERRAIN_EDIT_SNAPSHOT_BYTES, TerrainEdits, TerrainEditSnapshotError};
use crate::terrain_edits::terrain_edit_snapshot::{crc32, decode_biome, encode_biome};
use crate::wildlife_grid::{Animal, AnimalId, Species, WildlifeCheckpoint, WildlifeGrid, MAX_ANIMALS};

const MAGIC: &[u8; 4] = b"DME2";
const RULES: u16 = 1;
const FLAGS: u16 = 1; // Both bounded Surface Lab sections are mandatory.
const HEADER: usize = 16;
const CRC: usize = 4;
const CELLS: usize = REGION_SIDE as usize * REGION_SIDE as usize;
const SURFACE_LEN: usize = 12 + 10 * CELLS;
const WILDLIFE_HEADER: usize = 12; // next id, count, reserved
const ANIMAL_BYTES: usize = 15;
pub const MAX_LAB_SNAPSHOT_BYTES: usize = HEADER + MAX_TERRAIN_EDIT_SNAPSHOT_BYTES
    + SURFACE_LEN + WILDLIFE_HEADER + CELLS + ANIMAL_BYTES * MAX_ANIMALS + CRC;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum LabSnapshotError {
    Envelope,
    Integrity,
    UnsupportedRules,
    Terrain(TerrainEditSnapshotError),
    Surface,
    Wildlife,
}

pub struct RestoredLab {
    pub terrain: TerrainEdits,
    /// DME1 has no active experiment. A valid DME2 always has both pieces.
    pub experiment: Option<(SurfaceRegion, WildlifeGrid)>,
}

pub fn snapshot(terrain: &TerrainEdits, surface: &SurfaceRegion, wildlife: &WildlifeGrid)
    -> Result<Vec<u8>, LabSnapshotError>
{
    use LabSnapshotError as E;
    let surface = surface.checkpoint();
    let wild = wildlife.checkpoint();
    if (wild.width, wild.height) != (REGION_SIDE, REGION_SIDE)
        || wild.tick != surface.ticks || wild.seed != terrain.seed()
        || wild.forage.len() != CELLS || wild.animals.len() > MAX_ANIMALS
    { return Err(E::Wildlife); }
    let terrain = terrain.snapshot();
    let body_len = SURFACE_LEN + WILDLIFE_HEADER + CELLS + wild.animals.len() * ANIMAL_BYTES;
    let mut bytes = Vec::with_capacity(HEADER + terrain.len() + body_len + CRC);
    bytes.extend_from_slice(MAGIC);
    put16(&mut bytes, RULES);
    put16(&mut bytes, FLAGS);
    bytes.extend_from_slice(&(terrain.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&(body_len as u32).to_le_bytes());
    bytes.extend_from_slice(&terrain);
    put16(&mut bytes, surface.origin.0);
    put16(&mut bytes, surface.origin.1);
    put64(&mut bytes, surface.ticks);
    for cell in surface.cells.iter() {
        bytes.push(encode_biome(cell.baseline_biome));
        put16(&mut bytes, cell.water); put16(&mut bytes, cell.lava);
        put16(&mut bytes, cell.fuel); put16(&mut bytes, cell.stone);
        bytes.push(u8::from(cell.burning));
    }
    put64(&mut bytes, wild.next_id);
    put16(&mut bytes, wild.animals.len() as u16);
    put16(&mut bytes, 0);
    for amount in wild.forage { bytes.push(u8::try_from(amount).map_err(|_| E::Wildlife)?); }
    for animal in wild.animals {
        put64(&mut bytes, animal.id.0);
        bytes.push(match animal.species { Species::Grazer => 0, Species::Predator => 1 });
        put16(&mut bytes, animal.x); put16(&mut bytes, animal.y); put16(&mut bytes, animal.energy);
    }
    let crc = crc32(&bytes);
    bytes.extend_from_slice(&crc.to_le_bytes());
    Ok(bytes)
}

pub fn restore(bytes: &[u8]) -> Result<RestoredLab, LabSnapshotError> {
    use LabSnapshotError as E;
    if bytes.starts_with(b"DME1") {
        return Ok(RestoredLab { terrain: TerrainEdits::from_snapshot(bytes).map_err(E::Terrain)?, experiment: None });
    }
    let min_body = SURFACE_LEN + WILDLIFE_HEADER + CELLS;
    if !(HEADER + 32 + min_body + CRC..=MAX_LAB_SNAPSHOT_BYTES).contains(&bytes.len())
        || !bytes.starts_with(MAGIC)
    { return Err(E::Envelope); }
    let end = bytes.len() - CRC;
    if crc32(&bytes[..end]) != get32(bytes, end) { return Err(E::Integrity); }
    if get16(bytes, 4) != RULES { return Err(E::UnsupportedRules); }
    let terrain_len = get32(bytes, 8) as usize;
    let body_len = get32(bytes, 12) as usize;
    if get16(bytes, 6) != FLAGS || !(32..=MAX_TERRAIN_EDIT_SNAPSHOT_BYTES).contains(&terrain_len)
        || !(min_body..=min_body + ANIMAL_BYTES * MAX_ANIMALS).contains(&body_len)
        || HEADER + terrain_len + body_len != end
    { return Err(E::Envelope); }
    let terrain = TerrainEdits::from_snapshot(&bytes[HEADER..HEADER + terrain_len]).map_err(E::Terrain)?;
    let body = &bytes[HEADER + terrain_len..end];
    let origin = (get16(body, 0), get16(body, 2));
    let ticks = get64(body, 4);
    let mut cells = Vec::with_capacity(CELLS);
    for cell in body[12..SURFACE_LEN].chunks_exact(10) {
        let biome = decode_biome(cell[0]).ok_or(E::Surface)?;
        let burning = match cell[9] { 0 => false, 1 => true, _ => return Err(E::Surface) };
        cells.push(SurfaceCellState {
            baseline_biome: biome, water: get16(cell, 1), lava: get16(cell, 3), fuel: get16(cell, 5),
            stone: get16(cell, 7), burning,
        });
    }
    let state = SurfaceRegionState {
        origin, ticks, cells: cells.into_boxed_slice().try_into().map_err(|_| E::Surface)?,
    };
    let surface = SurfaceRegion::from_checkpoint(terrain.seed(), &state).ok_or(E::Surface)?;
    let wild = &body[SURFACE_LEN..];
    let count = usize::from(get16(wild, 8));
    if count > MAX_ANIMALS || get16(wild, 10) != 0
        || wild.len() != WILDLIFE_HEADER + CELLS + count * ANIMAL_BYTES
    { return Err(E::Wildlife); }
    let mut animals = Vec::with_capacity(count);
    for a in wild[WILDLIFE_HEADER + CELLS..].chunks_exact(ANIMAL_BYTES) {
        let species = match a[8] { 0 => Species::Grazer, 1 => Species::Predator, _ => return Err(E::Wildlife) };
        animals.push(Animal { id: AnimalId(get64(a, 0)), species, x: get16(a, 9),
            y: get16(a, 11), energy: get16(a, 13) });
    }
    let wildlife = WildlifeGrid::from_checkpoint(WildlifeCheckpoint {
        width: REGION_SIDE, height: REGION_SIDE, seed: terrain.seed(), tick: ticks,
        next_id: get64(wild, 0), animals,
        forage: wild[WILDLIFE_HEADER..WILDLIFE_HEADER + CELLS].iter().copied().map(u16::from).collect(),
    }).map_err(|_| E::Wildlife)?;
    Ok(RestoredLab { terrain, experiment: Some((surface, wildlife)) })
}

fn put16(out: &mut Vec<u8>, v: u16) { out.extend_from_slice(&v.to_le_bytes()); }
fn put64(out: &mut Vec<u8>, v: u64) { out.extend_from_slice(&v.to_le_bytes()); }
fn get16(a: &[u8], n: usize) -> u16 { u16::from_le_bytes(a[n..n+2].try_into().unwrap()) }
fn get32(a: &[u8], n: usize) -> u32 { u32::from_le_bytes(a[n..n+4].try_into().unwrap()) }
fn get64(a: &[u8], n: usize) -> u64 { u64::from_le_bytes(a[n..n+8].try_into().unwrap()) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface_dynamics::Weather;

    fn fixture() -> (TerrainEdits, SurfaceRegion, WildlifeGrid) {
        let terrain = TerrainEdits::new(4507);
        let mut surface = SurfaceRegion::new(&terrain, 208, 285).unwrap();
        let mut wildlife = WildlifeGrid::new(terrain.seed(), REGION_SIDE, REGION_SIDE, vec![30; CELLS]).unwrap();
        wildlife.spawn(Species::Grazer, 3, 4, 80, |_, _| true).unwrap();
        for _ in 0..5 {
            surface.step(Weather::default()).unwrap();
            wildlife.step(|_, _| true).unwrap();
        }
        (terrain, surface, wildlife)
    }

    #[test]
    fn legacy_unwrapped_and_lab_round_trip() {
        let (terrain, surface, wild) = fixture();
        let a = restore(&terrain.snapshot()).unwrap();
        assert!(a.experiment.is_none());
        let bytes = snapshot(&terrain, &surface, &wild).unwrap();
        let RestoredLab { terrain: next, experiment } = restore(&bytes).unwrap();
        let (next_surface, next_wild) = experiment.unwrap();
        assert_eq!(terrain, next);
        assert_eq!(surface.checkpoint(), next_surface.checkpoint());
        assert_eq!(wild.checkpoint(), next_wild.checkpoint());
        assert_eq!(bytes, snapshot(&next, &next_surface, &next_wild).unwrap());
    }

    #[test]
    fn malformed_sizes_and_rechecksummed_fields_are_rejected() {
        let (terrain, surface, wild) = fixture();
        let bytes = snapshot(&terrain, &surface, &wild).unwrap();
        for n in [0, 3, 16, bytes.len()-1] { assert!(restore(&bytes[..n]).is_err()); }
        let mut bad = bytes.clone();
        bad[20] ^= 1;
        assert!(matches!(restore(&bad), Err(LabSnapshotError::Integrity)));
        for (index, value) in [(4, 2), (6, 0), (8, 0xff), (HEADER + terrain.snapshot().len() + 12 + 9, 2)] {
            let mut bad = bytes.clone();
            bad[index] = value;
            let end = bad.len() - CRC;
            let crc = crc32(&bad[..end]);
            bad[end..].copy_from_slice(&crc.to_le_bytes());
            assert!(restore(&bad).is_err());
        }
        let other = TerrainEdits::new(5);
        assert!(snapshot(&other, &surface, &wild).is_err());
    }
}
