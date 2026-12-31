//! Presentation-only rounding where exactly one quadrant differs at a shoreline vertex.
//! Uses three paint masks in the existing AESTHERA texture; flips UVs for four corners.
//! No terrain, picking, hydraulics, memory of a frame, or save state is modified.

use crate::painterly_atlas::PAINTERLY_ATLAS_SELECTOR;

const MAX_CELLS: usize = 128 * 128;
const MAX_SHORE_QUADS: usize = 128;
const MIN_PITCH: f32 = 12.0;
const RADIUS: f32 = 0.42;
const ATLAS: f32 = 2048.0;
const FROZEN_LAKE_ID: u8 = 132;

#[derive(Clone, Copy)]
enum Paint {
    Shallow = 0,
    Deep = 1,
    Silt = 2,
}

impl Paint {
    fn uv(self, flip_x: bool, flip_y: bool) -> [f32; 4] {
        // Authored allocation strips at x=1512,1548,1584. Each 36² allocation
        // contains a 32² frame with 2px extruded linear-sampling gutters.
        let x = 1514.0 + self as u8 as f32 * 36.0;
        let (mut u0, mut v0, mut u1, mut v1) = (x, 2.0, x + 32.0, 34.0);
        if flip_x {
            std::mem::swap(&mut u0, &mut u1);
        }
        if flip_y {
            std::mem::swap(&mut v0, &mut v1);
        }
        [u0 / ATLAS, v0 / ATLAS, u1 / ATLAS, v1 / ATLAS]
    }
}

