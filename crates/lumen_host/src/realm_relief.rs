//! Sunlit terrain relief for the existing packed LUMEN terrain pass.
//! Whole-tile light is a cheap slope cue; dry bank strips give the eye a
//! low, textured-looking ledge without offsetting any atlas UV or picking.

const MAX_CELLS: usize = 20_000;
const MAX_BANK_QUADS: usize = 96;
const MIN_LIGHT: u8 = 3;

#[derive(Clone, Copy, Eq, PartialEq)]
enum Bank {
    WetLip,
    DryLedge,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_relief(
    mask: &[u8],
    elevations: &[u8],
    protected: &[bool],
    lights: &mut [u8],
    cols: usize,
    rows: usize,
    origin: [f32; 2],
    cell_px: f32,
    stride: usize,
    floats: &mut Vec<f32>,
    flags: &mut Vec<i32>,
) -> bool {
    let Some(n) = cols.checked_mul(rows) else {
        return false;
    };
    if n == 0
        || n > MAX_CELLS
        || [mask.len(), elevations.len(), protected.len(), lights.len()].iter().any(|&len| len != n)
        || !origin.iter().all(|v| v.is_finite() && v.abs() < 1.0e7)
        || !cell_px.is_finite()
        || !(4.0..=2048.0).contains(&cell_px)
        || stride == 0
        || flags.len().checked_mul(16) != Some(floats.len())
    {
        return false;
    }

    let mut changed = false;
    let dry = |i: usize| !protected[i] && mask[i] == 0;
    for (i, light) in lights.iter_mut().enumerate() {
        if !dry(i) {
            continue;
        }
        let (x, y) = (i % cols, i / cols);
        let here = i16::from(elevations[i]);
        let e = |neighbor: Option<usize>| {
            neighbor.filter(|&j| dry(j)).map_or(here, |j| i16::from(elevations[j]))
        };
        // A west/north-high face slopes away from sun in the upper-left.
        // Substitute center for water, hazards or unknown cells: no false ridge.
        let northwest = e(x.checked_sub(1).map(|_| i - 1)) + e(y.checked_sub(1).map(|_| i - cols));
        let southeast = e((x + 1 < cols).then_some(i + 1)) + e((y + 1 < rows).then_some(i + cols));
        // At overview scale adjacent centers are further apart.
        let shade = (i32::from(northwest - southeast) / stride.min(128) as i32).max(0);
        let mut step = match shade {
            0..=7 => 0,
            8..=20 => 1,
            _ => 2,
        };
        let low = *light & 0x0f;
        // Keep low ambient levels intact (rather than lighting dark places).
        step = step.min(low.saturating_sub(MIN_LIGHT));
        if step != 0 {
            *light = (*light & 0xf0) | (low - step);
            changed = true;
        }
    }

    if stride > 1 || cell_px < 8.0 {
        return changed;
    }

    // Only south/east shadow faces. Ignore unknown and protected neighbors.
    // Wet banks and bare ledges have their own restrained material tint.
    let bank = |x: usize, y: usize, horizontal: bool| -> Option<Bank> {
        let i = y * cols + x;
        if !dry(i) {
            return None;
        }
        let j = if horizontal && y + 1 < rows {
            i + cols
        } else if !horizontal && x + 1 < cols {
            i + 1
        } else {
            return None;
        };
        if protected[j] {
            return None;
        }
        if matches!(mask[j], 1..=3) {
            Some(Bank::WetLip)
        } else if mask[j] == 0 && elevations[i].saturating_sub(elevations[j]) >= 8 {
            Some(Bank::DryLedge)
        } else {
            None
        }
    };

    let mut emitted = 0;
    for horizontal in [true, false] {
        let (lines, span) = if horizontal { (rows, cols) } else { (cols, rows) };
        for line in 0..lines {
            let mut at = 0;
            while at < span {
                let coordinate = |step| if horizontal { (step, line) } else { (line, step) };
                let (x, y) = coordinate(at);
                let Some(kind) = bank(x, y, horizontal) else {
                    at += 1;
                    continue;
                };
                let mut run = 1;
                while run < 4 && at + run < span {
                    let (nx, ny) = coordinate(at + run);
                    if bank(nx, ny, horizontal) != Some(kind) {
                        break;
                    }
                    run += 1;
                }
                if emitted == MAX_BANK_QUADS {
                    return true;
                }
                let fade = ((cell_px - 8.0) / 12.0).clamp(0.2, 1.0);
                let (width, color, opacity) = match kind {
                    Bank::WetLip => (0.12, [0.095, 0.20, 0.18], 0.16 * fade),
                    Bank::DryLedge => (0.10, [0.23, 0.15, 0.10], 0.11 * fade),
                };
                let (px, py) = (origin[0] + x as f32 * cell_px, origin[1] + y as f32 * cell_px);
                let (run_px, depth) = (run as f32 * cell_px, width * cell_px);
                let rect = if horizontal {
                    [px, py + cell_px - depth, px + run_px, py + cell_px]
                } else {
                    [px + cell_px - depth, py, px + cell_px, py + run_px]
                };
                let [r, g, b] = color;
                floats.extend_from_slice(&rect);
                floats.extend_from_slice(&[0.0, 0.0, 1.0, 1.0, r, g, b, opacity, r, g, b, opacity]);
                flags.push(0);
                emitted += 1;
                at += run;
            }
        }
    }
    changed || emitted != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relief_uses_dry_slope_and_retains_light_mask_hazards_and_darkness() {
        let mut lights = [0xbf, 0xbf, 0xbf, 0xbf, 0x02];
        assert!(apply_relief(&[0; 5], &[44, 32, 8, 0, 0], &[false, false, false, true, false],
            &mut lights, 5, 1, [0.0; 2], 24.0, 1, &mut vec![], &mut vec![]));
        assert_eq!(lights, [0xbe, 0xbd, 0xbd, 0xbf, 0x02]);
        let mut facing_sun = [0x4f; 3];
        let _ = apply_relief(&[0; 3], &[8, 32, 44], &[false; 3], &mut facing_sun, 3, 1,
            [0.0; 2], 24.0, 1, &mut vec![], &mut vec![]);
        assert_eq!(facing_sun, [0x4f; 3]);
    }

    #[test]
    fn wet_bank_is_coalesced_on_dry_land_only_with_no_overview_strips() {
        let mask = [0, 0, 0, 0, 2, 2, 2, 2];
        for stride in [1, 2] {
            let mut floats = vec![];
            let mut flags = vec![];
            let mut lights = [15; 8];
            let changed = apply_relief(&mask, &[12; 8], &[false; 8], &mut lights, 4, 2,
                [0.0; 2], 24.0, stride, &mut floats, &mut flags);
            assert_eq!(changed, stride == 1);
            assert_eq!(lights, [15; 8]);
            if stride == 1 {
                assert_eq!(flags, [0]);
                assert_eq!(floats.len(), 16);
                assert_eq!((floats[0], floats[2], floats[3]), (0.0, 96.0, 24.0));
                assert!(floats[1] > 21.0 && floats[11] <= 0.18);
            } else {
                assert!(floats.is_empty() && flags.is_empty());
            }
        }
    }

    #[test]
    fn pathological_coast_caps_output_and_bad_geometry_is_noop() {
        let mask: Vec<u8> = (0..120 * 120).map(|i| ((i % 120 + i / 120) % 2) as u8).collect();
        let mut floats = vec![];
        let mut flags = vec![];
        let mut lights = vec![15; mask.len()];
        assert!(apply_relief(&mask, &vec![14; mask.len()], &vec![false; mask.len()], &mut lights,
            120, 120, [-128.0, -128.0], 24.0, 1, &mut floats, &mut flags));
        assert_eq!(flags.len(), MAX_BANK_QUADS);
        assert_eq!(floats.len(), MAX_BANK_QUADS * 16);
        assert!(floats.iter().all(|v| v.is_finite()));
        assert!(!apply_relief(&mask, &[], &[], &mut lights, usize::MAX, 2, [0.0; 2], 24.0,
            1, &mut floats, &mut flags));
        assert_eq!(flags.len(), MAX_BANK_QUADS);
        assert!(lights.iter().all(|&light| light == 15));
    }
}
