//! Pixel-authored terrain manufactured into LUMEN's RGBA8 atlas at startup.
//! The scalar integer kernels have no random state, files, or dependencies.

const WIDTH: usize = 448;
const HEIGHT: usize = 420;
const COLUMNS: usize = 16;
const INTERIOR: usize = 24;
const GUTTER: usize = 2;
// 32–40 biome material, 41–43 reactions, 48–57 fauna, 60–61 camp.
pub const FOREST_BASE_ID: i16 = 36;
pub const HILLS_BASE_ID: i16 = 37;
pub const HILL_VARIANT_IDS: [i16; 3] = [76, 77, 78];
const HILL_DISPLAY_IDS: [i16; 4] = [HILLS_BASE_ID, HILL_VARIANT_IDS[0], HILL_VARIANT_IDS[1], HILL_VARIANT_IDS[2]];
pub const FOREST_VARIANT_IDS: [i16; 3] = [44, 45, 46];
pub const FOREST_DISPLAY_IDS: [i16; 4] = [
    FOREST_BASE_ID, FOREST_VARIANT_IDS[0], FOREST_VARIANT_IDS[1], FOREST_VARIANT_IDS[2]
];

// 62–69 wet shore, 70–73 sparse forest sapling presentation.
pub const FOREST_SAPLING_IDS: [i16; 4] = [70, 71, 72, 73];

/// Collapse a sapling presentation tile to its exact prior woodland palette.
/// This does not convert display IDs to world-state biome data.
pub const fn forest_canopy_display_id(id: i16) -> i16 {
    if id >= FOREST_SAPLING_IDS[0] && id <= FOREST_SAPLING_IDS[3] {
        FOREST_DISPLAY_IDS[(id - FOREST_SAPLING_IDS[0]) as usize]
    } else {
        id
    }
}

