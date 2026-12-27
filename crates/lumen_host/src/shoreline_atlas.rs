//! Wet sand and a depth shelf at actual post-surface material boundaries.
//! Base climates and hydraulics retain IDs 32–34; only the display packet varies.

use crate::{ATLAS_BYTES, ATLAS_HEIGHT, ATLAS_WIDTH, PADDING, STRIDE, TILE, terrain_atlas};
use crate::surface_overlay::{COOLED_STONE_ID, EMBER_FAULT_FIRST};
const LAVA_ID: i16 = 40;

const DEEP_ID: i16 = 32;
pub(crate) const SAND_ID: i16 = 34;
pub(crate) const SHELF_FIRST_ID: i16 = 120;
pub(crate) const SHELF_LAST_ID: i16 = SHELF_FIRST_ID + 14;

pub(crate) const fn is_shallow_display(id: i16) -> bool {
    id == SHALLOW_ID || (id >= SHELF_FIRST_ID && id <= SHELF_LAST_ID)
}
pub(crate) const SHALLOW_ID: i16 = 33;
pub const SHORE_ATLAS_FIRST_ID: i16 = 62;
pub const SHORE_ATLAS_LAST_ID: i16 = 69;
pub const JOINED_SHORE_FIRST_ID: i16 = 79;
pub const JOINED_SHORE_LAST_ID: i16 = 89;
const JOINED_MASKS: [u8; 11] = [3,5,6,7,9,10,11,12,13,14,15];
pub const fn is_shore(id: i16) -> bool {
    (id >= SHORE_ATLAS_FIRST_ID && id <= SHORE_ATLAS_LAST_ID)
        || (id >= JOINED_SHORE_FIRST_ID && id <= JOINED_SHORE_LAST_ID)
}

const DIRS: [(i16,i16);4] = [(0,-1),(1,0),(0,1),(-1,0)];
// Two ebb paths share endpoints so adjacent straight edges do not jump at a
// variant boundary. These are sediment bands on dry land, not moving water.
const EBB_DEPTH: [[usize; TILE]; 2] = [
    [2,2,2,2,3,3,3,4,4,4,3,3,3,2,2,2,3,3,3,2,2,2,2,2],
    [2,2,2,3,3,2,2,2,3,3,4,4,4,4,3,3,2,2,2,3,3,2,2,2],
];

fn shade(x: usize, y: usize, direction: usize, profile: usize) -> [u8;3] {
    let (along, d)=match direction {
        0=>(x,y), 1=>(y,TILE-1-x), 2=>(TILE-1-x,TILE-1-y), _=>(TILE-1-y,x)
    };
    let base=terrain_atlas::sand_pixel(x,y);
    let ebb=EBB_DEPTH[profile][along];
    let span=ebb+4;
    if d>=span { return base; }

    // Cool saturated sand near water, warmed by a broken ridge of pale silt.
    // Original sand texture remains visible through every tone.
    let falloff=((span-d)*166/span) as i32;
    let wet=terrain_atlas::blend(base,[38,72,67],falloff);
    if d==0 {
        terrain_atlas::blend(wet,[96,143,130],80)
    } else if d==ebb && (along+profile*3)%11!=5 && (along+profile*3)%11!=6 {
        terrain_atlas::blend(wet,[216,188,133],if along%4==1 { 131 } else { 95 })
    } else if d==ebb+1 && (along+profile*2)%6==2 {
        terrain_atlas::blend(wet,[197,173,124],66)
    } else {
        wet
    }
}

