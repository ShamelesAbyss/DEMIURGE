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

// Exact pinned AION's non-critical foreground lane. This function emits no
// critical quads; its caller must account for other world emitters separately.
const AION_WORLD_CAP: usize = 3072;

#[derive(Debug)]
struct SceneQuota { actors: usize, banners: usize, structures: usize, territory: usize }

fn allocate_scene_quota(cap: usize, buildings: usize, citizens: usize, banners: usize) -> SceneQuota {
    // When two or more entity classes are visible, leave an explicit share
    // for each. A one-record view gives the building first claim, if any.
    let structural_min=usize::from(buildings!=0).min(cap);
    let actors=citizens.min((cap/3).max(1)).min(cap-structural_min);
    let remaining=cap-actors-structural_min;
    let banners=banners.min((cap/8).max(1)).min(remaining);
    let structures=buildings.min(cap-actors-banners);
    let territory=cap.saturating_sub(buildings.saturating_add(citizens).saturating_add(banners));
    SceneQuota { actors, banners, structures, territory }
}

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
    let cap = quads.len().min(flags.len()).min(profile.max_total_fg_quads()).min(AION_WORLD_CAP);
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

    let building_rect = |b: &demiurge_core::civilization::architekton::BuildingRecord| {
        let (tx,ty)=project_tile(b.x,b.y);
        let scale=match b.kind {
            BuildingKind::Fortress | BuildingKind::CivicHall => 1.55,
            BuildingKind::GuardTower | BuildingKind::Warehouse | BuildingKind::Market => 1.38,
            BuildingKind::Road | BuildingKind::Farm | BuildingKind::Bridge => 1.06,
            _ => 1.26,
        };
        let edge=(v.tile_pitch*scale).floor().max(2.0);
        let left=(tx+v.tile_pitch*0.5-edge*0.5).floor();
        let bottom=(ty+v.tile_pitch*0.92).floor();
        (left,bottom-edge,left+edge,bottom)
    };
    let actor_rect = |c: &demiurge_core::civilization::hominis::Inhabitant| {
        let (tx,ty)=project_tile(c.x,c.y);
        let scale=match c.traits.build_scale {0=>0.90,2=>1.08,_=>0.98};
        let edge=(v.tile_pitch*scale).floor().max(3.0);
        let left=(tx+v.tile_pitch*0.5-edge*0.5).floor();
        let bottom=(ty+v.tile_pitch*0.88).floor();
        (left,bottom-edge,left+edge,bottom)
    };
    let banner_rect = |site: (u16,u16)| {
        let (tx,ty)=project_tile(site.0,site.1);
        let size=(v.tile_pitch*1.15).floor().max(4.0);
        let left=(tx+v.tile_pitch*0.62).floor();
        let bottom=(ty+v.tile_pitch*0.45).floor();
        (left,bottom-size,left+size,bottom)
    };

    // Frustum-filter before sorting. Only drawable entities may reserve space.
    let mut buildings: Vec<_> = civ.buildings.iter().filter(|b| {
        if zoom==ZoomTier::Distant && !b.kind.is_major_landmark() && !matches!(b.kind,BuildingKind::Tent|BuildingKind::Campfire) {
            return false;
        }
        let (l,t,r,b)=building_rect(b);
        on_screen(l,t,r,b)
    }).collect();
    let mut citizens: Vec<_>=if zoom==ZoomTier::Distant {Vec::new()} else {
        civ.inhabitants.iter().filter(|c| {
            let (l,t,r,b)=actor_rect(c);
            on_screen(l,t,r,b)
        }).collect()
    };
    let banners=civ.polis.iter().filter(|s| {
        let (l,t,r,b)=banner_rect(s.site);
        on_screen(l,t,r,b)
    }).count();
    let quota=allocate_scene_quota(cap,buildings.len(),citizens.len().min(profile.max_citizens()),banners);

    // Select major landmarks / solid buildings before infrastructure under
    // pressure, then restore original painter order for the selected records.
    let layer=|kind|match kind {
        BuildingKind::Road | BuildingKind::Farm => 0u8,
        BuildingKind::Bridge | BuildingKind::Dock => 1u8,
        _=>2u8,
    };
    buildings.sort_by_key(|b| (!b.kind.is_major_landmark(), 2-layer(b.kind), b.y, b.x));
    buildings.truncate(quota.structures);
    buildings.sort_by_key(|b| (layer(b.kind),b.y,b.x));
    citizens.sort_by_key(|c| (c.y,c.x,c.id.0));

    // Lower-priority map pips are still drawn underneath, but may only use
    // capacity left by all drawable architecture, banners and inhabitants.
    let pip_cap=quota.territory.min(cap/8);
    if zoom!=ZoomTier::Close && pip_cap!=0 {
        for (&(tx,ty),claim) in civ.territory.iter() {
            if used>=pip_cap {break;}
            if !civ.territory.is_border_tile(tx,ty) {continue;}
            let (l,t)=project_tile(tx,ty);
            let r=l+v.tile_pitch;
            let b=t+v.tile_pitch;
            if !on_screen(l,t,r,b) {continue;}
            let Some(s)=civ.polis.get(claim.owner) else {continue;};
            let [cr,cg,cb]=s.heraldry.primary_rgb;
            let (rf,gf,bf)=(cr as f32/255.0,cg as f32/255.0,cb as f32/255.0);
            quads[used]=[l,t,r,b,0.,0.,0.,0.,rf,gf,bf,0.30,rf,gf,bf,0.30];
            flags[used]=0;
            used+=1;
            report.territory_emitted+=1;
        }
    }

    for b in buildings {
        let (left,top,right,bottom)=building_rect(b);
        let slot = building_slot_id(b.kind, b.stage, b.crop_growth);
        let [u0, v0, u1, v1] = slot_uv(slot, false);
        quads[used] = [left, top, right, bottom, u0, v0, u1, v1, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0];
        flags[used] = CIV_TEX_SELECTOR;
        used += 1;
        report.buildings_emitted += 1;
    }

    // Actual selected banner records cannot consume the reserved actor share.
    let world_cap=cap-quota.actors;
    for s in civ.polis.iter() {
        if used>=world_cap || report.banners_emitted>=quota.banners {break;}
        let (left,top,right,bottom)=banner_rect(s.site);
        if on_screen(left,top,right,bottom) {
            let [u0, v0, u1, v1] = slot_uv(banner_slot_id(s.heraldry.emblem), false);
            let [cr, cg, cb] = s.heraldry.primary_rgb;
            let [sr, sg, sb] = s.heraldry.secondary_rgb;
            quads[used] = [
                left, top, right, bottom, u0, v0, u1, v1,
                cr as f32 / 255.0, cg as f32 / 255.0, cb as f32 / 255.0, 1.0,
                sr as f32 / 255.0, sg as f32 / 255.0, sb as f32 / 255.0, 1.0,
            ];
            flags[used] = CIV_TEX_SELECTOR;
            used += 1;
            report.banners_emitted += 1;
        }
    }
    let stockpile_cap=cap.saturating_sub(citizens.len().min(profile.max_citizens()));
    if zoom == ZoomTier::Close {
        for s in civ.polis.iter() {
            if used>=stockpile_cap {break;}
            let (tx,ty)=project_tile(s.site.0,s.site.1);

            let piles = [
                (ResourceKind::Wood, s.inventory.wood, -0.78f32, 0.25f32),
                (ResourceKind::Stone, s.inventory.stone, 0.88f32, 0.30f32),
                (ResourceKind::Food, s.inventory.food, -0.72f32, 0.78f32),
                (ResourceKind::Ore, s.inventory.ore, 0.84f32, 0.78f32),
            ];
            for (kind, amount, dx, dy) in piles {
                if amount == 0 || used >= stockpile_cap { continue; }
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

    // Sorted visible actors receive their reserved space; unused structure
    // space remains available to actors before any cosmetic FX.
    {
        let max_c=profile.max_citizens().min(cap-used);
        for c in citizens.into_iter().take(max_c) {
            let (left,top,right,bottom)=actor_rect(c);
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
    }
    report.citizens_culled_or_lod += civ.inhabitants.len().saturating_sub(report.citizens_emitted);

    // 5. Cosmetic LUMEN II FX (only from remaining fx_budget — NEVER steals entity/UI slots).
    let fx_budget=if zoom==ZoomTier::Distant {0} else {profile.max_cosmetic_fx()};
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
    fn quota_keeps_actors_and_signals_under_building_pressure() {
        let q=allocate_scene_quota(12,80,80,10);
        assert_eq!((q.structures,q.actors,q.banners,q.territory),(7,4,1,0));
        let q=allocate_scene_quota(2,80,80,10);
        assert_eq!((q.structures,q.actors,q.banners,q.territory),(1,1,0,0));
        let q=allocate_scene_quota(1,80,80,10);
        assert_eq!((q.structures,q.actors,q.banners,q.territory),(1,0,0,0));
        assert_eq!(allocate_scene_quota(0,80,80,10).actors,0);
    }

    #[test]
    fn real_medium_view_keeps_three_semantic_layers_before_territory_and_fx() {
        let mut terrain=TerrainEdits::new(42);
        terrain.paint((64..=79).flat_map(|y|(64..=95).map(move |x|(x,y))),Biome::Forest).unwrap();
        terrain.paint((80..=95).flat_map(|y|(64..=95).map(move |x|(x,y))),Biome::Forest).unwrap();
        let region=SurfaceRegion::new(&terrain,80,80).unwrap();
        let mut civ=CivilizationState::new(42);
        civ.found_settlement(&SingleRegionSurface::new(42,&region),74,74,12).unwrap();
        let v=WorldViewport {offset_x:64,offset_y:64,cols:32,rows:32,
            origin_x:0.,origin_y:0.,tile_pitch:12.};
        assert!(civ.territory.iter().count()>3);
        let mut quads=[[0.;16];3];
        let mut flags=[0;3];
        let mut rep=RenderBudgetReport::default();
        let n=emit_civilization_scene(&civ,&v,384,384,RenderProfile::Overdrive,0.30,&mut quads,&mut flags,&mut rep);
        assert_eq!(n,3);
        assert_eq!((rep.buildings_emitted,rep.banners_emitted,rep.citizens_emitted),(1,1,1));
        assert_eq!((rep.territory_emitted,rep.fx_emitted),(0,0));
        assert_eq!(flags,[CIV_TEX_SELECTOR;3]);
    }

    #[test]
    fn actor_only_view_reclaims_remaining_capacity_up_to_profile_limit() {
        let mut terrain=TerrainEdits::new(42);
        terrain.paint((64..=79).flat_map(|y|(64..=95).map(move |x|(x,y))),Biome::Forest).unwrap();
        terrain.paint((80..=95).flat_map(|y|(64..=95).map(move |x|(x,y))),Biome::Forest).unwrap();
        let region=SurfaceRegion::new(&terrain,80,80).unwrap();
        let mut civ=CivilizationState::new(42);
        civ.found_settlement(&SingleRegionSurface::new(42,&region),74,74,12).unwrap();
        civ.buildings.clear();
        for settlement in civ.polis.iter_mut() { settlement.site=(300,300); }
        civ.territory=Default::default();
        // Deliberately crowded direct render fixture, not a claim about
        // simulation counts or frame rate. No buildings/banners in this view.
        let first=civ.inhabitants[0].clone();
        let start=civ.inhabitants.len();
        for index in start..120 {
            let mut c=first.clone();
            c.id.0=1_000+index as u64;
            civ.inhabitants.push(c);
        }
        let v=WorldViewport {offset_x:64,offset_y:64,cols:32,rows:32,
            origin_x:0.,origin_y:0.,tile_pitch:12.};
        for (cap,expected) in [(8,8),(140,96)] {
            let mut quads=vec![[0.;16];cap];
            let mut flags=vec![0;cap];
            let mut rep=RenderBudgetReport::default();
            let n=emit_civilization_scene(&civ,&v,384,384,RenderProfile::Efficiency,0.30,&mut quads,&mut flags,&mut rep);
            assert_eq!(n,expected);
            assert_eq!(rep.citizens_emitted,expected);
            assert_eq!((rep.buildings_emitted,rep.banners_emitted,rep.territory_emitted,rep.fx_emitted),(0,0,0,0));
        }
    }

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
            assert!(n <= max_q.min(AION_WORLD_CAP));
            assert!(rep.buildings_emitted > 0);
            assert!(rep.citizens_emitted > 0);
        }
    }
}
