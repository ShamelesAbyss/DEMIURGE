//! Persistent, read-only brushfire atmosphere using CELESTIAL's existing alpha decals.
use crate::celestial_atlas::{decal_uv, CelestialDecal, CELESTIAL_TEX_SELECTOR};

const GROUP: usize = 3;
const MAX_PLUMES: usize = 16;
const MAX_CELLS: usize = 128 * 128;

pub(crate) struct BrushfireView<'a> {
    /// Row-major live fire only. The caller zeroes submerged or unqualified cells.
    pub fire: &'a [u8],
    pub cols: usize,
    pub rows: usize,
    pub world: [usize; 2],
    pub origin: [f32; 2],
    pub pitch: f32,
    pub phase: f32,
    pub daylight: f32,
    pub storm: f32,
}

fn hash(x: usize, y: usize) -> u32 {
    let n = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
    n.wrapping_mul(0xc2b2_ae35).rotate_left(13)
}

pub(crate) fn emit_brushfire(
    g: BrushfireView<'_>, floats: &mut Vec<f32>, flags: &mut Vec<i32>,
) -> usize {
    let n = g.fire.len();
    if g.cols.checked_mul(g.rows) != Some(n) || !(1..=MAX_CELLS).contains(&n)
        || !(13.0..=320.0).contains(&g.pitch)
        || ![g.phase, g.daylight, g.storm].into_iter().all(f32::is_finite)
        || !g.origin.iter().all(|v| v.is_finite() && v.abs() < 1e7)
        || g.world[0].checked_add(g.cols).is_none()
        || g.world[1].checked_add(g.rows).is_none()
        || flags.len().checked_mul(16) != Some(floats.len())
    { return 0; }
    let daylight = g.daylight.clamp(0., 1.);
    let wind = 0.24 + 0.51*g.storm.clamp(0., 1.);
    let phase = g.phase.rem_euclid(60.);
    let mut count = 0;
    let first_x = (GROUP - g.world[0] % GROUP) % GROUP;
    let first_y = (GROUP - g.world[1] % GROUP) % GROUP;
    // Ignore clipped groups: a frame boundary must not elect a different
    // representative of the same active cluster when panning.
    for y0 in (first_y..g.rows.saturating_sub(GROUP-1)).step_by(GROUP) {
        for x0 in (first_x..g.cols.saturating_sub(GROUP-1)).step_by(GROUP) {
            let mut best = (0u8, 0usize, 0usize);
            for y in y0..y0+GROUP {
                for x in x0..x0+GROUP {
                    let v = g.fire[y*g.cols+x];
                    if v > best.0 { best = (v,x,y); }
                }
            }
            if best.0 == 0 { continue; }
            let (fire,x,y) = best;
            let strength = (f32::from(fire) / 80.).min(1.).sqrt();
            let seed = (hash(g.world[0] + x, g.world[1] + y) & 1023) as f32 / 1024.;
            let (sx,sy)=(g.origin[0]+(x as f32+0.5)*g.pitch,g.origin[1]+(y as f32+0.53)*g.pitch);
            let mut draw = |decal, x, y, w: f32, h: f32, rgb: [f32;3], a| {
                let [u0,v0,u1,v1]=decal_uv(decal);
                let [r,g,b]=rgb;
                floats.extend_from_slice(&[x-w*0.5,y-h*0.5,x+w*0.5,y+h*0.5,
                    u0,v0,u1,v1,r,g,b,a,r,g,b,a]);
                flags.push(CELESTIAL_TEX_SELECTOR);
            };
            for j in 0..2 {
                let t = (phase * (17./60.) + seed + 0.5*j as f32).fract();
                let shade = 0.57 + 0.31 * daylight + 0.13*t;
                let size = g.pitch*(1.25 + 1.9*t);
                let a = (4.*t*(1.-t))*strength*(0.88 + 0.10*daylight);
                draw(CelestialDecal::SmokePuff,
                    sx + g.pitch*(wind*t + 0.16*(t*5.+seed*6.).sin()),
                    sy - g.pitch*(0.35 + 2.4*t),
                    size,size*0.79,[shade,shade*0.91,shade*0.82],a);
            }
            for j in 0..2 {
                let t = (phase*(47./60.)+seed+0.5*j as f32).fract();
                let size = g.pitch*(0.28+0.18*(1.-t));
                draw(CelestialDecal::EmberSpark,sx+g.pitch*(wind*t+0.22*(t*6.+j as f32*2.).sin()),
                    sy-g.pitch*(0.15 + 1.34*t),size,size,
                    [1.,0.83,0.64],strength*(4.*t*(1.-t))*0.83);
            }
            count += 1;
            if count == MAX_PLUMES { return count; }
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clusters_are_bounded_camera_anchored_and_never_survive_extinction() {
        let sizes = [24;2];
        let phase = |fire:&[u8],camera,origin,phase| {
            let mut floats=Vec::new(); let mut flags=Vec::new();
            let count=emit_brushfire(BrushfireView {
                fire,cols:sizes[0],rows:sizes[1],world:camera,origin,pitch:24.,
                phase,daylight:1.,storm:0.3
            }, &mut floats,&mut flags);
            assert_eq!(count*4, flags.len());
            assert!(flags.into_iter().all(|f| f==4));
            (count,floats)
        };
        let mut a=[0;24*24]; let mut b=a;
        assert_eq!(phase(&a,[0,0],[0.,0.],0.).0,0);
        a[11*24+7]=64; b[8*24+4]=64;
        let full=phase(&a,[0,0],[0.,0.],0.).1;
        assert_eq!(full,phase(&b,[3,3],[72.,72.],0.).1);
        assert_ne!(full,phase(&a,[0,0],[0.,0.],0.3).1);
        a[11*24+7]=10;
        assert!(phase(&a,[0,0],[0.,0.],0.).1[11] < full[11]);
        a[11*24+7]=0;
        assert_eq!(phase(&a,[0,0],[0.,0.],0.7).0,0);
        assert_eq!(phase(&[u8::MAX;24*24],[0,0],[0.,0.],0.).0,MAX_PLUMES);
    }
}
