//! Pixel-authored terrain manufactured into LUMEN's RGBA8 atlas at startup.
//! The scalar integer kernels have no random state, files, or dependencies.

const WIDTH: usize = 448;
const HEIGHT: usize = 420;
const COLUMNS: usize = 16;
const INTERIOR: usize = 24;
const GUTTER: usize = 2;
// 32–40 biome material, 41–43 reactions, 48–57 fauna, 60–61 camp.
const GRASS_BASE_ID: i16 = 35;
const SNOW_BASE_ID: i16 = 39;
// Below AION's 144–191 full-bright range; display only.
const SNOW_DISPLAY_IDS: [i16; 3] = [107, 108, 109];
// Decorative meadow pigments, not additional simulation terrain.
pub(crate) const MEADOW_DISPLAY_IDS: [i16; 3] = [104, 105, 106];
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

fn meadow_display_id(seed: u64, x: usize, y: usize) -> i16 {
    let salt = seed as u32 ^ ((seed >> 32) as u32).rotate_left(11) ^ 0xe1a5_bd6e;
    // Interpolate a six-cell lattice: neighboring accents can form loose patches,
    // with neither camera-relative variation nor hard grid-aligned clumps.
    let (gx, gy) = (x / 6, y / 6);
    let (fx, fy) = (x % 6, y % 6);
    let low = usize::from(hash(gx,gy,salt)) * (6-fx) + usize::from(hash(gx+1,gy,salt)) * fx;
    let high = usize::from(hash(gx,gy+1,salt)) * (6-fx) + usize::from(hash(gx+1,gy+1,salt)) * fx;
    if (low * (6-fy) + high * fy) / 36 < 145 { return GRASS_BASE_ID; }
    MEADOW_DISPLAY_IDS[usize::from(hash(x,y,salt ^ 0x563f_441b)) % MEADOW_DISPLAY_IDS.len()]
}

