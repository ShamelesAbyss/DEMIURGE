//! Pixel-authored terrain manufactured into LUMEN's RGBA8 atlas at startup.
//! The scalar integer kernels have no random state, files, or dependencies.

const WIDTH: usize = 448;
const HEIGHT: usize = 420;
const COLUMNS: usize = 16;
const INTERIOR: usize = 24;
const GUTTER: usize = 2;
const STRIDE: usize = INTERIOR + 2 * GUTTER;

pub const TERRAIN_ATLAS_FIRST_ID: i16 = 32;
pub const TERRAIN_ATLAS_LAST_ID: i16 = 40;

#[derive(Clone, Copy)]
enum Terrain {
    DeepWater,
    Shallows,
    Sand,
    Grass,
    Forest,
    Hills,
    Mountain,
    Snow,
    Lava,
}

const TILES: [Terrain; 9] = [
    Terrain::DeepWater,
    Terrain::Shallows,
    Terrain::Sand,
    Terrain::Grass,
    Terrain::Forest,
    Terrain::Hills,
    Terrain::Mountain,
    Terrain::Snow,
    Terrain::Lava,
];

type Color = [u8; 3];

fn hash(x: usize, y: usize, seed: u32) -> u8 {
    let mut n = (x as u32).wrapping_mul(0x9e37_79b9)
        ^ (y as u32).wrapping_mul(0x85eb_ca6b)
        ^ seed.wrapping_mul(0xc2b2_ae35);
    n ^= n >> 16;
    n = n.wrapping_mul(0x7feb_352d);
    n ^= n >> 15;
    n = n.wrapping_mul(0x846c_a68b);
    (n >> 24) as u8
}

pub(crate) fn blend(min: Color, max: Color, t: i32) -> Color {
    let t = t.clamp(0, 255);
    core::array::from_fn(|i| {
        ((i32::from(min[i]) * (255 - t) + i32::from(max[i]) * t + 127) / 255) as u8
    })
}

fn lerp(a: i32, b: i32, t: i32) -> i32 {
    (a * (256 - t) + b * t + 128) / 256
}

/// Periodic interpolated lattice. Divisors 4, 6, 8 all tile exactly in 24px.
pub(crate) fn field(x: usize, y: usize, period: usize, seed: u32) -> i32 {
    let cols = INTERIOR / period;
    let u = x / period;
    let v = y / period;
    let un = (u + 1) % cols;
    let vn = (v + 1) % cols;
    let fade = |k: usize| {
        let t = (k % period * 256 / period) as i32;
        (t * t * (768 - 2 * t) + 32768) / 65536
    };
    let a = lerp(i32::from(hash(u, v, seed)), i32::from(hash(un, v, seed)), fade(x));
    let b = lerp(i32::from(hash(u, vn, seed)), i32::from(hash(un, vn, seed)), fade(x));
    lerp(a, b, fade(y))
}

