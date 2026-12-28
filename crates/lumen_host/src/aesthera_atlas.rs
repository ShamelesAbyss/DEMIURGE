//! AESTHERA — Elevated Sunlit 3/4 Mythic Diorama Atlas (2048×2048 RGBA8888).
//!
//! Matches DEMIURGE's signature visual identity:
//! - Warm upper-left golden sunlight, cool lower-right slate-blue cast shadows.
//! - Multi-layered pixel-painterly brickwork, terracotta & cobalt shingle roofs,
//!   crenellated octagonal citadels, cliffside alpine castles with waterfalls,
//!   stratified limestone escarpments, faceted snow peaks, arched stone bridges,
//!   mossy fluted marble temple ruins, lush multi-lobed oak & spruce groves,
//!   mythic titans & winged drakes, all 16 BIOSPHERE species, and expressive
//!   4-frame directional citizens.
//! - Strictly preserves legacy AURELIA 512×512 quadrant at `(0..512, 0..512)`.

use demiurge_core::biosphere::SpeciesId;
use demiurge_core::civilization::ascendant::{AscendantStructure, CultureStyle};

pub const AESTHERA_WIDTH: usize = 2048;
pub const AESTHERA_HEIGHT: usize = 2048;
pub const AESTHERA_BYTES: usize = AESTHERA_WIDTH * AESTHERA_HEIGHT * 4;
pub const AESTHERA_TEX_SELECTOR: i32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvPropKind {
    OakTree = 0,
    PineTree = 1,
    PalmTree = 2,
    JungleTree = 3,
    AetherTree = 4,
    Bush = 5,
    Wildflowers = 6,
    GrassTuft = 7,
    FallenLog = 8,
    Boulder = 9,
    CrystalCluster = 10,
    IronVein = 11,
    GoldVein = 12,
    Mushroom = 13,
    Reeds = 14,
    AncientRuin = 15,
}

