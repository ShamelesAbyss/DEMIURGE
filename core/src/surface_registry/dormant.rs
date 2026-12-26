//! Internal versioned, bounded dormant page. Not a DME world save.
use super::RegistryError;
use crate::{
    surface_region::{REGION_TILES, SurfaceCellState, SurfaceRegion, SurfaceRegionState},
    terrain_edits::terrain_edit_snapshot::{crc32, decode_biome, encode_biome},
};

const MAGIC: &[u8; 4] = b"OMDP";
const VERSION: u16 = 1;
const HEADER: usize = 36;
const CELL_LEN: usize = 10;
pub const DORMANT_SURFACE_PAGE_BYTES: usize = HEADER + REGION_TILES * CELL_LEN + 4;

pub(super) fn encode(seed: u64, frozen_at: u64, state: &SurfaceRegionState) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(DORMANT_SURFACE_PAGE_BYTES);
    bytes.extend(MAGIC);
    bytes.extend(VERSION.to_le_bytes());
    bytes.extend(0u16.to_le_bytes()); // Reserved.
    bytes.extend(seed.to_le_bytes());
    bytes.extend(state.origin.0.to_le_bytes());
    bytes.extend(state.origin.1.to_le_bytes());
    bytes.extend(frozen_at.to_le_bytes());
    bytes.extend(state.ticks.to_le_bytes());
    debug_assert_eq!(bytes.len(), HEADER);
    for c in &state.cells[..] {
        bytes.push(encode_biome(c.baseline_biome));
        for value in [c.water, c.lava, c.fuel, c.stone] {
            bytes.extend(value.to_le_bytes());
        }
        bytes.push(u8::from(c.burning));
    }
    bytes.extend(crc32(&bytes).to_le_bytes());
    debug_assert_eq!(bytes.len(), DORMANT_SURFACE_PAGE_BYTES);
    bytes
}

pub(super) fn decode(bytes: &[u8], seed: u64, max_epoch: u64)
    -> Result<SurfaceRegion, RegistryError>
{
    let err = RegistryError::InvalidCheckpoint;
    if bytes.len() != DORMANT_SURFACE_PAGE_BYTES || !bytes.starts_with(MAGIC) {
        return Err(err);
    }
    // Fixed-size envelope checked before indexing or allocation.
    let end = bytes.len() - 4;
    let u16_at = |i| u16::from_le_bytes(bytes[i..i+2].try_into().expect("fixed header"));
    let u64_at = |i| u64::from_le_bytes(bytes[i..i+8].try_into().expect("fixed header"));
    if crc32(&bytes[..end]) != u32::from_le_bytes(bytes[end..].try_into().expect("fixed checksum"))
        || u16_at(4) != VERSION || u16_at(6) != 0 || u64_at(8) != seed
    { return Err(err); }
    let origin = (u16_at(16), u16_at(18));
    let (frozen_at, ticks) = (u64_at(20), u64_at(28));
    if ticks > frozen_at || frozen_at > max_epoch { return Err(err); }
    let mut cells = Vec::with_capacity(REGION_TILES);
    for item in bytes[HEADER..end].chunks_exact(CELL_LEN) {
        let value = |i| u16::from_le_bytes(item[i..i+2].try_into().expect("fixed cell fields"));
        let burning = match item[9] { 0 => false, 1 => true, _ => return Err(err) };
        cells.push(SurfaceCellState {
            baseline_biome: decode_biome(item[0]).ok_or(err)?,
            water: value(1), lava: value(3), fuel: value(5), stone: value(7), burning,
        });
    }
    let state = SurfaceRegionState { origin, ticks, cells: cells.into_boxed_slice().try_into().map_err(|_| err)? };
    SurfaceRegion::from_checkpoint(seed, &state).ok_or(err)
}
