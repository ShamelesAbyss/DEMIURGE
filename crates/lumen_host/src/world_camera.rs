//! Camera math for a viewport-clipped world submitted to EIDOLITH LUMEN.

pub const WORLD_SIDE: u16 = 512;
const SUBMISSION_MAX: u16 = 128;
const REFERENCE_VISIBLE_TILES: f64 = 80.0;
const WORLD_MAX: f64 = WORLD_SIDE as f64;
// A continuous interval spanning at most 126 tiles may need two extra
// boundary cells after floor/ceil. Never ask EIDOLITH for more than 128.
const MIN_ZOOM: f64 = REFERENCE_VISIBLE_TILES / (SUBMISSION_MAX - 2) as f64;
const MAX_ZOOM: f64 = 8.0;
const MAX_SCREEN_SIDE: i32 = 65_536;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldCamera {
    center_x: f64,
    center_y: f64,
    zoom: f64,
}

/// The row-major world window and pixel transform passed to LUMEN.
/// Origin is the top-left pixel coordinate of the tile at (offset_x,offset_y);
/// it is not clamped to the viewport and can be negative.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldViewport {
    pub offset_x: u16,
    pub offset_y: u16,
    pub cols: u16,
    pub rows: u16,
    pub origin_x: f32,
    pub origin_y: f32,
    pub tile_pitch: f32,
}

impl Default for WorldCamera {
    fn default() -> Self {
        Self {
            center_x: WORLD_MAX / 2.0,
            center_y: WORLD_MAX / 2.0,
            zoom: 1.0,
        }
    }
}

impl WorldCamera {
    /// Start at the default zoom on a bounded point in continuous world space.
    /// Camera coordinates are derived at load rather than saved in the file.
    pub(crate) fn centered_on(x: u16, y: u16) -> Option<Self> {
        if x >= WORLD_SIDE || y >= WORLD_SIDE {
            return None;
        }
        Some(Self { center_x: f64::from(x), center_y: f64::from(y), ..Self::default() })
    }

    pub(crate) fn recenter(&mut self, x: u16, y: u16) -> bool {
        let Some(center) = Self::centered_on(x, y) else { return false; };
        self.center_x = center.center_x;
        self.center_y = center.center_y;
        true
    }

    fn valid(self) -> bool {
        (0.0..=WORLD_MAX).contains(&self.center_x)
            && (0.0..=WORLD_MAX).contains(&self.center_y)
            && (MIN_ZOOM..=MAX_ZOOM).contains(&self.zoom)
    }

    /// Move the map in the direction of the input drag, measured in physical pixels.
    /// Invalid mutations leave this camera unchanged.
    pub fn pan(&mut self, dx: f32, dy: f32, width: i32, height: i32) -> Option<()> {
        let (width, height) = dimensions(width, height)?;
        if !self.valid() || !dx.is_finite() || !dy.is_finite() {
            return None;
        }
        let pitch = pitch(width, height, self.zoom);
        self.center_x = (self.center_x - f64::from(dx) / pitch).clamp(0.0, WORLD_MAX);
        self.center_y = (self.center_y - f64::from(dy) / pitch).clamp(0.0, WORLD_MAX);
        Some(())
    }

    /// Anchor zoom at a physical viewport pixel unless clamped by a world boundary.
    pub fn zoom_at(
        &mut self,
        factor: f32,
        anchor_x: f32,
        anchor_y: f32,
        width: i32,
        height: i32,
    ) -> Option<()> {
        let (width, height) = dimensions(width, height)?;
        let (ax, ay) = (f64::from(anchor_x), f64::from(anchor_y));
        if !self.valid()
            || !factor.is_finite()
            || factor <= 0.0
            || !(0.0..=width).contains(&ax)
            || !(0.0..=height).contains(&ay)
        {
            return None;
        }
        let new_zoom = (self.zoom * f64::from(factor)).clamp(MIN_ZOOM, MAX_ZOOM);
        if new_zoom != self.zoom {
            let old_pitch = pitch(width, height, self.zoom);
            let new_pitch = pitch(width, height, new_zoom);
            let (dx, dy) = (ax - width / 2.0, ay - height / 2.0);
            let anchor_world_x = self.center_x + dx / old_pitch;
            let anchor_world_y = self.center_y + dy / old_pitch;
            self.center_x = (anchor_world_x - dx / new_pitch).clamp(0.0, WORLD_MAX);
            self.center_y = (anchor_world_y - dy / new_pitch).clamp(0.0, WORLD_MAX);
            self.zoom = new_zoom;
        }
        Some(())
    }

