//! AESTHERA Terrain Extension — Adds rich 16-biome slots (`128..=136` and
//! emissive `144..=145`) on top of DEMIURGE's verified `compose_terrain_atlas`
//! (preserving 100% of Pantheon v0.0.3 & Hearthwatch snow-drift/shoreline/ash tests).

use crate::terrain_atlas::compose_terrain_atlas;

const ATLAS_W: usize = 448;
const ATLAS_H: usize = 420;
const ATLAS_COLS: usize = 16;
const STRIDE: usize = 28;
const TILE: usize = 24;
const PAD: usize = 2;

const SWATCH_SIDE: usize = TILE * 4;
const SWATCH_BYTES: usize = SWATCH_SIDE * SWATCH_SIDE * 4;
const WORLD_ALIGNED_TERRAIN: &[u8; 2 * SWATCH_BYTES] =
    include_bytes!("../assets/world-aligned-terrain-96.rgba");
const MEADOW_START: u8 = 208;
const WOODLAND_START: u8 = 224;

/// A world-aligned pigment sheet stays anchored during pan and camera zoom.
/// The caller only uses these detail IDs if sampling one actual tile per cell.
pub(crate) fn world_ground_id(woodland: bool, x: usize, y: usize) -> u8 {
    (if woodland { WOODLAND_START } else { MEADOW_START }) + ((x & 3) + 4 * (y & 3)) as u8
}

pub const SLOT_FLOWER_MEADOW: i16 = 128;
pub const SLOT_DENSE_JUNGLE: i16 = 129;
pub const SLOT_MARSHLAND: i16 = 130;
pub const SLOT_DESERT: i16 = 131;
pub const SLOT_FROZEN_LAKE: i16 = 132;
pub const SLOT_FOAM_WAVE_A: i16 = 133;
pub const SLOT_FOAM_WAVE_B: i16 = 134;
pub const SLOT_VOLCANIC_VENT: i16 = 135;
pub const SLOT_SNOW_GLINT: i16 = 136;
pub const SLOT_AETHER_GROVE: i16 = 144;    // EIDOLITH emissive slot range 144..=191
pub const SLOT_CRYSTAL_STEPPE: i16 = 145;  // EIDOLITH emissive slot range 144..=191

#[inline]
fn noise24(x: usize, y: usize, seed: u32) -> i32 {
    let mut h = seed
        .wrapping_add((x as u32).wrapping_mul(374_761_393))
        .wrapping_add((y as u32).wrapping_mul(668_265_263));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 255) as i32
}

#[inline]
fn lerp_rgb(a: [u8; 3], b: [u8; 3], t: i32) -> [u8; 3] {
    let t = t.clamp(0, 255);
    [
        ((i32::from(a[0]) * (255 - t) + i32::from(b[0]) * t) / 255) as u8,
        ((i32::from(a[1]) * (255 - t) + i32::from(b[1]) * t) / 255) as u8,
        ((i32::from(a[2]) * (255 - t) + i32::from(b[2]) * t) / 255) as u8,
    ]
}

fn paint_slot(out: &mut [u8], slot: i16, f: impl Fn(usize, usize) -> [u8; 3]) {
    let col = (slot as usize) % ATLAS_COLS;
    let row = (slot as usize) / ATLAS_COLS;
    let ox = col * STRIDE;
    let oy = row * STRIDE;
    for ay in 0..STRIDE {
        let ty = ay.saturating_sub(PAD).min(TILE - 1);
        for ax in 0..STRIDE {
            let tx = ax.saturating_sub(PAD).min(TILE - 1);
            let rgb = f(tx, ty);
            let idx = ((oy + ay) * ATLAS_W + (ox + ax)) * 4;
            out[idx] = rgb[0];
            out[idx + 1] = rgb[1];
            out[idx + 2] = rgb[2];
            out[idx + 3] = 255;
        }
    }
}

