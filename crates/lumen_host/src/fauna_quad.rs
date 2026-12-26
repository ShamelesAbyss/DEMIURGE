//! Renderer-side projection for code-generated fauna atlas cells.
use crate::{fauna_atlas::{fauna_atlas_id, FaunaPose, FaunaSprite, WILDLIFE_FOCUS_ATLAS_ID}, world_camera::WorldViewport};

/// Pinned EIDOLITH fragment shader selector for the RGBA terrain atlas.
pub const FAUNA_QUAD_FLAG: i32 = 1;
const PIXELS_PER_ATLAS_TILE: f32 = 24.0;
const ATLAS_WIDTH: f32 = 448.0;
const ATLAS_HEIGHT: f32 = 420.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FaunaPlacement {
    pub x: u16,
    pub y: u16,
    pub kind: FaunaSprite,
    pub pose: FaunaPose,
    pub west: bool,
}

/// Build a textured overlay quad, leaving clip-edge UVs intact for Vulkan.
/// Underlying terrain is unchanged, and ownership of picking stays with the board.
pub fn projected(
    v: &WorldViewport, width: i32, height: i32, actor: FaunaPlacement,
) -> Option<[f32; 16]> {
    if width <= 0 || height <= 0 || !v.origin_x.is_finite() || !v.origin_y.is_finite()
        || !v.tile_pitch.is_finite() || v.tile_pitch <= 0.0 || actor.x >= 512 || actor.y >= 512
    { return None; }
    let px = (i32::from(actor.x) - i32::from(v.offset_x)) as f32;
    let py = (i32::from(actor.y) - i32::from(v.offset_y)) as f32;
    let foot_x = (px + 0.5).mul_add(v.tile_pitch, v.origin_x);
    let foot_y = (py + 0.85).mul_add(v.tile_pitch, v.origin_y);
    let edge = (v.tile_pitch * 1.25).floor().max(1.0);
    let left = (foot_x - edge * 0.5).floor();
    let right = left + edge;
    let bottom = foot_y.floor();
    let top = bottom - edge;
    if right <= 0.0 || left >= width as f32 || bottom <= 0.0 || top >= height as f32 {
        return None;
    }

    let id = fauna_atlas_id(actor.kind, actor.pose);
    Some(textured_rect(left,top,right,bottom,id,actor.west))
}

fn textured_rect(left: f32, top: f32, right: f32, bottom: f32, id:i16, west:bool) -> [f32;16] {
    let u = f32::from((id % 16) * 28 + 2);
    let v = f32::from((id / 16) * 28 + 2);
    let (u0, u1) = (u / ATLAS_WIDTH, (u + PIXELS_PER_ATLAS_TILE) / ATLAS_WIDTH);
    let (u0, u1) = if west { (u1, u0) } else { (u0, u1) };
    let (v0, v1) = (v / ATLAS_HEIGHT, (v + PIXELS_PER_ATLAS_TILE) / ATLAS_HEIGHT);
    [left,top,right,bottom,u0,v0,u1,v1,1.,1.,1.,1.,1.,1.,1.,1.]
}

/// Place the marker under the real animal tile using the same pixel-rounded
/// foot transform as both species, without changing the actor's sprite.
pub(crate) fn projected_focus(
    v: &WorldViewport, width: i32, height: i32, x: u16, y: u16,
) -> Option<[f32;16]> {
    let q = projected(v,width,height,FaunaPlacement {
        x,y,kind:FaunaSprite::Grazer,pose:FaunaPose::Idle,west:false,
    })?;
    let span = q[2] - q[0];
    let half_x = (span * 0.62).ceil();
    let half_y = (span * 0.21).ceil().max(2.);
    let center_x = (q[0]+q[2])*0.5;
    let center_y = (q[3] - span*0.10).floor();
    let (l,t,r,b) = (center_x-half_x, center_y-half_y, center_x+half_x, center_y+half_y);
    if r <= 0. || l >= width as f32 || b <= 0. || t >= height as f32 { return None; }
    Some(textured_rect(l,t,r,b,WILDLIFE_FOCUS_ATLAS_ID,false))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fauna_atlas::compose_fauna_atlas;
    fn view() -> WorldViewport {
        WorldViewport { offset_x: 100, offset_y: 100, cols: 30, rows: 20,
                        origin_x: 0.0, origin_y: 0.0, tile_pitch: 20.0 }
    }

    #[test]
    fn actor_animation_reuses_foot_anchor_and_real_atlas_cell() {
        let mut atlas = vec![0;448*420*4];
        assert!(compose_fauna_atlas(&mut atlas));
        let mut a = FaunaPlacement { x: 105, y: 103, kind: FaunaSprite::Grazer, pose: FaunaPose::Idle, west: false };
        let idle = projected(&view(), 600, 400, a).unwrap();
        for phase in 0..4 {
            a.pose = FaunaPose::Walk(phase);
            let step = projected(&view(), 600, 400, a).unwrap();
            assert_eq!(&idle[..4], &step[..4]);
            assert_ne!(&idle[4..8], &step[4..8]);
            let sx = (step[4] * ATLAS_WIDTH).round() as usize;
            let sy = (step[5] * ATLAS_HEIGHT).round() as usize;
            assert!((sy..sy+24).any(|y| (sx..sx+24).any(|x| atlas[(y*448+x)*4+3]>0)));
            a.west = true;
            let mirror = projected(&view(), 600, 400, a).unwrap();
            assert_eq!(&step[..4], &mirror[..4]);
            assert_eq!([step[4], step[6]], [mirror[6], mirror[4]]);
            a.west = false;
        }
    }

    #[test]
    fn screen_projection_culls_nonvisible_and_keeps_visible_slivers() {
        let mut a = FaunaPlacement { x: 0, y: 0, kind: FaunaSprite::Prowler, pose: FaunaPose::Walk(1), west: true };
        assert!(projected(&view(), 600, 400, a).is_none());
        a.x = 100;
        a.y = 100;
        let q = projected(&view(), 600, 400, a).unwrap();
        assert!(q[0] < 0.0 && q[2] > 0.0);
        assert!(projected(&view(), 0, 400, a).is_none());
    }
}