/// Only mutate the final render packet, after authoritative surface overlays.
pub(crate) fn apply_terrain_display_variants(seed: u64, x: u16, y: u16, cols: u16, ids: &mut [i16]) {
    use crate::surface_overlay::{ASH_ID, ASH_DISPLAY_IDS, FIRE_ID, FIRE_DISPLAY_IDS};
    debug_assert!(cols > 0);
    let width = usize::from(cols);
    for (i,id) in ids.iter_mut().enumerate() {
        if !matches!(*id, GRASS_BASE_ID | FOREST_BASE_ID | HILLS_BASE_ID | SNOW_BASE_ID | ASH_ID | FIRE_ID) { continue; }
        let x = u32::from(x) + (i % width) as u32;
        let y = u32::from(y) + (i / width) as u32;
        if *id == FOREST_BASE_ID {
            *id = forest_display_id(seed,x,y);
        } else if *id == GRASS_BASE_ID {
            *id = meadow_display_id(seed,x as usize,y as usize);
        } else if *id == SNOW_BASE_ID {
            let salt = (seed as u32) ^ ((seed >> 32) as u32).rotate_left(9) ^ 0x54a3_1e97;
            let choice = usize::from(hash(x as usize, y as usize, salt) >> 6);
            if choice > 0 {
                *id = SNOW_DISPLAY_IDS[choice - 1];
            }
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

// Three overlapping crown masses are large enough to read at compact
// camera scale. The north-west edges catch light; foliage and notches never
// introduce new world geometry. Coordinates wrap on the startup texture.
const FOREST_CROWNS: [[(usize,usize,i32);3];4] = [
    [(6,6,5),(13,16,7),(18,7,5)],
    [(6,8,5),(16,15,6),(19,5,4)],
    [(6,16,6),(14,7,5),(18,18,4)],
    [(7,6,5),(16,10,6),(9,18,5)],
];

fn forest_color(x: usize,y: usize,depth: i32,grain: i32,crowns: &[(usize,usize,i32)]) -> Color {
    let soil=blend([32,65,54],[67,108,76],depth+(grain-127)/24);
    let crisp=field(x,y,4,1207);
    let (mut best,mut light)=(i32::MIN,0);
    for &(cx,cy,r) in crowns {
        let dx=((x+24-cx+12)%24) as i32-12;
        let dy=((y+24-cy+12)%24) as i32-12;
        let margin=r*r-dx*dx-dy*dy+(crisp-119)/10;
        if margin>best {
            best=margin;
            light=-(dx+2*dy);
        }
    }
    let crown = if best < -7 { soil }
        else if best < 2 { blend(soil,[28,70,53],75) }
        else {
            let tree=blend([30,80,57],[92,139,84],98+light*6+best/4+(crisp-114)/8);
            if best<9 && light>4 { blend(tree,[117,154,91],53) } else { tree }
        };
    // Quiet, still leafy edge fill: don't let the same bright crown shape
    // recur on every shared perimeter. Never replace the exact seam strips.
    let edge=x.min(y).min(23-x).min(23-y);
    let litter=field(x,y,8,1553);
    let understory=blend([44,88,59],[65,118,75],(litter+depth)/2);
    blend(understory,crown,[112,133,164,204,237,255][edge.min(5)])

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

/// Open meadow: the upper blade color and lee pockets distinguish fine
/// grasses from the forest's overlapping canopy islands.
fn meadow_wash(x: usize, y: usize, soft: i32, grain: i32) -> Color {
    let sun=field(x,y,6,1249);
    let wind=field(x,y,8,1291);
    blend([73,116,58],[155,183,88],136+((2*sun+wind+soft)/4-128)/3+(grain-127)/21)
}

fn meadow(x: usize, y: usize, soft: i32, fine: i32, grain: i32) -> Color {
    let wash=meadow_wash(x,y,soft,grain);
    for (cx,cy,lean) in [(5,6,-1),(17,14,1),(9,20,1)] {
        let dx=x as i32-cx;
        let dy=y as i32-cy;
        if dy==0 && dx.abs()<2 {return blend(wash,[64,97,51],100);}
        if (dx==0 && dy==-1) || (dx==lean && dy==-2) {
            return blend(wash,[193,202,119],46+(fine-128)/8);
        }
    }
    wash
}

/// Move the tuft silhouettes inside the same meadow wash. Preserve the two
/// source edge rings and keep differences subtle enough for adjacent terrain.
fn meadow_variant(x: usize, y: usize, k: usize) -> Color {
    let base = pixel(Terrain::Grass,x,y);
    if x.min(y).min(23-x).min(23-y) < 2 { return base; }
    let seed = Terrain::Grass as u32 + 17;
    let wash = meadow_wash(x,y,field(x,y,8,seed+29),i32::from(hash(x,y,seed)));
    let (px,py)=(x as i32,y as i32);
    let (dx,dy)=(px-[9,15,12][k],py-[14,10,16][k]);
    let skirt = (88-3*dx*dx/2-2*dy*dy).max(0);
    let edge = x.min(y).min(23-x).min(23-y);
    let strength = skirt.min((edge as i32-1)*13);
    let color = blend(wash,[[159,168,92],[82,130,82],[146,170,104]][k],strength);
    let stems=[[(7,11,1),(13,17,-1),(19,8,1)],[(7,17,-1),(16,9,-1),(19,19,1)],[(5,10,1),(11,13,1),(17,18,-1)]];
    for (cx,cy,lean) in stems[k] {
        let (dx,dy)=(px-cx,py-cy);
        if dy==0 && dx.abs()<2 {return blend(color,[64,97,51],88);}
        if (dx==0 && dy==-1) || (dx==lean && dy==-2) {return blend(color,[192,194,108],64);}
    }
    color
}

/// Warm sunlit shoulders fall away into cooler, muted ochre lee slopes.
/// Broad contours stay asymmetrical; no long repetitive chains of strokes.
fn rolling_hills(x: usize, y: usize, seed: u32, grain: i32) -> Color {
    let height=|u,v| (field(u,v,8,seed+347)*3+field(u,v,6,seed+399)*2)/5;
    let h=height(x,y);
    let light=(height((x+1)%24,(y+23)%24)-h)*3;
    let elevation=(h/12)*12;
    let paint=blend([101,91,66],[189,160,95],elevation+light.clamp(-43,49)+(grain-127)/19);
    if h>145 && light>24 {
        blend(paint,[194,170,107],(light-17).min(82))
    } else if light < -28 {
        blend(paint,[99,98,84],(-light-15).min(77))
    } else { paint }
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
    // Break the cellular highlight lattice into long, low crests. Everything
    // is toroidal at 24 px; this is pigment, not fluid direction or animation.
    let tide = field(x,y,8,915);
    let bed = field(x,y,12,992);
    let wash = blend([35,109,123],[77,165,148],
        (tide+bed*3)/4 + 22 + (grain-128)/38);
    let flow = field(x,0,8,1272);
    let drift = flow/8 - 16;
    let arc = (y as i32*8 + drift - 11).rem_euclid(96);
    let distance = arc.min(96-arc);
    let gaps = field(x,y,6,1307);
    let crest = ((18-distance).max(0) * (gaps-78).max(0) / 53).min(46);
    let trough = ((20-(distance-25).abs()).max(0) * (156-bed).max(0) / 115).min(22);
    let paint = blend(wash,[29,104,122],trough);
    blend(paint,[139,199,172],crest)
}

pub(crate) fn shelf_pigment(x: usize, y: usize, openness: i32) -> Color {
    blend(pixel(Terrain::Shallows,x,y), pixel(Terrain::DeepWater,x,y), openness)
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

// Toroidal distance keeps sloping marks continuous when a terrain tile repeats.
fn terrain_wrap(value: usize, origin: i32) -> i32 {
    (value as i32 - origin + 12).rem_euclid(24) - 12
}

fn slate_ridge(x: usize, y: usize) -> Color {
    // A single open fault, not the old six equally bright pinpoints.
    // The rock's underlying periodic wash shows through the outer edge.
    let wash = field(x, y, 8, 0x8837);
    let grit = field(x, y, 4, 0x91b2);
    let mut rock = blend([37,45,57], [84,96,107], (wash*3+grit)/4);
    let edges = x.min(y).min(INTERIOR-1-x).min(INTERIOR-1-y) as i32;
    let (xx, yy) = (x as i32, y as i32);
    // The escarpment doglegs, with an open ravine cutting off its toe.
    let spine = if yy < 11 { 17 - yy/2 } else { 21 - yy*3/4 };
    let d = xx-spine;
    let run = (yy-3).min(21-yy).max(0);
    let shoulder = if d < 0 { 8 } else { 5 };
    let width = (shoulder-d.abs()).max(0);
    let silhouette = (run*38).min(width*43).min(edges*32);
    let facet = if d < -2 {
        let strata = (yy+xx*3/2 + (wash-100)/32).rem_euclid(9);
        let cut = if strata==1 || strata==2 { 31 } else { 0 };
        blend([74,91,107], [135,159,162], 161-cut+(wash-128)/3)
    } else if d <= 0 {
        blend([114,136,146], [185,196,187], 176+(grit-128)/4)
    } else {
        blend([28,35,50], [62,79,95], (wash+grit)/4)
    };
    rock=blend(rock,facet,silhouette);
    // Fine broken scree in the lee, never an isolated bright summit.
    if d>3 && run>1 && grit>181 {
        rock=blend(rock,[109,119,110],(grit-181).min(48)*edges.min(3)/3);
    }
    rock
}

fn wind_snow(x: usize,y: usize) -> Color {
    // Cut the periodic field through quiet facets rather than a bright line.
    let (x,y) = ((x + 1) % INTERIOR,(y + 20) % INTERIOR);
    let powder = field(x,y,8,0xa073);
    let granular = field(x,y,4,0xa35e);
    // Soft blue drift troughs and ivory crests, elongated across the wind.
    // Modulated phase has 24px period on both axes.
    let curl = [0,0,1,1,2,2,2,1,1,0,-1,-1,-2,-2,-2,-1,-1,0,0,1,1,1,0,0];
    let line = (y as i32 + curl[x] + (powder-126)/48).rem_euclid(8);
    let lift = match line { 0=>37,1=>27,2=>14,6=>-34,7=>-22,_=>0 };
    let white = 114 + powder/4 + granular/5 + lift;
    let base = blend([130,166,188],[250,246,233],white);
    if granular > 205 && line==1 { blend(base,[255,252,236],48) } else { base }
}

/// Ice shelves, wind-carved bowls and slate protrusions interrupt the base
/// drift without an extra draw or a change to the snow biome. Feather all
/// three shapes into the exact original two-pixel seam rings.
fn snow_drift(x: usize, y: usize, variant: usize) -> Color {
    let base = wind_snow(x, y);
    let edge = x.min(y).min(INTERIOR - 1 - x).min(INTERIOR - 1 - y);
    if edge < 2 {
        return base;
    }
    let (dx, dy) = (x as i32 - [11, 11, 13][variant], y as i32 - [12, 13, 11][variant]);
    let grain = field(x, y, 4, 0x7855 + variant as u32 * 37);
    let (color, weight) = match variant {
        0 => {
            // A broad crescent with a shaded lee and an illuminated lip.
            let d = dy + dx * dx / 13 - dx / 5;
            let taper = (10 - dx.abs()).max(0) * 19;
            match d {
                -3..=-1 => ([248, 247, 229], taper / 2),
                0..=1 => ([108, 155, 185], taper * 4 / 5),
                2..=4 => ([139, 178, 201], taper / 2),
                _ => (base, 0),
            }
        }
        1 => {
            // Shallow exposed blue ice under the shelter of a snowbank.
            let cross = dy + dx / 4;
            let valley = (142 - 2 * dx * dx - 8 * cross * cross + (grain - 128) / 4).max(0);
            let glass = blend([88, 141, 169], [155, 204, 220], 90 + grain / 2);
            (glass, valley)
        }
        _ => {
            // A slender dark ridge interrupted by two snow-covered shoulders.
            let cross = dx + dy / 2;
            let profile = (6 - cross.abs()).max(0) * (8 - dy.abs()).max(0);
            let tone = if cross < -1 { [121, 149, 158] } else { [69, 92, 116] };
            (tone, (profile * 4 + (grain - 128) / 6).clamp(0, 180))
        }
    };
    let blend_gate = [0, 0, 45, 98, 157, 255][edge.min(5)];
    let offset = [(3, 0), (4, 2), (0, 4)][variant];
    let base = blend(
        base,
        wind_snow((x + offset.0) % INTERIOR, (y + offset.1) % INTERIOR),
        blend_gate * 3 / 4,
    );
    blend(base, color, weight.min(blend_gate))
}

fn ember_plates(x: usize,y: usize) -> Color {
    // Cut the periodic field through quiet facets rather than a bright line.
    let (x,y) = ((x + 4) % INTERIOR,(y + 20) % INTERIOR);
    let glare = field(x,y,6,0xf814);
    let grit = field(x,y,4,0xf028);
    let plates = [(2,3,31),(10,2,80),(20,5,49),(5,11,95),(14,11,36),(21,14,122),
                  (0,20,62),(9,19,121),(16,22,67)];
    let (mut closest,mut next,mut tone)=(i32::MAX,i32::MAX,0);
    for (px,py,shade) in plates {
        let dx = terrain_wrap(x,px);
        let dy = terrain_wrap(y,py);
        let distance = 3*dx*dx + 3*dy*dy + dx*dy;
        if distance < closest { next=closest; closest=distance; tone=shade; }
        else if distance < next { next=distance; }
    }
    let seam = next-closest;
    match seam {
        0..=8 => blend([191,64,28],[255,198,92],130+glare/3),
        9..=23 => blend([95,39,42],[211,91,43],(23-seam)*9+glare/4),
        24..=43 => blend([53,31,39],[111,48,45],(43-seam)*5+grit/5),
        _ => blend([28,24,34],[81,49,49],tone+grit/4),
    }
}

fn pixel(terrain: Terrain, x: usize, y: usize) -> Color {
    let seed = terrain as u32 + 17;
    let grain = i32::from(hash(x, y, seed));
    let soft = field(x, y, 8, seed + 29);
    let fine = field(x, y, 4, seed + 71);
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
        Terrain::Mountain => slate_ridge(x,y),
        Terrain::Snow => wind_snow(x,y),
        Terrain::Lava => ember_plates(x,y),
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
    let meadows = MEADOW_DISPLAY_IDS.into_iter().enumerate().map(|(s,id)| (id as usize,Terrain::Grass,s+1,false));
    let snow = SNOW_DISPLAY_IDS.into_iter().enumerate().map(|(s,id)| (id as usize,Terrain::Snow,s+1,false));
    for (id, terrain, variant, sapling) in originals.chain(variants).chain(saplings).chain(terraces).chain(meadows).chain(snow) {
        let ox = (id % COLUMNS) * STRIDE;
        let oy = (id / COLUMNS) * STRIDE;
        for ay in 0..STRIDE {
            let y = ay.saturating_sub(GUTTER).min(INTERIOR - 1);
            for ax in 0..STRIDE {
                let x = ax.saturating_sub(GUTTER).min(INTERIOR - 1);
                let [r, g, b] = if sapling { forest_sapling(x,y,variant) }
                    else if variant == 0 { pixel(terrain,x,y) }
                    else if matches!(terrain,Terrain::Snow) { snow_drift(x,y,variant-1) }
                    else if matches!(terrain,Terrain::Grass) { meadow_variant(x,y,variant-1) }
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
    fn shallow_ribbons_keep_undertow_without_high_contrast_cells() {
        let page=atlas();
        let delta=|a:&[u8],b:&[u8]| -> usize {
            (0..3).map(|i|usize::from(a[i].abs_diff(b[i]))).sum()
        };
        let mut sum=0;
        let mut peak=0;
        let mut green=(255,0);
        for y in 0..24 { for x in 0..24 {
            let p=tile_sample(&page,33,x+2,y+2);
            green=(green.0.min(p[1]),green.1.max(p[1]));
            for (xx,yy) in [((x+1)%24,y),(x,(y+1)%24)] {
                let d=delta(p,tile_sample(&page,33,xx+2,yy+2));
                sum+=d;
                peak=peak.max(d);
            }
        }}
        assert!(green.1-green.0>=24, "washed out shallow texture: {green:?}");
        assert!(sum<24*24*2*7 && peak<=32, "strong shallow-water lattice: {sum}, {peak}");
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
    fn mountain_facet_is_connected_and_quiet_at_wrap() {
        let page=atlas();
        let pixel=|x,y| tile_sample(&page,38,x+GUTTER,y+GUTTER);
        let bright=|x,y| pixel(x,y)[0]>=115;
        let mut remaining=[[false; INTERIOR]; INTERIOR];
        let mut count=0;
        for y in 0..INTERIOR { for x in 0..INTERIOR {
            remaining[y][x]=bright(x,y);
            count+=usize::from(remaining[y][x]);
        }}
        assert!(count>=24, "the exposed slate face must read beyond isolated dots");
        let mut stack=Vec::new();
        'start: for y in 0..INTERIOR { for x in 0..INTERIOR {
            if remaining[y][x] { remaining[y][x]=false; stack.push((x,y)); break 'start; }
        }}
        let mut connected=0;
        while let Some((x,y))=stack.pop() {
            connected+=1;
            for (dx,dy) in [(0isize,1isize),(1,0),(0,-1),(-1,0)] {
                let Some((xx,yy))=x.checked_add_signed(dx).zip(y.checked_add_signed(dy)) else { continue; };
                if xx<INTERIOR && yy<INTERIOR && remaining[yy][xx] {
                    remaining[yy][xx]=false;
                    stack.push((xx,yy));
                }
            }
        }
        assert_eq!(connected,count,"scattered peak highlights");
        let delta=|a:&[u8],b:&[u8]| -> usize {
            (0..3).map(|i|usize::from(a[i].abs_diff(b[i]))).sum()
        };
        let horizontal=(0..INTERIOR).map(|p|delta(pixel(0,p),pixel(23,p))).sum::<usize>();
        let vertical=(0..INTERIOR).map(|p|delta(pixel(p,0),pixel(p,23))).sum::<usize>();
        assert!(horizontal < 24*18 && vertical < 24*18);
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
        let mut unaffected = [32,33,34,38,40,43,62,69];
        let old = unaffected;
        apply_terrain_display_variants(4507,124,118,12,&mut unaffected);
        assert_eq!(unaffected,old);
    }

    #[test]
    fn snow_drift_styles_are_distinct_edge_matched_and_world_locked() {
        let mut wide = [SNOW_BASE_ID; 12 * 8];
        let mut cropped = [SNOW_BASE_ID; 8 * 5];
        apply_terrain_display_variants(4507, 111, 39, 12, &mut wide);
        apply_terrain_display_variants(4507, 113, 41, 8, &mut cropped);
        for row in 0..5 {
            assert_eq!(&wide[(row + 2) * 12 + 2..(row + 2) * 12 + 10], &cropped[row * 8..row * 8 + 8]);
        }
        let page = atlas();
        for (k, id) in SNOW_DISPLAY_IDS.into_iter().enumerate() {
            assert!(wide.contains(&id));
            assert!(!(144..=191).contains(&id));
            let mut changed = 0;
            for y in 0..STRIDE {
                for x in 0..STRIDE {
                    let base = tile_sample(&page, SNOW_BASE_ID, x, y);
                    let current = tile_sample(&page, id, x, y);
                    if x.min(y).min(STRIDE - 1 - x).min(STRIDE - 1 - y) < GUTTER + 2 {
                        assert_eq!(current, base);
                    }
                    changed += usize::from(current != base);
                }
            }
            assert!(changed > 55, "snow variant {k} must have its own visible shape");
        }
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
                if (TERRAIN_ATLAS_FIRST_ID..=TERRAIN_ATLAS_LAST_ID).contains(&id) || FOREST_VARIANT_IDS.contains(&id) || FOREST_SAPLING_IDS.contains(&id) || HILL_VARIANT_IDS.contains(&id) || MEADOW_DISPLAY_IDS.contains(&id) || SNOW_DISPLAY_IDS.contains(&id) {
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
        for id in (TERRAIN_ATLAS_FIRST_ID..=TERRAIN_ATLAS_LAST_ID).chain(FOREST_VARIANT_IDS).chain(FOREST_SAPLING_IDS).chain(HILL_VARIANT_IDS).chain(MEADOW_DISPLAY_IDS).chain(SNOW_DISPLAY_IDS) {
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
        assert_eq!([scene[0],scene[1],scene[5],scene[8]], [32,33,40,43]);
        assert!(scene[2]==GRASS_BASE_ID || MEADOW_DISPLAY_IDS.contains(&scene[2]));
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
    assert_eq!(&control[1..3], &[COOLED_STONE_ID, 40]);
    assert!(control[3]==GRASS_BASE_ID || MEADOW_DISPLAY_IDS.contains(&control[3]));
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

#[cfg(test)]
#[test]
fn meadow_variants_follow_world_and_match_base_perimeter() {
    let mut wide = [GRASS_BASE_ID; 36*28];
    apply_terrain_display_variants(4507,240,242,36,&mut wide);
    for id in [GRASS_BASE_ID,104,105,106] { assert!(wide.contains(&id)); }
    let mut crop = [GRASS_BASE_ID; 14*12];
    apply_terrain_display_variants(4507,245,247,14,&mut crop);
    for y in 0..12 {
        assert_eq!(&crop[y*14..(y+1)*14],&wide[(y+5)*36+5..(y+5)*36+19]);
    }
    let mut a = vec![0; WIDTH * HEIGHT * 4];
    assert!(compose_terrain_atlas(&mut a));
    let pixel=|id: i16, x, y| {
        let id=id as usize;
        let p=((id/COLUMNS*STRIDE+y)*WIDTH + id%COLUMNS*STRIDE+x)*4;
        &a[p..p+4]
    };
    for id in MEADOW_DISPLAY_IDS {
        let mut different = 0;
        for y in 0..STRIDE { for x in 0..STRIDE {
            let changed = pixel(id,x,y) != pixel(GRASS_BASE_ID,x,y);
            if x.min(y).min(STRIDE-1-x).min(STRIDE-1-y)<4 { assert!(!changed); }
            different+=usize::from(changed);
        }}
        assert!(different>80);
    }
}
