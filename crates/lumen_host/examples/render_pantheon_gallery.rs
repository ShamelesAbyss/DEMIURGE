//! Renders genuine host visual evidence PNGs for Operation Pantheon into
//! `docs/media/pantheon/` directly from the real synthesized atlases (`448×420`
//! world atlas + `512×512` Aurelia civilization atlas), `WorldView` terrain
//! frames, `lumen_lighting`, `titanheart_budget`, and `observatory_panel`.
//!
//! Pure `std` — zero external image or compression crates.

use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

use demiurge_core::biome_field::Biome;
use demiurge_core::civilization::CivilizationState;
use demiurge_core::civilization::architekton::{BuildingKind, BuildingRecord, BuildingStage};
use demiurge_core::civilization::hominis::{CitizenAnimState, HeritableTraits, Inhabitant, MemoryBank, Occupation};
use demiurge_core::civilization::polis::ResourceKind;
use demiurge_core::civilization::surface_access::SingleRegionSurface;
use demiurge_core::surface_region::SurfaceRegion;
use demiurge_core::terrain_edits::TerrainEdits;

use demiurge_lumen_host::aurelia_atlas::{
    CIV_ATLAS_BYTES, CIV_ATLAS_HEIGHT, CIV_ATLAS_WIDTH, CIV_TEX_SELECTOR, compose_civilization_atlas,
};
use demiurge_lumen_host::lumen_lighting::compute_window_lights;
use demiurge_lumen_host::observatory_panel::{
    MAX_OBSERVATORY_QUADS, ObservatoryTab, compose_citizen_observatory,
    compose_settlement_observatory,
};
use demiurge_lumen_host::titanheart_budget::{
    QUAD_FLAG_CRITICAL, QUAD_FLAG_PARTICLE, RenderBudgetReport, RenderProfile,
    emit_civilization_scene,
};
use demiurge_lumen_host::world_camera::WorldViewport;
use demiurge_lumen_host::climate_view;
use demiurge_lumen_host::terrain_atlas::compose_terrain_atlas;

const WORLD_ATLAS_W: usize = 448;
const WORLD_ATLAS_H: usize = 420;
const WORLD_ATLAS_BYTES: usize = WORLD_ATLAS_W * WORLD_ATLAS_H * 4;

// --- Minimal pure-std PNG encoder (uncompressed zlib blocks + CRC-32 + Adler-32) ---
fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    const MOD: u32 = 65521;
    let mut a = 1u32;
    let mut b = 0u32;
    for &byte in data {
        a = (a + u32::from(byte)) % MOD;
        b = (b + a) % MOD;
    }
    (b << 16) | a
}

fn png_chunk(out: &mut Vec<u8>, tag: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(tag);
    out.extend_from_slice(data);
    let sum = crc32(&out[start..]);
    out.extend_from_slice(&sum.to_be_bytes());
}