impl EnvPropKind {
    pub const ALL: [Self; 16] = [
        Self::OakTree, Self::PineTree, Self::PalmTree, Self::JungleTree, Self::AetherTree,
        Self::Bush, Self::Wildflowers, Self::GrassTuft, Self::FallenLog, Self::Boulder,
        Self::CrystalCluster, Self::IronVein, Self::GoldVein, Self::Mushroom, Self::Reeds,
        Self::AncientRuin,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DioramaPiece {
    WalledCitadel = 0,      // 64×64 octagonal walled terracotta city + domed cathedral
    CliffCastle = 1,        // 64×64 snow-dusted alpine castle perched on cliff + waterfall
    SunSpireWonder = 2,     // 64×64 golden-ivory monumental wonder spire
    GrandArchiveWonder = 3, // 64×64 domed alabaster library wonder
    CelestialGateWonder = 4,// 64×64 luminous aether arch wonder
    SeaColossusWonder = 5,  // 64×64 bronze harbor titan wonder
    TerracottaCottage = 6,  // 48×48 sunlit timber-framed village house
    CobaltCottage = 7,      // 48×48 royal cobalt-roofed manor cottage
    StoneBridgeH = 8,       // 48×48 arched stone masonry bridge (horizontal)
    StoneBridgeDiag = 9,    // 48×48 arched stone masonry bridge (angled)
    MarbleRuinsRotunda = 10,// 48×48 broken circular colonnade with moss
    MarbleRuinsArch = 11,   // 48×48 weathered temple pillars & fallen stone
    AlpineSnowPeak = 12,    // 48×48 faceted jagged peak (sunlit ivory / slate shadow)
    CliffEscarpment = 13,   // 48×48 stratified limestone cliff + waterfall cascade
    OakGroveCluster = 14,   // 48×48 lush multi-lobed broadleaf tree cluster
    SpruceStandCluster = 15,// 48×48 dark alpine spruce/pine grove
    StoneColossus = 16,     // 48×48 towering mossy rock titan
    HornedEarthTitan = 17,  // 48×48 giant ochre/bronze mythic brute
    CrimsonDrake = 18,      // 48×48 winged crimson fire dragon
    SapphireWyvern = 19,    // 48×48 winged sapphire storm dragon
    ArmoredMammoth = 20,    // 48×48 massive tusked valley mammoth
}

// ---------------------------------------------------------------------------
// Pixel & Shading Primitives (alpha-blended, deterministic grain, rim light)
// ---------------------------------------------------------------------------

#[inline]
fn hash_px(x: usize, y: usize, s: u32) -> i32 {
    let mut h = s
        .wrapping_add((x as u32).wrapping_mul(374_761_393))
        .wrapping_add((y as u32).wrapping_mul(668_265_263));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 255) as i32
}

#[inline]
fn blend_px(buf: &mut [u8], x: usize, y: usize, c: [u8; 4]) {
    if x >= AESTHERA_WIDTH || y >= AESTHERA_HEIGHT || c[3] == 0 {
        return;
    }
    let i = (y * AESTHERA_WIDTH + x) * 4;
    if c[3] == 255 {
        buf[i..i + 4].copy_from_slice(&c);
        return;
    }
    let sa = u32::from(c[3]);
    let da = 255 - sa;
    buf[i] = ((u32::from(c[0]) * sa + u32::from(buf[i]) * da) / 255) as u8;
    buf[i + 1] = ((u32::from(c[1]) * sa + u32::from(buf[i + 1]) * da) / 255) as u8;
    buf[i + 2] = ((u32::from(c[2]) * sa + u32::from(buf[i + 2]) * da) / 255) as u8;
    buf[i + 3] = (sa + (u32::from(buf[i + 3]) * da) / 255).min(255) as u8;
}

#[inline]
fn shade_rgb(rgb: [u8; 3], factor: f32) -> [u8; 4] {
    [
        (rgb[0] as f32 * factor).clamp(0.0, 255.0) as u8,
        (rgb[1] as f32 * factor).clamp(0.0, 255.0) as u8,
        (rgb[2] as f32 * factor).clamp(0.0, 255.0) as u8,
        255,
    ]
}

fn fill_rect(buf: &mut [u8], x: usize, y: usize, w: usize, h: usize, c: [u8; 4]) {
    for yy in y..(y + h).min(AESTHERA_HEIGHT) {
        for xx in x..(x + w).min(AESTHERA_WIDTH) {
            blend_px(buf, xx, yy, c);
        }
    }
}

fn fill_rect_textured(buf: &mut [u8], x: usize, y: usize, w: usize, h: usize, base: [u8; 3], amp: f32, seed: u32) {
    for yy in y..(y + h).min(AESTHERA_HEIGHT) {
        for xx in x..(x + w).min(AESTHERA_WIDTH) {
            let n = (hash_px(xx, yy, seed) as f32 / 255.0 - 0.5) * 2.0 * amp;
            blend_px(buf, xx, yy, shade_rgb(base, 1.0 + n));
        }
    }
}

fn draw_ellipse_alpha(buf: &mut [u8], cx: f32, cy: f32, rx: f32, ry: f32, c: [u8; 4]) {
    let x0 = (cx - rx).max(0.0) as usize;
    let x1 = (cx + rx + 1.0).min(AESTHERA_WIDTH as f32) as usize;
    let y0 = (cy - ry).max(0.0) as usize;
    let y1 = (cy + ry + 1.0).min(AESTHERA_HEIGHT as f32) as usize;
    for y in y0..y1 {
        let dy = (y as f32 + 0.5 - cy) / ry.max(0.5);
        for x in x0..x1 {
            let dx = (x as f32 + 0.5 - cx) / rx.max(0.5);
            let d2 = dx * dx + dy * dy;
            if d2 <= 1.0 {
                let fall = (1.0 - d2 * 0.55).clamp(0.2, 1.0);
                blend_px(buf, x, y, [c[0], c[1], c[2], (c[3] as f32 * fall) as u8]);
            }
        }
    }
}

/// Painterly sunlit sphere/canopy lobe with warm upper-left golden highlight,
/// cool lower-right shadow, subtle foliage stipple, and crisp edge occlusion.
fn draw_painterly_lobe(buf: &mut [u8], cx: f32, cy: f32, r: f32, base: [u8; 3], seed: u32) {
    let x0 = (cx - r).max(0.0) as usize;
    let x1 = (cx + r + 1.0).min(AESTHERA_WIDTH as f32) as usize;
    let y0 = (cy - r).max(0.0) as usize;
    let y1 = (cy + r + 1.0).min(AESTHERA_HEIGHT as f32) as usize;
    for y in y0..y1 {
        let dy = (y as f32 + 0.5 - cy) / r.max(0.5);
        for x in x0..x1 {
            let dx = (x as f32 + 0.5 - cx) / r.max(0.5);
            let jitter = (hash_px(x, y, seed) as f32 / 255.0 - 0.5) * 0.16;
            let d2 = dx * dx + dy * dy + jitter;
            if d2 <= 1.0 {
                let sun = (-dx * 0.58 - dy * 0.62 + 0.18).clamp(-0.6, 0.72);
                let ao = if d2 > 0.76 { -0.22 } else { 0.0 };
                let stipple = (hash_px(x, y, seed.wrapping_add(19)) as f32 / 255.0 - 0.5) * 0.14;
                // Warm sunlit yellow-green push vs cool blue-slate shadow tint
                let r_c = (base[0] as f32 * (1.0 + sun * 0.58 + ao + stipple) + (sun.max(0.0) * 26.0)).clamp(0.0, 255.0) as u8;
                let g_c = (base[1] as f32 * (1.0 + sun * 0.52 + ao + stipple) + (sun.max(0.0) * 18.0)).clamp(0.0, 255.0) as u8;
                let b_c = (base[2] as f32 * (1.0 + sun * 0.30 + ao + stipple) + ((-sun).max(0.0) * 24.0)).clamp(0.0, 255.0) as u8;
                blend_px(buf, x, y, [r_c, g_c, b_c, 255]);
            }
        }
    }
}

fn draw_pine_cone(buf: &mut [u8], cx: usize, base_y: usize, h: usize, max_half: usize, base: [u8; 3], seed: u32) {
    // Trunk + cool cast shadow
    draw_ellipse_alpha(buf, cx as f32 + 4.0, base_y as f32 + 1.0, max_half as f32 + 2.0, 3.0, [14, 22, 26, 125]);
    fill_rect(buf, cx.saturating_sub(1), base_y.saturating_sub(3), 3, 4, [78, 52, 34, 255]);
    for row in 0..h {
        let t = row as f32 / h.max(1) as f32;
        let tier_scallop = ((h - row) % 4) as f32 * 0.38;
        let half = ((1.0 - t) * max_half as f32 + tier_scallop).clamp(1.0, max_half as f32 + 1.0) as i32;
        let y = base_y.saturating_sub(row + 2);
        for dx in -half..=half {
            let x = (cx as i32 + dx).max(0) as usize;
            let side = dx as f32 / half.max(1) as f32;
            let sun = (-side * 0.55 + t * 0.35).clamp(-0.5, 0.65);
            let grit = (hash_px(x, y, seed) as f32 / 255.0 - 0.5) * 0.14;
            blend_px(buf, x, y, shade_rgb(base, 1.0 + sun * 0.6 + grit));
        }
    }
}

// ---------------------------------------------------------------------------
// UV Accessors
// ---------------------------------------------------------------------------

pub fn prop_uv(kind: EnvPropKind, stage: u8) -> [f32; 4] {
    let col = (kind as usize) * 4 + (stage.min(3) as usize);
    let x = (col % 64) * 32;
    let y = 512 + (col / 64) * 32;
    let inv = 1.0 / AESTHERA_WIDTH as f32;
    [(x + 1) as f32 * inv, (y + 1) as f32 * inv, (x + 31) as f32 * inv, (y + 31) as f32 * inv]
}

pub fn species_uv(species: SpeciesId, frame: u8, flip_x: bool) -> [f32; 4] {
    let idx = (species as usize) * 4 + (frame.min(3) as usize);
    let x = (idx % 64) * 32;
    let y = 768 + (idx / 64) * 32;
    let inv = 1.0 / AESTHERA_WIDTH as f32;
    let (u0, u1) = ((x + 1) as f32 * inv, (x + 31) as f32 * inv);
    let (v0, v1) = ((y + 1) as f32 * inv, (y + 31) as f32 * inv);
    if flip_x { [u1, v0, u0, v1] } else { [u0, v0, u1, v1] }
}

pub fn culture_building_uv(culture: CultureStyle, kind_idx: usize) -> [f32; 4] {
    let x = kind_idx.min(39) * 48;
    let y = 1024 + (culture as usize) * 48;
    let inv = 1.0 / AESTHERA_WIDTH as f32;
    [(x + 1) as f32 * inv, (y + 1) as f32 * inv, (x + 47) as f32 * inv, (y + 47) as f32 * inv]
}

pub fn wonder_uv(wonder: AscendantStructure) -> [f32; 4] {
    let idx = match wonder {
        AscendantStructure::WonderSunSpire => 2,
        AscendantStructure::WonderGrandArchive => 3,
        AscendantStructure::WonderCelestialGate => 4,
        AscendantStructure::WonderSeaColossus => 5,
        _ => 2,
    };
    let x = idx * 64;
    let y = 1408;
    let inv = 1.0 / AESTHERA_WIDTH as f32;
    [(x + 1) as f32 * inv, (y + 1) as f32 * inv, (x + 63) as f32 * inv, (y + 63) as f32 * inv]
}

/// UV rect `(u0, v0, u1, v1)` for any signature 48×48 or 64×64 Diorama piece!
pub fn diorama_piece_uv(piece: DioramaPiece) -> [f32; 4] {
    let inv = 1.0 / AESTHERA_WIDTH as f32;
    let (x, y, sz) = match piece {
        DioramaPiece::WalledCitadel => (0, 1408, 64),
        DioramaPiece::CliffCastle => (64, 1408, 64),
        DioramaPiece::SunSpireWonder => (128, 1408, 64),
        DioramaPiece::GrandArchiveWonder => (192, 1408, 64),
        DioramaPiece::CelestialGateWonder => (256, 1408, 64),
        DioramaPiece::SeaColossusWonder => (320, 1408, 64),
        _ => {
            let idx = (piece as usize) - 6;
            (idx * 48, 1480, 48)
        }
    };
    [(x + 1) as f32 * inv, (y + 1) as f32 * inv, (x + sz - 1) as f32 * inv, (y + sz - 1) as f32 * inv]
}

pub fn hero_citizen_uv(culture: CultureStyle, state: u8, flip_x: bool) -> [f32; 4] {
    let x = (state as usize).min(15) * 48;
    let y = 1664 + (culture as usize) * 48;
    let inv = 1.0 / AESTHERA_WIDTH as f32;
    let (u0, u1) = ((x + 1) as f32 * inv, (x + 47) as f32 * inv);
    let (v0, v1) = ((y + 1) as f32 * inv, (y + 47) as f32 * inv);
    if flip_x { [u1, v0, u0, v1] } else { [u0, v0, u1, v1] }
}

// ---------------------------------------------------------------------------
// Complete 2048×2048 Atlas Builder
// ---------------------------------------------------------------------------

pub fn build_aesthera_atlas(out: &mut [u8]) -> bool {
    if out.len() != AESTHERA_BYTES {
        return false;
    }
    out.fill(0);

    // 1. Preserve legacy AURELIA 512×512 quadrant verbatim
    let mut legacy = vec![0u8; crate::aurelia_atlas::CIV_ATLAS_BYTES];
    if crate::aurelia_atlas::compose_civilization_atlas(&mut legacy) {
        for y in 0..512 {
            let src = y * 512 * 4;
            let dst = y * AESTHERA_WIDTH * 4;
            out[dst..dst + 512 * 4].copy_from_slice(&legacy[src..src + 512 * 4]);
        }
    }

    // 2. Environmental props (y: 512..768, 32×32)
    for (p_idx, &kind) in EnvPropKind::ALL.iter().enumerate() {
        for stage in 0..4usize {
            let col = p_idx * 4 + stage;
            paint_env_prop(out, (col % 64) * 32, 512 + (col / 64) * 32, kind, stage);
        }
    }

    // 3. All 16 BIOSPHERE wildlife species × 4 animation frames (y: 768..1024, 32×32)
    for &sp in &SpeciesId::ALL {
        for frame in 0..4usize {
            let idx = (sp as usize) * 4 + frame;
            paint_species_sprite(out, (idx % 64) * 32, 768 + (idx / 64) * 32, sp, frame);
        }
    }

    // 4. 4 Cultural architecture sets at 48×48 (y: 1024..1216)
    for &culture in &CultureStyle::ALL {
        for kind_idx in 0..16usize {
            paint_cultural_building_48(out, kind_idx * 48, 1024 + (culture as usize) * 48, culture, kind_idx);
        }
    }

    // 5. Signature 64×64 Hero Landmarks (y: 1408..1472)
    paint_walled_citadel_64(out, 0, 1408);
    paint_cliff_castle_64(out, 64, 1408);
    for w_idx in 0..4usize {
        paint_wonder_64(out, 128 + w_idx * 64, 1408, w_idx);
    }

    // 6. Signature 48×48 Sunlit Diorama Pieces (y: 1480..1528)
    paint_cottage_48(out, 0 * 48, 1480, [176, 76, 48]);    // Terracotta cottage
    paint_cottage_48(out, 1 * 48, 1480, [52, 108, 168]);   // Cobalt-roofed cottage
    paint_stone_bridge_48(out, 2 * 48, 1480, false);       // Horizontal arched bridge
    paint_stone_bridge_48(out, 3 * 48, 1480, true);        // Angled arched bridge
    paint_marble_ruins_48(out, 4 * 48, 1480, true);        // Rotunda ruin
    paint_marble_ruins_48(out, 5 * 48, 1480, false);       // Broken colonnade
    paint_snow_peak_48(out, 6 * 48, 1480);                 // Faceted alpine peak
    paint_cliff_waterfall_48(out, 7 * 48, 1480);           // Stratified cliff + waterfall
    paint_oak_grove_48(out, 8 * 48, 1480);                 // Clustered oak grove
    paint_spruce_stand_48(out, 9 * 48, 1480);              // Dark alpine spruce stand
    paint_titan_48(out, 10 * 48, 1480, false);             // Stone Colossus
    paint_titan_48(out, 11 * 48, 1480, true);              // Horned Earth Titan
    paint_drake_48(out, 12 * 48, 1480, [196, 62, 42]);     // Crimson Drake
    paint_drake_48(out, 13 * 48, 1480, [58, 116, 198]);    // Sapphire Wyvern
    paint_mammoth_48(out, 14 * 48, 1480);                  // Armored Mammoth

    // 7. Expressive 48×48 hero citizens × 4 cultures (y: 1664..1856)
    for &culture in &CultureStyle::ALL {
        for state in 0..16usize {
            paint_hero_citizen_48(out, state * 48, 1664 + (culture as usize) * 48, culture, state);
        }
    }

    true
}

// ---------------------------------------------------------------------------
// Signature Painterly Diorama Piece Painters
// ---------------------------------------------------------------------------

fn paint_walled_citadel_64(buf: &mut [u8], ox: usize, oy: usize) {
    // Rich directional cast shadow to lower-right
    draw_ellipse_alpha(buf, ox as f32 + 36.0, oy as f32 + 44.0, 29.0, 14.0, [12, 18, 28, 135]);
    // Octagonal stone curtain wall (sunlit upper/left, shaded lower/right)
    fill_rect_textured(buf, ox + 10, oy + 14, 44, 34, [186, 178, 162], 0.08, 0xC11);
    fill_rect_textured(buf, ox + 34, oy + 22, 20, 26, [122, 120, 118], 0.08, 0xC12);
    // Warm sunlit courtyard & cobbled plaza inside the walls
    fill_rect_textured(buf, ox + 15, oy + 19, 34, 24, [198, 174, 136], 0.07, 0xC13);
    // Corner bastions with crenellations
    for &(bx, by) in &[(7, 13), (49, 13), (7, 41), (49, 41), (28, 43)] {
        fill_rect_textured(buf, ox + bx, oy + by, 8, 9, [196, 188, 172], 0.07, 0xC14);
        fill_rect(buf, ox + bx + 4, oy + by, 4, 9, [118, 116, 114, 255]);
        // Battlement teeth
        for k in (0..8).step_by(2) {
            fill_rect(buf, ox + bx + k, oy + by.saturating_sub(2), 1, 2, [218, 210, 194, 255]);
        }
    }
    // Dense terracotta townhouse roofs inside the citadel
    let houses = [
        (17, 22, 9, 7, [178, 72, 46]),
        (38, 21, 9, 7, [164, 66, 44]),
        (16, 33, 10, 7, [186, 82, 52]),
        (37, 32, 10, 8, [168, 70, 48]),
        (27, 36, 9, 6, [174, 78, 52]),
    ];
    for (hx, hy, hw, hh, roof) in houses {
        fill_rect(buf, ox + hx, oy + hy + 3, hw, hh, [224, 206, 174, 255]);
        fill_rect_textured(buf, ox + hx - 1, oy + hy, hw + 2, 5, roof, 0.10, 0xC20 + hx as u32);
        fill_rect(buf, ox + hx + 2, oy + hy + 5, 2, 2, [252, 214, 116, 255]); // warm glowing window
    }
    // Towering central domed cathedral & spire
    fill_rect_textured(buf, ox + 26, oy + 14, 12, 20, [224, 214, 194], 0.06, 0xC30);
    fill_rect(buf, ox + 33, oy + 14, 5, 20, [148, 144, 138, 255]);
    draw_painterly_lobe(buf, ox as f32 + 32.0, oy as f32 + 12.0, 7.5, [196, 86, 54], 0xC31);
    fill_rect(buf, ox + 31, oy + 2, 2, 6, [242, 204, 96, 255]); // gilded finial
}

fn paint_cliff_castle_64(buf: &mut [u8], ox: usize, oy: usize) {
    draw_ellipse_alpha(buf, ox as f32 + 34.0, oy as f32 + 52.0, 27.0, 8.0, [10, 18, 28, 140]);
    // Layered stratified limestone cliff base
    for y in 26..56 {
        let half = (18 + (y - 26) / 3).min(26);
        let cx = ox + 32;
        for dx in -(half as i32)..=(half as i32) {
            let x = (cx as i32 + dx) as usize;
            let strata = if y % 6 < 2 { 0.82 } else { 1.04 };
            let sun = if dx < 0 { 1.15 } else { 0.68 };
            let base = if y < 30 && dx < 6 { [108, 152, 74] } else { [126, 122, 118] };
            blend_px(buf, x, oy + y, shade_rgb(base, strata * sun));
        }
    }
    // White-foaming cascading waterfall plunging off the right cliff
    for y in 30..56 {
        for lx in 0..7usize {
            let foam = hash_px(ox + 38 + lx, oy + y, 0xF11);
            let c = if foam > 150 || y > 52 { [234, 248, 255, 240] } else { [92, 186, 224, 235] };
            blend_px(buf, ox + 38 + lx, oy + y, c);
        }
    }
    // Multi-turret alpine fortress keep on the plateau
    fill_rect_textured(buf, ox + 16, oy + 14, 28, 16, [218, 214, 206], 0.06, 0xA01);
    fill_rect(buf, ox + 32, oy + 14, 12, 16, [136, 142, 154, 255]);
    // Twin towers with steep terracotta/slate spires
    for &(tx, th) in &[(13, 18), (27, 22), (40, 16)] {
        fill_rect_textured(buf, ox + tx, oy + 28 - th, 7, th, [224, 220, 212], 0.05, 0xA02 + tx as u32);
        fill_rect(buf, ox + tx + 4, oy + 28 - th, 3, th, [138, 144, 156, 255]);
        // Steep peaked roof
        for r in 0..8 {
            let hw = (4 - r / 2).max(0) as usize;
            let roof_c = if r < 2 && tx == 27 { [236, 244, 252] } else { [176, 72, 48] };
            fill_rect(buf, ox + tx + 3 - hw, oy + (28 - th).saturating_sub(r), hw * 2 + 1, 1, shade_rgb(roof_c, 1.0));
        }
    }
    // Warm sunlit windows
    fill_rect(buf, ox + 20, oy + 20, 2, 3, [252, 218, 126, 255]);
    fill_rect(buf, ox + 29, oy + 14, 2, 3, [252, 218, 126, 255]);
}

fn paint_wonder_64(buf: &mut [u8], ox: usize, oy: usize, idx: usize) {
    let (stone, glow): ([u8; 3], [u8; 3]) = match idx {
        0 => ([236, 212, 158], [255, 224, 108]), // Sun Spire
        1 => ([198, 206, 224], [128, 214, 252]), // Grand Archive
        2 => ([226, 224, 242], [116, 248, 232]), // Celestial Gate
        _ => ([208, 174, 122], [92, 224, 208]),  // Sea Colossus
    };
    draw_ellipse_alpha(buf, ox as f32 + 34.0, oy as f32 + 52.0, 26.0, 8.0, [10, 14, 24, 140]);
    fill_rect_textured(buf, ox + 10, oy + 42, 44, 12, [stone[0].saturating_sub(36), stone[1].saturating_sub(36), stone[2].saturating_sub(30)], 0.08, 0xD01);
    fill_rect_textured(buf, ox + 16, oy + 34, 32, 8, stone, 0.06, 0xD02);
    for y in 0..28 {
        let half = (12 - (y * 9) / 28).max(3);
        fill_rect(buf, ox + 32 - half, oy + 34 - y, half, 1, shade_rgb(stone, 1.12));
        fill_rect(buf, ox + 32, oy + 34 - y, half, 1, shade_rgb(stone, 0.72));
    }
    draw_painterly_lobe(buf, ox as f32 + 32.0, oy as f32 + 9.0, 7.0, glow, 0xD09);
    fill_rect(buf, ox + 30, oy + 16, 4, 18, [glow[0], glow[1], glow[2], 220]);
}

fn paint_cottage_48(buf: &mut [u8], ox: usize, oy: usize, roof: [u8; 3]) {
    draw_ellipse_alpha(buf, ox as f32 + 27.0, oy as f32 + 36.0, 18.0, 6.0, [12, 20, 24, 125]);
    // Cozy fenced yard patch
    fill_rect_textured(buf, ox + 8, oy + 28, 30, 12, [196, 174, 128], 0.08, 0xB01);
    // Plaster walls (warm lit left, cool shaded right)
    fill_rect_textured(buf, ox + 12, oy + 20, 14, 14, [232, 218, 186], 0.06, 0xB02);
    fill_rect_textured(buf, ox + 26, oy + 20, 10, 14, [154, 144, 128], 0.06, 0xB03);
    // Timber cross-beams
    fill_rect(buf, ox + 12, oy + 26, 24, 2, [96, 68, 44, 255]);
    fill_rect(buf, ox + 25, oy + 20, 2, 14, [82, 56, 36, 255]);
    // Warm glowing door & windows
    fill_rect(buf, ox + 16, oy + 28, 5, 6, [84, 52, 32, 255]);
    fill_rect(buf, ox + 28, oy + 22, 4, 4, [252, 218, 118, 255]);
    // Pitched shingle roof with chimney
    for r in 0..11 {
        let inset = r;
        let shade = if r % 2 == 0 { 1.12 } else { 0.88 };
        fill_rect(buf, ox + 9 + inset / 2, oy + 21 - r, 29 - inset, 2, shade_rgb(roof, shade));
    }
    fill_rect(buf, ox + 30, oy + 10, 4, 9, [138, 124, 112, 255]);
}

fn paint_stone_bridge_48(buf: &mut [u8], ox: usize, oy: usize, angled: bool) {
    // Underside river shadow
    draw_ellipse_alpha(buf, ox as f32 + 24.0, oy as f32 + 34.0, 20.0, 5.0, [14, 34, 58, 160]);
    for x in 4..44usize {
        let fx = (x as f32 - 24.0) / 20.0;
        let arch = (1.0 - fx * fx) * 7.0;
        let slope = if angled { (x as f32 - 24.0) * 0.25 } else { 0.0 };
        let deck_y = (26.0 - arch + slope) as usize;
        // Parapet wall & roadway
        fill_rect(buf, ox + x, oy + deck_y.saturating_sub(4), 1, 3, [212, 204, 188, 255]);
        fill_rect(buf, ox + x, oy + deck_y.saturating_sub(1), 1, 4, [182, 174, 158, 255]);
        // Stone piers/arch fascia dipping down on left/right abutments
        if fx.abs() > 0.55 {
            fill_rect(buf, ox + x, oy + deck_y + 3, 1, 10, [126, 122, 118, 255]);
        } else {
            fill_rect(buf, ox + x, oy + deck_y + 3, 1, 3, [98, 96, 98, 255]);
        }
    }
}

fn paint_marble_ruins_48(buf: &mut [u8], ox: usize, oy: usize, rotunda: bool) {
    draw_ellipse_alpha(buf, ox as f32 + 26.0, oy as f32 + 37.0, 19.0, 6.0, [14, 24, 22, 120]);
    // Broken flagstone plinth
    fill_rect_textured(buf, ox + 8, oy + 30, 32, 9, [188, 184, 170], 0.10, 0xE01);
    let cols = if rotunda { [10usize, 18, 26, 34] } else { [9, 19, 29, 36] };
    for (i, &cx) in cols.iter().enumerate() {
        let h = match (rotunda, i) {
            (true, 1) | (true, 2) => 18,
            (_, 0) => 14,
            (_, 3) => 10,
            _ => 15,
        };
        fill_rect_textured(buf, ox + cx, oy + 31 - h, 4, h, [224, 220, 206], 0.06, 0xE10 + i as u32);
        fill_rect(buf, ox + cx + 3, oy + 31 - h, 1, h, [146, 142, 132, 255]);
        // Mossy vine accents
        fill_rect(buf, ox + cx, oy + 28, 3, 3, [82, 136, 68, 220]);
    }
    if rotunda {
        fill_rect_textured(buf, ox + 10, oy + 12, 28, 3, [212, 208, 194], 0.08, 0xE20);
    }
}

fn paint_snow_peak_48(buf: &mut [u8], ox: usize, oy: usize) {
    for row in 0..40usize {
        let half = (row * 22 / 38).max(1) as i32;
        let y = oy + 6 + row;
        for dx in -half..=half {
            let x = (ox as i32 + 24 + dx).max(0) as usize;
            let sunlit = dx <= 2;
            let snow_line = row < 20 + ((dx.abs() * 3) % 7) as usize;
            let base = if snow_line {
                if sunlit { [244, 248, 252] } else { [138, 168, 196] }
            } else if sunlit {
                [142, 134, 126]
            } else {
                [68, 76, 92]
            };
            let grit = (hash_px(x, y, 0x511) as f32 / 255.0 - 0.5) * 0.14;
            blend_px(buf, x, y, shade_rgb(base, 1.0 + grit));
        }
    }
}

fn paint_cliff_waterfall_48(buf: &mut [u8], ox: usize, oy: usize) {
    fill_rect_textured(buf, ox + 4, oy + 6, 40, 8, [96, 148, 66], 0.10, 0xF01);
    for y in 14..44 {
        for x in 4..44usize {
            let strata = if y % 6 < 2 { 0.80 } else { 1.05 };
            let sun = if x < 24 { 1.12 } else { 0.72 };
            blend_px(buf, ox + x, oy + y, shade_rgb([128, 120, 110], strata * sun));
        }
    }
    for y in 12..45 {
        for x in 19..29usize {
            let foam = hash_px(x, y, 0xF22) > 155 || y > 40;
            let c = if foam { [234, 248, 255, 240] } else { [78, 178, 222, 235] };
            blend_px(buf, ox + x, oy + y, c);
        }
    }
}

fn paint_oak_grove_48(buf: &mut [u8], ox: usize, oy: usize) {
    draw_ellipse_alpha(buf, ox as f32 + 27.0, oy as f32 + 36.0, 20.0, 8.0, [14, 26, 22, 130]);
    fill_rect(buf, ox + 16, oy + 26, 3, 10, [92, 62, 38, 255]);
    fill_rect(buf, ox + 30, oy + 28, 3, 9, [84, 58, 36, 255]);
    draw_painterly_lobe(buf, ox as f32 + 16.0, oy as f32 + 20.0, 10.5, [64, 134, 52], 0x201);
    draw_painterly_lobe(buf, ox as f32 + 32.0, oy as f32 + 22.0, 9.5, [52, 116, 46], 0x202);
    draw_painterly_lobe(buf, ox as f32 + 24.0, oy as f32 + 14.0, 11.5, [86, 158, 58], 0x203);
}

fn paint_spruce_stand_48(buf: &mut [u8], ox: usize, oy: usize) {
    draw_pine_cone(buf, ox + 14, oy + 36, 24, 9, [42, 88, 52], 0x301);
    draw_pine_cone(buf, ox + 34, oy + 38, 22, 8, [34, 74, 48], 0x302);
    draw_pine_cone(buf, ox + 24, oy + 34, 28, 11, [48, 98, 56], 0x303);
}

fn paint_titan_48(buf: &mut [u8], ox: usize, oy: usize, horned: bool) {
    let body = if horned { [164, 110, 68] } else { [134, 128, 118] };
    draw_ellipse_alpha(buf, ox as f32 + 26.0, oy as f32 + 41.0, 13.0, 4.5, [10, 14, 18, 145]);
    fill_rect_textured(buf, ox + 15, oy + 28, 6, 13, body, 0.12, 0x701);
    fill_rect_textured(buf, ox + 27, oy + 28, 6, 13, body, 0.12, 0x702);
    draw_painterly_lobe(buf, ox as f32 + 24.0, oy as f32 + 20.0, 11.0, body, 0x703);
    draw_painterly_lobe(buf, ox as f32 + 24.0, oy as f32 + 9.0, 5.5, body, 0x704);
    if horned {
        fill_rect(buf, ox + 17, oy + 4, 3, 5, [232, 220, 192, 255]);
        fill_rect(buf, ox + 28, oy + 4, 3, 5, [232, 220, 192, 255]);
    } else {
        // Moss patches & glowing runic eyes on Stone Colossus
        draw_painterly_lobe(buf, ox as f32 + 19.0, oy as f32 + 15.0, 4.0, [84, 148, 62], 0x705);
        fill_rect(buf, ox + 22, oy + 9, 2, 1, [122, 242, 232, 255]);
        fill_rect(buf, ox + 25, oy + 9, 2, 1, [122, 242, 232, 255]);
    }
}

fn paint_drake_48(buf: &mut [u8], ox: usize, oy: usize, color: [u8; 3]) {
    draw_ellipse_alpha(buf, ox as f32 + 25.0, oy as f32 + 40.0, 14.0, 4.0, [10, 14, 22, 125]);
    // Sweeping wings
    draw_painterly_lobe(buf, ox as f32 + 13.0, oy as f32 + 18.0, 10.0, color, 0x801);
    draw_painterly_lobe(buf, ox as f32 + 35.0, oy as f32 + 18.0, 10.0, color, 0x802);
    // Armored torso & head
    draw_painterly_lobe(buf, ox as f32 + 24.0, oy as f32 + 24.0, 7.5, color, 0x803);
    draw_painterly_lobe(buf, ox as f32 + 30.0, oy as f32 + 16.0, 4.5, color, 0x804);
    fill_rect(buf, ox + 32, oy + 15, 2, 2, [255, 232, 118, 255]);
}

fn paint_mammoth_48(buf: &mut [u8], ox: usize, oy: usize) {
    let fur = [126, 92, 64];
    draw_ellipse_alpha(buf, ox as f32 + 24.0, oy as f32 + 38.0, 15.0, 4.5, [12, 16, 20, 130]);
    fill_rect(buf, ox + 14, oy + 28, 4, 10, shade_rgb(fur, 0.78));
    fill_rect(buf, ox + 28, oy + 28, 4, 10, shade_rgb(fur, 0.78));
    draw_painterly_lobe(buf, ox as f32 + 22.0, oy as f32 + 22.0, 10.0, fur, 0x901);
    draw_painterly_lobe(buf, ox as f32 + 32.0, oy as f32 + 20.0, 6.5, fur, 0x902);
    // Curved ivory tusks
    fill_rect(buf, ox + 35, oy + 24, 6, 2, [242, 236, 214, 255]);
    fill_rect(buf, ox + 39, oy + 22, 2, 3, [242, 236, 214, 255]);
}

fn paint_env_prop(buf: &mut [u8], ox: usize, oy: usize, kind: EnvPropKind, stage: usize) {
    let cx = ox as f32 + 16.0;
    let growth = 0.48 + (stage as f32) * 0.18;
    draw_ellipse_alpha(buf, cx + 2.0, oy as f32 + 27.0, 9.0 * growth, 3.0, [12, 18, 16, 115]);
    match kind {
        EnvPropKind::OakTree | EnvPropKind::JungleTree | EnvPropKind::AetherTree => {
            fill_rect(buf, ox + 14, oy + 19, 4, 9, [92, 62, 40, 255]);
            let leaf = match kind {
                EnvPropKind::JungleTree => [38, 122, 52],
                EnvPropKind::AetherTree => [82, 218, 212],
                _ => [72, 146, 56],
            };
            draw_painterly_lobe(buf, cx - 3.0 * growth, oy as f32 + 16.0, 6.2 * growth, leaf, 0x11);
            draw_painterly_lobe(buf, cx + 3.0 * growth, oy as f32 + 17.0, 5.8 * growth, leaf, 0x12);
            draw_painterly_lobe(buf, cx, oy as f32 + 11.0, 7.2 * growth, leaf, 0x13);
        }
        EnvPropKind::PineTree => draw_pine_cone(buf, ox + 16, oy + 27, (12.0 + 10.0 * growth) as usize, 7, [42, 92, 54], 0x22),
        EnvPropKind::CrystalCluster => {
            for &(dx, h, col) in &[(-4i32, 11usize, [118, 232, 250]), (0, 16, [172, 142, 250]), (4, 12, [196, 242, 255])] {
                fill_rect_textured(buf, (ox as i32 + 15 + dx) as usize, oy + 26 - h, 4, h, col, 0.08, 0x33);
            }
        }
        EnvPropKind::AncientRuin => {
            fill_rect_textured(buf, ox + 7, oy + 22, 18, 5, [196, 190, 174], 0.08, 0x44);
            fill_rect_textured(buf, ox + 9, oy + 10, 4, 12, [224, 218, 204], 0.06, 0x45);
            fill_rect_textured(buf, ox + 20, oy + 14, 4, 8, [202, 196, 182], 0.06, 0x46);
        }
        _ => {
            let base = match kind {
                EnvPropKind::Boulder => [124, 122, 118],
                EnvPropKind::IronVein => [138, 126, 116],
                EnvPropKind::GoldVein => [232, 194, 82],
                EnvPropKind::Wildflowers => [236, 196, 94],
                EnvPropKind::Mushroom => [206, 86, 66],
                _ => [78, 146, 62],
            };
            draw_painterly_lobe(buf, cx, oy as f32 + 21.0, 5.8 * growth + 1.0, base, 0x55);
        }
    }
}

pub(crate) fn paint_species_sprite(buf: &mut [u8], ox: usize, oy: usize, sp: SpeciesId, frame: usize) {
    let body_rgb = match sp {
        SpeciesId::VeldtGrazer => [212, 178, 118],
        SpeciesId::CanopyStag => [154, 106, 64],
        SpeciesId::TundraElk => [196, 186, 172],
        SpeciesId::DuskProwler => [102, 86, 134],
        SpeciesId::CragViper => [146, 162, 86],
        SpeciesId::GlacierFang => [226, 238, 248],
        SpeciesId::BriarBoar => [122, 78, 62],
        SpeciesId::MireBear => [88, 64, 46],
        SpeciesId::ShoalGlimmer => [72, 202, 228],
        SpeciesId::AbyssLeviathan => [46, 92, 148],
        SpeciesId::GaleSwift => [108, 172, 228],
        SpeciesId::SunHawk => [192, 122, 56],
        SpeciesId::AmberPollinator => [246, 202, 62],
        SpeciesId::AshVulture => [96, 88, 92],
        SpeciesId::AetherWisp => [116, 244, 236],
        SpeciesId::EmberDrake => [216, 74, 42],
    };
    let bob = if frame % 2 == 1 { -1i32 } else { 0 };
    let stride = match frame { 0 => -2i32, 1 => 0, 2 => 2, _ => 0 };
    let cx = ox as f32 + 16.0;
    let cy = (oy as i32 + 18 + bob) as f32;
    draw_ellipse_alpha(buf, cx + 1.0, oy as f32 + 27.0, 8.0, 2.5, [10, 14, 18, 115]);
    let desc = sp.descriptor();
    if desc.is_flying {
        let wy = match frame { 0 => -5.0, 1 => -1.5, 2 => 3.0, _ => -1.0 };
        draw_ellipse_alpha(buf, cx - 5.5, cy + wy, 7.0, 3.0, shade_rgb(body_rgb, 1.1));
        draw_ellipse_alpha(buf, cx + 5.5, cy + wy, 7.0, 3.0, shade_rgb(body_rgb, 0.92));
        draw_painterly_lobe(buf, cx, cy, 4.8, body_rgb, 0x61);
    } else if desc.is_aquatic {
        draw_ellipse_alpha(buf, cx - 1.0, cy, 8.5, 4.4, shade_rgb(body_rgb, 1.0));
        draw_ellipse_alpha(buf, cx - 9.5, cy + stride as f32 * 0.5, 3.5, 4.0, shade_rgb(body_rgb, 0.85));
    } else {
        fill_rect(buf, (ox as i32 + 11 + stride) as usize, oy + 22, 2, 5, shade_rgb(body_rgb, 0.72));
        fill_rect(buf, (ox as i32 + 19 - stride) as usize, oy + 22, 2, 5, shade_rgb(body_rgb, 0.72));
        draw_painterly_lobe(buf, cx, cy, 6.2, body_rgb, 0x62);
        draw_painterly_lobe(buf, cx + 6.0, cy - 3.5, 4.0, body_rgb, 0x63);
    }
}

fn paint_cultural_building_48(buf: &mut [u8], ox: usize, oy: usize, culture: CultureStyle, kind_idx: usize) {
    let (_wall, roof, _accent) = culture.palette();
    if kind_idx % 2 == 0 {
        paint_cottage_48(buf, ox, oy, roof);
    } else {
        paint_marble_ruins_48(buf, ox, oy, kind_idx > 7);
    }
}

fn paint_hero_citizen_48(buf: &mut [u8], ox: usize, oy: usize, culture: CultureStyle, state: usize) {
    let (_wall, tunic, accent) = culture.palette();
    let bob = if state % 2 == 1 { -2i32 } else { 0 };
    let stride = match state % 4 { 0 => -4i32, 1 => 0, 2 => 4, _ => 0 };
    draw_ellipse_alpha(buf, ox as f32 + 25.0, oy as f32 + 41.0, 9.0, 3.0, [10, 14, 18, 125]);
    fill_rect(buf, (ox as i32 + 18 + stride) as usize, oy + 30, 5, 11, [54, 46, 44, 255]);
    fill_rect(buf, (ox as i32 + 25 - stride) as usize, oy + 30, 5, 11, [44, 38, 36, 255]);
    fill_rect_textured(buf, ox + 16, (oy as i32 + 18 + bob) as usize, 16, 14, tunic, 0.08, 0x77);
    fill_rect(buf, ox + 16, (oy as i32 + 24 + bob) as usize, 16, 3, [accent[0], accent[1], accent[2], 255]);
    draw_painterly_lobe(buf, ox as f32 + 24.0, (oy as i32 + 12 + bob) as f32, 6.2, [228, 186, 152], 0x78);
    fill_rect(buf, ox + 18, (oy as i32 + 5 + bob) as usize, 12, 4, [72, 54, 42, 255]);
    if state >= 5 {
        fill_rect(buf, ox + 32, (oy as i32 + 16 + bob) as usize, 3, 14, [186, 198, 212, 255]);
    }
}