/// Build the complete 448×420 terrain atlas covering all 16 Apotheosis biomes,
/// foaming wave frames, volcanic vents, and emissive Aether/Crystal terrain.
pub fn compose_apotheosis_terrain_atlas(out: &mut [u8]) -> bool {
    if out.len() != ATLAS_W * ATLAS_H * 4 || !compose_terrain_atlas(out) {
        return false;
    }

    paint_slot(out, SLOT_FLOWER_MEADOW, |x, y| {
        let n = noise24(x, y, 0x101);
        let mut c = lerp_rgb([74, 146, 62], [122, 184, 78], n);
        if noise24(x / 2, y / 2, 0x102) > 226 {
            c = match (x + y) % 3 {
                0 => [246, 214, 84],
                1 => [242, 128, 152],
                _ => [248, 246, 232],
            };
        }
        c
    });

    paint_slot(out, SLOT_DENSE_JUNGLE, |x, y| {
        let n = noise24(x, y, 0x201);
        let canopy = ((x + y * 2) % 9 == 0) || noise24(x / 2, y / 2, 0x202) > 155;
        if canopy {
            lerp_rgb([22, 76, 40], [52, 126, 56], n)
        } else {
            lerp_rgb([16, 54, 34], [38, 86, 46], n)
        }
    });

    paint_slot(out, SLOT_MARSHLAND, |x, y| {
        let n = noise24(x, y, 0x301);
        let puddle = noise24(x / 3, y / 3, 0x302) > 168;
        if puddle {
            lerp_rgb([48, 92, 96], [76, 128, 118], n)
        } else {
            lerp_rgb([66, 98, 62], [108, 118, 74], n)
        }
    });

    paint_slot(out, SLOT_DESERT, |x, y| {
        let n = noise24(x, y, 0x401);
        let ripple = ((x + y / 2 + (n / 48) as usize) % 6) < 2;
        if ripple {
            lerp_rgb([214, 174, 108], [238, 206, 146], n)
        } else {
            lerp_rgb([182, 138, 84], [214, 172, 110], n)
        }
    });

    paint_slot(out, SLOT_FROZEN_LAKE, |x, y| {
        let n = noise24(x, y, 0x501);
        let crack = ((x * 3 + y) % 19 == 0) && noise24(x, y, 0x502) > 140;
        if crack {
            [230, 246, 255]
        } else {
            lerp_rgb([132, 192, 218], [188, 228, 244], n)
        }
    });

    paint_slot(out, SLOT_FOAM_WAVE_A, |x, y| {
        let n = noise24(x, y, 0x601);
        if (y + (x % 4)) % 8 < 2 && n > 90 {
            [222, 242, 248]
        } else {
            lerp_rgb([44, 136, 158], [86, 178, 186], n)
        }
    });

    paint_slot(out, SLOT_FOAM_WAVE_B, |x, y| {
        let n = noise24(x, y, 0x602);
        if (y + 3 + (x % 4)) % 8 < 2 && n > 85 {
            [232, 246, 252]
        } else {
            lerp_rgb([38, 128, 152], [78, 170, 180], n)
        }
    });

    paint_slot(out, SLOT_VOLCANIC_VENT, |x, y| {
        let n = noise24(x, y, 0x701);
        let fissure = (x as i32 - 12).abs() <= 2 && n > 110;
        if fissure {
            lerp_rgb([238, 102, 28], [255, 206, 86], n)
        } else {
            lerp_rgb([46, 36, 38], [84, 58, 52], n)
        }
    });

    paint_slot(out, SLOT_SNOW_GLINT, |x, y| {
        let n = noise24(x, y, 0x801);
        if n > 240 {
            [255, 254, 246]
        } else {
            lerp_rgb([188, 214, 232], [244, 248, 252], n)
        }
    });

    paint_slot(out, SLOT_AETHER_GROVE, |x, y| {
        let n = noise24(x, y, 0x901);
        let vein = noise24(x / 2, y / 2, 0x902) > 205;
        if vein {
            [132, 248, 238]
        } else {
            lerp_rgb([48, 118, 122], [86, 178, 172], n)
        }
    });

    paint_slot(out, SLOT_CRYSTAL_STEPPE, |x, y| {
        let n = noise24(x, y, 0xA01);
        let shard = (x + y) % 7 == 0 && n > 165;
        if shard {
            [218, 206, 255]
        } else {
            lerp_rgb([102, 94, 158], [154, 140, 212], n)
        }
    });

    for family in 0..2 {
        for y in 0..4 {
            for x in 0..4 {
                paint_slot(out, i16::from(world_ground_id(family == 1, x, y)), |u, v| {
                    let i = family * SWATCH_BYTES + ((y * TILE + v) * SWATCH_SIDE + x * TILE + u) * 4;
                    WORLD_ALIGNED_TERRAIN[i..i + 3].try_into().unwrap()
                });
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn world_ground_wrap_and_fallback_gutters_match_original_pigment() {
        let mut atlas = vec![0; ATLAS_W * ATLAS_H * 4];
        assert!(compose_apotheosis_terrain_atlas(&mut atlas));
        for family in 0..2 {
            for y in 0..4 {
                for x in 0..4 {
                    let id = world_ground_id(family == 1, x, y) as usize;
                    assert_eq!(id, usize::from(MEADOW_START) + family * 16 + y * 4 + x);
                    assert_eq!(id, world_ground_id(family == 1, x + 8, y + 12) as usize);
                    let ox = id % ATLAS_COLS * STRIDE;
                    let oy = id / ATLAS_COLS * STRIDE;
                    for py in 0..STRIDE {
                        for px in 0..STRIDE {
                            let sx = x * TILE + px.saturating_sub(PAD).min(TILE - 1);
                            let sy = y * TILE + py.saturating_sub(PAD).min(TILE - 1);
                            let dst = ((oy + py) * ATLAS_W + ox + px) * 4;
                            let src = family * SWATCH_BYTES + (sy * SWATCH_SIDE + sx) * 4;
                            assert_eq!(atlas[dst..dst+4], WORLD_ALIGNED_TERRAIN[src..src+4]);
                        }
                    }
                }
            }
        }
    }
}
