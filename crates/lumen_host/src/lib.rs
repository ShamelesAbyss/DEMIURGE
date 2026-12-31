//! Rust-side camera and synthesized texture data for EIDOLITH's Android LUMEN host.
#![deny(unsafe_op_in_unsafe_fn)]

pub mod aesthera_atlas;
pub mod aesthera_terrain;
pub mod apotheosis_ffi;
pub mod aurelia_atlas;
mod camp_panel;
mod camp_routes;
pub mod celestial_atlas;
pub mod celestial_fx;
pub mod climate_view;
pub mod diorama_scene;
mod ethelia_atlas;
mod realm_water;
mod realm_relief;
mod realm_footpaths;
mod realm_shoreline;
mod realm_cascades;
mod realm_brushfire;
mod realm_season_visual;
pub mod fauna_atlas;
pub mod fauna_quad;
pub mod lumen_lighting;
pub mod morphos_anim;
pub mod observatory_panel;
pub mod painterly_atlas;
pub mod region_wildlife;
pub mod settlement_atlas;
pub mod shoreline_atlas;
pub mod sovereign_ui;
pub mod sovereign_ui_atlas;
pub mod terrain_atlas;
pub mod terrain_toolbar;
pub mod titanheart_budget;
pub mod surface_overlay;
pub mod world_camera;
pub mod world_frame;
pub mod world_pick;
mod world_ffi;

const ATLAS_WIDTH: usize = 448;
const ATLAS_HEIGHT: usize = 420;
const STRIDE: usize = 28;
const TILE: usize = 24;
const PADDING: usize = 2;
const ATLAS_BYTES: usize = ATLAS_WIDTH * ATLAS_HEIGHT * 4;
const MIN_ZOOM: f32 = 0.25;
const MAX_ZOOM: f32 = 8.0;
const MAX_PAN: f32 = 64.0;

/// Screen offset in units of the viewport's shorter edge; zoom is a multiplier.
#[repr(C)]
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct DmCamera {
    pub pan_x: f32,
    pub pan_y: f32,
    pub zoom: f32,
}

impl Default for DmCamera {
    fn default() -> Self {
        Self { pan_x: 0.0, pan_y: 0.0, zoom: 1.0 }
    }
}

impl DmCamera {
    fn valid(self) -> bool {
        self.pan_x.abs() <= MAX_PAN
            && self.pan_y.abs() <= MAX_PAN
            && (MIN_ZOOM..=MAX_ZOOM).contains(&self.zoom)
    }

    fn pan(&mut self, dx: f32, dy: f32, width: i32, height: i32) -> Option<()> {
        let edge = edge(width, height)?;
        if !self.valid() || !dx.is_finite() || !dy.is_finite() {
            return None;
        }
        self.pan_x = (self.pan_x + dx / edge).clamp(-MAX_PAN, MAX_PAN);
        self.pan_y = (self.pan_y + dy / edge).clamp(-MAX_PAN, MAX_PAN);
        Some(())
    }

    fn zoom_at(
        &mut self,
        factor: f32,
        anchor_x: f32,
        anchor_y: f32,
        width: i32,
        height: i32,
    ) -> Option<()> {
        let edge = edge(width, height)?;
        if !self.valid()
            || !factor.is_finite()
            || factor <= 0.0
            || !(0.0..=width as f32).contains(&anchor_x)
            || !(0.0..=height as f32).contains(&anchor_y)
        {
            return None;
        }
        let next = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        let ratio = next / self.zoom;
        let x = (anchor_x - width as f32 * 0.5) / edge;
        let y = (anchor_y - height as f32 * 0.5) / edge;
        self.pan_x = (x + (self.pan_x - x) * ratio).clamp(-MAX_PAN, MAX_PAN);
        self.pan_y = (y + (self.pan_y - y) * ratio).clamp(-MAX_PAN, MAX_PAN);
        self.zoom = next;
        Some(())
    }

