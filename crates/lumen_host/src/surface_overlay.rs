//! Convert a changed local simulation cell to a real procedural atlas tile.
use demiurge_core::{biome_field::Biome, surface_dynamics::SurfaceTile};
use crate::{climate_view::atlas_id, terrain_atlas::{blend, field}};

pub const FIRE_ID: i16 = 41;
pub const FIRE_DISPLAY_IDS: [i16; 4] = [94, 95, 96, 97];
pub const ASH_ID: i16 = 42;
pub const ASH_DISPLAY_IDS: [i16; 4] = [ASH_ID, 91, 92, 93];
pub const COOLED_STONE_ID: i16 = 43;

// Display-only cooled basalt aliases. These do not imply a temperature.
// AION LUMEN renders terrain IDs 144..=191 full-bright; keep cooled rock
// in a regular lit range regardless of which edge mask is selected.
pub(crate) const EMBER_FAULT_FIRST: i16 = 192;
pub(crate) const EMBER_FAULT_LAST: i16 = EMBER_FAULT_FIRST + 14;

#[cfg(test)]
pub(crate) const fn is_crust_display(id: i16) -> bool {
    id == COOLED_STONE_ID || (id >= EMBER_FAULT_FIRST && id <= EMBER_FAULT_LAST)
}

pub fn visible_tile(base: &SurfaceTile, now: &SurfaceTile) -> Option<i16> {
    if now.burning { return Some(FIRE_ID); }
    if now.lava > 0 && (now.lava != base.lava || now.water != base.water) {
        return Some(atlas_id(Biome::Lava));
    }
    if now.water > 0 && (now.water != base.water || now.lava != base.lava) {
        return Some(atlas_id(if now.water >= 128 { Biome::DeepOcean } else { Biome::Shallows }));
    }
    if now.stone > base.stone { return Some(COOLED_STONE_ID); }
    if now.fuel < base.fuel { return Some(ASH_ID); }
    if now.water == 0 && base.water > 0 { return Some(atlas_id(Biome::Sand)); }
    if now.lava == 0 && base.lava > 0 { return Some(COOLED_STONE_ID); }
    None
}

fn ash_ground(x: usize, y: usize, grain: u8) -> [u8; 4] {
    let broad = field(x, y, 8, 201);
    let detail = field(x, y, 4, 263);
    let variation = i32::from(grain) - 11;
    let loam = blend([58,54,50],[125,111,91],(broad*3 + detail*2)/5+variation);
    let crease=(detail-broad).abs();
    let color=if crease>54 {
        blend(loam,[60,49,43],(crease-53).min(75))
    } else {
        loam
    };
    [color[0],color[1],color[2],255]
}

fn ash_scrub(x: usize, y: usize, grain: u8, v: usize) -> [u8; 4] {
    // Broken stems and fallen twigs are a low silhouette, not full trees:
    // this material also covers burnt grass. Keep the outer ash continuous.
    let x = x as i32;
    let y = y as i32;
    let broad = field(x as usize, y as usize, 8, 201);
    let grit = field(x as usize, y as usize, 4, 263);
    let loam = blend([57, 51, 49], [158, 138, 114],
        (broad * 2 + grit) / 3 + i32::from(grain) - 11);
    let mut color = loam;
    for (cx, cy, skew) in [[(5,15,-1),(16,21,1)],[(8,19,1),(17,11,-1)],[(4,15,1),(16,18,-1)]][v] {
        let dx = x - cx;
        let dy = y - cy;
        if dx * dx + 4 * dy * dy <= 25 {
            color = blend(color, [48, 39, 37], 75);
        }
        let stem_top = if skew < 0 { -7 } else { -4 };
        let center = if dy < -4 { skew } else { 0 };
        let stem = (stem_top..=0).contains(&dy) && (dx - center).abs() <= i32::from(dy >= -3);
        let fork = (-6..=-3).contains(&dy) && dx == (dy + 2) * -skew;
        let twig = (1..=4).contains(&(dx * skew)) && dy == 2 - (dx * skew) / 2;
        if stem || fork || twig {
            color = if stem && dx == center - 1 { [92, 73, 61] } else { [40, 35, 33] };
        } else if dy == 1 && dx.abs() <= 1 {
            color = blend(color, [174, 155, 130], 124);
        }
    }
    [color[0], color[1], color[2], 255]
}