/// Called after water and before life overlays, at native stride only.
/// Skip unknown masks, runoff, ice, protected cells and high cliff steps; diagonal
/// saddles are intentionally unchanged. Center is scanned first so budget
/// exhaustion does not preferentially omit the area the player is inspecting.
#[allow(clippy::too_many_arguments)]
pub(crate) fn emit_rounded_shores(
    water: &[u8],
    elevations: &[u8],
    protected: &[bool],
    terrain: &[u8],
    cols: usize,
    rows: usize,
    origin: [f32; 2],
    pitch: f32,
    daylight: f32,
    floats: &mut Vec<f32>,
    flags: &mut Vec<i32>,
) -> bool {
    let Some(n) = cols.checked_mul(rows) else {
        return false;
    };
    if cols < 2 || rows < 2 || cols > 128 || rows > 128 || n > MAX_CELLS
        || [water.len(), elevations.len(), protected.len(), terrain.len()].into_iter().any(|len| len != n)
        || !(MIN_PITCH..=2048.0).contains(&pitch)
        || !origin.iter().all(|v| v.is_finite() && v.abs() < 1.0e7)
        || !daylight.is_finite()
        || flags.len().checked_mul(16) != Some(floats.len())
    {
        return false;
    }

    let first = flags.len();
    let tint = (0.72 + 0.48 * daylight.clamp(0.0, 1.0)).min(1.0);
    let extent = pitch * RADIUS;
    for center_pass in [true, false] {
        for y in 1..rows {
            for x in 1..cols {
                let is_center = (cols / 4..cols - cols / 4).contains(&x)
                    && (rows / 4..rows - rows / 4).contains(&y);
                if is_center != center_pass {
                    continue;
                }
                let se = y * cols + x;
                let corners = [se - cols - 1, se - cols, se - 1, se];
                if corners.iter().any(|&i| protected[i] || water[i] > 3 || terrain[i] == FROZEN_LAKE_ID) {
                    continue;
                }
                let wets = corners.map(|i| water[i] != 0);
                let wet_count = wets.into_iter().filter(|&wet| wet).count();
                if wet_count != 1 && wet_count != 3 {
                    continue;
                }
                let heights = corners.map(|i| elevations[i]);
                if heights.iter().max().unwrap() - heights.iter().min().unwrap() > 32 {
                    continue;
                }

                let lone_is_wet = wet_count == 1;
                let lone = wets.iter().position(|&wet| wet == lone_is_wet).unwrap();
                let paint = if lone_is_wet {
                    Paint::Silt
                } else if corners.into_iter().filter(|&i| water[i] == 2).count() >= 2 {
                    Paint::Deep
                } else {
                    Paint::Shallow
                };
                let west = lone.is_multiple_of(2);
                let north = lone < 2;
                let vx = origin[0] + x as f32 * pitch;
                let vy = origin[1] + y as f32 * pitch;
                let (x0, x1) = if west { (vx - extent, vx) } else { (vx, vx + extent) };
                let (y0, y1) = if north { (vy - extent, vy) } else { (vy, vy + extent) };
                floats.extend_from_slice(&[x0, y0, x1, y1]);
                floats.extend_from_slice(&paint.uv(west, north));
                floats.extend_from_slice(&[tint, tint, tint, 1.0, tint, tint, tint, 1.0]);
                flags.push(PAINTERLY_ATLAS_SELECTOR);
                if flags.len() - first == MAX_SHORE_QUADS {
                    return true;
                }
            }
        }
    }
    flags.len() != first
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(mask: [u8; 4], elev: [u8; 4], protected: [bool; 4], terrain: [u8; 4]) -> Vec<f32> {
        let mut floats = Vec::new();
        let mut flags = Vec::new();
        let changed = emit_rounded_shores(&mask, &elev, &protected, &terrain, 2, 2, [8.0, 12.0],
            24.0, 0.75, &mut floats, &mut flags);
        assert_eq!(changed, !flags.is_empty());
        assert_eq!(floats.len(), flags.len() * 16);
        assert!(flags.iter().all(|&f| f == PAINTERLY_ATLAS_SELECTOR));
        floats
    }

    #[test]
    fn rounded_vertex_contained_in_lone_quadrant_with_expected_atlas_flips() {
        for lone in 0..4 {
            for lone_wet in [false, true] {
                let mut wet = [if lone_wet { 0 } else { 2 }; 4];
                wet[lone] = if lone_wet { 2 } else { 0 };
                let f = draw(wet, [15; 4], [false; 4], [35; 4]);
                assert_eq!(f.len(), 16);
                let vx = 8.0 + 24.0;
                let vy = 12.0 + 24.0;
                let west = lone % 2 == 0;
                let north = lone < 2;
                assert_eq!(f[if west { 2 } else { 0 }], vx);
                assert_eq!(f[if north { 3 } else { 1 }], vy);
                let paint = if lone_wet { Paint::Silt } else { Paint::Deep };
                assert_eq!(f[4..8], paint.uv(west, north));
                assert_eq!(f[8..12], f[12..16]);
                assert!(f[8] >= 0.72 && f[8] <= 1.0);
            }
        }
    }

    #[test]
    fn skips_straights_diagonal_saddles_runoff_invalid_water_ice_and_hazards() {
        for mask in [[0, 1, 0, 1], [1, 0, 0, 1], [0; 4], [2; 4], [0, 2, 4, 1], [1, 2, 5, 0]] {
            assert!(draw(mask, [15; 4], [false; 4], [35; 4]).is_empty());
        }
        let corner = [1, 2, 2, 0];
        assert!(draw(corner, [15; 4], [false, true, false, false], [35; 4]).is_empty());
        assert!(draw(corner, [15; 4], [false; 4], [35, 35, 35, 132]).is_empty());
        assert!(draw(corner, [15, 15, 15, 49], [false; 4], [35; 4]).is_empty());
        let f = draw([1, 1, 2, 0], [15; 4], [false; 4], [35; 4]);
        assert_eq!(f[4..8], Paint::Shallow.uv(false, false));
    }

    #[test]
    fn budget_is_hard_bounded_and_invalid_inputs_do_not_touch_outputs() {
        let rows = 64;
        let cols = 64;
        let n = cols * rows;
        let mask: Vec<u8> = (0..n).map(|i| u8::from(i % cols % 2 == 0 && i / cols % 2 == 0)).collect();
        let elev = vec![15; n];
        let protected = vec![false; n];
        let terrain = vec![35; n];
        for real_pitch in [11.9, f32::NAN, 24.0] {
            let mut floats = vec![0.0; 16];
            let mut flags = vec![0];
            let changed = emit_rounded_shores(&mask, &elev, &protected, &terrain, cols, rows,
                [0.0, 0.0], real_pitch, 0.25, &mut floats, &mut flags);
            assert_eq!(changed, real_pitch == 24.0);
            assert_eq!(flags.len(), 1 + if changed { MAX_SHORE_QUADS } else { 0 });
            assert_eq!(floats.len(), flags.len()*16);
        }
    }
}