/// Blend neighboring wet-sand bands through their shared corner. Distances
/// are evaluated at atlas startup; the projection sends one ID per tile.
fn joined_shade(x: usize, y: usize, mask: u8) -> [u8;3] {
    let d = [y,TILE-1-x,TILE-1-y,x];
    let nearest = (0..4).filter(|&side| mask & (1<<side) != 0)
        .min_by_key(|&side| d[side]).expect("joined mask has at least two edges");
    // Opposite shores remain two separate banks. Only an actual adjacent
    // pair can soften an inside turn in the damp sand.
    let adjacent = [(nearest+1)%4,(nearest+3)%4].into_iter()
        .filter(|&side| mask & (1<<side) != 0).map(|side|d[side]).min();
    let Some(corner) = adjacent.filter(|&n| n < 10) else {
        return shade(x,y,nearest,0);
    };
    let along = corner as i32;
    let depth = d[nearest] as i32;
    let pinch = (8 - (along - depth).abs()).max(0);
    let softened = (depth * 16 - pinch*pinch/2).max(0);
    let wetfall = ((112 - softened)*166/112).max(0);
    let sand = terrain_atlas::sand_pixel(x,y);
    let wet = terrain_atlas::blend(sand,[38,72,67],wetfall);
    let glow = (5*16 - (softened - 3*16).abs()).max(0);
    let joined = if depth == 0 {
        terrain_atlas::blend(wet,[96,143,130],80)
    } else if softened < 96 && (x+3*y)%13 != 7 {
        terrain_atlas::blend(wet,[214,187,133],(glow-48).max(0)*4)
    } else {
        wet
    };
    // Hand off smoothly to the existing straight-bank artwork once away
    // from the turn, with no wet pigment beyond eight pixels of either side.
    terrain_atlas::blend(joined,shade(x,y,nearest,0),((along-6)*85).clamp(0,255))
}

// Strongest real deep-water edge wins. Profiles line up along contiguous
// straight banks; corner masks taper both faces without doubling darkness.
fn shelf_shade(x: usize, y: usize, mask: u8) -> [u8;3] {
    const WASH: [i32;12] = [246,234,218,201,181,156,127,98,68,42,22,8];
    let distances = [y,TILE-1-x,TILE-1-y,x];
    let d = (0..4).filter(|&i| mask & (1<<i) != 0)
        .map(|i|distances[i]).min().expect("shelf mask has a deep side");
    terrain_atlas::shelf_pigment(x,y,WASH.get(d).copied().unwrap_or(0))
}

pub(crate) fn compose(rgba: &mut [u8]) -> bool {
    if rgba.len()!=ATLAS_BYTES { return false; }
    let cols=ATLAS_WIDTH/STRIDE;
    debug_assert!((SHELF_LAST_ID as usize/cols+1)*STRIDE<=ATLAS_HEIGHT);
    for id in (SHORE_ATLAS_FIRST_ID..=SHORE_ATLAS_LAST_ID)
        .chain(JOINED_SHORE_FIRST_ID..=JOINED_SHORE_LAST_ID)
        .chain(SHELF_FIRST_ID..=SHELF_LAST_ID)
    {
        let x0=id as usize%cols*STRIDE;
        let y0=id as usize/cols*STRIDE;
        for ay in 0..STRIDE {
            for ax in 0..STRIDE {
                let x=ax.saturating_sub(PADDING).min(TILE-1);
                let y=ay.saturating_sub(PADDING).min(TILE-1);
                let [r,g,b]=if id >= SHELF_FIRST_ID {
                    shelf_shade(x,y,(id-SHELF_FIRST_ID+1) as u8)
                } else if id >= JOINED_SHORE_FIRST_ID {
                    joined_shade(x,y,JOINED_MASKS[(id-JOINED_SHORE_FIRST_ID) as usize])
                } else {
                    let n=(id-SHORE_ATLAS_FIRST_ID) as usize;
                    shade(x,y,n/2,n%2)
                };
                let offset=((y0+ay)*ATLAS_WIDTH+x0+ax)*4;
                rgba[offset..offset+4].copy_from_slice(&[r,g,b,255]);
            }
        }
    }
    true
}

fn profile_seed(seed: u64,x: u16,y: u16) -> u64 {
    let mut n=(seed ^ u64::from(x).wrapping_mul(0xd6e8_feb8_6659_fd93)
        ^ u64::from(y).wrapping_mul(0xa076_1d64_78bd_642f)).wrapping_add(0xe703_7ed1_a0b4_28db);
    n=(n^(n>>32)).wrapping_mul(0xe703_7ed1_a0b4_28db);
    n^(n>>31)
}

