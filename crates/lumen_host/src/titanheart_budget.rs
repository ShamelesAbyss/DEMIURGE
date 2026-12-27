//! TITANHEART — AEGIS-profiled scalable rendering budget, zoom-dependent LOD,
//! frustum culling, Y-depth sorting, and priority guarantees.
//!
//! Ensures critical UI, Observatory cards, selection rings, and key inhabitants
//! are NEVER discarded to render cosmetic particles or smoke.

use demiurge_core::civilization::{
    CivilizationState,
    architekton::BuildingKind,
    hominis::CitizenAnimState,
    polis::ResourceKind,
};

use crate::aurelia_atlas::{
    CIV_TEX_SELECTOR, banner_slot_id, building_slot_id, citizen_slot_id, slot_uv,
    stockpile_slot_id,
};
use crate::world_camera::WorldViewport;

/// Matches `eidolith::lumen` `kQuadFlagCritical` (`1 << 8`) — guaranteed reserved slots.
pub const QUAD_FLAG_CRITICAL: i32 = 1 << 8;
/// Matches `eidolith::lumen` `FX_PARTICLE` (`1 << 12`) — soft radial falloff on selector 0.
pub const QUAD_FLAG_PARTICLE: i32 = 1 << 12;

/// AEGIS Governor rendering profiles modeled on EIDOLITH v0.6.0 AION.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RenderProfile {
    Efficiency = 0,
    #[default]
    Balanced = 1,
    Performance = 2,
    Overdrive = 3,
}

impl RenderProfile {
    pub const fn max_total_fg_quads(self) -> usize {
        match self {
            Self::Efficiency => 1024,
            Self::Balanced => 2048,
            Self::Performance => 3072,
            Self::Overdrive => 4096,
        }
    }

    pub const fn max_cosmetic_fx(self) -> usize {
        match self {
            Self::Efficiency => 24,
            Self::Balanced => 160,
            Self::Performance => 360,
            Self::Overdrive => 640,
        }
    }

    pub const fn max_citizens(self) -> usize {
        match self {
            Self::Efficiency => 96,
            Self::Balanced => 320,
            Self::Performance => 768,
            Self::Overdrive => 1200,
        }
    }

    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Efficiency),
            1 => Some(Self::Balanced),
            2 => Some(Self::Performance),
            3 => Some(Self::Overdrive),
            _ => None,
        }
    }

    pub fn label(self) -> &'static [u8] {
        match self {
            Self::Efficiency => b"EFFICIENCY",
            Self::Balanced => b"BALANCED",
            Self::Performance => b"PERFORMANCE",
            Self::Overdrive => b"OVERDRIVE",
        }
    }
}

/// Zoom-dependent rendering detail tiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoomTier {
    /// `< 8 px/tile`: settlement silhouettes, heraldic banners, major landmarks.
    Distant,
    /// `8..18 px/tile`: buildings, roads, bridges, moving inhabitants.
    Medium,
    /// `>= 18 px/tile`: full architectural detail, stockpiles, animations, firelight, smoke.
    Close,
}