fn save_png(path: &Path, width: usize, height: usize, rgba: &[u8]) {
    assert_eq!(rgba.len(), width * height * 4);
    let mut raw = Vec::with_capacity((width * 4 + 1) * height);
    for y in 0..height {
        raw.push(0); // filter type 0 (None)
        let row = &rgba[y * width * 4..(y + 1) * width * 4];
        raw.extend_from_slice(row);
    }
    // zlib stream with stored (uncompressed) deflate blocks
    let mut zlib = Vec::with_capacity(raw.len() + 64);
    zlib.push(0x78);
    zlib.push(0x01);
    let mut pos = 0usize;
    while pos < raw.len() {
        let len = (raw.len() - pos).min(65_535);
        let is_final = pos + len >= raw.len();
        zlib.push(if is_final { 1 } else { 0 });
        zlib.extend_from_slice(&(len as u16).to_le_bytes());
        zlib.extend_from_slice(&(!(len as u16)).to_le_bytes());
        zlib.extend_from_slice(&raw[pos..pos + len]);
        pos += len;
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut png = Vec::with_capacity(zlib.len() + 128);
    png.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&(width as u32).to_be_bytes());
    ihdr.extend_from_slice(&(height as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA
    png_chunk(&mut png, b"IHDR", &ihdr);
    png_chunk(&mut png, b"IDAT", &zlib);
    png_chunk(&mut png, b"IEND", &[]);
    let mut f = File::create(path).expect("create png");
    f.write_all(&png).expect("write png");
}

// --- Software rasterizer matching EIDOLITH's Vulkan foreground semantics ---
struct Canvas {
    w: usize,
    h: usize,
    px: Vec<u8>,
}

impl Canvas {
    fn new(w: usize, h: usize, bg: [u8; 4]) -> Self {
        let mut px = Vec::with_capacity(w * h * 4);
        for _ in 0..w * h {
            px.extend_from_slice(&bg);
        }
        Self { w, h, px }
    }

    #[inline]
    fn blend(&mut self, x: usize, y: usize, sr: f32, sg: f32, sb: f32, sa: f32) {
        if x >= self.w || y >= self.h || sa <= 0.001 { return; }
        let idx = (y * self.w + x) * 4;
        let dr = self.px[idx] as f32 / 255.0;
        let dg = self.px[idx + 1] as f32 / 255.0;
        let db = self.px[idx + 2] as f32 / 255.0;
        let inv = 1.0 - sa.clamp(0.0, 1.0);
        let a = sa.clamp(0.0, 1.0);
        self.px[idx] = ((sr * a + dr * inv).clamp(0.0, 1.0) * 255.0) as u8;
        self.px[idx + 1] = ((sg * a + dg * inv).clamp(0.0, 1.0) * 255.0) as u8;
        self.px[idx + 2] = ((sb * a + db * inv).clamp(0.0, 1.0) * 255.0) as u8;
        self.px[idx + 3] = 255;
    }

    fn blit_from(&mut self, dx: usize, dy: usize, src: &Canvas) {
        for y in 0..src.h {
            if dy + y >= self.h { break; }
            for x in 0..src.w {
                if dx + x >= self.w { break; }
                let s = (y * src.w + x) * 4;
                let d = ((dy + y) * self.w + (dx + x)) * 4;
                self.px[d..d + 4].copy_from_slice(&src.px[s..s + 4]);
            }
        }
    }

    fn rect_outline(&mut self, x0: usize, y0: usize, w: usize, h: usize, c: [f32; 4]) {
        for x in x0..(x0 + w).min(self.w) {
            self.blend(x, y0, c[0], c[1], c[2], c[3]);
            self.blend(x, (y0 + h).saturating_sub(1), c[0], c[1], c[2], c[3]);
        }
        for y in y0..(y0 + h).min(self.h) {
            self.blend(x0, y, c[0], c[1], c[2], c[3]);
            self.blend((x0 + w).saturating_sub(1), y, c[0], c[1], c[2], c[3]);
        }
    }

    fn render_terrain(
        &mut self,
        region: &SurfaceRegion,
        v: &WorldViewport,
        world_atlas: &[u8],
        lights: &[u8],
        daylight: f32,
    ) {
        let dl = daylight.clamp(0.18, 1.0);
        for ry in 0..usize::from(v.rows) {
            for rx in 0..usize::from(v.cols) {
                let wx = v.offset_x + rx as u16;
                let wy = v.offset_y + ry as u16;
                let biome = region.baseline_biome(wx, wy).unwrap_or(Biome::Grass);
                let live_water = region.tile(wx, wy).map_or(0, |t| t.water);
                let tile_id = if live_water >= 12 {
                    climate_view::atlas_id(Biome::Shallows)
                } else {
                    climate_view::atlas_id(biome)
                } as usize;
                let col = tile_id % 16;
                let row = tile_id / 16;
                let tx0 = col * 28 + 2;
                let ty0 = row * 28 + 2;

                let sample_light = |sx: isize, sy: isize| -> f32 {
                    let fx = (sx as f32 - v.origin_x) / v.tile_pitch - 0.5;
                    let fy = (sy as f32 - v.origin_y) / v.tile_pitch - 0.5;
                    let x0 = fx.floor().clamp(0.0, f32::from(v.cols - 1)) as usize;
                    let y0 = fy.floor().clamp(0.0, f32::from(v.rows - 1)) as usize;
                    let x1 = (x0 + 1).min(usize::from(v.cols - 1));
                    let y1 = (y0 + 1).min(usize::from(v.rows - 1));
                    let tx = (fx - x0 as f32).clamp(0.0, 1.0);
                    let ty = (fy - y0 as f32).clamp(0.0, 1.0);
                    let cw = usize::from(v.cols);
                    let l00 = lights.get(y0 * cw + x0).copied().unwrap_or(15) as f32 / 15.0;
                    let l10 = lights.get(y0 * cw + x1).copied().unwrap_or(15) as f32 / 15.0;
                    let l01 = lights.get(y1 * cw + x0).copied().unwrap_or(15) as f32 / 15.0;
                    let l11 = lights.get(y1 * cw + x1).copied().unwrap_or(15) as f32 / 15.0;
                    let top = l00 * (1.0 - tx) + l10 * tx;
                    let bot = l01 * (1.0 - tx) + l11 * tx;
                    top * (1.0 - ty) + bot * ty
                };

                let px0 = (rx as f32 * v.tile_pitch + v.origin_x).floor() as isize;
                let py0 = (ry as f32 * v.tile_pitch + v.origin_y).floor() as isize;
                let px1 = ((rx as f32 + 1.0) * v.tile_pitch + v.origin_x).floor() as isize;
                let py1 = ((ry as f32 + 1.0) * v.tile_pitch + v.origin_y).floor() as isize;
                let pw = (px1 - px0).max(1) as usize;
                let ph = (py1 - py0).max(1) as usize;

                for dy in 0..ph {
                    let sy = py0 + dy as isize;
                    if sy < 0 || sy >= self.h as isize { continue; }
                    let ay = ty0 + (dy * 24 / ph).min(23);
                    for dx in 0..pw {
                        let sx = px0 + dx as isize;
                        if sx < 0 || sx >= self.w as isize { continue; }
                        let tile_light = sample_light(sx, sy);
                        let warmth = ((tile_light - dl).max(0.0) * 1.45).clamp(0.0, 0.48);
                        let lum = (dl * 0.85 + tile_light * 0.35).clamp(0.20, 1.15);
                        let mr = (lum + warmth * 0.55).min(1.2);
                        let mg = (lum + warmth * 0.20).min(1.1);
                        let mb = (lum * (0.94 + (1.0 - dl) * 0.24) - warmth * 0.22).clamp(0.18, 1.15);
                        let ax = tx0 + (dx * 24 / pw).min(23);
                        let off = (ay * WORLD_ATLAS_W + ax) * 4;
                        let r = (world_atlas[off] as f32 / 255.0) * mr;
                        let g = (world_atlas[off + 1] as f32 / 255.0) * mg;
                        let b = (world_atlas[off + 2] as f32 / 255.0) * mb;
                        self.blend(sx as usize, sy as usize, r, g, b, 1.0);
                    }
                }
            }
        }
    }

    fn render_quads(&mut self, quads: &[[f32; 16]], flags: &[i32], civ_atlas: &[u8]) {
        for (q, &flag) in quads.iter().zip(flags.iter()) {
            let base = flag & !QUAD_FLAG_CRITICAL;
            let x0 = q[0].floor().max(0.0) as usize;
            let y0 = q[1].floor().max(0.0) as usize;
            let x1 = q[2].ceil().min(self.w as f32) as usize;
            let y1 = q[3].ceil().min(self.h as f32) as usize;
            if x1 <= x0 || y1 <= y0 { continue; }
            let qw = (x1 - x0) as f32;
            let qh = (y1 - y0) as f32;
            let [u0, v0, u1, v1] = [q[4], q[5], q[6], q[7]];
            let [r0, g0, b0, a0] = [q[8], q[9], q[10], q[11]];
            let [r1, g1, b1, a1] = [q[12], q[13], q[14], q[15]];

            if base == QUAD_FLAG_PARTICLE {
                for y in y0..y1 {
                    let ny = ((y - y0) as f32 + 0.5) / qh * 2.0 - 1.0;
                    for x in x0..x1 {
                        let nx = ((x - x0) as f32 + 0.5) / qw * 2.0 - 1.0;
                        let d2 = nx * nx + ny * ny;
                        if d2 >= 1.0 { continue; }
                        let falloff = (1.0 - d2) * (1.0 - d2);
                        let t = ((y - y0) as f32) / qh;
                        let r = r0 * (1.0 - t) + r1 * t;
                        let g = g0 * (1.0 - t) + g1 * t;
                        let b = b0 * (1.0 - t) + b1 * t;
                        let a = (a0 * (1.0 - t) + a1 * t) * falloff;
                        self.blend(x, y, r, g, b, a);
                    }
                }
            } else if base == CIV_TEX_SELECTOR {
                for y in y0..y1 {
                    let ty = ((y - y0) as f32 + 0.5) / qh;
                    let vv = v0 * (1.0 - ty) + v1 * ty;
                    let ay = (vv * CIV_ATLAS_HEIGHT as f32).clamp(0.0, (CIV_ATLAS_HEIGHT - 1) as f32) as usize;
                    let r = r0 * (1.0 - ty) + r1 * ty;
                    let g = g0 * (1.0 - ty) + g1 * ty;
                    let b = b0 * (1.0 - ty) + b1 * ty;
                    let a_mul = a0 * (1.0 - ty) + a1 * ty;
                    for x in x0..x1 {
                        let tx = ((x - x0) as f32 + 0.5) / qw;
                        let uu = u0 * (1.0 - tx) + u1 * tx;
                        let ax = (uu * CIV_ATLAS_WIDTH as f32).clamp(0.0, (CIV_ATLAS_WIDTH - 1) as f32) as usize;
                        let off = (ay * CIV_ATLAS_WIDTH + ax) * 4;
                        let sa = (civ_atlas[off + 3] as f32 / 255.0) * a_mul;
                        if sa <= 0.01 { continue; }
                        let sr = (civ_atlas[off] as f32 / 255.0) * r;
                        let sg = (civ_atlas[off + 1] as f32 / 255.0) * g;
                        let sb = (civ_atlas[off + 2] as f32 / 255.0) * b;
                        self.blend(x, y, sr, sg, sb, sa);
                    }
                }
            } else {
                for y in y0..y1 {
                    let ty = ((y - y0) as f32) / qh;
                    let r = r0 * (1.0 - ty) + r1 * ty;
                    let g = g0 * (1.0 - ty) + g1 * ty;
                    let b = b0 * (1.0 - ty) + b1 * ty;
                    let a = a0 * (1.0 - ty) + a1 * ty;
                    for x in x0..x1 {
                        self.blend(x, y, r, g, b, a);
                    }
                }
            }
        }
    }
}

fn make_rich_terrain() -> (TerrainEdits, SurfaceRegion) {
    let mut t = TerrainEdits::new(4507);
    // Split into <= 625-tile strips to respect MAX_BRUSH_TILES.
    t.paint((64..=79).flat_map(|y| (64..=95).map(move |x| (x, y))), Biome::Grass).unwrap();
    t.paint((80..=95).flat_map(|y| (64..=95).map(move |x| (x, y))), Biome::Grass).unwrap();
    // Forest grove north-west & east.
    t.paint((66..=72).flat_map(|y| (66..=73).map(move |x| (x, y))), Biome::Forest).unwrap();
    t.paint((78..=85).flat_map(|y| (88..=93).map(move |x| (x, y))), Biome::Forest).unwrap();
    // Hills & stone ridge north-east.
    t.paint((66..=70).flat_map(|y| (85..=93).map(move |x| (x, y))), Biome::Hills).unwrap();
    // River channel bisecting vertically around x=80 with shoreline sand.
    t.paint((65..=94).map(|y| (80, y)), Biome::Shallows).unwrap();
    t.paint((65..=94).map(|y| (79, y)), Biome::Sand).unwrap();
    t.paint((65..=94).map(|y| (81, y)), Biome::Sand).unwrap();
    let region = SurfaceRegion::new(&t, 80, 80).unwrap();
    (t, region)
}

fn add_building(civ: &mut CivilizationState, sid: demiurge_core::civilization::ids::SettlementId, kind: BuildingKind, x: u16, y: u16, stage: BuildingStage, crop: u8) {
    let bid = civ.allocate_building_id();
    let mut b = BuildingRecord::new_complete(bid, sid, kind, x, y);
    b.stage = stage;
    b.crop_growth = crop;
    civ.buildings.push(b);
}

fn add_citizen(civ: &mut CivilizationState, sid: demiurge_core::civilization::ids::SettlementId, occ: Occupation, anim: CitizenAnimState, x: u16, y: u16) {
    let cid = civ.allocate_inhabitant_id();
    let traits = HeritableTraits::seeded(4507, cid);
    let mut c = Inhabitant::new(4507, cid, sid, occ, x, y, traits, true);
    c.anim = anim;
    c.health = 92;
    c.hunger = 24;
    c.energy = 78;
    c.carry.kind = Some(ResourceKind::Wood);
    c.carry.amount = 4;
    c.memories.remember(MemoryBank::FoodSource, x.saturating_sub(2), y, 60, 12);
    civ.inhabitants.push(c);
}

fn build_town(region: &SurfaceRegion) -> CivilizationState {
    let mut civ = CivilizationState::new(4507);
    let access = SingleRegionSurface::new(4507, region);
    let s1 = civ.found_settlement(&access, 74, 78, 3).unwrap();
    let s2 = civ.found_settlement(&access, 85, 78, 3).unwrap();
    if let Some(st) = civ.polis.get_mut(s1) {
        st.inventory.food = 48;
        st.inventory.wood = 36;
        st.inventory.stone = 28;
        st.inventory.ore = 14;
        st.inventory.tools = 6;
        st.inventory.goods = 12;
        st.housing_capacity = 18;
        st.population_count = 11;
    }
    if let Some(st) = civ.polis.get_mut(s2) {
        st.inventory.food = 30;
        st.inventory.wood = 22;
        st.inventory.stone = 12;
        st.housing_capacity = 10;
        st.population_count = 6;
    }
    // Walled town around s1 (west bank).
    for (kind, x, y, st, cg) in [
        (BuildingKind::CivicHall, 74, 76, BuildingStage::Complete, 0),
        (BuildingKind::Market, 76, 78, BuildingStage::Complete, 0),
        (BuildingKind::Granary, 72, 77, BuildingStage::Complete, 0),
        (BuildingKind::Warehouse, 72, 79, BuildingStage::Complete, 0),
        (BuildingKind::Workshop, 74, 80, BuildingStage::Complete, 0),
        (BuildingKind::StoneHouse, 76, 76, BuildingStage::Complete, 0),
        (BuildingKind::TimberHouse, 73, 75, BuildingStage::Complete, 0),
        (BuildingKind::TimberHouse, 75, 80, BuildingStage::Complete, 0),
        (BuildingKind::Farm, 71, 80, BuildingStage::Complete, 3),
        (BuildingKind::Farm, 71, 81, BuildingStage::Complete, 2),
        (BuildingKind::Farm, 72, 81, BuildingStage::Complete, 1),
        (BuildingKind::Road, 75, 78, BuildingStage::Complete, 0),
        (BuildingKind::Road, 77, 78, BuildingStage::Complete, 0),
        (BuildingKind::Road, 78, 78, BuildingStage::Complete, 0),
        (BuildingKind::Road, 79, 78, BuildingStage::Complete, 0),
        (BuildingKind::Bridge, 80, 78, BuildingStage::Complete, 0),
        (BuildingKind::Dock, 79, 79, BuildingStage::Complete, 0),
        (BuildingKind::GuardTower, 77, 75, BuildingStage::Complete, 0),
        (BuildingKind::DefensiveWall, 76, 74, BuildingStage::Complete, 0),
        (BuildingKind::DefensiveWall, 75, 74, BuildingStage::Complete, 0),
        (BuildingKind::Fortress, 74, 74, BuildingStage::Framing, 0),
        (BuildingKind::TimberHouse, 76, 80, BuildingStage::Foundation, 0),
    ] {
        add_building(&mut civ, s1, kind, x, y, st, cg);
    }
    // Neighbor village around s2 (east bank).
    for (kind, x, y, st, cg) in [
        (BuildingKind::Road, 81, 78, BuildingStage::Complete, 0),
        (BuildingKind::Road, 82, 78, BuildingStage::Complete, 0),
        (BuildingKind::Road, 83, 78, BuildingStage::Complete, 0),
        (BuildingKind::Road, 84, 78, BuildingStage::Complete, 0),
        (BuildingKind::PrimitiveHut, 84, 76, BuildingStage::Complete, 0),
        (BuildingKind::TimberHouse, 86, 76, BuildingStage::Complete, 0),
        (BuildingKind::Farm, 86, 80, BuildingStage::Complete, 2),
        (BuildingKind::Campfire, 85, 79, BuildingStage::Complete, 0),
        (BuildingKind::GuardTower, 83, 75, BuildingStage::Complete, 0),
    ] {
        add_building(&mut civ, s2, kind, x, y, st, cg);
    }
    // Inhabitants across occupations & poses.
    for (occ, anim, x, y) in [
        (Occupation::Farmer, CitizenAnimState::Farm, 71, 80),
        (Occupation::Builder, CitizenAnimState::Construct, 74, 74),
        (Occupation::Trader, CitizenAnimState::GuardTrade, 80, 78),
        (Occupation::Woodcutter, CitizenAnimState::Carry, 73, 78),
        (Occupation::Miner, CitizenAnimState::Mine, 75, 79),
        (Occupation::Guard, CitizenAnimState::GuardTrade, 77, 76),
        (Occupation::Healer, CitizenAnimState::Idle, 75, 77),
        (Occupation::Forager, CitizenAnimState::Harvest, 72, 76),
    ] {
        add_citizen(&mut civ, s1, occ, anim, x, y);
    }
    add_citizen(&mut civ, s2, Occupation::Explorer, CitizenAnimState::Walk, 82, 78);
    add_citizen(&mut civ, s2, Occupation::Hunter, CitizenAnimState::Walk, 84, 79);
    civ.refresh_territory(&access);
    civ
}

fn render_panel(
    w: usize,
    h: usize,
    region: &SurfaceRegion,
    civ: &CivilizationState,
    world_atlas: &[u8],
    civ_atlas: &[u8],
    center_x: f32,
    center_y: f32,
    pitch: f32,
    daylight: f32,
) -> Canvas {
    let cols = ((w as f32 / pitch).ceil() as u16 + 2).min(32);
    let rows = ((h as f32 / pitch).ceil() as u16 + 2).min(32);
    let (ox, oy) = region.origin();
    let offset_x = ((center_x - cols as f32 * 0.5).floor() as u16).clamp(ox, ox + 32 - cols);
    let offset_y = ((center_y - rows as f32 * 0.5).floor() as u16).clamp(oy, oy + 32 - rows);
    let origin_x = w as f32 * 0.5 - (center_x - f32::from(offset_x)) * pitch;
    let origin_y = h as f32 * 0.5 - (center_y - f32::from(offset_y)) * pitch;
    let v = WorldViewport { offset_x, offset_y, cols, rows, origin_x, origin_y, tile_pitch: pitch };

    let mut lights = vec![15u8; usize::from(cols) * usize::from(rows)];
    compute_window_lights(offset_x, offset_y, cols, rows, daylight, Some(region), Some(civ), &mut lights);

    let mut canvas = Canvas::new(w, h, [18, 22, 30, 255]);
    canvas.render_terrain(region, &v, world_atlas, &lights, daylight);

    let mut quads = vec![[0.0f32; 16]; 4096];
    let mut flags = vec![0i32; 4096];
    let mut report = RenderBudgetReport::default();
    let n = emit_civilization_scene(civ, &v, w as i32, h as i32, RenderProfile::Overdrive, daylight, &mut quads, &mut flags, &mut report);
    canvas.render_quads(&quads[..n], &flags[..n], civ_atlas);
    canvas
}

fn main() {
    let out_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/media/pantheon");
    fs::create_dir_all(&out_dir).expect("create media dir");

    let mut world_atlas = vec![0u8; WORLD_ATLAS_BYTES];
    assert!(compose_terrain_atlas(&mut world_atlas));
    let mut civ_atlas = vec![0u8; CIV_ATLAS_BYTES];
    assert!(compose_civilization_atlas(&mut civ_atlas));

    // 1. aurelia-civilization-atlas.png (2× nearest-neighbor upscale of 512×512)
    let mut sheet = Canvas::new(CIV_ATLAS_WIDTH * 2, CIV_ATLAS_HEIGHT * 2, [20, 24, 32, 255]);
    for y in 0..CIV_ATLAS_HEIGHT * 2 {
        let sy = y / 2;
        for x in 0..CIV_ATLAS_WIDTH * 2 {
            let sx = x / 2;
            let checker = ((sx / 16 + sy / 16) % 2) as f32 * 0.05;
            sheet.blend(x, y, 0.08 + checker, 0.10 + checker, 0.13 + checker, 1.0);
            let off = (sy * CIV_ATLAS_WIDTH + sx) * 4;
            let a = civ_atlas[off + 3] as f32 / 255.0;
            if a > 0.0 {
                sheet.blend(x, y, civ_atlas[off] as f32 / 255.0, civ_atlas[off + 1] as f32 / 255.0, civ_atlas[off + 2] as f32 / 255.0, a);
            }
        }
    }
    save_png(&out_dir.join("aurelia-civilization-atlas.png"), sheet.w, sheet.h, &sheet.px);

    let (_terrain, region) = make_rich_terrain();
    let access = SingleRegionSurface::new(4507, &region);

    // 2. settlement-progression-stages.png (4 side-by-side panels)
    let mut camp = CivilizationState::new(4507);
    let _cs = camp.found_settlement(&access, 76, 78, 3).unwrap();

    let mut village = CivilizationState::new(4507);
    let vs = village.found_settlement(&access, 76, 78, 4).unwrap();
    if let Some(s) = village.polis.get_mut(vs) { s.inventory.wood = 24; s.inventory.food = 22; }
    for (k, x, y, st, cg) in [
        (BuildingKind::PrimitiveHut, 74, 77, BuildingStage::Complete, 0),
        (BuildingKind::TimberHouse, 78, 77, BuildingStage::Complete, 0),
        (BuildingKind::Farm, 75, 80, BuildingStage::Complete, 2),
        (BuildingKind::Road, 75, 78, BuildingStage::Complete, 0),
        (BuildingKind::Road, 77, 78, BuildingStage::Complete, 0),
        (BuildingKind::Granary, 76, 76, BuildingStage::Framing, 0),
    ] { add_building(&mut village, vs, k, x, y, st, cg); }
    add_citizen(&mut village, vs, Occupation::Woodcutter, CitizenAnimState::Carry, 74, 78);
    add_citizen(&mut village, vs, Occupation::Farmer, CitizenAnimState::Farm, 75, 80);

    let town = build_town(&region);

    let mut ruin = build_town(&region);
    for b in &mut ruin.buildings {
        b.stage = if (b.id.0 % 2) == 0 { BuildingStage::Abandoned } else { BuildingStage::Damaged };
    }
    ruin.inhabitants.clear();
    if let Some(s) = ruin.polis.iter_mut().next() {
        s.population_count = 0;
        s.inventory.food = 0;
        s.inventory.wood = 0;
    }

    let pw = 320;
    let ph = 380;
    let mut prog = Canvas::new(pw * 4, ph, [12, 15, 22, 255]);
    for (i, (c, cx, pitch)) in [
        (&camp, 76.5f32, 34.0f32),
        (&village, 76.5, 32.0),
        (&town, 76.5, 26.0),
        (&ruin, 76.5, 26.0),
    ].into_iter().enumerate() {
        let p = render_panel(pw, ph, &region, c, &world_atlas, &civ_atlas, cx, 78.0, pitch, 0.96);
        prog.blit_from(i * pw, 0, &p);
        prog.rect_outline(i * pw, 0, pw, ph, [0.74, 0.59, 0.34, 0.85]);
    }
    save_png(&out_dir.join("settlement-progression-stages.png"), prog.w, prog.h, &prog.px);

    // 3. zoom-lod-triptych.png (Distant / Medium / Close)
    let zw = 420;
    let zh = 420;
    let mut zoom = Canvas::new(zw * 3, zh, [12, 15, 22, 255]);
    for (i, pitch) in [6.5f32, 13.5, 24.0].into_iter().enumerate() {
        let p = render_panel(zw, zh, &region, &town, &world_atlas, &civ_atlas, 79.5, 78.0, pitch, 0.98);
        zoom.blit_from(i * zw, 0, &p);
        zoom.rect_outline(i * zw, 0, zw, zh, [0.74, 0.59, 0.34, 0.85]);
    }
    save_png(&out_dir.join("zoom-lod-triptych.png"), zoom.w, zoom.h, &zoom.px);

    // 4. day-night-lumen-lighting.png (Noon / Dusk / Midnight)
    let mut lighting = Canvas::new(zw * 3, zh, [12, 15, 22, 255]);
    for (i, dl) in [1.0f32, 0.56, 0.24].into_iter().enumerate() {
        let p = render_panel(zw, zh, &region, &town, &world_atlas, &civ_atlas, 77.5, 78.0, 24.0, dl);
        lighting.blit_from(i * zw, 0, &p);
        lighting.rect_outline(i * zw, 0, zw, zh, [0.74, 0.59, 0.34, 0.85]);
    }
    save_png(&out_dir.join("day-night-lumen-lighting.png"), lighting.w, lighting.h, &lighting.px);

    // 5. observatory-hud-preview.png (Settlement OVERVIEW + Citizen Observatory)
    let hw = 588;
    let hh = 720;
    let mut hud_sheet = Canvas::new(hw * 2 + 12, hh, [10, 12, 18, 255]);
    let mut left = render_panel(hw, hh, &region, &town, &world_atlas, &civ_atlas, 78.0, 79.5, 25.0, 0.72);
    let sid = town.polis.iter().next().unwrap().id;
    let mut oq = vec![[0.0f32; 16]; MAX_OBSERVATORY_QUADS];
    let on = compose_settlement_observatory(hw as i32, hh as i32, &town, sid, ObservatoryTab::Overview, &mut oq);
    let oflags = vec![QUAD_FLAG_CRITICAL; on];
    left.render_quads(&oq[..on], &oflags, &civ_atlas);
    hud_sheet.blit_from(0, 0, &left);

    let mut right = render_panel(hw, hh, &region, &town, &world_atlas, &civ_atlas, 78.0, 79.5, 25.0, 0.72);
    let c0 = town.inhabitants.iter().find(|c| c.occupation == Occupation::Woodcutter).unwrap_or(&town.inhabitants[0]);
    let cn = compose_citizen_observatory(hw as i32, hh as i32, &town, c0.id, Some(c0), &mut oq);
    let cflags = vec![QUAD_FLAG_CRITICAL; cn];
    right.render_quads(&oq[..cn], &cflags, &civ_atlas);
    hud_sheet.blit_from(hw + 12, 0, &right);
    save_png(&out_dir.join("observatory-hud-preview.png"), hud_sheet.w, hud_sheet.h, &hud_sheet.px);

    println!("Rendered 5 Pantheon visual evidence PNGs into {}", out_dir.display());
}
