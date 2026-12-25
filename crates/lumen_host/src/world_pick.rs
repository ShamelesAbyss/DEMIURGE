//! Map physical SurfaceView coordinates to the actual LUMEN terrain quads.
//!
//! LUMEN floors each tile edge independently. Inverting the unrounded camera
//! transform would put a fractional strip on the wrong tile.
use crate::world_camera::{WORLD_SIDE, WorldViewport};

const MAX_TILES_PER_AXIS: u16 = 128; // pinned LUMEN CPU quad builder bound
const MAX_SURFACE_SIDE: i32 = 65_536; // same domain as WorldCamera

/// Pick a global tile at a physical surface pixel, in top-left coordinates.
///
/// Each rendered rectangle is half-open: its top and left edges belong to it;
/// its bottom and right edges do not. Pixels on the unused part of the display,
/// including beyond a clipped world boundary, have no tile. Pass the viewport
/// and the physical surface dimensions associated with the same submission.
pub fn pick_world_tile(
    view: &WorldViewport,
    width: i32,
    height: i32,
    pixel_x: f32,
    pixel_y: f32,
) -> Option<(u16, u16)> {
    if !(1..=MAX_SURFACE_SIDE).contains(&width)
        || !(1..=MAX_SURFACE_SIDE).contains(&height)
        || !(0.0..width as f32).contains(&pixel_x)
        || !(0.0..height as f32).contains(&pixel_y)
        || !(view.tile_pitch.is_finite() && view.tile_pitch > 0.0)
    {
        return None;
    }
    let x = axis_pick(pixel_x, view.origin_x, view.tile_pitch, view.offset_x, view.cols)?;
    let y = axis_pick(pixel_y, view.origin_y, view.tile_pitch, view.offset_y, view.rows)?;
    Some((x, y))
}