/// Stable cosmetic choice from the complete world seed and world coordinates.
/// Never use frame-relative cells or renderer timing to choose a material.
fn forest_display_id(seed: u64, x: u32, y: u32) -> i16 {
    let mut n = seed ^ u64::from(x).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ u64::from(y).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    n = (n ^ (n >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    let n=n ^ (n >> 31);
    let v=(n >> 62) as usize;
    // A sparse cosmetic plant anchored to an existing, living forest cell.
    // The final render pass has already substituted flood, lava, fire and ash.
    if (n>>24)&7==4 { FOREST_SAPLING_IDS[v] } else { FOREST_DISPLAY_IDS[v] }
}

/// Only mutate the final render packet, after authoritative surface overlays.
pub(crate) fn apply_terrain_display_variants(seed: u64, x: u16, y: u16, cols: u16, ids: &mut [i16]) {
    use crate::surface_overlay::{ASH_ID, ASH_DISPLAY_IDS, FIRE_ID, FIRE_DISPLAY_IDS};
    debug_assert!(cols > 0);
    let width = usize::from(cols);
    for (i,id) in ids.iter_mut().enumerate() {
        if !matches!(*id, FOREST_BASE_ID | HILLS_BASE_ID | ASH_ID | FIRE_ID) { continue; }
        let x = u32::from(x) + (i % width) as u32;
        let y = u32::from(y) + (i / width) as u32;
        if *id == FOREST_BASE_ID {
            *id = forest_display_id(seed,x,y);
        } else if *id == FIRE_ID {
            let salt = (seed as u32) ^ ((seed >> 32) as u32).rotate_left(17) ^ 0x99c2_b4ef;
            *id = FIRE_DISPLAY_IDS[usize::from(hash(x as usize,y as usize,salt) >> 6)];
        } else if *id == ASH_ID {
            let salt = (seed as u32) ^ ((seed >> 32) as u32).rotate_left(13) ^ 0x87d1_c4e3;
            *id = ASH_DISPLAY_IDS[usize::from(hash(x as usize,y as usize,salt) >> 6)];
        } else {
            let salt = (seed as u32) ^ (seed >> 32) as u32 ^ 0x800d_b11a;
            *id = HILL_DISPLAY_IDS[usize::from(hash(x as usize,y as usize,salt) >> 6)];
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

/// Wide open sward with low-contrast sedge tufts, not dark canopy stamps.
fn meadow(x: usize, y: usize, soft: i32, fine: i32, grain: i32) -> Color {
    let n = (soft * 3 + fine * 2) / 5;
    let steps = match n { 0..=96 => 101, 97..=135 => 124, 136..=164 => 145, _ => 165 };
    let relief = steps + (grain - 127) / 11;
    let base = blend([61, 100, 53], [136, 180, 86], relief);
    // Sparse asymmetrical blades; no luminous flower dots that compete with
    // small moving wildlife or tactical markers.
    for (ox, oy, tilt) in [(4,7,-1),(16,5,1),(10,14,-1),(19,16,1),(6,21,1)] {
        let dx=x as i32-ox;
        let dy=y as i32-oy;
        if dy==0 && (-1..=1).contains(&dx) {
            return blend(base,[43,76,45],78);
        }
        if (dx==0 && dy==-1) || (dx==tilt && dy==-2) || (dx==-tilt && dy==-1) {
            return blend(base,[167,192,107],92);
        }
    }
    base
}

/// Broken rounded crests and lee slopes distinguish hills from level sand.
/// This is startup pigment only, not elevation, geometry, or movement rules.
fn rolling_hills(x: usize, y: usize, seed: u32, grain: i32) -> Color {
    let height = |u,v| (field(u,v,8,seed+121)*3+field(u,v,6,seed+170)*2)/5;
    let h=height(x,y);
    let advance=height((x+1)%24,(y+23)%24)-h;
    let broad=match h { 0..=96 => 72, 97..=128 => 94, 129..=156 => 127, _ => 148 };
    let base=blend([88,71,46],[177,153,97],broad+(advance*3).clamp(-24,24)+(grain-127)/13);
    // Neither crest runs across a tile border. A one-pixel lit stroke sits
    // above a darker lower edge, at two distinct rhythms and orientations.
    let crest_y=match x {
        2..=9 => 7-(x.abs_diff(5)/2),
        14..=21 => 16+(x.abs_diff(18)/2),
        _ => 99,
    };
    if y==crest_y && (x!=8 && x!=19) {
        blend(base,[175,150,94],72)
    } else if y==crest_y+1 && (x!=2 && x!=21) {
        blend(base,[69,54,40],70)
    } else {
        base
    }
}

/// Wind-cut terraces vary the direction and shape of each ridge while sharing
/// the old hill tile's perimeter. They are pigment, not terrain heights or rules.
fn highland_variant(x: usize, y: usize, k: usize) -> Color {
    let base = pixel(Terrain::Hills,x,y);
    let edge = x.min(y).min(INTERIOR - 1 - x).min(INTERIOR - 1 - y);
    if edge < 2 { return base; }
    let x = x as i32;
    let y = y as i32;
    let dx = x - [11,13,11][k];
    let dy = y - [11,10,13][k];
    // Asymmetrical convex terraces: hill angle, slope and a short lee face.
    let contour = dy + [dx/3,-dx/3,dx/5][k] + dx*dx / [18,23,15][k];
    let width = [8,9,8][k] - (dy.abs()/4);
    let facet: i32 = if dx.abs() > width { 0 } else {
        match contour {
            -4..=-3 => 23,
            -2..=0 => 35,
            1 => 12,
            2..=4 => -25,
            5..=6 => -11,
            _ => 0,
        }
    };
    let grain = (i32::from(hash(x as usize,y as usize,183 + k as u32*41))-128)/24;
    let pigment = if facet >= 0 {
        blend(base,[199,174,113],facet*4)
    } else {
        blend(base,[75,63,49],-facet*5)
    };
    let pigment = pigment.map(|c| (i32::from(c)+grain).clamp(0,255) as u8);
    blend(base,pigment,if edge == 2 { 78 } else if edge == 3 { 166 } else { 255 })
}

/// Original DEMIURGE coastal materials, authored as 24 px periodic kernels.
/// The base pigments stay quiet when a large world area repeats them.
fn coastal_deep(x: usize, y: usize, grain: i32) -> Color {
    let broad=field(x,y,8,821);
    let shear=field((x+y/3)%24,y,6,877);
    let paint=blend([13,33,61],[34,66,104],(2*broad+shear)/3+(grain-128)/22);
    // Broken wave ribbons, naturally ending without high-contrast cyan dots.
    let run=(y+((field(x,0,8,151)+28)/60) as usize+2*(x/12))%8;
    if run == 2 && shear > 126 {
        blend(paint,[64,113,144],(shear-122)/2)
    } else { paint }
}

fn coastal_shallow(x: usize, y: usize, grain: i32) -> Color {
    const CELLS: [(i32,i32);7] = [(2,3),(10,1),(18,5),(5,12),(14,13),(21,16),(8,21)];
    let (mut first,mut second)=(i32::MAX,i32::MAX);
    for (cx,cy) in CELLS {
        let dx=(x as i32-cx+12).rem_euclid(24)-12;
        let dy=(y as i32-cy+12).rem_euclid(24)-12;
        let d=dx*dx+dy*dy;
        if d<first { second=first; first=d; }
        else if d<second { second=d; }
    }
    let tide=field(x,y,8,915);
    let sediment=field(x,y,6,992);
    let paint=blend([28,107,120],[81,166,150],(2*tide+sediment)/3+(grain-128)/20);
    let delta=second-first;
    // A broken refracted seam revealing the bottom, not surface foam.
    if delta<=5 && tide>103 {
        blend(paint,[154,208,171],(61-5*delta+(tide-103)/4).min(83))
    } else if delta<=13 {
        blend(paint,[124,189,166],(14-delta)*3)
    } else { paint }
}

fn coastal_sand(x: usize,y: usize,grain: i32) -> Color {
    let broad=field(x,y,8,1033);
    let grit=field(x,y,4,1123);
    let wash=blend([152,113,77],[222,180,121],(3*broad+grit)/4+(grain-128)/19+32);
    let dune = (x+2*y+((field(x,y,6,1109)+40)/60) as usize)%12;
    if dune < 2 && grit > 114 {
        blend(wash,[233,194,137],(grit-98)/2)
    } else if dune == 3 && grit > 161 {
        blend(wash,[120,83,60],48)
    } else if grain > 248 && broad > 120 {
        blend(wash,[244,215,165],59)
    } else { wash }
}

fn pixel(terrain: Terrain, x: usize, y: usize) -> Color {
    let seed = terrain as u32 + 17;
    let grain = i32::from(hash(x, y, seed));
    let soft = field(x, y, 8, seed + 29);
    let fine = field(x, y, 4, seed + 71);
    let m = (soft * 3 + fine * 2 + grain) / 6;
    match terrain {
        Terrain::DeepWater => coastal_deep(x,y,grain),
        Terrain::Shallows => coastal_shallow(x,y,grain),
        Terrain::Sand => coastal_sand(x,y,grain),
        Terrain::Grass => meadow(x,y,soft,fine,grain),
        Terrain::Forest => {
            let depth = (field(x,y,6,seed+95) * 5 + field(x,y,4,seed+131) * 3 + soft * 2) / 10;
            forest_color(x,y,depth,grain,&FOREST_CROWNS[0])
        }
        Terrain::Hills => rolling_hills(x,y,seed,grain),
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

/// Hand-placed needle and trunk silhouettes on a matching forest interior.
/// No sprite entity is spawned; the artwork is printed into the terrain layer
/// so live creatures remain in front of it. All dots preserve original texels.
fn forest_sapling(x: usize, y: usize, variant: usize) -> Color {
    const NEEDLES: [&[u8; 9]; 11] = [
        b"....L....",
        b"...LLM...",
        b"...LMM...",
        b"..LLMMD..",
        b"..LMMMD..",
        b".LLMMDMD.",
        b".LLMMMDD.",
        b"LLMMDDDDD",
        b".MMDDDDD.",
        b"...TT....",
        b"..SSSSS..",
    ];
    let base=if variant==0 { pixel(Terrain::Forest,x,y) } else { forest_variant(x,y,variant) };
    let left=[7,4,10,7][variant];
    let top=[5,7,6,9][variant];
    if !(left..left+9).contains(&x) || !(top..top+11).contains(&y) { return base; }
    let local_x=x-left;
    let stamp=NEEDLES[y-top][if variant%2==1 { 8-local_x } else { local_x }];
    match stamp {
        b'L'=>blend(base,[129,160,90],169),
        b'M'=>blend(base,[75,112,61],173),
        b'D'=>blend(base,[25,61,43],175),
        b'T'=>blend(base,[111,84,57],181),
        b'S'=>blend(base,[17,32,24],120),
        _=>base,
    }
}

pub(crate) fn sand_pixel(x: usize, y: usize) -> [u8;3] {
    pixel(Terrain::Sand,x,y)
}

/// Composes biome terrain, forest and sapling variations, and hill terraces.
/// Each footprint is a 24×24 tile plus two pixels of nearest-edge extrusion.
/// The caller supplies the packed RGBA 448×420 buffer; all other atlas
/// contents, including the Milestone 1 marker, are left byte-for-byte intact.
pub fn compose_terrain_atlas(rgba: &mut [u8]) -> bool {
    if rgba.len() != WIDTH * HEIGHT * 4 {
        return false;
    }
    let originals = TILES.into_iter().enumerate().map(|(s,t)| (TERRAIN_ATLAS_FIRST_ID as usize+s,t,0,false));
    let variants = FOREST_VARIANT_IDS.into_iter().enumerate().map(|(s,id)| (id as usize,Terrain::Forest,s+1,false));
    let saplings = FOREST_SAPLING_IDS.into_iter().enumerate().map(|(s,id)| (id as usize,Terrain::Forest,s,true));
    let terraces = HILL_VARIANT_IDS.into_iter().enumerate().map(|(s,id)| (id as usize,Terrain::Hills,s+1,false));
    for (id, terrain, variant, sapling) in originals.chain(variants).chain(saplings).chain(terraces) {
        let ox = (id % COLUMNS) * STRIDE;
        let oy = (id / COLUMNS) * STRIDE;
        for ay in 0..STRIDE {
            let y = ay.saturating_sub(GUTTER).min(INTERIOR - 1);
            for ax in 0..STRIDE {
                let x = ax.saturating_sub(GUTTER).min(INTERIOR - 1);
                let [r, g, b] = if sapling { forest_sapling(x,y,variant) }
                    else if variant == 0 { pixel(terrain,x,y) }
                    else if matches!(terrain,Terrain::Hills) { highland_variant(x,y,variant-1) }
                    else { forest_variant(x,y,variant) };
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
    fn coastal_palette_reads_depth_and_retains_calm_periodic_wrap_edges() {
        let atlas=atlas();
        let average=|id,channel| ->usize {
            (2..26).flat_map(|y|(2..26).map(move |x|(x,y)))
                .map(|(x,y)|usize::from(tile_sample(&atlas,id,x,y)[channel])).sum::<usize>()/576
        };
        assert!(average(33,1) > average(32,1)+48);
        assert!(average(33,2) > average(32,2)+21);
        assert!(average(34,0) > average(34,2)+65);
        for id in 32..=34 {
            let delta=|a:&[u8],b:&[u8]| ->u32 {
                (0..3).map(|c|u32::from(a[c].abs_diff(b[c]))).sum()
            };
            let ax=(2..26).map(|y|delta(tile_sample(&atlas,id,2,y),tile_sample(&atlas,id,25,y))).sum::<u32>();
            let ay=(2..26).map(|x|delta(tile_sample(&atlas,id,x,2),tile_sample(&atlas,id,x,25))).sum::<u32>();
            assert!(ax<24*20 && ay<24*20, "visible wrap jump for {id}: {ax}, {ay}");
        }
    }

    #[test]
    fn hill_terraces_match_original_edges_and_are_distinct_and_camera_stable() {
        let atlas = atlas();
        for (i, id) in HILL_VARIANT_IDS.into_iter().enumerate() {
            let mut differs = 0;
            for y in 0..STRIDE {
                for x in 0..STRIDE {
                    let edge = x.min(y).min(STRIDE - 1 - x).min(STRIDE - 1 - y);
                    let tile = tile_sample(&atlas,id,x,y);
                    let raw = tile_sample(&atlas,HILLS_BASE_ID,x,y);
                    if edge < GUTTER + 2 { assert_eq!(tile,raw); }
                    differs += usize::from(tile != raw);
                }
            }
            assert!(differs > 90, "terrace {i} is a meaningful interior variant");
        }
        let mut a = [HILLS_BASE_ID; 12*8];
        let mut b = [HILLS_BASE_ID; 10*5];
        apply_terrain_display_variants(4507,124,118,12,&mut a);
        apply_terrain_display_variants(4507,126,120,10,&mut b);
        for row in 0..5 {
            assert_eq!(a[(row+2)*12+2..(row+3)*12],b[row*10..(row+1)*10]);
        }
        for id in HILL_DISPLAY_IDS { assert!(a.contains(&id)); }
        let mut unaffected = [32,33,34,35,38,39,40,43,62,69];
        let old = unaffected;
        apply_terrain_display_variants(4507,124,118,12,&mut unaffected);
        assert_eq!(unaffected,old);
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
                if (TERRAIN_ATLAS_FIRST_ID..=TERRAIN_ATLAS_LAST_ID).contains(&id) || FOREST_VARIANT_IDS.contains(&id) || FOREST_SAPLING_IDS.contains(&id) || HILL_VARIANT_IDS.contains(&id) {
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
        for id in (TERRAIN_ATLAS_FIRST_ID..=TERRAIN_ATLAS_LAST_ID).chain(FOREST_VARIANT_IDS).chain(FOREST_SAPLING_IDS).chain(HILL_VARIANT_IDS) {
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
    fn saplings_are_sparse_world_locked_art_on_paired_canopy() {
        let atlas=atlas();
        for (i,id) in FOREST_SAPLING_IDS.into_iter().enumerate() {
            assert!(id>crate::shoreline_atlas::SHORE_ATLAS_LAST_ID);
            assert_eq!(forest_canopy_display_id(id),FOREST_DISPLAY_IDS[i]);
            let mut changed=0;
            for y in 0..STRIDE {
                for x in 0..STRIDE {
                    let a=tile_sample(&atlas,id,x,y);
                    let b=tile_sample(&atlas,FOREST_DISPLAY_IDS[i],x,y);
                    if x.min(y).min(STRIDE-1-x).min(STRIDE-1-y)<GUTTER+3 { assert_eq!(a,b); }
                    changed+=usize::from(a!=b);
                }
            }
            assert!((30..85).contains(&changed));
        }
        let sparse=(0..1024).filter(|&x|FOREST_SAPLING_IDS.contains(&forest_display_id(4507,x,47))).count();
        assert!((85..181).contains(&sparse));
        let mut scene=[32,33,35,36,37,40,41,42,43];
        apply_terrain_display_variants(4507,26,42,9,&mut scene);
        assert_eq!([scene[0],scene[1],scene[2],scene[5],scene[8]], [32,33,35,40,43]);
        assert!(HILL_DISPLAY_IDS.contains(&scene[4]));
        assert!(FOREST_DISPLAY_IDS.contains(&forest_canopy_display_id(scene[3])));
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
    fn native_meadow_remains_brighter_than_forest_without_looking_like_ridges() {
        let image=atlas();
        let component_avg=|id:i16,component:usize| {
            (2..26).flat_map(|y|(2..26).map(move|x|(x,y)))
                .map(|(x,y)|u32::from(tile_sample(&image,id,x,y)[component])).sum::<u32>()/576
        };
        assert!(component_avg(35,1)>component_avg(36,1)+25);
        assert!(component_avg(35,1)>component_avg(35,0)+32);
        assert!(component_avg(37,0)>component_avg(37,1)+12);
        assert!(component_avg(35,2)>component_avg(36,2));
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

#[cfg(test)]
#[test]
fn ash_variants_are_world_anchored_and_preserve_other_reactions() {
    use crate::surface_overlay::{ASH_ID, ASH_DISPLAY_IDS, FIRE_ID, COOLED_STONE_ID};
    let mut wide = [ASH_ID; 64];
    apply_terrain_display_variants(4507, 250, 210, 8, &mut wide);
    for id in ASH_DISPLAY_IDS { assert!(wide.contains(&id)); }
    let mut narrow = [ASH_ID; 16];
    apply_terrain_display_variants(4507, 253, 212, 4, &mut narrow);
    for y in 0..4 { assert_eq!(&narrow[y*4..y*4+4], &wide[(y+2)*8+3..(y+2)*8+7]); }
    let mut control = [FIRE_ID, COOLED_STONE_ID, 40, 35];
    apply_terrain_display_variants(4507,250,210,4,&mut control);
    assert!(crate::surface_overlay::FIRE_DISPLAY_IDS.contains(&control[0]));
    assert_eq!(&control[1..], &[COOLED_STONE_ID, 40, 35]);
}

#[cfg(test)]
#[test]
fn active_fire_variants_are_world_anchored() {
    use crate::surface_overlay::{FIRE_ID, FIRE_DISPLAY_IDS};
    let mut all = [FIRE_ID; 64];
    apply_terrain_display_variants(4507, 250, 210, 8, &mut all);
    for id in FIRE_DISPLAY_IDS { assert!(all.contains(&id)); }
    let mut crop = [FIRE_ID; 16];
    apply_terrain_display_variants(4507, 253, 212, 4, &mut crop);
    for y in 0..4 { assert_eq!(&crop[y*4..y*4+4], &all[(y+2)*8+3..(y+2)*8+7]); }
}
