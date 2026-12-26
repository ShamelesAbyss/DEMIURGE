//! Native presentation-only wet sand on a real sand–shallow boundary.
//! Hydraulic water tiles themselves remain exactly IDs 32 and 33.

use crate::{ATLAS_BYTES, ATLAS_HEIGHT, ATLAS_WIDTH, PADDING, STRIDE, TILE, terrain_atlas};

pub(crate) const SAND_ID: i16 = 34;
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

pub(crate) fn compose(rgba: &mut [u8]) -> bool {
    if rgba.len()!=ATLAS_BYTES { return false; }
    let cols=ATLAS_WIDTH/STRIDE;
    debug_assert!((JOINED_SHORE_LAST_ID as usize/cols+1)*STRIDE<=ATLAS_HEIGHT);
    for id in (SHORE_ATLAS_FIRST_ID..=SHORE_ATLAS_LAST_ID).chain(JOINED_SHORE_FIRST_ID..=JOINED_SHORE_LAST_ID) {
        let x0=id as usize%cols*STRIDE;
        let y0=id as usize/cols*STRIDE;
        for ay in 0..STRIDE {
            for ax in 0..STRIDE {
                let x=ax.saturating_sub(PADDING).min(TILE-1);
                let y=ay.saturating_sub(PADDING).min(TILE-1);
                let [r,g,b]=if id >= JOINED_SHORE_FIRST_ID {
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
/// Replace only sand that has an adjacent shallow tile. At viewport edges,
/// `outside` must retrieve the same authoritative state as the main packet.
/// Variants are written in place; neither they nor sand can satisfy SHALLOW_ID.
pub(crate) fn decorate(
    seed: u64,x0: u16,y0: u16,cols: u16,rows: u16,ids: &mut [i16],
    mut outside: impl FnMut(u16,u16)->Option<i16>,
) {
    let w=usize::from(cols);
    let h=usize::from(rows);
    debug_assert!(w>0 && h>0 && ids.len()==w*h);
    for i in 0..ids.len() {
        if ids[i]!=SAND_ID { continue; }
        let a=(i%w) as i16;
        let b=(i/w) as i16;
        let x=x0+a as u16;
        let y=y0+b as u16;
        let n=profile_seed(seed,x,y);
        let start=(n>>62) as usize;
        let profile=((n>>61)&1) as i16;
        let mut mask=0u8;
        for (d,(dx,dy)) in DIRS.into_iter().enumerate() {
            let (col,row)=(a+dx,b+dy);
            let neighbour=if col>=0 && row>=0 && (col as usize)<w && (row as usize)<h {
                Some(ids[row as usize*w+col as usize])
            } else {
                x.checked_add_signed(dx).zip(y.checked_add_signed(dy))
                    .and_then(|(nx,ny)|outside(nx,ny))
            };
            if neighbour==Some(SHALLOW_ID) { mask |= 1<<d; }
        }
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
                if is_shore(k) {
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
            for i in [0,1,2,3,5,6,7,8] { assert_eq!(complete[i],authority[i]); }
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
    fn coastline_only_decorates_sand_directly_touching_shallow_and_keeps_water_ids() {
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
