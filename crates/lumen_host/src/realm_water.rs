//! Presentation-only ocean motion composited through LUMEN's solid quads.
//! Coordinates are world-aligned; gameplay time, terrain and saves stay untouched.

const MAX_WATER_QUADS: usize = 360;
const MAX_CELLS: usize = 20_000;
const TAU: f32 = std::f32::consts::TAU;
const DIRS: [(isize, isize); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

#[inline]
fn hash(x: usize, y: usize) -> u32 {
    let mut value = (x as u32).wrapping_mul(0x85eb_ca6b) ^ (y as u32).wrapping_mul(0xc2b2_ae35);
    value ^= value >> 16;
    value = value.wrapping_mul(0x7feb_352d);
    value ^= value >> 15;
    value.wrapping_mul(0x846c_a68b) ^ (value >> 16)
}

fn append(rect: [f32; 4], rgb: [f32; 3], alpha: f32, floats: &mut Vec<f32>, flags: &mut Vec<i32>) {
    let [r, g, b] = rgb;
    floats.extend_from_slice(&rect);
    floats.extend_from_slice(&[0.0, 0.0, 1.0, 1.0, r, g, b, alpha, r, g, b, alpha]);
    flags.push(0);
}

/// Appends viewport-bounded, water-only current streaks and shore wash.
/// Mask: 0 = dry, 1 = shallows, 2 = open water, 3 = stream/river.
/// Missing neighbors are unknown, not dry (pass a halo for full edge coverage).
/// `phase` is presentation time in seconds, and `world_cell` is the tile at `origin`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn emit_realm_water(
    mask: &[u8],
    cols: usize,
    rows: usize,
    origin: [f32; 2],
    cell_px: f32,
    world_cell: [usize; 2],
    phase: f32,
    daylight: f32,
    floats: &mut Vec<f32>,
    flags: &mut Vec<i32>,
) -> bool {
    if !matches!(cols.checked_mul(rows), Some(n) if n == mask.len() && (1..=MAX_CELLS).contains(&n))
        || !cell_px.is_finite()
        || !(4.0..=2048.0).contains(&cell_px)
        || !origin.iter().all(|v| v.is_finite() && v.abs() < 1.0e7)
        || !phase.is_finite()
        || !daylight.is_finite()
        || flags.len().checked_mul(16) != Some(floats.len())
        || world_cell[0].checked_add(cols).is_none()
        || world_cell[1].checked_add(rows).is_none()
    {
        return false;
    }
    let phase = phase.rem_euclid(120.0);
    let ambient = 0.35 + 0.65 * daylight.clamp(0.0, 1.0);
    let first = flags.len();
    // A view-wide sample, then a hard bound as a backstop. Keep densities static
    // over time so advancing phase cannot turn an entire ocean strip on or off.
    let coast_divisor = mask.len().div_ceil(280) as u32;
    let flow_divisor = mask
        .len()
        .div_ceil(105)
        .max(if cell_px < 12.0 { 4 } else { 2 }) as u32;
    for (i, &class) in mask.iter().enumerate() {
        if !(1..=3).contains(&class) {
            continue;
        }
        let (x, y) = (i % cols, i / cols);
        let (wx, wy) = (world_cell[0] + x, world_cell[1] + y);
        let h = hash(wx, wy);
        let (px, py) = (
            origin[0] + x as f32 * cell_px,
            origin[1] + y as f32 * cell_px,
        );
        let rect = |u0: f32, v0: f32, u1: f32, v1: f32| {
            [
                px + u0 * cell_px,
                py + v0 * cell_px,
                px + u1 * cell_px,
                py + v1 * cell_px,
            ]
        };

        if h % coast_divisor == 0 {
            for (edge, (dx, dy)) in DIRS.into_iter().enumerate() {
                let (Some(nx), Some(ny)) = (x.checked_add_signed(dx), y.checked_add_signed(dy))
                else {
                    continue;
                };
                if nx >= cols || ny >= rows || mask[ny * cols + nx] != 0 {
                    continue;
                }
                if flags.len() - first == MAX_WATER_QUADS {
                    return true;
                }
                let tangent = if edge % 2 == 0 { wx } else { wy };
                let wave = (tangent as f32 * 0.57 - phase * (TAU / 120.0 * 33.0)).sin();
                let reach = 0.07 + 0.05 * (0.5 + 0.5 * wave);
                let inset = 0.02;
                let extents = match edge {
                    0 => rect(inset, inset, 1.0 - inset, reach),
                    1 => rect(1.0 - reach, inset, 1.0 - inset, 1.0 - inset),
                    2 => rect(inset, 1.0 - reach, 1.0 - inset, 1.0 - inset),
                    _ => rect(inset, inset, reach, 1.0 - inset),
                };
                append(
                    extents,
                    [0.66 * ambient, 0.91 * ambient, ambient],
                    (0.24 + 0.12 * wave) * ambient,
                    floats,
                    flags,
                );
            }
        }

        if h.rotate_left(13) % flow_divisor != 0 {
            continue;
        }
        if flags.len() - first == MAX_WATER_QUADS {
            return true;
        }
        let wave = (wx as f32 * 0.52 + wy as f32 * 0.23 - phase * (TAU / 120.0 * 23.0)).sin();
        let jitter = ((h >> 21) & 255) as f32 / 255.0;
        let t = (jitter - phase * if class == 3 { 0.20 } else { 0.10 }).rem_euclid(1.0);
        let fade = (4.0 * t * (1.0 - t)).powi(2);
        let u = 0.04 + (1.0 - t) * 0.49;
        let v = 0.13 + jitter * 0.55 + wave * 0.07;
        let length = 0.24 + 0.08 * (0.5 + 0.5 * wave);
        let width = if class == 2 { 0.037 } else { 0.06 };
        let alpha = fade * (0.16 + 0.09 * (0.5 + 0.5 * wave)) * ambient;
        if alpha >= 0.018 {
            let color = match class {
                1 => [0.48, 0.89, 0.83],
                3 => [0.65, 0.89, 1.0],
                _ => [0.44, 0.71, 0.97],
            };
            append(
                rect(u, v, u + length, v + width),
                color.map(|c| c * ambient),
                alpha,
                floats,
                flags,
            );
        }
    }
    flags.len() != first
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(
        mask: &[u8],
        cols: usize,
        rows: usize,
        world_cell: [usize; 2],
        phase: f32,
    ) -> (Vec<f32>, Vec<i32>) {
        let mut floats = Vec::new();
        let mut flags = Vec::new();
        emit_realm_water(
            mask,
            cols,
            rows,
            [0.0; 2],
            24.0,
            world_cell,
            phase,
            1.0,
            &mut floats,
            &mut flags,
        );
        (floats, flags)
    }

    #[test]
    fn no_dry_overlays_and_unknown_neighbors_are_not_coast() {
        assert!(render(&[0, 0, 0, 0], 2, 2, [0; 2], 0.0).1.is_empty());
        let (open, _) = render(&[1], 1, 1, [0; 2], 0.0);
        assert!(open.chunks_exact(16).all(|p| p[8] != 0.66));
        let (coast, flags) = render(&[1, 0], 2, 1, [0; 2], 0.0);
        let edge = coast
            .chunks_exact(16)
            .find(|p| p[8] == 0.66)
            .expect("eastern shore");
        assert!(edge[0] > 20.0 && edge[2] < 24.0);
        assert!(coast.chunks_exact(16).all(|p| p[0] >= 0.0 && p[2] <= 24.0));
        assert_eq!(coast.chunks_exact(16).filter(|p| p[8] == 0.66).count(), 1);
        assert!(flags.iter().all(|&f| f == 0));
    }

    #[test]
    fn world_alignment_and_phase_drive_coherent_changes() {
        let mask = [2; 64];
        let a = render(&mask, 8, 8, [300, 400], 1.0);
        assert!(!a.1.is_empty());
        assert_eq!(a, render(&mask, 8, 8, [300, 400], 1.0));
        assert_ne!(a, render(&mask, 8, 8, [300, 400], 2.0));
        assert_ne!(a, render(&mask, 8, 8, [301, 400], 1.0));
        assert_eq!(a, render(&mask, 8, 8, [300, 400], 121.0));
        let mut shifted = Vec::new();
        let mut flags = Vec::new();
        assert!(emit_realm_water(
            &mask,
            8,
            8,
            [24.0, 48.0],
            24.0,
            [300, 400],
            1.0,
            1.0,
            &mut shifted,
            &mut flags
        ));
        assert_eq!(flags, a.1);
        for (original, moved) in a.0.chunks_exact(16).zip(shifted.chunks_exact(16)) {
            for (i, offset) in [24.0, 48.0, 24.0, 48.0].into_iter().enumerate() {
                assert!((moved[i] - original[i] - offset).abs() < 0.0001);
            }
            assert_eq!(&original[4..], &moved[4..]);
        }
    }

    #[test]
    fn checkerboard_worst_case_respects_budget_and_layout() {
        let mask: Vec<u8> = (0..120 * 120)
            .map(|i| ((i % 120 + i / 120) % 2) as u8)
            .collect();
        let (floats, flags) = render(&mask, 120, 120, [0; 2], 7.0);
        assert!((1..=MAX_WATER_QUADS).contains(&flags.len()));
        assert_eq!(floats.len(), flags.len() * 16);
        assert!(floats.iter().all(|n| n.is_finite()));
        assert!(render(&[1], usize::MAX, 2, [0; 2], 0.0).1.is_empty());
    }
}