    /// Build the smallest whole-tile window that intersects the physical viewport.
    pub fn viewport(&self, width: i32, height: i32) -> Option<WorldViewport> {
        let (w, h) = dimensions(width, height)?;
        if !self.valid() {
            return None;
        }
        let tile_pitch = pitch(w, h, self.zoom);
        let (offset_x, cols) = clipped_window(self.center_x, w, tile_pitch)?;
        let (offset_y, rows) = clipped_window(self.center_y, h, tile_pitch)?;
        let origin_x = w * 0.5 + (f64::from(offset_x) - self.center_x) * tile_pitch;
        let origin_y = h * 0.5 + (f64::from(offset_y) - self.center_y) * tile_pitch;
        Some(WorldViewport {
            offset_x,
            offset_y,
            cols,
            rows,
            origin_x: origin_x as f32,
            origin_y: origin_y as f32,
            tile_pitch: tile_pitch as f32,
        })
    }
}

fn dimensions(w: i32, h: i32) -> Option<(f64, f64)> {
    ((1..=MAX_SCREEN_SIDE).contains(&w) && (1..=MAX_SCREEN_SIDE).contains(&h))
        .then_some((f64::from(w), f64::from(h)))
}

fn pitch(w: f64, h: f64, zoom: f64) -> f64 {
    w.max(h) * zoom / REFERENCE_VISIBLE_TILES
}

fn clipped_window(center: f64, screen: f64, tile_pitch: f64) -> Option<(u16, u16)> {
    let half = screen / (2.0 * tile_pitch);
    let start = (center - half).floor().clamp(0.0, WORLD_MAX) as u16;
    let end = (center + half).ceil().clamp(0.0, WORLD_MAX) as u16;
    let count = end.checked_sub(start)?;
    (1..=SUBMISSION_MAX).contains(&count).then_some((start, count))
}

#[cfg(test)]
mod tests {
    use super::*;

    // A pixel coordinate mapped back using the public renderer transform.
    fn world_at(v: WorldViewport, x: f32, y: f32) -> (f32, f32) {
        (
            f32::from(v.offset_x) + (x - v.origin_x) / v.tile_pitch,
            f32::from(v.offset_y) + (y - v.origin_y) / v.tile_pitch,
        )
    }

    fn approx(a: f32, b: f32) {
        assert!((a - b).abs() < 0.002, "{a} != {b}");
    }

    #[test]
    fn centered_and_exactly_aligned_board_has_no_extra_boundary_cell() {
        let c = WorldCamera::default();
        let v = c.viewport(800, 600).unwrap();
        assert_eq!((v.offset_x, v.offset_y, v.cols, v.rows), (216, 226, 80, 60));
        assert_eq!((v.origin_x, v.origin_y, v.tile_pitch), (0.0, 0.0, 10.0));
    }

    #[test]
    fn clipped_corners_have_correct_world_bounds_and_nonzero_window() {
        let mut c = WorldCamera::default();
        c.pan(1.0e10, -1.0e10, 800, 600).unwrap();
        let v = c.viewport(800, 600).unwrap();
        assert_eq!((v.offset_x, v.offset_y, v.cols, v.rows), (0, 482, 40, 30));
        approx(v.origin_x, 400.0);
        approx(v.origin_y, 0.0);
        let on_skinny_screen = c.viewport(1, 65_536).unwrap();
        assert_eq!(on_skinny_screen.cols, 1);
        c.pan(-1.0e10, 1.0e10, 800, 600).unwrap();
        let v = c.viewport(800, 600).unwrap();
        assert_eq!((v.offset_x, v.offset_y, v.cols, v.rows), (472, 0, 40, 30));
        approx(v.origin_y, 300.0);
    }

