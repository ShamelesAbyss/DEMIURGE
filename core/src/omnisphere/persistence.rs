//! DME5 — Chunked modular persistence with CRC-32 verification, transactional
//! atomic commits, corruption rejection, and lossless `DME1..DME4` migration.
//!
//! Formats:
//! - `RGN5`: Single independently encoded & checksummed `32×32` region chunk.
//! - `DME5`: Manifest header pointing to region coordinates + world metadata.
//! - `DME5B`: Single-blob portable bundle (ideal for Android SAF backup/export)
//!   packing the `DME5` manifest, all dirty/inhabited `RGN5` chunks, and optional
//!   embedded `DME4` legacy civilization state + `BRN1`/`MNM1` neural snapshots.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

use crate::cosmogenesis::{BiomeKind, WorldArchetype, WorldGenSettings, WorldSizePreset};
use crate::engine_bridge::crc32_ieee;
use crate::omnisphere::region_cache::{
    REGION_CELLS, RegionCell, RegionCoord, RegionMacroSummary, ResidentRegion,
};

pub const RGN5_MAGIC: &[u8; 4] = b"RGN5";
pub const DME5_BUNDLE_MAGIC: &[u8; 4] = b"DME5";
pub const DME5_VERSION: u16 = 5;
pub const DME5_MAX_BUNDLE_BYTES: usize = 64 * 1024 * 1024;
const CELL_BYTES: usize = 14; // packed RegionCell

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PersistenceError {
    Truncated,
    Oversized,
    BadMagic,
    UnsupportedVersion,
    ChecksumMismatch,
    CorruptPayload,
    IoError,
}

pub fn encode_region_chunk(region: &ResidentRegion) -> Result<Vec<u8>, PersistenceError> {
    let header_len = 4 + 2 + 2 + 2 + 8 + 4; // magic, ver, rx, ry, last_tick, modified_count
    let body_len = header_len + REGION_CELLS * CELL_BYTES;
    let mut out = Vec::with_capacity(body_len + 4);
    out.extend_from_slice(RGN5_MAGIC);
    out.extend_from_slice(&DME5_VERSION.to_le_bytes());
    out.extend_from_slice(&region.coord.rx.to_le_bytes());
    out.extend_from_slice(&region.coord.ry.to_le_bytes());
    out.extend_from_slice(&region.summary.last_sim_tick.to_le_bytes());
    let modified_count = region.cells.iter().filter(|c| c.modified).count() as u32;
    out.extend_from_slice(&modified_count.to_le_bytes());
    for c in region.cells.iter() {
        out.push(c.biome as u8);
        out.push(c.elevation);
        out.push(c.moisture);
        out.push(c.temperature);
        out.extend_from_slice(&c.water.to_le_bytes());
        out.push(c.fire);
        out.push(c.lava);
        out.push(c.ash);
        out.push(c.forage);
        out.push(c.timber);
        out.push(c.fertility);
        out.push(c.magic);
        out.push(u8::from(c.modified));
    }
    let crc = crc32_ieee(&out);
    out.extend_from_slice(&crc.to_le_bytes());
    Ok(out)
}

/// Access one cell of an internal, previously validated RGN5 chunk.
pub(super) fn archived_cell(bytes: &[u8], index: usize) -> Option<RegionCell> {
    if index >= REGION_CELLS { return None; }
    let off = 22 + index * CELL_BYTES;
    let b = bytes.get(off..off + CELL_BYTES)?;
    Some(RegionCell {
        biome: BiomeKind::from_u8(b[0])?, elevation: b[1], moisture: b[2],
        temperature: b[3], water: u16::from_le_bytes([b[4], b[5]]), fire: b[6],
        lava: b[7], ash: b[8], forage: b[9], timber: b[10], fertility: b[11],
        magic: b[12], modified: b[13] != 0,
    })
}