impl ZoomTier {
    pub fn from_pitch(tile_pitch: f32) -> Self {
        if tile_pitch < 8.0 {
            Self::Distant
        } else if tile_pitch < 18.0 {
            Self::Medium
        } else {
            Self::Close
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RenderBudgetReport {
    pub buildings_emitted: usize,
    pub stockpiles_emitted: usize,
    pub banners_emitted: usize,
    pub territory_emitted: usize,
    pub citizens_emitted: usize,
    pub citizens_culled_or_lod: usize,
    pub fx_emitted: usize,
    pub fx_shed: usize,
}

/// Emits depth-sorted, frustum-culled civilization quads into `(quads, flags)`.
///
/// Priority order:
/// 1. Buildings & roads/bridges (`selector = 2`)
/// 2. Territory edge markers (Distant/Medium)
/// 3. Heraldic banners & visible stockpiles (`selector = 2`)
/// 4. Individual inhabitants (`selector = 2`)
/// 5. Cosmetic `LUMEN II` FX (`selector = 0`, `QUAD_FLAG_PARTICLE`: shadows, firelight glow, smoke wisps)
///
/// Cosmetic FX NEVER overwrite or crowd out buildings, inhabitants, or reserved UI slots.
pub fn emit_civilization_scene(
    civ: &CivilizationState,
    v: &WorldViewport,
    view_w: i32,
    view_h: i32,
    profile: RenderProfile,
    daylight: f32,
    quads: &mut [[f32; 16]],
    flags: &mut [i32],
    report: &mut RenderBudgetReport,
) -> usize {
    let cap = quads.len().min(flags.len()).min(profile.max_total_fg_quads());
    if cap == 0 || view_w <= 0 || view_h <= 0 || v.tile_pitch <= 0.0 {
        return 0;
    }
    let zoom = ZoomTier::from_pitch(v.tile_pitch);
    let mut used = 0usize;
    let night_factor = (1.0 - daylight.clamp(0.0, 1.0)).clamp(0.0, 1.0);

    let project_tile = |tx: u16, ty: u16| -> (f32, f32) {
        let px = (f32::from(tx) - f32::from(v.offset_x)).mul_add(v.tile_pitch, v.origin_x);
        let py = (f32::from(ty) - f32::from(v.offset_y)).mul_add(v.tile_pitch, v.origin_y);
        (px, py)
    };
    let on_screen = |l: f32, t: f32, r: f32, b: f32| -> bool {
        r > 0.0 && l < view_w as f32 && b > 0.0 && t < view_h as f32
    };

    // 1. Subtle territory border pips at Distant/Medium zoom (disjoint settlement colors).
    if zoom != ZoomTier::Close {
        for (&(tx, ty), claim) in civ.territory.iter() {
            if used >= cap { break; }
            if !civ.territory.is_border_tile(tx, ty) { continue; }
            let (l, t) = project_tile(tx, ty);
            let r = l + v.tile_pitch;
            let b = t + v.tile_pitch;
            if !on_screen(l, t, r, b) { continue; }
            let Some(s) = civ.polis.get(claim.owner) else { continue; };
            let [cr, cg, cb] = s.heraldry.primary_rgb;
            let (rf, gf, bf) = (cr as f32 / 255.0, cg as f32 / 255.0, cb as f32 / 255.0);
            quads[used] = [l, t, r, b, 0.0, 0.0, 0.0, 0.0, rf, gf, bf, 0.30, rf, gf, bf, 0.30];
            flags[used] = 0;
            used += 1;
            report.territory_emitted += 1;
        }
    }

    // 2. Depth-sorted infrastructure (roads/bridges/farms) first, then upright buildings.
    let mut b_indices: Vec<usize> = (0..civ.buildings.len()).collect();
    b_indices.sort_by_key(|&i| {
        let b = &civ.buildings[i];
        let layer = match b.kind {
            BuildingKind::Road | BuildingKind::Farm => 0u8,
            BuildingKind::Bridge | BuildingKind::Dock => 1u8,
            _ => 2u8,
        };
        (layer, b.y, b.x)
    });

    // Reserve slots for inhabitants + banners before placing cosmetic FX.
    let fx_budget = if zoom == ZoomTier::Distant { 0 } else { profile.max_cosmetic_fx() };
    let world_cap = cap.saturating_sub(fx_budget.min(cap / 4));

    for bi in b_indices {
        if used >= world_cap { break; }
        let b = &civ.buildings[bi];
        if zoom == ZoomTier::Distant && !b.kind.is_major_landmark() && !matches!(b.kind, BuildingKind::Tent | BuildingKind::Campfire) {
            continue;
        }
        let (tx, ty) = project_tile(b.x, b.y);
        let scale = match b.kind {
            BuildingKind::Fortress | BuildingKind::CivicHall => 1.55,
            BuildingKind::GuardTower | BuildingKind::Warehouse | BuildingKind::Market => 1.38,
            BuildingKind::Road | BuildingKind::Farm | BuildingKind::Bridge => 1.06,
            _ => 1.26,
        };
        let edge = (v.tile_pitch * scale).floor().max(2.0);
        let left = (tx + v.tile_pitch * 0.5 - edge * 0.5).floor();
        let bottom = (ty + v.tile_pitch * 0.92).floor();
        let top = bottom - edge;
        let right = left + edge;
        if !on_screen(left, top, right, bottom) { continue; }

        let slot = building_slot_id(b.kind, b.stage, b.crop_growth);
        let [u0, v0, u1, v1] = slot_uv(slot, false);
        quads[used] = [left, top, right, bottom, u0, v0, u1, v1, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0];
        flags[used] = CIV_TEX_SELECTOR;
        used += 1;
        report.buildings_emitted += 1;
    }

    // 3. Settlement heraldic banners & real stockpile piles (close/medium zoom).
    for s in civ.polis.iter() {
        if used >= world_cap { break; }
        let (tx, ty) = project_tile(s.site.0, s.site.1);
        let size = (v.tile_pitch * 1.15).floor().max(4.0);
        let left = (tx + v.tile_pitch * 0.62).floor();
        let bottom = (ty + v.tile_pitch * 0.45).floor();
        if on_screen(left, bottom - size, left + size, bottom) {
            let [u0, v0, u1, v1] = slot_uv(banner_slot_id(s.heraldry.emblem), false);
            let [cr, cg, cb] = s.heraldry.primary_rgb;
            let [sr, sg, sb] = s.heraldry.secondary_rgb;
            quads[used] = [
                left, bottom - size, left + size, bottom, u0, v0, u1, v1,
                cr as f32 / 255.0, cg as f32 / 255.0, cb as f32 / 255.0, 1.0,
                sr as f32 / 255.0, sg as f32 / 255.0, sb as f32 / 255.0, 1.0,
            ];
            flags[used] = CIV_TEX_SELECTOR;
            used += 1;
            report.banners_emitted += 1;
        }
        if zoom == ZoomTier::Close {
            let piles = [
                (ResourceKind::Wood, s.inventory.wood, -0.78f32, 0.25f32),
                (ResourceKind::Stone, s.inventory.stone, 0.88f32, 0.30f32),
                (ResourceKind::Food, s.inventory.food, -0.72f32, 0.78f32),
                (ResourceKind::Ore, s.inventory.ore, 0.84f32, 0.78f32),
            ];
            for (kind, amount, dx, dy) in piles {
                if amount == 0 || used >= world_cap { continue; }
                let ps = (v.tile_pitch * 0.72).floor().max(2.0);
                let pl = (tx + dx * v.tile_pitch).floor();
                let pt = (ty + dy * v.tile_pitch).floor();
                if !on_screen(pl, pt, pl + ps, pt + ps) { continue; }
                let [u0, v0, u1, v1] = slot_uv(stockpile_slot_id(kind), false);
                quads[used] = [pl, pt, pl + ps, pt + ps, u0, v0, u1, v1, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0];
                flags[used] = CIV_TEX_SELECTOR;
                used += 1;
                report.stockpiles_emitted += 1;
            }
        }
    }

    // 4. Depth-sorted inhabitants (culled by frustum and zoom/profile budget).
    if zoom != ZoomTier::Distant {
        let mut c_indices: Vec<usize> = (0..civ.inhabitants.len()).collect();
        c_indices.sort_by_key(|&i| (civ.inhabitants[i].y, civ.inhabitants[i].x, civ.inhabitants[i].id.0));
        let max_c = profile.max_citizens();
        for ci in c_indices {
            if used >= world_cap || report.citizens_emitted >= max_c {
                report.citizens_culled_or_lod += 1;
                continue;
            }
            let c = &civ.inhabitants[ci];
            let (tx, ty) = project_tile(c.x, c.y);
            let scale = match c.traits.build_scale { 0 => 0.90, 2 => 1.08, _ => 0.98 };
            let edge = (v.tile_pitch * scale).floor().max(3.0);
            let left = (tx + v.tile_pitch * 0.5 - edge * 0.5).floor();
            let bottom = (ty + v.tile_pitch * 0.88).floor();
            let top = bottom - edge;
            let right = left + edge;
            if !on_screen(left, top, right, bottom) {
                report.citizens_culled_or_lod += 1;
                continue;
            }
            let anim = if c.anim == CitizenAnimState::Walk && (c.step_phase % 2 == 1) {
                CitizenAnimState::Idle
            } else {
                c.anim
            };
            let [u0, v0, u1, v1] = slot_uv(citizen_slot_id(c.occupation, anim), c.facing_west);
            let tint_r = 0.88 + (c.traits.garment_hue as f32 / 255.0) * 0.12;
            let tint_g = 0.88 + (c.traits.accent_hue as f32 / 255.0) * 0.12;
            let tint_b = 0.92;
            quads[used] = [
                left, top, right, bottom, u0, v0, u1, v1,
                tint_r, tint_g, tint_b, 1.0,
                tint_r * 0.92, tint_g * 0.92, tint_b * 0.94, 1.0,
            ];
            flags[used] = CIV_TEX_SELECTOR;
            used += 1;
            report.citizens_emitted += 1;
        }
    } else {
        report.citizens_culled_or_lod += civ.inhabitants.len();
    }

    // 5. Cosmetic LUMEN II FX (only from remaining fx_budget — NEVER steals entity/UI slots).
    if fx_budget > 0 && used < cap {
        let fx_limit = (used + fx_budget).min(cap);
        for b in &civ.buildings {
            if !b.stage.is_operational() { continue; }
            let light = b.kind.emits_light();
            if light == 0 { continue; }
            let (tx, ty) = project_tile(b.x, b.y);
            // Warm campfire / window halo (stronger at dusk & night).
            let pulse = 0.88 + 0.12 * (((civ.tick.wrapping_mul(3) + u64::from(b.id.0)) % 8) as f32 / 7.0);
            let alpha = (0.14 + 0.34 * night_factor) * (light as f32 / 13.0) * pulse;
            let r = v.tile_pitch * (if b.kind == BuildingKind::Campfire { 1.45 } else { 1.05 });
            let cx = tx + v.tile_pitch * 0.5;
            let cy = ty + v.tile_pitch * 0.55;
            if on_screen(cx - r, cy - r, cx + r, cy + r) {
                if used >= fx_limit {
                    report.fx_shed += 1;
                } else {
                    quads[used] = [
                        cx - r, cy - r, cx + r, cy + r, 0.0, 0.0, 1.0, 1.0,
                        1.0, 0.72, 0.34, alpha, 0.94, 0.44, 0.16, alpha * 0.5,
                    ];
                    flags[used] = QUAD_FLAG_PARTICLE;
                    used += 1;
                    report.fx_emitted += 1;
                }
            }
            // Chimney smoke wisps on occupied houses/workshops/campfires at close zoom.
            if zoom == ZoomTier::Close
                && matches!(b.kind, BuildingKind::Campfire | BuildingKind::TimberHouse | BuildingKind::StoneHouse | BuildingKind::Workshop)
            {
                let drift = ((civ.tick + u64::from(b.id.0)) % 6) as f32;
                let sr = (v.tile_pitch * 0.24).clamp(2.0, 9.0);
                let sx = cx + v.tile_pitch * 0.22 + drift * 0.9;
                let sy = ty - v.tile_pitch * (0.10 + drift * 0.11);
                if on_screen(sx - sr, sy - sr, sx + sr, sy + sr) {
                    if used >= fx_limit {
                        report.fx_shed += 1;
                    } else {
                        let sa = (0.36 - drift * 0.045).max(0.08);
                        quads[used] = [
                            sx - sr, sy - sr, sx + sr, sy + sr, 0.0, 0.0, 1.0, 1.0,
                            0.84, 0.84, 0.88, sa, 0.62, 0.64, 0.70, sa * 0.6,
                        ];
                        flags[used] = QUAD_FLAG_PARTICLE;
                        used += 1;
                        report.fx_emitted += 1;
                    }
                }
            }
        }
    }

    used
}

#[cfg(test)]
mod tests {
    use super::*;
    use demiurge_core::biome_field::Biome;
    use demiurge_core::civilization::surface_access::SingleRegionSurface;
    use demiurge_core::surface_region::SurfaceRegion;
    use demiurge_core::terrain_edits::TerrainEdits;

    #[test]
    fn budget_profiles_never_exceed_cap_and_prioritize_buildings_and_citizens_over_fx() {
        let mut terrain = TerrainEdits::new(42);
        terrain.paint((64..=79).flat_map(|y| (64..=95).map(move |x| (x, y))), Biome::Forest).unwrap();
        terrain.paint((80..=95).flat_map(|y| (64..=95).map(move |x| (x, y))), Biome::Forest).unwrap();
        let region = SurfaceRegion::new(&terrain, 80, 80).unwrap();
        let mut civ = CivilizationState::new(42);
        civ.found_settlement(&SingleRegionSurface::new(42, &region), 74, 74, 12).unwrap();
        civ.found_settlement(&SingleRegionSurface::new(42, &region), 86, 86, 12).unwrap();

        let view = WorldViewport {
            offset_x: 64, offset_y: 64, cols: 32, rows: 32,
            origin_x: 0.0, origin_y: 0.0, tile_pitch: 24.0,
        };
        for profile in [
            RenderProfile::Efficiency, RenderProfile::Balanced,
            RenderProfile::Performance, RenderProfile::Overdrive,
        ] {
            let max_q = profile.max_total_fg_quads();
            let mut quads = vec![[0.0f32; 16]; max_q];
            let mut flags = vec![0i32; max_q];
            let mut rep = RenderBudgetReport::default();
            let n = emit_civilization_scene(&civ, &view, 800, 800, profile, 0.25, &mut quads, &mut flags, &mut rep);
            assert!(n <= max_q);
            assert!(rep.buildings_emitted > 0);
            assert!(rep.citizens_emitted > 0);
        }
    }
}
