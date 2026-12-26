//! World-space drawing of the camp's actual read-only supplier traces.
use crate::world_camera::WorldViewport;
use demiurge_core::settlement::{CampSupply, CampSupplyTraces, MAX_CAMP_ROUTE_CELLS};

pub(crate) const MAX_QUADS: usize = 2 * (MAX_CAMP_ROUTE_CELLS + 1);
pub(crate) const FOOD: [f32; 4] = [0.63, 0.96, 0.67, 1.];
pub(crate) const WOOD: [f32; 4] = [1.00, 0.75, 0.34, 1.];

/// Solid quads only. Food and timber have offset lanes so no shared tile path
/// can hide the other. Route marker positions stay tied to world tile centers.
pub(crate) fn emit(v: &WorldViewport, w: i32, h: i32, traces: CampSupplyTraces, out: &mut [[f32; 16]]) -> usize {
    if v.tile_pitch < 6. { return 0; }
    let mut used = 0;
    let mut push = |l: f32, t: f32, r: f32, b: f32, rgba: [f32; 4]| {
        let [l, t, r, b] = [l.clamp(0., w as f32), t.clamp(0., h as f32),
            r.clamp(0., w as f32), b.clamp(0., h as f32)];
        if l >= r || t >= b { return; }
        if let Some(dst) = out.get_mut(used) {
            *dst = [l,t,r,b,0.,0.,0.,0.,rgba[0],rgba[1],rgba[2],rgba[3],
                rgba[0],rgba[1],rgba[2],rgba[3]];
            used += 1;
        }
    };
    for (trace, rgba, side) in [(traces.food, FOOD, -1.), (traces.wood, WOOD, 1.)] {
        let CampSupply::Open(route) = trace else { continue; };
        let center = |(x,y): (u16,u16)| {
            let x = (i32::from(x) - i32::from(v.offset_x)) as f32 + 0.5 + side * 0.14;
            let y = (i32::from(y) - i32::from(v.offset_y)) as f32 + 0.5 + side * 0.14;
            (x.mul_add(v.tile_pitch,v.origin_x), y.mul_add(v.tile_pitch,v.origin_y))
        };
        let line = (v.tile_pitch * 0.063).clamp(0.8,3.);
        for points in route.points().windows(2) {
            let (x,y)=center(points[0]);let (a,b)=center(points[1]);
            push(x.min(a)-line,y.min(b)-line,x.max(a)+line,y.max(b)+line,
                [rgba[0],rgba[1],rgba[2],0.88]);
        }
        if let Some(&end) = route.points().last() {
            let (x,y)=center(end);
            let radius=(v.tile_pitch*0.14).clamp(1.5,6.);
            push(x-radius-1.,y-radius-1.,x+radius+1.,y+radius+1.,[0.04,0.10,0.11,1.]);
            push(x-radius,y-radius,x+radius,y+radius,rgba);
        }
    }
    used
}
