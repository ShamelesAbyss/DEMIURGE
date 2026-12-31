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

fn wet(c: u8) -> bool { matches!(c, 1..=4) }

fn current(
    mask: &[u8], heads: &[i32], cols: usize, rows: usize, x: usize, y: usize,
) -> ([f32; 2], f32) {
    let mut outgoing = [0.0_f32; 2];
    let mut incoming = [0.0_f32; 2];
    for (dx, dy) in DIRS {
        let (Some(nx), Some(ny)) = (x.checked_add_signed(dx), y.checked_add_signed(dy))
        else { continue; };
        if nx >= cols || ny >= rows || !wet(mask[ny * cols + nx]) { continue; }
        let delta = heads[y * cols + x].saturating_sub(heads[ny * cols + nx]).clamp(-48, 48) as f32;
        let v = if delta > 0.0 { &mut outgoing } else { &mut incoming };
        v[0] += dx as f32 * delta;
        v[1] += dy as f32 * delta;
    }
    let v = if outgoing[0].hypot(outgoing[1]) > 0.0 { outgoing } else { incoming };
    let slope = v[0].hypot(v[1]);
    if slope > 0.0 { ([v[0] / slope, v[1] / slope], slope) } else { ([0.96, 0.28], 0.0) }
}

fn coast(mask: &[u8], cols: usize, rows: usize, x: usize, y: usize, edge: usize) -> bool {
    let (dx, dy) = DIRS[edge];
    let (Some(nx), Some(ny)) = (x.checked_add_signed(dx), y.checked_add_signed(dy))
    else { return false; };
    nx < cols && ny < rows && mask[ny * cols + nx] == 0
}

