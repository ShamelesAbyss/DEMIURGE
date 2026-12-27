//! LUMEN II — Dynamic localized lighting from authoritative settlement emitters,
//! fires, lava, and smooth world day/night transitions.

use demiurge_core::{
    civilization::CivilizationState,
    surface_region::SurfaceRegion,
};

/// Returns smooth daylight intensity in `0.22..=1.0` from simulation tick.
/// Default cycle length is 240 ticks; callers can lock `1.0` for classic daylight.
pub fn daylight_for_tick(tick: u64, cycle_enabled: bool) -> f32 {
    if !cycle_enabled {
        return 1.0;
    }
    const CYCLE: f32 = 240.0;
    let phase = (tick % CYCLE as u64) as f32 / CYCLE * core::f32::consts::TAU;
    let sun = phase.cos() * 0.5 + 0.5; // 1.0 noon -> 0.0 midnight
    0.22 + 0.78 * sun
}

/// Computes per-tile `light_levels` (`0..=15`) across the visible window
/// from real operational buildings, campfires, burning terrain, and lava.
/// Never alters simulation state.
pub fn compute_window_lights(
    origin_x: u16,
    origin_y: u16,
    cols: u16,
    rows: u16,
    daylight: f32,
    surface: Option<&SurfaceRegion>,
    civ: Option<&CivilizationState>,
    out: &mut [u8],
) {
    let w = usize::from(cols);
    let h = usize::from(rows);
    let count = w * h;
    if out.len() < count { return; }

    let base_light = ((daylight.clamp(0.0, 1.0) * 15.0).round() as u8).clamp(3, 15);
    out[..count].fill(base_light);

    let mut stamp_emitter = |ex: u16, ey: u16, power: u8, radius: i32| {
        if power == 0 { return; }
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                let dist = dx.abs() + dy.abs();
                if dist > radius { continue; }
                let Some(tx) = ex.checked_add_signed(dx as i16) else { continue; };
                let Some(ty) = ey.checked_add_signed(dy as i16) else { continue; };
                if tx < origin_x || ty < origin_y { continue; }
                let lx = usize::from(tx - origin_x);
                let ly = usize::from(ty - origin_y);
                if lx >= w || ly >= h { continue; }
                let falloff = (dist * 3) as u8;
                let lvl = power.saturating_sub(falloff).min(15);
                let idx = ly * w + lx;
                if lvl > out[idx] {
                    out[idx] = lvl;
                }
            }
        }
    };

    if let Some(civ) = civ {
        for b in &civ.buildings {
            if !b.stage.is_operational() { continue; }
            let emit = b.kind.emits_light();
            if emit > 0 {
                let radius = if emit >= 12 { 4 } else if emit >= 9 { 3 } else { 2 };
                stamp_emitter(b.x, b.y, emit, radius);
            }
        }
    }

    if let Some(region) = surface {
        let (rx, ry) = region.origin();
        let x0 = rx.max(origin_x);
        let y0 = ry.max(origin_y);
        let x1 = (rx + 32).min(origin_x.saturating_add(cols));
        let y1 = (ry + 32).min(origin_y.saturating_add(rows));
        for y in y0..y1 {
            for x in x0..x1 {
                if let Some(t) = region.tile(x, y) {
                    if t.burning {
                        stamp_emitter(x, y, 14, 3);
                    } else if t.lava > 0 {
                        stamp_emitter(x, y, 13, 3);
                    }
                }
            }
        }
    }
}
