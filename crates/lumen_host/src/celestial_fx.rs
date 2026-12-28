//! CELESTIAL FX — Continuous sky palettes, day/night/eclipse lighting, weather
//! particles, cloud shadows, aurora, and EIDOLITH AION shader FX flag emission.

use demiurge_core::divinity::{DivineVfxEvent, PowerCategory};

use crate::celestial_atlas::{CELESTIAL_TEX_SELECTOR, CelestialDecal, decal_uv};

// Exact EIDOLITH v0.6.0 AION fragment shader FX flags (`lumen_quad.frag` bits 9..=16).
// Bit 8 is reserved for CPU `kQuadFlagCritical` and strictly masked before SPIR-V.
pub const FX_WATER_REFRACT_REFLECT: i32 = 1 << 9;
pub const FX_VOLUMETRIC_FOG: i32 = 1 << 10;
pub const FX_WEAPON_TRAIL: i32 = 1 << 11;
pub const FX_PARTICLE: i32 = 1 << 12;
pub const FX_SHADOW_OCCLUDED: i32 = 1 << 13;
pub const FX_PLANAR_REFLECTION: i32 = 1 << 14;
pub const FX_LAYERED_PARALLAX_FOG: i32 = 1 << 15;
pub const FX_POST_TONEMAP: i32 = 1 << 16;

#[derive(Clone, Copy, Debug)]
pub struct SkyAtmosphere {
    pub sky_top_argb: i32,
    pub sky_horizon_argb: i32,
    pub daylight: f32,
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    (f32::from(a) + (f32::from(b) - f32::from(a)) * t.clamp(0.0, 1.0)) as u8
}

fn argb(r: u8, g: u8, b: u8) -> i32 {
    (0xFFu32 << 24 | u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b)) as i32
}

/// Compute continuous sky gradient & daylight factor across sunrise, noon,
/// sunset, midnight, storms, and Astral Eclipses.
pub fn atmosphere_for_state(
    tick: u64,
    cycle_enabled: bool,
    eclipse_active: bool,
    storm: f32,
) -> SkyAtmosphere {
    if eclipse_active {
        return SkyAtmosphere {
            sky_top_argb: argb(10, 6, 22),
            sky_horizon_argb: argb(66, 28, 36),
            daylight: 0.24,
        };
    }
    let phase = if cycle_enabled {
        (tick % 240) as f32 / 240.0
    } else {
        0.25 // bright crisp noon
    };
    let sun = ((phase * core::f32::consts::TAU).sin() * 0.5 + 0.5).clamp(0.0, 1.0);
    let dusk = (1.0 - ((sun - 0.35).abs() * 3.8).clamp(0.0, 1.0)).powi(2);
    let top_r = lerp_u8(12, 46, sun).saturating_add((dusk * 58.0) as u8);
    let top_g = lerp_u8(16, 102, sun).saturating_add((dusk * 16.0) as u8);
    let top_b = lerp_u8(42, 168, sun);
    let hor_r = lerp_u8(20, 128, sun).saturating_add((dusk * 108.0) as u8);
    let hor_g = lerp_u8(24, 178, sun).saturating_add((dusk * 48.0) as u8);
    let hor_b = lerp_u8(54, 214, sun);
    let storm_dim = 1.0 - storm.clamp(0.0, 1.0) * 0.42;
    SkyAtmosphere {
        sky_top_argb: argb(
            (f32::from(top_r) * storm_dim) as u8,
            (f32::from(top_g) * storm_dim) as u8,
            (f32::from(top_b) * storm_dim) as u8,
        ),
        sky_horizon_argb: argb(
            (f32::from(hor_r) * storm_dim) as u8,
            (f32::from(hor_g) * storm_dim) as u8,
            (f32::from(hor_b) * storm_dim) as u8,
        ),
        daylight: (0.20 + 0.80 * sun) * storm_dim.max(0.45),
    }
}