/// The main slice contains final authoritative atlas IDs before presentation.
/// Decorate sand alongside actual shallows, and shallows alongside actual deep
/// water, and cooled basalt alongside lava. Only boundary reads use `outside`,
/// which must reflect the same surface state. A shelf still counts as shallow
/// for sand; it never counts as deep.
pub(crate) fn decorate(
    seed: u64,x0: u16,y0: u16,cols: u16,rows: u16,ids: &mut [i16],
    mut outside: impl FnMut(u16,u16)->Option<i16>,
) {
    let w=usize::from(cols);
    let h=usize::from(rows);
    debug_assert!(w>0 && h>0 && ids.len()==w*h);
    for i in 0..ids.len() {
        let is_sand = ids[i] == SAND_ID;
        let is_crust = ids[i] == COOLED_STONE_ID;
        if !is_sand && !is_crust && ids[i] != SHALLOW_ID { continue; }
        let a=(i%w) as i16;
        let b=(i/w) as i16;
        let x=x0+a as u16;
        let y=y0+b as u16;
        let mut mask=0u8;
        for (d,(dx,dy)) in DIRS.into_iter().enumerate() {
            let (col,row)=(a+dx,b+dy);
            let neighbour=if col>=0 && row>=0 && (col as usize)<w && (row as usize)<h {
                Some(ids[row as usize*w+col as usize])
            } else {
                x.checked_add_signed(dx).zip(y.checked_add_signed(dy))
                    .and_then(|(nx,ny)|outside(nx,ny))
            };
            let border = if is_sand {
                neighbour.is_some_and(is_shallow_display)
            } else if is_crust {
                neighbour == Some(LAVA_ID)
            } else {
                neighbour == Some(DEEP_ID)
            };
            if border { mask |= 1<<d; }
        }
        if mask == 0 { continue; }
        if !is_sand {
            ids[i] = (if is_crust { EMBER_FAULT_FIRST } else { SHELF_FIRST_ID }) + i16::from(mask)-1;
            continue;
        }
        let n=profile_seed(seed,x,y);
        let start=(n>>62) as usize;
        let profile=((n>>61)&1) as i16;
        if mask.count_ones() == 1 {
            // The old seed chose the shade profile. With one eligible side
            // its original scan order cannot affect the selected direction.
            let d=(0..4).map(|i|(start+i)%4).find(|&d|mask & (1<<d) != 0).unwrap();
            ids[i]=SHORE_ATLAS_FIRST_ID+d as i16*2+profile;
        } else if let Some(j) = JOINED_MASKS.iter().position(|&m| m==mask) {
            ids[i]=JOINED_SHORE_FIRST_ID+j as i16;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_original_and_joined_shores_written_with_opaque_extruded_gutters() {
        let mut a=vec![128;ATLAS_BYTES];
        let cols=ATLAS_WIDTH/STRIDE;
        assert!(compose(&mut a));
        for y in 0..ATLAS_HEIGHT {
            for x in 0..ATLAS_WIDTH {
                let o=(y*ATLAS_WIDTH+x)*4;
                let k=(y/STRIDE*cols+x/STRIDE) as i16;
                if is_shore(k) || (SHELF_FIRST_ID..=SHELF_LAST_ID).contains(&k) {
                    let tx=x/STRIDE*STRIDE + (x%STRIDE).clamp(PADDING,PADDING+TILE-1);
                    let ty=y/STRIDE*STRIDE + (y%STRIDE).clamp(PADDING,PADDING+TILE-1);
                    let p=(ty*ATLAS_WIDTH+tx)*4;
                    assert_eq!(&a[o..o+4],&a[p..p+4]);
                    assert_eq!(a[o+3],255);
                } else {
                    assert_eq!(&a[o..o+4],&[128;4]);
                }
            }
        }
        let b=a.clone();
        assert!(compose(&mut a));
        assert_eq!(a,b);
        assert!(!compose(&mut a[1..]));
        assert_eq!(a,b);
    }

    #[test]
    fn ebb_has_matched_profile_endpoints_and_fades_to_original_sand() {
        for profile in 0..2 {
            assert_eq!(EBB_DEPTH[profile][0],2);
            assert_eq!(EBB_DEPTH[profile][TILE-1],2);
            for direction in 0..4 {
                for y in 8..16 {
                    for x in 8..16 {
                        assert_eq!(shade(x,y,direction,profile),terrain_atlas::sand_pixel(x,y));
                    }
                }
            }
        }
    }

    #[test]
    fn multiple_authoritative_edges_join_across_camera_boundary() {
        for (index,mask) in JOINED_MASKS.into_iter().enumerate() {
            let mut complete=[32;9];
            complete[4]=SAND_ID;
            for (dir,cell) in [1,5,7,3].into_iter().enumerate() {
                if mask & (1<<dir) != 0 { complete[cell]=SHALLOW_ID; }
            }
            let authority=complete;
            decorate(5,10,10,3,3,&mut complete,|_,_|None);
            assert_eq!(complete[4],JOINED_SHORE_FIRST_ID+index as i16);
            for i in [0,1,2,3,5,6,7,8] {
                if authority[i]==SHALLOW_ID { assert!(is_shallow_display(complete[i])); }
                else { assert_eq!(complete[i],authority[i]); }
            }
            let mut clipped=[SAND_ID];
            decorate(5,11,11,1,1,&mut clipped,|x,y| {
                Some(authority[usize::from(y-10)*3+usize::from(x-10)])
            });
            assert_eq!(clipped,[complete[4]]);
        }
    }

    #[test]
    fn joined_corners_remain_sand_and_opposite_banks_stay_distinct() {
        // North and west share a corner. South/east and center retain sand.
        assert_ne!(joined_shade(3,3,9),shade(3,3,0,0));
        assert_eq!(joined_shade(12,12,9),terrain_atlas::sand_pixel(12,12));
        assert_eq!(joined_shade(22,22,9),terrain_atlas::sand_pixel(22,22));
        // North and south are two independent bands, not a joined corner.
        assert_eq!(joined_shade(12,2,5),shade(12,2,0,0));
        assert_eq!(joined_shade(12,21,5),shade(12,21,2,0));
        assert_eq!(joined_shade(12,12,5),terrain_atlas::sand_pixel(12,12));
    }

    #[test]
    fn shelf_claims_only_previously_unwritten_atlas_slots() {
        let mut page=vec![173;ATLAS_BYTES];
        assert!(terrain_atlas::compose_terrain_atlas(&mut page));
        assert!(crate::surface_overlay::compose(&mut page));
        assert!(crate::fauna_atlas::compose_fauna_atlas(&mut page));
        assert!(crate::settlement_atlas::compose_settlement_atlas(&mut page));
        let cols=ATLAS_WIDTH/STRIDE;
        for id in SHELF_FIRST_ID..=SHELF_LAST_ID {
            let x=id as usize%cols*STRIDE;
            let y=id as usize/cols*STRIDE;
            for row in y..y+STRIDE {
                let p=(row*ATLAS_WIDTH+x)*4;
                assert!(page[p..p+STRIDE*4].iter().all(|&v|v==173));
            }
        }
    }

    #[test]
    fn shelf_reads_only_offscreen_boundaries_and_preserves_sand_wetness() {
        let mut largest=[SHALLOW_ID;128*128];
        let mut reads=0;
        decorate(5,30,30,128,128,&mut largest,|_,_| { reads+=1; Some(SHALLOW_ID) });
        assert_eq!(reads,4*128);
        assert!(largest.iter().all(|&id|id==SHALLOW_ID));

        // Sand and shelf meet with the shallow cell visited before the sand.
        let mut row=[DEEP_ID,SHALLOW_ID,SAND_ID,40];
        decorate(5,30,30,4,1,&mut row,|_,_|None);
        assert_eq!(row[0],DEEP_ID);
        assert_eq!(row[1],SHELF_FIRST_ID+7);
        assert!(is_shore(row[2]));
        assert_eq!(row[3],40);
        let mut crop=[SHALLOW_ID,SAND_ID];
        decorate(5,31,30,2,1,&mut crop,|x,y| (x==30 && y==30).then_some(DEEP_ID));
        assert_eq!(crop,row[1..3]);
    }

    #[test]
    fn fault_respects_only_real_lava_and_same_world_neighborhood() {
        use crate::surface_overlay::{ASH_ID,FIRE_ID,FIRE_DISPLAY_IDS,is_crust_display};
        let mut inert=[FIRE_ID, ASH_ID, FIRE_DISPLAY_IDS[2], 35, 39, LAVA_ID];
        let old=inert;
        decorate(7,45,46,6,1,&mut inert,|_,_|panic!("no surface edge to inspect"));
        assert_eq!(inert,old);
        let mut full=[COOLED_STONE_ID;128*128];
        let mut read=0;
        decorate(7,45,46,128,128,&mut full,|_,_|{read+=1;Some(FIRE_ID)});
        assert_eq!(read,512);
        assert!(full.iter().all(|&id|id==COOLED_STONE_ID));

        let mut strip=[LAVA_ID,COOLED_STONE_ID,FIRE_ID,COOLED_STONE_ID,ASH_ID];
        decorate(7,45,46,5,1,&mut strip,|_,_|None);
        assert_eq!(strip,[LAVA_ID,EMBER_FAULT_FIRST+7,FIRE_ID,COOLED_STONE_ID,ASH_ID]);
        let mut crop=[COOLED_STONE_ID];
        decorate(7,46,46,1,1,&mut crop,|x,y|(x==45 && y==46).then_some(LAVA_ID));
        assert_eq!(crop,[strip[1]]);
        assert!(is_crust_display(crop[0]));
        let mut next=[COOLED_STONE_ID;2];
        decorate(7,45,46,2,1,&mut next,|_,_|None);
        assert_eq!(next,[COOLED_STONE_ID;2],"last molten side cooled away");
    }

    #[test]
    fn shelf_gradients_near_deep_water_and_wrap_along_straight_banks() {
        let delta=|a:[u8;3],b:[u8;3]| ->usize {
            (0..3).map(|i|usize::from(a[i].abs_diff(b[i]))).sum()
        };
        for y in 0..TILE {
            let near = shelf_shade(0,y,8);
            let far = shelf_shade(TILE-1,y,8);
            assert!(delta(near,terrain_atlas::shelf_pigment(0,y,255)) < 18);
            assert_eq!(far,terrain_atlas::shelf_pigment(TILE-1,y,0));
        }
        let along = (0..TILE).map(|x|delta(shelf_shade(x,0,8),shelf_shade(x,TILE-1,8))).sum::<usize>();
        assert!(along < TILE*12,"straight shelf wrap discontinuity: {along}");
        // Adjacent north+west mask keeps its two gradient cross-sections.
        assert_eq!(shelf_shade(3,15,9),shelf_shade(3,15,8));
        assert_eq!(shelf_shade(15,3,9),shelf_shade(15,3,1));
    }

    #[test]
    fn coastline_keeps_sand_and_water_without_eligible_neighbors_plain() {
        let x=36;
        let y=24;
        for d in 0..4 {
            let (dx,dy)=DIRS[d];
            let mut a=[SAND_ID];
            decorate(5,x,y,1,1,&mut a,|nx,ny| {
                (nx==x.checked_add_signed(dx).unwrap() && ny==y.checked_add_signed(dy).unwrap())
                    .then_some(SHALLOW_ID)
            });
            assert_eq!((a[0]-SHORE_ATLAS_FIRST_ID)/2,d as i16);
        }
        let mut a=[32,34,40,34,33,36,41];
        decorate(5,6,8,7,1,&mut a,|_,_|None);
        assert_eq!([a[0],a[1],a[2],a[4],a[5],a[6]],[32,34,40,33,36,41]);
        assert!(is_shore(a[3]));
    }
}