/// Appends viewport-bounded, water-only current streaks and shore wash.
/// Mask: 0 = dry, 1 = shallows, 2 = open water, 3 = stream/river, 4 = thin runoff.
/// Heads are row-major hydraulic surface heights, read only for visual flow direction.
/// Missing neighbors are unknown, not dry (pass a halo for full edge coverage).
/// `phase` is presentation time in seconds, and `world_cell` is the tile at `origin`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn emit_realm_water(
    mask: &[u8],
    heads: &[i32],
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
        || heads.len() != mask.len()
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
    let flow_divisor = mask.len().div_ceil(85).max(if cell_px < 12.0 { 4 } else { 2 }) as u32;
    let rect = |x: usize, y: usize, u0: f32, v0: f32, u1: f32, v1: f32| {
        let (px, py) = (origin[0] + x as f32 * cell_px, origin[1] + y as f32 * cell_px);
        [px + u0 * cell_px, py + v0 * cell_px, px + u1 * cell_px, py + v1 * cell_px]
    };
    'shore: for (i, &class) in mask.iter().enumerate() {
        if !wet(class) { continue; }
        let (x, y) = (i % cols, i / cols);
        if class == 4 { continue; } // A wet film does not form a breaking wave.
        for edge in 0..4 {
            if flags.len() - first == 200 { break 'shore; }
            if !coast(mask, cols, rows, x, y, edge) { continue; }
            let horizontal = edge % 2 == 0;
            let coordinate = if horizontal { x } else { y };
            let tangent = coordinate + world_cell[usize::from(!horizontal)];
            let (tx, ty) = if horizontal { (1, 0) } else { (0, 1) };
            if tangent % 4 != 0 && coordinate != 0 {
                let (px, py) = (x - tx, y - ty);
                if wet(mask[py * cols + px]) && coast(mask, cols, rows, px, py, edge) { continue; }
            }
            let mut span = 1;
            while span < 4 - tangent % 4 {
                let (nx, ny) = (x + tx * span, y + ty * span);
                if nx >= cols || ny >= rows || !wet(mask[ny * cols + nx])
                    || !coast(mask, cols, rows, nx, ny, edge) { break; }
                span += 1;
            }
            let wave = ((tangent / 4) as f32 * 0.84 - phase * (TAU / 120.0 * 30.0)).sin();
            let reach = 0.07 + 0.06 * (0.5 + 0.5 * wave);
            let n = span as f32;
            let p = match edge {
                0 => rect(x, y, 0.0, 0.02, n, reach),
                1 => rect(x, y, 1.0 - reach, 0.0, 0.98, n),
                2 => rect(x, y, 0.0, 1.0 - reach, n, 0.98),
                _ => rect(x, y, 0.02, 0.0, reach, n),
            };
            append(p, [0.66 * ambient, 0.91 * ambient, ambient], (0.22 + 0.11 * wave) * ambient, floats, flags);
        }
    }
    for (i, &class) in mask.iter().enumerate() {
        if !wet(class) { continue; }
        let (x, y) = (i % cols, i / cols);
        let (wx, wy) = (world_cell[0] + x, world_cell[1] + y);
        let h = hash(wx, wy);
        if class == 4 && cell_px >= 10.0 && flags.len() - first < MAX_WATER_QUADS {
            // Let the ground texture remain visible. Clear separation from a
            // full-depth blue tile matters at the advancing edge of a flood.
            append(rect(x, y, 0.05, 0.05, 0.95, 0.95), [0.25, 0.46, 0.49],
                0.21 * ambient, floats, flags);
        }
        let divisor = if class >= 3 { flow_divisor.min(4) } else { flow_divisor };
        if h.rotate_left(13) % divisor != 0 { continue; }
        let (dir, slope) = if class >= 3 { current(mask, heads, cols, rows, x, y) } else { ([0.96, 0.28], 0.0) };
        let wave = (wx as f32 * 0.25 + wy as f32 * 0.12 - phase * (TAU / 120.0 * 23.0)).sin();
        let jitter = ((h >> 21) & 255) as f32 / 255.0;
        let cycles = if class >= 3 && slope > 0.0 { 17.0 + (slope / 3.0).round().min(18.0) }
            else if class >= 3 { 6.0 } else { 11.0 };
        let t = (jitter + phase * (cycles / 120.0)).rem_euclid(1.0);
        let fade = (4.0 * t * (1.0 - t)).powi(2);
        let along = (t - 0.5) * 0.49;
        let lateral = (jitter - 0.5) * 0.28 + wave * 0.07;
        let u = 0.5 + dir[0] * along - dir[1] * lateral;
        let v = 0.5 + dir[1] * along + dir[0] * lateral;
        let length = 0.23 + 0.11 * (0.5 + 0.5 * wave);
        let width = if class == 2 { 0.044 } else { 0.07 };
        let alpha = fade * (0.18 + 0.10 * (0.5 + 0.5 * wave)) * ambient
            * if class == 4 { 0.55 } else { 1.0 };
        if alpha < 0.018 { continue; }
        let rgb: [f32; 3] = match class {
            1 => [0.48, 0.89, 0.83],
            3 => [0.65, 0.89, 1.0],
            _ => [0.44, 0.71, 0.97],
        };
        let segments = if dir[0].abs().min(dir[1].abs()) >= 0.18 { 3 } else { 1 };
        if flags.len() - first + segments > MAX_WATER_QUADS { break; }
        for n in 0..segments {
            let offset = (n as f32 - (segments - 1) as f32 * 0.5) * length / segments as f32;
            let (u, v) = (u + offset * dir[0], v + offset * dir[1]);
            let half_len = length / segments as f32 * 0.5;
            let du = half_len * dir[0].abs() + width * dir[1].abs() * 0.5;
            let dv = half_len * dir[1].abs() + width * dir[0].abs() * 0.5;
            append(rect(x, y, (u - du).max(0.01), (v - dv).max(0.01),
                (u + du).min(0.99), (v + dv).min(0.99)), rgb.map(|c| c * ambient), alpha, floats, flags);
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
            &vec![0; mask.len()],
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
    fn thin_runoff_keeps_ground_visible_without_breaking_waves() {
        let (data, _) = render(&[4, 0], 2, 1, [0; 2], 0.0);
        let film = data.chunks_exact(16).find(|q| q[8] == 0.25).unwrap();
        assert!(film[0] > 0.0 && film[2] < 24.0 && film[11] < 0.25);
        assert!(data.chunks_exact(16).all(|q| q[8] != 0.66 && q[2] <= 24.0));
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
            &[0; 64],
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
    fn slope_reversal_reverses_streak_motion_and_dry_heads_do_not_influence_it() {
        let mark = |heads: [i32; 3], phase| {
            let mut verts = Vec::new();
            let mut flags = Vec::new();
            assert!(emit_realm_water(&[3, 3, 0], &heads, 3, 1, [0.0; 2],
                24.0, [0; 2], phase, 1.0, &mut verts, &mut flags));
            assert!(verts.iter().all(|v| v.is_finite()));
            let stroke = verts.chunks_exact(16).find(|r| r[0] < 24.0 && r[8] == 0.65).unwrap();
            assert!(stroke[2] < 24.0);
            (stroke[0] + stroke[2]) * 0.5
        };
        let east = [24, 0, i32::MAX];
        let west = [0, 24, i32::MIN];
        assert!(mark(east, 2.2) > mark(east, 2.0));
        assert!(mark(west, 2.2) < mark(west, 2.0));
        assert_eq!(mark(east, 2.0), mark([24, 0, i32::MIN], 2.0));
    }

    #[test]
    fn foam_is_continuous_between_four_tile_banks() {
        let mask = [1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0];
        let (floats, _) = render(&mask, 8, 2, [0; 2], 2.0);
        let foam: Vec<_> = floats.chunks_exact(16).filter(|p| p[8] == 0.66).collect();
        assert_eq!(foam.len(), 2);
        assert_eq!((foam[0][0], foam[0][2], foam[1][0], foam[1][2]), (0.0, 96.0, 96.0, 192.0));
        assert!(foam.iter().all(|r| r[3] < 24.0));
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