/// Obsidian-like plates on exposed quench crust. The nearest periodic seeds
/// define the broad faces; their difference shades the fractured seam.
fn quench_crust(x: usize, y: usize, grain: u8) -> [u8;4] {
    const PLATES: [(i32,i32,i32);9] = [
        (2,3,48),(10,1,83),(20,4,54),(5,12,92),(12,10,47),
        (21,13,112),(1,21,73),(11,20,66),(18,22,98),
    ];
    let periodic = |a: usize,b: i32| (a as i32-b+12).rem_euclid(24)-12;
    let mut nearest=i32::MAX;
    let mut second=i32::MAX;
    let mut facing=(0,0,0);
    for (cx,cy,value) in PLATES {
        let dx=periodic(x,cx);
        let dy=periodic(y,cy);
        let distance=2*dx*dx+3*dy*dy+dx*dy;
        if distance<nearest {
            second=nearest;
            nearest=distance;
            facing=(dx,dy,value);
        } else if distance<second {
            second=distance;
        }
    }
    let (dx,dy,value)=facing;
    let fleck=field(x,y,4,393);
    let contour=field(x,y,8,361);
    let key=dx+dy*2;
    let solid=blend([27,37,49],[134,155,168],value+(contour-100)/4
        +(fleck-115)/6+(i32::from(grain)-11)/2 + if key<0 { 28 } else { -9 });
    let gap=second-nearest;
    let color=if gap<9 {
        blend(solid,[17,27,40],156)
    } else if gap<27 && key < -1 {
        blend(solid,[143,166,175],(108-gap*2).clamp(38,94))
    } else if key == -2 && fleck > 122 {
        blend(solid,[128,149,161],62)
    } else {
        solid
    };
    [color[0],color[1],color[2],255]
}

/// A glassy lip and broken copper fractures on the cool side of a mapped
/// lava boundary. Uniformly indexed at startup, with no flicker or emission.
fn ember_fault(x: usize, y: usize, grain: u8, mask: u8) -> [u8;4] {
    const WARM: [i32;8] = [102,126,111,84,63,44,24,10];
    let base=quench_crust(x,y,grain);
    let depths=[y,23-x,23-y,x];
    let best=(0..4).filter(|&i|mask&(1<<i)!=0).map(|i|depths[i]).min().expect("nonempty fault mask");
    let Some(&warm)=WARM.get(best) else { return base; };
    let plate=[base[0],base[1],base[2]];
    let glass=blend(plate,[31,24,27],(96-best as i32*23).max(0));
    let mut color=blend(glass,[118,59,39],warm);
    // Evaluate the strongest eligible cut so adjacent masks share their lip
    // without a double-bright corner. Both tangent fields wrap at 24 px.
    let mut fracture=0;
    for (i,&distance) in depths.iter().enumerate() {
        if mask&(1<<i)==0 || distance>5 { continue; }
        let along=if i%2==0 {x} else {y};
        // The crack phase and amplitude agree at both visible ends of a
        // straight bank, even when warm fractures cross a repeated tile edge.
        let tangent=if along==23 {0} else {along};
        let phase=field(tangent,0,8,0x2f78);
        let grain_field=field(tangent,distance,6,0x7744);
        let depth=1+(phase/51) as usize;
        if distance==depth && grain_field>81 {
            fracture=fracture.max((102+(grain_field-81)/2).min(179));
        } else if distance==depth+1 && grain_field>148 {
            fracture=fracture.max(42);
        }
    }
    color=blend(color,[234,139,61],fracture);
    [color[0],color[1],color[2],255]
}