    fn board(self, width: i32, height: i32) -> Option<[f32; 3]> {
        let edge = edge(width, height)?;
        if !self.valid() {
            return None;
        }
        let pitch = edge * 0.44 * self.zoom;
        let x = (width as f32 * 0.5 + edge * self.pan_x) - pitch * 0.5;
        let y = (height as f32 * 0.5 + edge * self.pan_y) - pitch * 0.5;
        Some([x, y, pitch])
    }
}

fn edge(width: i32, height: i32) -> Option<f32> {
    (width > 0 && height > 0).then_some(width.min(height) as f32)
}

fn marker_pixel(x: usize, y: usize) -> [u8; 4] {
    let dx = (x as i32 * 2 - 23).abs();
    let dy = (y as i32 * 2 - 23).abs();
    let diamond = dx + dy;
    let radius = dx * dx + dy * dy;
    let noise = ((x * 91 + y * 157 + ((x * y) ^ (x + y)) * 35) % 12) as u8;
    match (x, y) {
        (0 | 23, _) | (_, 0 | 23) => [28, 34, 48, 255],
        _ if (15..=17).contains(&diamond) => [222, 181, 99, 255],
        _ if diamond <= 5 => [239, 217, 150, 255],
        _ if (260..=325).contains(&radius) => [62, 114, 123, 255],
        _ if dx == 1 || dy == 1 => [42, 78, 87, 255],
        _ => [11 + noise, 36 + noise, 49 + noise, 255],
    }
}

fn marker_atlas(out: &mut [u8]) -> bool {
    if out.len() != ATLAS_BYTES {
        return false;
    }
    out.fill(0);
    // EIDOLITH tile zero has its 24×24 interior at (2,2). Duplicated gutters
    // extend the nearest texel, not neighboring atlas slots.
    for ay in 0..STRIDE {
        for ax in 0..STRIDE {
            let x = ax.saturating_sub(PADDING).min(TILE - 1);
            let y = ay.saturating_sub(PADDING).min(TILE - 1);
            let start = (ay * ATLAS_WIDTH + ax) * 4;
            out[start..start + 4].copy_from_slice(&marker_pixel(x, y));
        }
    }
    true
}

/// # Safety
/// A non-null camera must point to a live, aligned, exclusively borrowed DmCamera.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_camera_pan(
    camera: *mut DmCamera,
    dx: f32,
    dy: f32,
    width: i32,
    height: i32,
) -> i32 {
    // SAFETY: pointer validity and exclusivity are provided by the caller.
    unsafe { camera.as_mut() }
        .is_some_and(|c| c.pan(dx, dy, width, height).is_some()) as i32
}

/// # Safety
/// A non-null camera must point to a live, aligned, exclusively borrowed DmCamera.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_camera_zoom(
    camera: *mut DmCamera,
    factor: f32,
    anchor_x: f32,
    anchor_y: f32,
    width: i32,
    height: i32,
) -> i32 {
    // SAFETY: pointer validity and exclusivity are provided by the caller.
    unsafe { camera.as_mut() }
        .is_some_and(|c| c.zoom_at(factor, anchor_x, anchor_y, width, height).is_some()) as i32
}

/// # Safety
/// The camera and output, when non-null, must be valid, aligned, nonoverlapping,
/// and accessible for a DmCamera read and three f32 writes respectively.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_camera_board(
    camera: *const DmCamera,
    width: i32,
    height: i32,
    out_origin_pitch: *mut f32,
) -> i32 {
    if out_origin_pitch.is_null() {
        return 0;
    }
    // SAFETY: the caller provides a readable camera and a disjoint writable output.
    let Some(board) = unsafe { camera.as_ref() }.and_then(|c| c.board(width, height)) else {
        return 0;
    };
    unsafe { core::ptr::copy_nonoverlapping(board.as_ptr(), out_origin_pitch, 3) };
    1
}