    #[test]
    fn negative_drag_increases_world_coordinate_and_keeps_overlap() {
        let mut c = WorldCamera::default();
        let before = c.viewport(800, 600).unwrap();
        c.pan(-15.0, -10.0, 800, 600).unwrap();
        let after = c.viewport(800, 600).unwrap();
        assert_eq!((after.offset_x, after.cols), (217, 81));
        assert_eq!((after.offset_y, after.rows), (227, 60));
        assert_eq!(after.origin_x, -5.0);
        let p = world_at(before, 400.0, 300.0);
        let q = world_at(after, 400.0, 300.0);
        approx(q.0 - p.0, 1.5);
        approx(q.1 - p.1, 1.0);
        assert!(after.offset_x < before.offset_x + before.cols);
        assert!(after.offset_y < before.offset_y + before.rows);
    }

    #[test]
    fn rotation_keeps_center_and_uses_physical_dimensions() {
        let mut c = WorldCamera::default();
        c.pan(-123.0, 98.0, 900, 600).unwrap();
        let landscape = c.viewport(900, 600).unwrap();
        let portrait = c.viewport(600, 900).unwrap();
        let lp = world_at(landscape, 450.0, 300.0);
        let pp = world_at(portrait, 300.0, 450.0);
        approx(lp.0, pp.0);
        approx(lp.1, pp.1);
        assert!(landscape.cols > landscape.rows);
        assert!(portrait.cols < portrait.rows);
    }

    #[test]
    fn pinch_preserves_focal_world_point_and_caps_the_zoom() {
        let mut c = WorldCamera::default();
        let anchor = (654.5, 101.25);
        let before = c.viewport(800, 600).unwrap();
        c.zoom_at(2.7, anchor.0, anchor.1, 800, 600).unwrap();
        let after = c.viewport(800, 600).unwrap();
        let a = world_at(before, anchor.0, anchor.1);
        let b = world_at(after, anchor.0, anchor.1);
        approx(a.0, b.0);
        approx(a.1, b.1);
        c.zoom_at(f32::MAX, 400.0, 300.0, 800, 600).unwrap();
        assert_eq!(c.viewport(800, 600).unwrap().tile_pitch, 80.0);
    }

    #[test]
    fn minimum_zoom_window_remains_bounded_across_fractional_pans_and_resizes() {
        for (w, h) in [(1, 16384), (512, 512), (1080, 2317), (1536, 1024), (65536, 9)] {
            let mut c = WorldCamera::default();
            c.zoom_at(f32::MIN_POSITIVE, w as f32 / 2.0, h as f32 / 2.0, w, h).unwrap();
            for i in 0..48 {
                c.pan(i as f32 * 0.71, -(i as f32) * 0.39, w, h).unwrap();
                let v = c.viewport(w, h).unwrap();
                assert!((1..=128).contains(&v.cols));
                assert!((1..=128).contains(&v.rows));
                assert!(v.offset_x + v.cols <= WORLD_SIDE);
                assert!(v.offset_y + v.rows <= WORLD_SIDE);
            }
        }
    }

    #[test]
    fn nonfinite_and_invalid_gestures_do_not_mutate_camera() {
        let mut c = WorldCamera::default();
        let initial = c;
        assert!(c.pan(f32::INFINITY, 0.0, 10, 10).is_none());
        assert!(c.pan(0.0, 0.0, 0, 10).is_none());
        assert!(c.zoom_at(f32::NAN, 5.0, 5.0, 10, 10).is_none());
        assert!(c.zoom_at(3.0, -1.0, 5.0, 10, 10).is_none());
        assert!(c.zoom_at(0.0, 5.0, 5.0, 10, 10).is_none());
        assert!(c.viewport(-1, 10).is_none());
        assert!(c.viewport(i32::MAX, 10).is_none());
        assert_eq!(c, initial);
        c.center_x = f64::NAN;
        assert!(c.viewport(10, 10).is_none());
    }
}