/// A bank of wind-leaning tongues over a dark, irregular bed of embers.
/// Atlas synthesis uses only integer coordinates; this is not a new flame tick.
fn wildfire(x: usize, y: usize, grain: u8, v: usize) -> [u8; 4] {
    const TIPS: [[(i32,i32,i32,i32);3];4] = [
        [(2,11,8,0),(8,13,9,2),(19,22,7,-1)],
        [(6,21,11,1),(10,20,7,-2),(18,11,8,2)],
        [(2,19,6,1),(12,15,11,2),(17,16,7,-1)],
        [(3,13,9,1),(13,23,7,0),(20,19,10,-2)],
    ];
    let ash = ash_ground(x,y,grain);
    let e = field(x,y,4,518);
    let broad = field(x,y,8,562);
    let x = x as i32;
    let y = y as i32;
    let mut c = blend([38,30,30],[ash[0],ash[1],ash[2]],(broad-20).max(0));
    let mut flame = 0;
    for (cx,root,height,lean) in TIPS[v] {
        let t=root-y;
        if (-2..=0).contains(&t) && (x-cx).abs() <= 3 {
            c=blend(c,[175,54,27],(110+i32::from(grain)*4).min(200));
        }
        if !(0..height).contains(&t) { continue; }
        let center=cx+(lean*t)/height;
        let d=(x-center+12).rem_euclid(24)-12;
        let width=1+((height-t)*4)/height;
        let lip=width-d.abs();
        if lip<0 { continue; }
        flame=flame.max(if lip>=3 && t*2<height { 4 }
            else if lip>=2 { 3 }
            else if lip>=1 { 2 }
            else { 1 });
    }
    c=match flame {
        4 => blend([255,193,71],[255,239,161],broad),
        3 => blend([225,86,28],[255,174,59],broad),
        2 => blend([164,40,24],[234,97,28],e),
        1 => blend(c,[186,48,28],162),
        _ if y<15 && grain==0 && e>110 =>
            blend(c,[248,127,48],(164-y.abs_diff(13) as i32*5).max(0)),
        _ => c,
    };
    [c[0],c[1],c[2],255]
}

