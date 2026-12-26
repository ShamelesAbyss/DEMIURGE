//! Convert a changed local simulation cell to a real procedural atlas tile.
use demiurge_core::{biome_field::Biome, surface_dynamics::SurfaceTile};
use crate::{climate_view::atlas_id, terrain_atlas::{blend, field}};

pub const FIRE_ID: i16 = 41;
pub const ASH_ID: i16 = 42;
pub const ASH_DISPLAY_IDS: [i16; 4] = [ASH_ID, 91, 92, 93];
pub const COOLED_STONE_ID: i16 = 43;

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

/// Patterned opaque texture cells for burning, ash and cooled lava. The
/// normal biome painter's footprints and all other atlas space are untouched.
pub fn compose(rgba: &mut [u8]) -> bool {
    const W: usize = 448;
    const H: usize = 420;
    if rgba.len() != W * H * 4 { return false; }
    for id in [FIRE_ID, ASH_ID, COOLED_STONE_ID, 91, 92, 93] {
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
                    _ => ash_scrub(x,y,grain,(id - 91) as usize),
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