/// # Safety
/// If len equals 448×420×4 and out is non-null, out must be a writable,
/// exclusively borrowed buffer containing that many initialized bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_make_marker_atlas(out: *mut u8, len: i32) -> i32 {
    if out.is_null() || len != ATLAS_BYTES as i32 {
        return 0;
    }
    // SAFETY: exact length checked; buffer validity is the caller's contract.
    marker_atlas(unsafe { core::slice::from_raw_parts_mut(out, ATLAS_BYTES) }) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(actual: f32, expected: f32) {
        assert!((actual - expected).abs() < 0.001, "{actual} != {expected}");
    }

    #[test]
    fn camera_centers_and_keeps_normalized_pan_on_rotation() {
        let mut c = DmCamera::default();
        let a = c.board(800, 600).unwrap();
        close(a[0] + a[2] / 2.0, 400.0);
        close(a[1] + a[2] / 2.0, 300.0);
        c.pan(120.0, -60.0, 800, 600).unwrap();
        let b = c.board(900, 1200).unwrap();
        close((b[0] + b[2] / 2.0 - 450.0) / 900.0, 0.2);
        close((b[1] + b[2] / 2.0 - 600.0) / 900.0, -0.1);
    }

    #[test]
    fn zoom_keeps_world_point_under_the_fingers() {
        let mut c = DmCamera::default();
        c.pan(-20.0, 10.0, 800, 600).unwrap();
        let a = c.board(800, 600).unwrap();
        c.zoom_at(2.3, 337.0, 226.0, 800, 600).unwrap();
        let b = c.board(800, 600).unwrap();
        close((337.0 - a[0]) / a[2], (337.0 - b[0]) / b[2]);
        close((226.0 - a[1]) / a[2], (226.0 - b[1]) / b[2]);
    }

    #[test]
    fn invalid_input_does_not_mutate_and_zoom_is_bounded() {
        let mut c = DmCamera::default();
        assert!(c.pan(f32::NAN, 1.0, 10, 10).is_none());
        assert!(c.zoom_at(0.0, 5.0, 5.0, 10, 10).is_none());
        assert!(c.zoom_at(2.0, 11.0, 5.0, 10, 10).is_none());
        assert!(c.board(10, 0).is_none());
        assert_eq!(c, DmCamera::default());
        c.zoom_at(f32::MAX, 5.0, 5.0, 10, 10).unwrap();
        assert_eq!(c.zoom, MAX_ZOOM);
        c.zoom_at(f32::MIN_POSITIVE, 5.0, 5.0, 10, 10).unwrap();
        assert_eq!(c.zoom, MIN_ZOOM);
    }

    #[test]
    fn atlas_is_deterministic_and_clamps_gutters_to_tile_zero() {
        let mut a = vec![127; ATLAS_BYTES];
        let mut b = vec![255; ATLAS_BYTES];
        assert!(marker_atlas(&mut a));
        assert!(marker_atlas(&mut b));
        assert_eq!(a, b);
        let texel = |x, y| {
            let i: usize = (y * ATLAS_WIDTH + x) * 4;
            &a[i..i + 4]
        };
        assert_eq!(texel(0, 9), texel(2, 9));
        assert_eq!(texel(27, 9), texel(25, 9));
        assert_eq!(texel(11, 0), texel(11, 2));
        assert_eq!(texel(11, 27), texel(11, 25));
        assert_eq!(texel(28, 0), [0; 4]);
        assert_eq!(texel(0, 28), [0; 4]);
        assert_ne!(texel(13, 13), texel(2, 2));
    }

    #[test]
    fn ffi_returns_zero_for_nulls_or_invalid_lengths() {
        let mut camera = DmCamera::default();
        let mut out = [91.0; 3];
        let mut one_byte = [17; 1];
        // SAFETY: null inputs are explicitly rejected; non-null buffers meet each
        // accepted input's stated size, and the invalid atlas length is rejected.
        unsafe {
            assert_eq!(dm_camera_pan(core::ptr::null_mut(), 0.0, 0.0, 5, 5), 0);
            assert_eq!(dm_camera_board(&camera, 5, 0, out.as_mut_ptr()), 0);
            assert_eq!(out, [91.0; 3]);
            assert_eq!(dm_camera_zoom(&mut camera, 1.8, 4.0, 3.0, 10, 10), 1);
            assert_eq!(dm_camera_board(&camera, 5, 5, out.as_mut_ptr()), 1);
            assert_eq!(dm_make_marker_atlas(one_byte.as_mut_ptr(), 1), 0);
            assert_eq!(one_byte, [17; 1]);
        }
    }
}