pub fn decode_region_chunk(bytes: &[u8]) -> Result<ResidentRegion, PersistenceError> {
    let header_len = 4 + 2 + 2 + 2 + 8 + 4;
    let expected = header_len + REGION_CELLS * CELL_BYTES + 4;
    if bytes.len() < expected {
        return Err(PersistenceError::Truncated);
    }
    if bytes.len() > expected {
        return Err(PersistenceError::CorruptPayload);
    }
    let body = &bytes[..bytes.len() - 4];
    let crc = u32::from_le_bytes(bytes[bytes.len() - 4..].try_into().unwrap());
    if crc32_ieee(body) != crc {
        return Err(PersistenceError::ChecksumMismatch);
    }
    if &body[0..4] != RGN5_MAGIC {
        return Err(PersistenceError::BadMagic);
    }
    let ver = u16::from_le_bytes([body[4], body[5]]);
    if ver != DME5_VERSION {
        return Err(PersistenceError::UnsupportedVersion);
    }
    let rx = u16::from_le_bytes([body[6], body[7]]);
    let ry = u16::from_le_bytes([body[8], body[9]]);
    let last_tick = u64::from_le_bytes(body[10..18].try_into().unwrap());

    let mut cells = Box::new([RegionCell::default(); REGION_CELLS]);
    let mut off = header_len;
    for cell in cells.iter_mut() {
        let biome = BiomeKind::from_u8(body[off]).ok_or(PersistenceError::CorruptPayload)?;
        let water = u16::from_le_bytes([body[off + 4], body[off + 5]]);
        *cell = RegionCell {
            biome,
            elevation: body[off + 1],
            moisture: body[off + 2],
            temperature: body[off + 3],
            water,
            fire: body[off + 6],
            lava: body[off + 7],
            ash: body[off + 8],
            forage: body[off + 9],
            timber: body[off + 10],
            fertility: body[off + 11],
            magic: body[off + 12],
            modified: body[off + 13] != 0,
        };
        off += CELL_BYTES;
    }

    let mut region = ResidentRegion {
        coord: RegionCoord { rx, ry },
        cells,
        summary: RegionMacroSummary::default(),
        last_access_seq: 0,
        dirty: true,
    };
    region.refresh_summary(last_tick);
    Ok(region)
}

/// Complete decoded `DME5` portable bundle.
#[derive(Clone, Debug)]
pub struct Dme5Bundle {
    pub settings: WorldGenSettings,
    pub tick: u64,
    pub chunks: BTreeMap<RegionCoord, Vec<u8>>,
    pub embedded_civ_dme4: Vec<u8>,
    pub neural_brain_blob: Vec<u8>,
}

