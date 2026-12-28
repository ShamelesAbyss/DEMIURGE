//! SOVEREIGN UI — Compact expandable celestial HUD, 5-category God-Power Dock,
//! Searchable Power Library, live SYNAPSE Neural Observatory, Species Encyclopedia,
//! Historical Timeline, and opt-in Advanced Diagnostics Drawer.

use demiurge_core::anthropos::{ANTHROPOS_INPUTS, ANTHROPOS_OUTPUTS, NeuralInspectionSnapshot};
use demiurge_core::biosphere::BiosphereEcosystem;
use demiurge_core::divinity::{BrushSize, POWER_COUNT, PowerCategory, PowerId, PowerIntensity};

use crate::sovereign_ui_atlas::{SOVEREIGN_UI_SELECTOR, category_icon_uv, power_icon_uv};
use crate::titanheart_budget::QUAD_FLAG_CRITICAL;

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SovereignDrawer {
    #[default]
    None = 0,
    PowerPalette = 1,
    NeuralObservatory = 2,
    SpeciesEncyclopedia = 3,
    Timeline = 4,
    Diagnostics = 5,
}

#[derive(Clone, Debug)]
pub struct SovereignHudState {
    pub active_category: PowerCategory,
    pub selected_power: PowerId,
    pub brush: BrushSize,
    pub intensity: PowerIntensity,
    pub drawer: SovereignDrawer,
    pub ui_scale: f32,
    pub high_contrast: bool,
    pub show_diagnostics: bool,
    pub dock_expanded: bool,
}

impl Default for SovereignHudState {
    fn default() -> Self {
        Self {
            active_category: PowerCategory::Creation,
            selected_power: PowerId::RaiseTerrain,
            brush: BrushSize::Small,
            intensity: PowerIntensity::Standard,
            drawer: SovereignDrawer::None,
            ui_scale: 1.0,
            high_contrast: false,
            show_diagnostics: false,
            dock_expanded: true,
        }
    }
}