/// Patterned opaque texture cells for burning, ash and cooled lava edges. The
/// normal biome painter's footprints and all other atlas space are untouched.
pub fn compose(rgba: &mut [u8]) -> bool {
    const W: usize = 448;
    const H: usize = 420;
    if rgba.len() != W * H * 4 { return false; }
    for id in [FIRE_ID, ASH_ID, COOLED_STONE_ID, 91, 92, 93].into_iter().chain(FIRE_DISPLAY_IDS).chain(EMBER_FAULT_FIRST..=EMBER_FAULT_LAST) {
        let idu = id as usize;
        let ox = idu % 16 * 28;
        let oy = idu / 16 * 28;
        for ay in 0..28usize {
            for ax in 0..28usize {
                let x = ax.saturating_sub(2).min(23);
                let y = ay.saturating_sub(2).min(23);
                let grain = ((x * 73 + y * 139 + x * y * 17) % 23) as u8;
                let pixel = match id {
                    FIRE_ID if (x * 7 + y * 3 + y * y) % 19 < 5 => [238, 98 + grain, 26, 255],
                    FIRE_ID if (x * 11 + y * 13) % 31 < 4 => [245, 176 + grain, 62, 255],
                    FIRE_ID => [61 + grain, 32 + grain / 2, 37, 255],
                    ASH_ID => ash_ground(x,y,grain),
                    COOLED_STONE_ID => quench_crust(x,y,grain),
                    91..=93 => ash_scrub(x,y,grain,(id - 91) as usize),
                    EMBER_FAULT_FIRST..=EMBER_FAULT_LAST => ember_fault(x,y,grain,(id-EMBER_FAULT_FIRST+1) as u8),
                    _ => wildfire(x,y,grain,(id-FIRE_DISPLAY_IDS[0]) as usize),
                };
                let offset = ((oy + ay) * W + ox + ax) * 4;
                rgba[offset..offset + 4].copy_from_slice(&pixel);
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn composed_slots_and_gutters_are_distinct_and_opaque() {
        let mut pixels = vec![0; 448 * 420 * 4];
        assert!(compose(&mut pixels));
        let origin = |id: usize| (id % 16 * 28, id / 16 * 28);
        let rgba = |x: usize, y: usize| {
            let o = (y * 448 + x) * 4;
            [pixels[o], pixels[o + 1], pixels[o + 2], pixels[o + 3]]
        };
        let (x, y) = origin(FIRE_ID as usize);
        assert_eq!(rgba(x, y), rgba(x + 2, y + 2));
        assert_eq!(rgba(x + 27, y + 27), rgba(x + 25, y + 25));
        let (a, b) = origin(ASH_ID as usize);
        assert_ne!(rgba(x, y), rgba(a, b));
        assert_eq!(rgba(a, b)[3], 255);
        let (a, b) = origin(40);
        assert_eq!(rgba(a, b), [0; 4]);
    }

    #[test]
    fn ash_and_cool_crust_have_distinct_color_temperature_and_depth() {
        let mut a = vec![0x19; 448 * 420 * 4];
        let mut b = a.clone();
        assert!(compose(&mut a));
        assert!(compose(&mut b));
        assert_eq!(a, b);
        for (id, warm) in [(ASH_ID, true),(COOLED_STONE_ID,false)] {
            let ox = id as usize % 16 * 28;
            let oy = id as usize / 16 * 28;
            let mut values = [false; 256];
            for y in 0..28 {
                for x in 0..28 {
                    let p = ((oy + y) * 448 + ox + x) * 4;
                    let q = ((oy + y.clamp(2,25)) * 448 + ox + x.clamp(2,25)) * 4;
                    assert_eq!(&a[p..p+4], &a[q..q+4]);
                    assert_eq!(a[p+3], 255);
                    assert_eq!(a[p] >= a[p+2], warm);
                    values[a[p] as usize] = true;
                }
            }
            assert!(values.into_iter().filter(|&x| x).count() >= 24);
        }
    }

    #[test]
    fn ember_fault_owns_unused_slots_keeps_quiet_far_side_and_extrudes_edges() {
        assert_eq!((EMBER_FAULT_FIRST, EMBER_FAULT_LAST), (192, 206));
        assert!((EMBER_FAULT_FIRST..=EMBER_FAULT_LAST).all(|id| !(144..=191).contains(&id)));
        let mut page=vec![0x6d;448*420*4];
        assert!(crate::terrain_atlas::compose_terrain_atlas(&mut page));
        assert!(crate::fauna_atlas::compose_fauna_atlas(&mut page));
        assert!(crate::settlement_atlas::compose_settlement_atlas(&mut page));
        assert!(crate::shoreline_atlas::compose(&mut page));
        let offset=|id:i16,x:usize,y:usize| ((id as usize/16*28+y)*448+id as usize%16*28+x)*4;
        for id in EMBER_FAULT_FIRST..=EMBER_FAULT_LAST { for x in 0..28 { for y in 0..28 {
            let p=offset(id,x,y);
            assert_eq!(&page[p..p+4],&[0x6d;4]);
        }}}
        assert!(compose(&mut page));
        for id in EMBER_FAULT_FIRST..=EMBER_FAULT_LAST { for x in 0..28 { for y in 0..28 {
            let p=offset(id,x,y);
            let q=offset(id,x.clamp(2,25),y.clamp(2,25));
            assert_eq!(&page[p..p+4],&page[q..q+4]);
            assert_eq!(page[p+3],255);
            if (10..=17).contains(&x) && (10..=17).contains(&y) {
                let cold=offset(COOLED_STONE_ID,x,y);
                assert_eq!(&page[p..p+4],&page[cold..cold+4]);
            }
        }}}
        // A genuinely copper fracture exists on every single cardinal edge.
        for mask in [1,2,4,8] {
            let id=EMBER_FAULT_FIRST+mask-1;
            assert!((2..26).any(|y|(2..26).any(|x| {
                let p=offset(id,x,y);
                i16::from(page[p])-i16::from(page[p+2])>36
            })));
        }
        // The overlay must not sharpen the native crust's tangential jump.
        // Sample all four straight banks, including the nearly flat east edge.
        for (d,mask) in [1,2,4,8].into_iter().enumerate() {
            let jump=|id| (0..8).map(|q| {
                let (x,y,xx,yy)=match d {
                    0=>(0,q,23,q), 1=>(23-q,0,23-q,23),
                    2=>(0,23-q,23,23-q), _=>(q,0,q,23),
                };
                let a=offset(id,x+2,y+2);
                let b=offset(id,xx+2,yy+2);
                (0..3).map(|i|usize::from(page[a+i].abs_diff(page[b+i]))).sum::<usize>()
            }).sum::<usize>();
            let heated=jump(EMBER_FAULT_FIRST+mask-1);
            let plain=jump(COOLED_STONE_ID);
            assert!(heated<=plain+8,"fault sharpened bank {d}: {heated}>{plain}");
        }
    }

    #[test]
    fn matching_water_really_quenches_visible_lava_to_cold_crust() {
        use demiurge_core::surface_dynamics::{SurfaceGrid,Weather};
        let dry=SurfaceTile::default();
        let mut grid=SurfaceGrid::new(3,1,vec![dry;3]).unwrap();
        assert_eq!(grid.pour_lava(1,0,64),Some(64));
        assert_eq!(visible_tile(&dry,grid.tile(1,0).unwrap()),Some(atlas_id(Biome::Lava)));
        assert_eq!(grid.pour_water(1,0,64),Some(64));
        assert_eq!(visible_tile(&dry,grid.tile(1,0).unwrap()),Some(atlas_id(Biome::Lava)));
        let receipt=grid.step(Weather::default());
        assert_eq!((receipt.steam_generated,receipt.stone_generated),(64,64));
        assert_eq!(visible_tile(&dry,grid.tile(1,0).unwrap()),Some(COOLED_STONE_ID));
        assert_eq!(visible_tile(&dry,grid.tile(0,0).unwrap()),None);
        let atlas=|kind| (kind as usize/16*28+2,kind as usize%16*28+2);
        let mut rgba=vec![0x44;448*420*4];
        assert!(crate::terrain_atlas::compose_terrain_atlas(&mut rgba));
        assert!(compose(&mut rgba));
        let (row,col)=atlas(COOLED_STONE_ID);
        let mut lo=255; let mut hi=0;
        for dy in 0..24 { for dx in 0..24 {
            let p=((row+dy)*448+col+dx)*4;
            assert!(rgba[p+2]>rgba[p]); // no orange flecks that imply active lava
            lo=lo.min(rgba[p]); hi=hi.max(rgba[p]);
        } }
        assert!(hi-lo>=52,"cracks and faces have distinct values");
    }

    #[test]
    fn visual_reaction_prefers_real_fluid_then_exposed_cooled_stone() {
        let before = SurfaceTile::default();
        let wet = SurfaceTile { water: 9, stone: 3, ..before };
        let dry = SurfaceTile { water: 0, ..wet };
        assert_eq!(visible_tile(&before, &before), None);
        assert_eq!(visible_tile(&before, &wet), Some(atlas_id(Biome::Shallows)));
        assert_eq!(visible_tile(&before, &dry), Some(COOLED_STONE_ID));
    }
}