/// Emit screen-space weather, stars, cloud shadows, and active divine VFX quads.
pub fn emit_celestial_vfx(
    view_w: f32,
    view_h: f32,
    tick: u64,
    daylight: f32,
    storm: f32,
    snow_mode: bool,
    events: &[DivineVfxEvent],
    origin_x: f32,
    origin_y: f32,
    pitch: f32,
    max_fx_quads: usize,
    floats: &mut Vec<f32>,
    flags: &mut Vec<i32>,
) {
    let mut emitted = 0usize;
    let push_quad = |floats: &mut Vec<f32>, flags: &mut Vec<i32>, rect: [f32; 4], uv: [f32; 4], rgba: [f32; 4], flag: i32| {
        floats.extend_from_slice(&rect);
        floats.extend_from_slice(&uv);
        floats.extend_from_slice(&rgba);
        floats.extend_from_slice(&rgba);
        flags.push(flag);
    };

    // 1. Drifting soft cloud shadows (desktop/mobile depth)
    if max_fx_quads >= 16 {
        let uv = decal_uv(CelestialDecal::CloudShadow);
        for i in 0..4usize {
            let cx = ((tick as f32 * 4.5 + i as f32 * 310.0) % (view_w + 320.0)) - 160.0;
            let cy = 90.0 + (i as f32 * 145.0) % (view_h - 120.0).max(80.0);
            push_quad(
                floats,
                flags,
                [cx, cy, cx + 220.0, cy + 110.0],
                uv,
                [0.05, 0.08, 0.14, 0.18],
                CELESTIAL_TEX_SELECTOR | FX_VOLUMETRIC_FOG,
            );
            emitted += 1;
        }
    }

    // 2. Precipitation (rain streaks or drifting snow)
    let drop_count = ((storm * 90.0) as usize).min(max_fx_quads.saturating_sub(emitted));
    let drop_uv = decal_uv(if snow_mode {
        CelestialDecal::SnowFlake
    } else {
        CelestialDecal::RainStreak
    });
    for i in 0..drop_count {
        let seed = (i as u32).wrapping_mul(2_654_435_761);
        let rx = ((seed.wrapping_add((tick as u32) * 19)) % view_w.max(1.0) as u32) as f32;
        let ry = ((seed.rotate_left(13).wrapping_add((tick as u32) * 37)) % view_h.max(1.0) as u32) as f32;
        let sz = if snow_mode { 8.0 } else { 14.0 };
        push_quad(
            floats,
            flags,
            [rx, ry, rx + if snow_mode { sz } else { 4.0 }, ry + sz],
            drop_uv,
            [0.82, 0.90, 1.0, if snow_mode { 0.72 } else { 0.45 }],
            CELESTIAL_TEX_SELECTOR,
        );
        emitted += 1;
    }

    // 3. Fireflies / stars at night
    if daylight < 0.45 {
        let star_uv = decal_uv(CelestialDecal::RelicStar);
        let stars = 18usize.min(max_fx_quads.saturating_sub(emitted));
        for i in 0..stars {
            let sx = ((i as f32 * 97.3) % view_w.max(10.0)).max(2.0);
            let sy = ((i as f32 * 61.7) % (view_h * 0.45).max(10.0)).max(2.0);
            let alpha = ((0.45 - daylight) * 1.9).clamp(0.0, 0.85);
            push_quad(
                floats,
                flags,
                [sx, sy, sx + 6.0, sy + 6.0],
                star_uv,
                [0.98, 0.94, 0.82, alpha],
                CELESTIAL_TEX_SELECTOR,
            );
            emitted += 1;
        }
    }

    // 4. Active God-Power VFX decals
    for ev in events {
        if emitted >= max_fx_quads {
            break;
        }
        let sx = origin_x + ev.world_x * pitch;
        let sy = origin_y + ev.world_y * pitch;
        let half = (ev.radius * pitch).max(18.0);
        let decal = match ev.power.meta().category {
            PowerCategory::Creation => CelestialDecal::AetherRing,
            PowerCategory::Life => CelestialDecal::BlessingHalo,
            PowerCategory::Environment => CelestialDecal::WaterCaustic,
            PowerCategory::Cataclysm => CelestialDecal::MeteorCore,
            PowerCategory::Mythology => CelestialDecal::EclipseCorona,
        };
        let alpha = (f32::from(ev.ttl_ticks) / 24.0).clamp(0.25, 0.95);
        push_quad(
            floats,
            flags,
            [sx - half, sy - half, sx + half, sy + half],
            decal_uv(decal),
            [1.0, 0.96, 0.88, alpha],
            CELESTIAL_TEX_SELECTOR,
        );
        emitted += 1;
    }
}