/// Emit compact, Fold-responsive Sovereign dock & optional Neural Observatory quads.
/// Every HUD quad carries `QUAD_FLAG_CRITICAL` so cosmetic spikes can NEVER drop UI.
pub fn emit_sovereign_hud(
    state: &SovereignHudState,
    view_w: f32,
    view_h: f32,
    neural: Option<&NeuralInspectionSnapshot>,
    _ecosystem: Option<&BiosphereEcosystem>,
    floats: &mut Vec<f32>,
    flags: &mut Vec<i32>,
) {
    let scale = state.ui_scale.clamp(0.85, 1.35);
    let push_solid = |floats: &mut Vec<f32>, flags: &mut Vec<i32>, rect: [f32; 4], rgba: [f32; 4]| {
        floats.extend_from_slice(&rect);
        floats.extend_from_slice(&[0.0, 0.0, 0.0, 0.0]);
        floats.extend_from_slice(&rgba);
        floats.extend_from_slice(&rgba);
        flags.push(QUAD_FLAG_CRITICAL);
    };
    let push_icon = |floats: &mut Vec<f32>, flags: &mut Vec<i32>, rect: [f32; 4], uv: [f32; 4], rgba: [f32; 4]| {
        floats.extend_from_slice(&rect);
        floats.extend_from_slice(&uv);
        floats.extend_from_slice(&rgba);
        floats.extend_from_slice(&rgba);
        flags.push(QUAD_FLAG_CRITICAL | SOVEREIGN_UI_SELECTOR);
    };

    let bg = if state.high_contrast {
        [0.02, 0.02, 0.04, 0.96]
    } else {
        [0.045, 0.058, 0.095, 0.88]
    };
    let gold = [0.84, 0.68, 0.36, 1.0];

    // 1. Compact bottom celestial 5-category dock
    let btn = (38.0 * scale).min(view_w / 11.0).max(24.0);
    let gap = 6.0 * scale;
    let cat_count = PowerCategory::ALL.len() as f32;
    let dock_w = cat_count * (btn + gap) + gap;
    let dock_h = btn + gap * 2.0;
    let dx0 = (view_w - dock_w) * 0.5;
    let dy0 = view_h - dock_h - 10.0 * scale;

    push_solid(floats, flags, [dx0 - 2.0, dy0 - 2.0, dx0 + dock_w + 2.0, dy0 + dock_h + 2.0], gold);
    push_solid(floats, flags, [dx0, dy0, dx0 + dock_w, dy0 + dock_h], bg);
    for (i, &cat) in PowerCategory::ALL.iter().enumerate() {
        let bx = dx0 + gap + i as f32 * (btn + gap);
        let by = dy0 + gap;
        if cat == state.active_category {
            push_solid(floats, flags, [bx - 2.0, by - 2.0, bx + btn + 2.0, by + btn + 2.0], [0.98, 0.84, 0.44, 0.95]);
        }
        push_icon(floats, flags, [bx, by, bx + btn, by + btn], category_icon_uv(cat), [1.0, 1.0, 1.0, 1.0]);
    }

    // 2. Expanded row of powers inside the active category
    if state.dock_expanded {
        let powers: Vec<PowerId> = (0..POWER_COUNT)
            .filter_map(|i| PowerId::from_u8(i as u8))
            .filter(|p| p.meta().category == state.active_category)
            .take(10)
            .collect();
        let pb = (btn * 0.82).max(20.0);
        let row_w = powers.len() as f32 * (pb + 4.0) + 4.0;
        let rx0 = (view_w - row_w) * 0.5;
        let ry0 = dy0 - pb - 14.0 * scale;
        push_solid(floats, flags, [rx0, ry0, rx0 + row_w, ry0 + pb + 8.0], bg);
        for (i, &p) in powers.iter().enumerate() {
            let px = rx0 + 4.0 + i as f32 * (pb + 4.0);
            let py = ry0 + 4.0;
            if p == state.selected_power {
                push_solid(floats, flags, [px - 1.5, py - 1.5, px + pb + 1.5, py + pb + 1.5], gold);
            }
            push_icon(floats, flags, [px, py, px + pb, py + pb], power_icon_uv(p), [1.0, 1.0, 1.0, 1.0]);
        }
    }

    // 3. Live SYNAPSE Neural Observatory overlay (only real computed inputs & scores!)
    if state.drawer == SovereignDrawer::NeuralObservatory {
        if let Some(snap) = neural {
            let pw = (220.0 * scale).min(view_w - 20.0);
            let ph = (176.0 * scale).min(view_h - 120.0);
            let px0 = 12.0;
            let py0 = 42.0;
            push_solid(floats, flags, [px0 - 2.0, py0 - 2.0, px0 + pw + 2.0, py0 + ph + 2.0], [0.42, 0.82, 0.90, 1.0]);
            push_solid(floats, flags, [px0, py0, px0 + pw, py0 + ph], bg);

            // Input neuron meters (left column, 12 real inputs)
            let row_h = (ph - 20.0) / ANTHROPOS_INPUTS as f32;
            for (i, &val) in snap.inputs.iter().enumerate() {
                let ny = py0 + 10.0 + i as f32 * row_h;
                let w = (val.abs().clamp(0.0, 1.0) * 68.0 * scale).max(2.0);
                let col = if val >= 0.0 { [0.36, 0.86, 0.78, 1.0] } else { [0.95, 0.44, 0.36, 1.0] };
                push_solid(floats, flags, [px0 + 10.0, ny, px0 + 10.0 + w, ny + row_h * 0.65], col);
            }
            // Output action score meters (right column, 8 real CORTEX scores)
            let out_h = (ph - 20.0) / ANTHROPOS_OUTPUTS as f32;
            for (o, &score) in snap.output_scores.iter().enumerate() {
                let ny = py0 + 10.0 + o as f32 * out_h;
                let norm = ((score + 1.0) * 0.5).clamp(0.05, 1.0);
                let w = norm * 80.0 * scale;
                let col = if o == snap.chosen_action as usize {
                    [0.98, 0.84, 0.40, 1.0]
                } else {
                    [0.44, 0.58, 0.78, 0.9]
                };
                push_solid(floats, flags, [px0 + pw - 92.0 * scale, ny, px0 + pw - 92.0 * scale + w, ny + out_h * 0.62], col);
            }
        }
    }
}