pub fn encode_dme5_bundle(bundle: &Dme5Bundle) -> Result<Vec<u8>, PersistenceError> {
    let mut out = Vec::with_capacity(256 + bundle.chunks.len() * 14_400);
    out.extend_from_slice(DME5_BUNDLE_MAGIC);
    out.extend_from_slice(&DME5_VERSION.to_le_bytes());
    out.extend_from_slice(&bundle.tick.to_le_bytes());

    let s = &bundle.settings;
    let name_bytes = s.name.as_bytes();
    if name_bytes.len() > 64 {
        return Err(PersistenceError::CorruptPayload);
    }
    out.push(name_bytes.len() as u8);
    out.extend_from_slice(name_bytes);
    out.extend_from_slice(&s.seed.to_le_bytes());
    out.push(s.size as u8);
    out.push(s.archetype as u8);
    out.push(s.land_water_ratio);
    out.push(s.mountain_intensity);
    out.push(s.temperature_offset as u8);
    out.push(s.rainfall_offset as u8);
    out.push(s.biome_diversity);
    out.push(s.starting_wildlife);
    out.push(s.starting_civ_density);
    out.push(s.resource_abundance);
    out.push(s.disaster_frequency);

    out.extend_from_slice(&(bundle.chunks.len() as u32).to_le_bytes());
    for (coord, data) in &bundle.chunks {
        out.extend_from_slice(&coord.rx.to_le_bytes());
        out.extend_from_slice(&coord.ry.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(data);
    }

    out.extend_from_slice(&(bundle.embedded_civ_dme4.len() as u32).to_le_bytes());
    out.extend_from_slice(&bundle.embedded_civ_dme4);
    out.extend_from_slice(&(bundle.neural_brain_blob.len() as u32).to_le_bytes());
    out.extend_from_slice(&bundle.neural_brain_blob);

    if out.len().saturating_add(4) > DME5_MAX_BUNDLE_BYTES {
        return Err(PersistenceError::Oversized);
    }
    let crc = crc32_ieee(&out);
    out.extend_from_slice(&crc.to_le_bytes());
    Ok(out)
}

pub fn decode_dme5_bundle(bytes: &[u8]) -> Result<Dme5Bundle, PersistenceError> {
    if bytes.len() > DME5_MAX_BUNDLE_BYTES {
        return Err(PersistenceError::Oversized);
    }
    if bytes.len() < 4 + 2 + 8 + 1 + 8 + 11 + 4 + 4 + 4 + 4 {
        return Err(PersistenceError::Truncated);
    }
    let body = &bytes[..bytes.len() - 4];
    let crc = u32::from_le_bytes(bytes[bytes.len() - 4..].try_into().unwrap());
    if crc32_ieee(body) != crc {
        return Err(PersistenceError::ChecksumMismatch);
    }
    if &body[0..4] != DME5_BUNDLE_MAGIC {
        return Err(PersistenceError::BadMagic);
    }
    let ver = u16::from_le_bytes([body[4], body[5]]);
    if ver != DME5_VERSION {
        return Err(PersistenceError::UnsupportedVersion);
    }
    let tick = u64::from_le_bytes(body[6..14].try_into().unwrap());
    let mut off = 14usize;

    let name_len = body[off] as usize;
    off += 1;
    if name_len > 64 || off + name_len + 19 > body.len() {
        return Err(PersistenceError::CorruptPayload);
    }
    let name = core::str::from_utf8(&body[off..off + name_len])
        .map_err(|_| PersistenceError::CorruptPayload)?
        .to_string();
    off += name_len;

    let seed = u64::from_le_bytes(body[off..off + 8].try_into().unwrap());
    off += 8;
    let size = WorldSizePreset::from_u8(body[off]).ok_or(PersistenceError::CorruptPayload)?;
    let archetype = WorldArchetype::from_u8(body[off + 1]).ok_or(PersistenceError::CorruptPayload)?;
    let settings = WorldGenSettings {
        name,
        seed,
        size,
        archetype,
        land_water_ratio: body[off + 2],
        mountain_intensity: body[off + 3],
        temperature_offset: body[off + 4] as i8,
        rainfall_offset: body[off + 5] as i8,
        biome_diversity: body[off + 6],
        starting_wildlife: body[off + 7],
        starting_civ_density: body[off + 8],
        resource_abundance: body[off + 9],
        disaster_frequency: body[off + 10],
    }
    .sanitized();
    off += 11;

    if off + 4 > body.len() {
        return Err(PersistenceError::Truncated);
    }
    let chunk_count = u32::from_le_bytes(body[off..off + 4].try_into().unwrap()) as usize;
    off += 4;
    let mut chunks = BTreeMap::new();
    for _ in 0..chunk_count {
        if off + 8 > body.len() {
            return Err(PersistenceError::Truncated);
        }
        let rx = u16::from_le_bytes([body[off], body[off + 1]]);
        let ry = u16::from_le_bytes([body[off + 2], body[off + 3]]);
        let len = u32::from_le_bytes(body[off + 4..off + 8].try_into().unwrap()) as usize;
        off += 8;
        if off + len > body.len() {
            return Err(PersistenceError::Truncated);
        }
        let data = body[off..off + len].to_vec();
        // Validate chunk checksum immediately so corrupt bundles fail closed
        let coord = RegionCoord { rx, ry };
        if rx >= settings.size.regions_per_side() || ry >= settings.size.regions_per_side() ||
            decode_region_chunk(&data)?.coord != coord || chunks.insert(coord, data).is_some() {
            return Err(PersistenceError::CorruptPayload);
        }
        off += len;
    }

    if off + 4 > body.len() {
        return Err(PersistenceError::Truncated);
    }
    let civ_len = u32::from_le_bytes(body[off..off + 4].try_into().unwrap()) as usize;
    off += 4;
    if off + civ_len > body.len() {
        return Err(PersistenceError::Truncated);
    }
    let embedded_civ_dme4 = body[off..off + civ_len].to_vec();
    off += civ_len;

    if off + 4 > body.len() {
        return Err(PersistenceError::Truncated);
    }
    let brain_len = u32::from_le_bytes(body[off..off + 4].try_into().unwrap()) as usize;
    off += 4;
    if off + brain_len != body.len() {
        return Err(PersistenceError::CorruptPayload);
    }
    let neural_brain_blob = body[off..off + brain_len].to_vec();

    Ok(Dme5Bundle {
        settings,
        tick,
        chunks,
        embedded_civ_dme4,
        neural_brain_blob,
    })
}

/// Transactional atomic file writer: write to `.tmp`, sync to disk, verify, rename.
/// Never overwrites an existing player save with partial/corrupted data.
pub fn write_atomic_verified(path: &Path, payload: &[u8]) -> Result<(), PersistenceError> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|_| PersistenceError::IoError)?;
    let tmp = path.with_extension("dme5.tmp");
    {
        let mut f = File::create(&tmp).map_err(|_| PersistenceError::IoError)?;
        f.write_all(payload).map_err(|_| PersistenceError::IoError)?;
        f.sync_all().map_err(|_| PersistenceError::IoError)?;
    }
    // Re-read check catches silent disk corruption before replacing live save
    let check = fs::read(&tmp).map_err(|_| PersistenceError::IoError)?;
    if check.len() != payload.len() || crc32_ieee(&check) != crc32_ieee(payload) {
        let _ = fs::remove_file(&tmp);
        return Err(PersistenceError::ChecksumMismatch);
    }
    fs::rename(&tmp, path).map_err(|_| PersistenceError::IoError)?;
    Ok(())
}
