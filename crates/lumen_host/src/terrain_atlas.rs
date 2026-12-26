//! Pixel-authored terrain manufactured into LUMEN's RGBA8 atlas at startup.
//! The scalar integer kernels have no random state, files, or dependencies.

const WIDTH: usize = 448;
const HEIGHT: usize = 420;
const COLUMNS: usize = 16;
const INTERIOR: usize = 24;
const GUTTER: usize = 2;
// 32–40 biome material, 41–43 reactions, 48–57 fauna, 60–61 camp.
pub const FOREST_BASE_ID: i16 = 36;
pub const FOREST_VARIANT_IDS: [i16; 3] = [44, 45, 46];
pub const FOREST_DISPLAY_IDS: [i16; 4] = [
    FOREST_BASE_ID, FOREST_VARIANT_IDS[0], FOREST_VARIANT_IDS[1], FOREST_VARIANT_IDS[2]
];

/// Stable cosmetic choice from the complete world seed and world coordinates.
/// Never use frame-relative cells or renderer timing to choose a material.
fn forest_display_id(seed: u64, x: u32, y: u32) -> i16 {
    let mut n = seed ^ u64::from(x).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ u64::from(y).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    n = (n ^ (n >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    FOREST_DISPLAY_IDS[((n ^ (n >> 31)) >> 62) as usize]
}

/// Only mutate the final render packet, after authoritative surface overlays.
pub(crate) fn apply_forest_display_variants(seed: u64, x: u16, y: u16, cols: u16, ids: &mut [i16]) {
    debug_assert!(cols > 0);
    let width = usize::from(cols);
    for (i,id) in ids.iter_mut().enumerate() {
        if *id == FOREST_BASE_ID {
            *id = forest_display_id(seed, u32::from(x) + (i % width) as u32,
                u32::from(y) + (i / width) as u32);
        }
    }
}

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

// Each variation has separately placed leaf crowns inside the shared edges.
const FOREST_CROWNS: [[(usize,usize,i32);6];4] = [
    [(2,4,2),(11,1,1),(17,7,2),(6,14,1),(20,17,2),(12,20,2)],
    [(4,6,2),(9,8,2),(14,5,1),(7,14,1),(18,14,2),(16,20,2)],
    [(6,6,1),(18,5,2),(12,8,2),(14,13,2),(6,17,2),(19,18,1)],
    [(5,4,1),(4,11,2),(12,7,2),(17,11,1),(11,17,2),(18,19,2)],
];

fn forest_color(x: usize,y: usize,depth: i32,grain: i32,crowns: &[(usize,usize,i32)]) -> Color {
    let mut band = match depth {
        0..=104 => 38,
        105..=135 => 80,
        136..=162 => 119,
        _ => 148,
    };
    for &(ox,oy,span) in crowns {
        let dx = ((x + 24 - ox + 12) % 24) as i32 - 12;
        let dy = ((y + 24 - oy + 12) % 24) as i32 - 12;
        if dy.abs() <= 1 && dx.abs() <= span - i32::from(dy == 1) {
            band += if dy == 1 { -15 } else { 21 };
        }
    }
    blend([27,56,46],[100,137,75],band + (grain - 127) / 23)
}

fn forest_variant(x: usize,y: usize,v: usize) -> Color {
    let edge = x.min(y).min(23-x).min(23-y);
    let base = pixel(Terrain::Forest,x,y);
    if edge < 2 { return base; }
    let seed = [0,183,227,281][v];
    let canopy = field(x,y,6,seed);
    let bed = field(x,y,4,seed+36);
    let larger = field(x,y,8,seed+72);
    let depth = (canopy * 5 + bed * 3 + larger * 2) / 10;
    let shade = forest_color(x,y,depth,i32::from(hash(x,y,seed+67)), &FOREST_CROWNS[v]);
    // Two exact matching pixels, then graded pigment weights in the next two
    // rings. All variants share the original tile's edge and 2 px extrusion.
    blend(base,shade, if edge == 2 { 83 } else if edge == 3 { 171 } else { 255 })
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
            let depth = (field(x,y,6,seed+95) * 5 + field(x,y,4,seed+131) * 3 + soft * 2) / 10;
            forest_color(x,y,depth,grain,&FOREST_CROWNS[0])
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

pub(crate) fn sand_pixel(x: usize, y: usize) -> [u8;3] {
    pixel(Terrain::Sand,x,y)
}

/// Composes the nine semantic terrain cells (32–40) and forest display variants (44–46).
/// Each footprint is a 24×24 tile plus two pixels of nearest-edge extrusion.
/// The caller supplies the packed RGBA 448×420 buffer; all other atlas
/// contents, including the Milestone 1 marker, are left byte-for-byte intact.
pub fn compose_terrain_atlas(rgba: &mut [u8]) -> bool {
    if rgba.len() != WIDTH * HEIGHT * 4 {
        return false;
    }
    let originals = TILES.into_iter().enumerate().map(|(s,t)| (TERRAIN_ATLAS_FIRST_ID as usize+s,t,0));
    let variants = FOREST_VARIANT_IDS.into_iter().enumerate().map(|(s,id)| (id as usize,Terrain::Forest,s+1));
    for (id, terrain, variant) in originals.chain(variants) {
        let ox = (id % COLUMNS) * STRIDE;
        let oy = (id / COLUMNS) * STRIDE;
        for ay in 0..STRIDE {
            let y = ay.saturating_sub(GUTTER).min(INTERIOR - 1);
            for ax in 0..STRIDE {
                let x = ax.saturating_sub(GUTTER).min(INTERIOR - 1);
                let [r, g, b] = if variant == 0 { pixel(terrain, x, y) } else { forest_variant(x,y,variant) };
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
                if (TERRAIN_ATLAS_FIRST_ID..=TERRAIN_ATLAS_LAST_ID).contains(&id) || FOREST_VARIANT_IDS.contains(&id) {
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
        for id in (TERRAIN_ATLAS_FIRST_ID..=TERRAIN_ATLAS_LAST_ID).chain(FOREST_VARIANT_IDS) {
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
    fn forest_variants_break_interior_repeats_but_match_every_edge() {
        let atlas=atlas();
        for (i,variant) in FOREST_VARIANT_IDS.into_iter().enumerate() {
            assert!(variant > crate::surface_overlay::COOLED_STONE_ID && variant < crate::fauna_atlas::FAUNA_ATLAS_FIRST_ID);
            for prior in &FOREST_DISPLAY_IDS[..i+1] {
                let mut diff=0;
                for y in 0..STRIDE {
                    for x in 0..STRIDE {
                        let a=tile_sample(&atlas,variant,x,y);
                        let b=tile_sample(&atlas,*prior,x,y);
                        let edge = x.min(y).min(STRIDE-1-x).min(STRIDE-1-y);
                        if edge < GUTTER+2 { assert_eq!(a,b); }
                        diff+=usize::from(a!=b);
                    }
                }
                assert!(diff>=100,"variant {variant} is not distinct from {prior}");
            }
        }
        let id_for_seed = |seed| (0..64).map(|x|forest_display_id(seed,x,7)).collect::<Vec<_>>();
        assert_ne!(id_for_seed(0),id_for_seed(1<<47));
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