fn pixel(terrain: Terrain, x: usize, y: usize) -> Color {
    let seed = terrain as u32 + 17;
    let grain = i32::from(hash(x, y, seed));
    let soft = field(x, y, 8, seed + 29);
    let fine = field(x, y, 4, seed + 71);
    let m = (soft * 3 + fine * 2 + grain) / 6;
    match terrain {
        Terrain::DeepWater => {
            let ripple = (y + (x / 4) % 3 + (soft as usize / 54)) % 8;
            let base = blend([9, 20, 43], [29, 63, 104], m);
            if ripple == 0 && fine > 112 {
                blend(base, [71, 120, 173], (fine - 98) / 2)
            } else {
                base
            }
        }
        Terrain::Shallows => {
            let ripple = (y + (x + 2) / 5 + (fine as usize / 42)) % 6;
            let base = blend([16, 83, 107], [78, 185, 175], m);
            if ripple == 0 && soft > 106 {
                blend(base, [151, 221, 193], (soft - 72) / 2)
            } else {
                base
            }
        }
        Terrain::Sand => {
            let dunes = if (x + y + (soft as usize / 35)) % 7 < 2 { 27 } else { 0 };
            let base = blend([123, 83, 59], [234, 193, 132], (m + dunes + 26).min(255));
            if grain > 246 {
                blend(base, [246, 215, 169], 67)
            } else {
                base
            }
        }
        Terrain::Grass => {
            let base = blend([45, 85, 48], [130, 181, 82], m + 27);
            if grain > 225 && soft > 97 {
                blend(base, [174, 199, 112], 87)
            } else if grain < 13 {
                blend(base, [27, 57, 34], 94)
            } else {
                base
            }
        }
        Terrain::Forest => {
            // Three native-value bands for crisp canopy shadows. Short
            // hand-placed branch stamps interrupt the repeating crown shapes.
            let canopy = field(x, y, 6, seed + 95);
            let understory = field(x, y, 4, seed + 131);
            let depth = (canopy * 5 + understory * 3 + soft * 2) / 10;
            let grain = (grain - 127) / 23;
            let mut band = match depth {
                0..=104 => 38,
                105..=135 => 80,
                136..=162 => 119,
                _ => 148,
            };
            // Crowns share the same tile period but are staggered in size and
            // spacing. The irregular three-pixel edge will not form checker rows.
            for (ox, oy, span) in [(2,4,2),(11,1,1),(17,7,2),(6,14,1),(20,17,2),(12,20,2)] {
                let dx = (x + 24 - ox + 12) % 24;
                let dy = (y + 24 - oy + 12) % 24;
                let dx = dx as i32 - 12;
                let dy = dy as i32 - 12;
                if dy.abs() <= 1 && dx.abs() <= span - i32::from(dy == 1) {
                    band += if dy == 1 { -15 } else { 21 };
                }
            }
            blend([27, 56, 46], [100, 137, 75], band + grain)
        }
        Terrain::Hills => {
            let stripe = ((x / 3 + y / 2) as i32 + (soft / 37)) % 5;
            let value = m + if stripe == 0 { 37 } else if stripe == 4 { -29 } else { 0 };
            blend([76, 60, 45], [167, 145, 81], value)
        }
        Terrain::Mountain => {
            let fault = (x + y * 3 + (soft as usize / 26)) % 12;
            let facet = if fault < 3 { 60 } else if fault >= 10 { -43 } else { 0 };
            blend([48, 47, 64], [156, 156, 172], m + facet)
        }
        Terrain::Snow => {
            let shade = if soft < 98 { -30 } else if grain > 234 { 38 } else { 0 };
            blend([149, 178, 200], [238, 246, 244], 84 + m / 2 + shade)
        }
        Terrain::Lava => {
            // Volcanic charcoal pockets remain readable beneath brightly lit seams.
            let cell = field(x, y, 6, seed + 117);
            let seam = (cell - 125).abs();
            if seam < 33 {
                blend([183, 49, 21], [255, 193, 59], 249 - seam * 4 + grain / 8)
            } else if seam < 63 {
                blend([81, 34, 38], [186, 58, 25], 244 - (seam - 33) * 6)
            } else {
                blend([51, 29, 38], [112, 51, 43], m)
            }
        }
    }
}