fn axis_pick(pixel: f32, origin: f32, pitch: f32, offset: u16, count: u16) -> Option<u16> {
    if !origin.is_finite()
        || !(1..=MAX_TILES_PER_AXIS).contains(&count)
        || offset.checked_add(count).is_none_or(|end| end > WORLD_SIDE)
    {
        return None;
    }
    // NDK r27c AArch64 -O2 emits FMADD and FRINTM for the pinned C++ expression
    // std::floor(frame.origin_x + static_cast<float>(c) * u). Keep the single
    // f32 rounding step so picks still agree when an edge rounds to an integer.
    let boundary = |i| f32::from(i).mul_add(pitch, origin).floor();
    let first = boundary(0);
    let last = boundary(count);
    if !last.is_finite() || !(first..last).contains(&pixel) {
        return None;
    }

    // Find the rightmost boundary not greater than the pixel. Repeated
    // boundaries from a subpixel pitch describe zero-area tiles; this search
    // skips them without ambiguity and never extends past the declared window.
    let (mut left, mut right) = (0, count);
    while right - left > 1 {
        let mid = left + (right - left) / 2;
        if boundary(mid) <= pixel {
            left = mid;
        } else {
            right = mid;
        }
    }
    Some(offset + left)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world_camera::WorldCamera;

    fn view() -> WorldViewport {
        WorldViewport {
            offset_x: 20,
            offset_y: 40,
            cols: 4,
            rows: 3,
            origin_x: -2.4,
            origin_y: 3.7,
            tile_pitch: 4.6,
        }
    }

    #[test]
    fn fractional_quads_use_floored_boundaries_and_clip_to_screen() {
        let v = view();
        // Floored x: -3, 2, 6, 11, 16; floored y: 3, 8, 12, 17.
        assert_eq!(pick_world_tile(&v, 30, 30, 0.0, 3.0), Some((20, 40)));
        assert_eq!(pick_world_tile(&v, 30, 30, 1.9, 7.9), Some((20, 40)));
        assert_eq!(pick_world_tile(&v, 30, 30, 2.0, 8.0), Some((21, 41)));
        assert_eq!(pick_world_tile(&v, 30, 30, 6.0, 12.0), Some((22, 42)));
        assert_eq!(pick_world_tile(&v, 30, 30, 11.0, 16.9), Some((23, 42)));
        for (x, y) in [(-0.1, 3.0), (0.0, 2.9), (15.0, 17.0), (16.0, 8.0)] {
            assert_eq!(pick_world_tile(&v, 30, 30, x, y), None);
        }
        assert_eq!(pick_world_tile(&v, 8, 10, 7.99, 9.99), Some((22, 41)));
        assert_eq!(pick_world_tile(&v, 8, 10, 8.0, 9.99), None);
        assert_eq!(pick_world_tile(&v, 8, 10, 7.99, 10.0), None);
    }

    #[test]
    fn fused_rounding_and_repeated_edges_choose_the_drawn_tile() {
        let v = WorldViewport {
            offset_x: 0,
            offset_y: 0,
            cols: 20,
            rows: 4,
            origin_x: -5.0,
            origin_y: 0.0,
            tile_pitch: 0.7,
        };
        let separately_rounded = (10.0f32 * v.tile_pitch + v.origin_x).floor();
        let fused = 10.0f32.mul_add(v.tile_pitch, v.origin_x).floor();
        assert_eq!((separately_rounded, fused), (2.0, 1.0));
        // Row 0 has no pixel area, and tile 10 starts exactly at x=1
        // with the actual fused AArch64 boundary.
        assert_eq!(pick_world_tile(&v, 20, 20, 1.0, 0.0), Some((10, 1)));
        assert_eq!(pick_world_tile(&v, 20, 20, 8.99, 1.5), Some((19, 2)));
        assert_eq!(pick_world_tile(&v, 20, 20, 9.0, 1.5), None);
    }

    #[test]
    fn rejects_invalid_geometry_even_at_pathological_limits() {
        let v = view();
        for v in [
            WorldViewport { cols: 0, ..v },
            WorldViewport { rows: 129, ..v },
            WorldViewport { offset_x: u16::MAX, ..v },
            WorldViewport { offset_y: WORLD_SIDE - 1, ..v },
            WorldViewport { tile_pitch: -1.0, ..v },
            WorldViewport { tile_pitch: 0.0, ..v },
            WorldViewport { tile_pitch: f32::NAN, ..v },
            WorldViewport { tile_pitch: f32::INFINITY, ..v },
            WorldViewport { tile_pitch: f32::MAX, ..v },
            WorldViewport { origin_x: f32::NEG_INFINITY, ..v },
            WorldViewport { origin_y: f32::NAN, ..v },
            WorldViewport { origin_x: 100.0, ..v },
            WorldViewport { origin_x: -100.0, ..v },
            WorldViewport { tile_pitch: f32::from_bits(1), ..v },
        ] {
            assert_eq!(pick_world_tile(&v, 30, 30, 5.0, 5.0), None, "{v:?}");
        }
        for (w, h, x, y) in [
            (0, 30, 5.0, 5.0),
            (30, -1, 5.0, 5.0),
            (65_537, 30, 5.0, 5.0),
            (30, 30, f32::NAN, 5.0),
            (30, 30, 5.0, f32::INFINITY),
        ] {
            assert_eq!(pick_world_tile(&v, w, h, x, y), None);
        }
        let corner = WorldViewport {
            offset_x: WORLD_SIDE - 1,
            offset_y: WORLD_SIDE - 1,
            cols: 1,
            rows: 1,
            origin_x: 65_535.0,
            origin_y: 65_535.0,
            tile_pitch: 1.0,
        };
        assert_eq!(
            pick_world_tile(&corner, 65_536, 65_536, 65_535.0, 65_535.0),
            Some((511, 511))
        );
        assert_eq!(pick_world_tile(&corner, 65_536, 65_536, 65_536.0, 65_535.0), None);
    }

    fn reference(
        view: &WorldViewport,
        width: i32,
        height: i32,
        x: f32,
        y: f32,
    ) -> Option<(u16, u16)> {
        if !(0.0..width as f32).contains(&x) || !(0.0..height as f32).contains(&y) {
            return None;
        }
        // Linear scan and separately written cross-language reference for
        // the sane camera inputs below: exact f64 evaluation then f32 round.
        let axis = |p, origin, offset, count| {
            let edge = |i| {
                ((f64::from(i) * f64::from(view.tile_pitch) + f64::from(origin)) as f32).floor()
            };
            (0..count).find(|&i| (edge(i)..edge(i + 1)).contains(&p)).map(|i| offset + i)
        };
        Some((
            axis(x, view.origin_x, view.offset_x, view.cols)?,
            axis(y, view.origin_y, view.offset_y, view.rows)?,
        ))
    }

    #[test]
    fn camera_gestures_match_reference_scan_at_and_around_edges() {
        let mut cam = WorldCamera::default();
        for (width, height, dx, dy, factor) in [
            (1080, 1920, 8.5, -13.0, 1.271),
            (1920, 1080, -260.0, 160.0, 0.73),
            (645, 427, 20_000.0, -20_000.0, 0.001),
            (131, 251, -20_000.0, 20_000.0, 16.0),
            (1, 1, 0.0, 0.0, 0.01),
        ] {
            let (cx, cy) = (width as f32 * 0.6, height as f32 * 0.4);
            cam.pan(dx, dy, width, height).unwrap();
            cam.zoom_at(factor, cx, cy, width, height).unwrap();
            let v = cam.viewport(width, height).unwrap();
            let xs: Vec<_> = (0..=v.cols)
                .flat_map(|i| {
                    let edge = f32::from(i).mul_add(v.tile_pitch, v.origin_x).floor();
                    [edge - 0.25, edge, edge + 0.25]
                })
                .chain([-0.1, 0.0, cx, width as f32 - 0.25, width as f32])
                .collect();
            let ys: Vec<_> = (0..=v.rows)
                .flat_map(|i| {
                    let edge = f32::from(i).mul_add(v.tile_pitch, v.origin_y).floor();
                    [edge - 0.25, edge, edge + 0.25]
                })
                .chain([-0.1, 0.0, cy, height as f32 - 0.25, height as f32])
                .collect();
            for &x in &xs {
                for &y in &ys {
                    assert_eq!(
                        pick_world_tile(&v, width, height, x, y),
                        reference(&v, width, height, x, y),
                        "{width}×{height} @ ({x}, {y}): {v:?}"
                    );
                }
            }
        }
    }
}