/// Composes exactly the nine 28×28 footprints of terrain IDs 32–40.
/// Each footprint is a 24×24 tile plus two pixels of nearest-edge extrusion.
/// The caller supplies the packed RGBA 448×420 buffer; all other atlas
/// contents, including the Milestone 1 marker, are left byte-for-byte intact.
pub fn compose_terrain_atlas(rgba: &mut [u8]) -> bool {
    if rgba.len() != WIDTH * HEIGHT * 4 {
        return false;
    }
    for (slot, terrain) in TILES.into_iter().enumerate() {
        let id = TERRAIN_ATLAS_FIRST_ID as usize + slot;
        let ox = (id % COLUMNS) * STRIDE;
        let oy = (id / COLUMNS) * STRIDE;
        for ay in 0..STRIDE {
            let y = ay.saturating_sub(GUTTER).min(INTERIOR - 1);
            for ax in 0..STRIDE {
                let x = ax.saturating_sub(GUTTER).min(INTERIOR - 1);
                let [r, g, b] = pixel(terrain, x, y);
                let p = ((oy + ay) * WIDTH + ox + ax) * 4;
                rgba[p..p + 4].copy_from_slice(&[r, g, b, 255]);
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgba_at(out: &[u8], ax: usize, ay: usize) -> &[u8] {
        let offset = (ay * WIDTH + ax) * 4;
        &out[offset..offset + 4]
    }

    fn tile_sample(out: &[u8], id: i16, x: usize, y: usize) -> &[u8] {
        let id = id as usize;
        rgba_at(out, (id % COLUMNS) * STRIDE + x, (id / COLUMNS) * STRIDE + y)
    }

    fn atlas() -> Vec<u8> {
        let mut out = vec![0; 4 * WIDTH * HEIGHT];
        assert!(compose_terrain_atlas(&mut out));
        out
    }

    #[test]
    fn exact_slots_are_opaque_and_others_untouched() {
        assert_eq!(TILES.len() as i16, TERRAIN_ATLAS_LAST_ID - TERRAIN_ATLAS_FIRST_ID + 1);
        let mut out: Vec<u8> = (0..4 * WIDTH * HEIGHT).map(|i| (i % 251) as u8).collect();
        let initial = out.clone();
        assert!(compose_terrain_atlas(&mut out));
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let id = ((y / STRIDE) * COLUMNS + x / STRIDE) as i16;
                let value = rgba_at(&out, x, y);
                if (TERRAIN_ATLAS_FIRST_ID..=TERRAIN_ATLAS_LAST_ID).contains(&id) {
                    assert_eq!(value[3], 255);
                } else {
                    assert_eq!(value, rgba_at(&initial, x, y));
                }
            }
        }
    }

    #[test]
    fn gutters_match_all_edges_and_corners() {
        let out = atlas();
        for id in TERRAIN_ATLAS_FIRST_ID..=TERRAIN_ATLAS_LAST_ID {
            for y in 0..STRIDE {
                for x in 0..STRIDE {
                    assert_eq!(
                        tile_sample(&out, id, x, y),
                        tile_sample(&out, id, x.clamp(GUTTER, GUTTER + INTERIOR - 1),
                                    y.clamp(GUTTER, GUTTER + INTERIOR - 1))
                    );
                }
            }
        }
    }

    #[test]
    fn repeated_outputs_identical_and_invalid_extent_is_untouched() {
        assert_eq!(atlas(), atlas());
        let mut invalid = vec![123; 4 * WIDTH * HEIGHT - 1];
        assert!(!compose_terrain_atlas(&mut invalid));
        assert!(invalid.iter().all(|x| *x == 123));
    }

    #[test]
    fn nine_palettes_are_textured_and_separate() {
        use std::collections::BTreeSet;

        let out = atlas();
        let mut means = Vec::new();
        for id in TERRAIN_ATLAS_FIRST_ID..=TERRAIN_ATLAS_LAST_ID {
            let mut sum = [0i32; 3];
            let mut colors = BTreeSet::new();
            for y in GUTTER..GUTTER + INTERIOR {
                for x in GUTTER..GUTTER + INTERIOR {
                    let px = tile_sample(&out, id, x, y);
                    colors.insert(px);
                    for channel in 0..3 {
                        sum[channel] += i32::from(px[channel]);
                    }
                }
            }
            assert!(colors.len() >= 32, "tile {id} must not be a flat swatch");
            for channel in &mut sum {
                *channel /= (INTERIOR * INTERIOR) as i32;
            }
            means.push(sum);
        }
        for i in 0..means.len() {
            for j in 0..i {
                let distance = (0..3).map(|k| (means[i][k] - means[j][k]).abs()).sum::<i32>();
                assert!(distance >= 32, "tiles {} and {} too similar: {:?}", i + 32, j + 32, means);
            }
        }
    }
}
