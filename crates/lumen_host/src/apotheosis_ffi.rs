//! APOTHEOSIS FFI & `DMR3` Wire Protocol Builder.
//!
//! Preserves 100% of existing `dm_world_*` Pantheon/Hearthwatch symbols intact
//! while exposing the complete Operation Apotheosis runtime:
//! - 4 GPU atlas builders (`terrain`, `aesthera 2048²`, `sovereign_ui 1024²`, `celestial 512²`)
//! - `DMR3` frame packet supporting `sky_top_argb`, `sky_horizon_argb`, `daylight`,
//!   `bg_quads`, `fg_quads` (`tex_sel 0..=4` + AION FX bits `9..=16`)
//! - `ApotheosisSession` uniting `OmnisphereWorld`, `BiosphereEcosystem`,
//!   `AnthroposEngine`, `EuphoniaEngine`, `TitanheartRuntime`, `Morphos`,
//!   `Celestial`, and `SovereignHudState`
//! - Cosmogenesis custom world generation & RGBA preview export
//! - 48 Divinity powers (cast, select, brush, intensity, search)
//! - Euphonia stereo PCM rendering & 5-bus volume control
//! - AEGIS adaptive telemetry ingestion & ORACLE JSON export
//! - DME5 save/load portable bundles.

use std::ffi::{CStr, c_char};
use std::ptr;

use demiurge_core::anthropos::{AnthroposEngine, CognitiveTier};
use demiurge_core::biosphere::BiosphereEcosystem;
use demiurge_core::cosmogenesis::{
    WorldArchetype, WorldGenSettings, WorldSizePreset, render_world_preview_rgba,
};
use demiurge_core::divinity::{
    BrushSize, DivineVfxEvent, PowerId, PowerIntensity, cast_power,
};
use demiurge_core::engine_bridge::{GovernorMode, SubsystemTimingsUs, ThermalState, TitanheartRuntime};
use demiurge_core::euphonia::{EuphoniaEngine, SoundEvent};
use demiurge_core::omnisphere::OmnisphereWorld;

use crate::aesthera_atlas::{AESTHERA_BYTES, build_aesthera_atlas};
use crate::aesthera_terrain::compose_apotheosis_terrain_atlas;
use crate::celestial_atlas::{CELESTIAL_BYTES, build_celestial_atlas};
use crate::celestial_fx::{atmosphere_for_state, emit_celestial_vfx};
use crate::morphos_anim::MorphosInterpolator;
use crate::sovereign_ui::{SovereignDrawer, SovereignHudState, emit_sovereign_hud};
use crate::sovereign_ui_atlas::{SOVEREIGN_UI_BYTES, build_sovereign_ui_atlas};

pub const DMR3_MAGIC: &[u8; 4] = b"DMR3";
pub const DMR3_HEADER_BYTES: usize = 64;
pub const DMR3_MAX_BG_QUADS: usize = 2048;
pub const DMR3_MAX_FG_QUADS: usize = 4096;

/// Unified host runtime for an Operation Apotheosis living world.
pub struct ApotheosisSession {
    pub world: OmnisphereWorld,
    pub ecosystem: BiosphereEcosystem,
    pub anthropos: AnthroposEngine,
    pub euphonia: EuphoniaEngine,
    pub engine: TitanheartRuntime,
    pub morphos: MorphosInterpolator,
    pub hud: SovereignHudState,
    pub vfx_events: Vec<DivineVfxEvent>,
    pub day_night_enabled: bool,
    pub eclipse_active: bool,
    pub storm_intensity: f32,
    pub snow_mode: bool,
    pub camera_x: f32,
    pub camera_y: f32,
    pub tile_pitch: f32,
}

impl ApotheosisSession {
    pub fn new(settings: WorldGenSettings) -> Result<Self, String> {
        let s = settings.sanitized();
        let side = s.size.side();
        let world = OmnisphereWorld::new(s.clone(), 48);
        let mut ecosystem = BiosphereEcosystem::new(s.seed, side, 2048);
        let center = (side / 2) as f32;
        ecosystem.seed_starter_biome(center, center, 16.0, s.starting_wildlife);
        let mut anthropos = AnthroposEngine::new(s.seed, 256).map_err(|e| format!("{e:?}"))?;
        let _ = anthropos.ensure_agent(1, CognitiveTier::SovereignMind, [550; 6], true);
        let engine = TitanheartRuntime::new(s.seed, i32::from(side), i32::from(side), GovernorMode::AutoAdaptive)?;
        let mut session = Self {
            world,
            ecosystem,
            anthropos,
            euphonia: EuphoniaEngine::new(),
            engine,
            morphos: MorphosInterpolator::new(),
            hud: SovereignHudState::default(),
            vfx_events: Vec::new(),
            day_night_enabled: true,
            eclipse_active: false,
            storm_intensity: 0.0,
            snow_mode: false,
            camera_x: center,
            camera_y: center,
            tile_pitch: 24.0,
        };
        session.world.stream_around_camera(side / 2, side / 2, 2);
        Ok(session)
    }

    pub fn step_tick(&mut self) {
        let start = std::time::Instant::now();
        let _ = self.world.step_tick(Some(&mut self.engine));
        let season_shift = ((self.world.tick / 120) % 2) as i16 * 12 - 6;
        self.ecosystem.step_tick(season_shift);
        for c in self.ecosystem.creatures.iter().take(256) {
            self.morphos.update_authoritative(c.id, c.x, c.y);
        }
        self.morphos.prune_to(512);
        for ev in &mut self.vfx_events {
            ev.ttl_ticks = ev.ttl_ticks.saturating_sub(1);
        }
        self.vfx_events.retain(|e| e.ttl_ticks > 0);
        let elapsed_us = start.elapsed().as_micros() as u64;
        let dec = self.engine.governor.decision();
        self.engine.oracle.record_tick(
            self.world.tick,
            self.world.state_hash(),
            SubsystemTimingsUs {
                total_tick_us: elapsed_us,
                ..SubsystemTimingsUs::default()
            },
            self.world.cache.tracked_bytes() as u64,
            0,
            (self.world.cache.resident_len() as u32, 0, 0, 0),
            &dec,
            self.engine.governor.last_gpu_us(),
            self.engine.governor.last_present_fps(),
        );
    }

    pub fn cast_selected_at(&mut self, wx: u16, wy: u16) {
        let p = self.hud.selected_power;
        let out = cast_power(
            p,
            &mut self.world,
            &mut self.ecosystem,
            wx,
            wy,
            self.hud.brush,
            self.hud.intensity,
        );
        if let Some(vfx) = out.vfx {
            if self.vfx_events.len() >= 32 {
                self.vfx_events.remove(0);
            }
            self.vfx_events.push(vfx);
        }
        if let Some(e) = out.trigger_eclipse {
            self.eclipse_active = e;
        }
        self.euphonia.trigger(SoundEvent::PowerCast(p.meta().category), 0.0);
    }

    /// Build a complete `DMR3` wire frame ready for native Vulkan submission.
    pub fn build_dmr3_packet(&self, view_w: u32, view_h: u32, out: &mut [u8]) -> usize {
        let pitch = self.tile_pitch.max(4.0);
        let cols = ((view_w as f32 / pitch).ceil() as usize + 2).clamp(1, 128);
        let rows = ((view_h as f32 / pitch).ceil() as usize + 2).clamp(1, 128);
        let side = usize::from(self.world.side());
        let start_x = ((self.camera_x - (cols as f32 * 0.5)).floor().max(0.0) as usize)
            .min(side.saturating_sub(cols));
        let start_y = ((self.camera_y - (rows as f32 * 0.5)).floor().max(0.0) as usize)
            .min(side.saturating_sub(rows));
        let origin_x = (view_w as f32 * 0.5) - (self.camera_x - start_x as f32) * pitch;
        let origin_y = (view_h as f32 * 0.5) - (self.camera_y - start_y as f32) * pitch;

        let atmo = atmosphere_for_state(
            self.world.tick,
            self.day_night_enabled,
            self.eclipse_active,
            self.storm_intensity,
        );
        let base_light = (atmo.daylight * 15.0).round().clamp(3.0, 15.0) as u8;

        let cell_count = cols * rows;
        let mut terrain = vec![35u8; cell_count];
        let mut lights = vec![base_light; cell_count];
        for r in 0..rows {
            for c in 0..cols {
                if let Some(cell) = self.world.sample_or_cached((start_x + c) as u16, (start_y + r) as u16) {
                    let i = r * cols + c;
                    terrain[i] = cell.biome.base_atlas_id().clamp(0, 239) as u8;
                    if cell.fire > 0 || cell.lava > 0 || cell.magic > 120 {
                        lights[i] = 15;
                    }
                }
            }
        }

        let bg_floats: Vec<f32> = Vec::new();
        let bg_flags: Vec<i32> = Vec::new();
        let mut fg_floats: Vec<f32> = Vec::new();
        let mut fg_flags: Vec<i32> = Vec::new();

        // Populate Y-sorted sunlit mythic painterly HD diorama landmarks when zoomed to realm view
        if pitch <= 16.0 {
            crate::diorama_scene::emit_painterly_diorama_quads(
                view_w as f32,
                view_h as f32,
                &mut fg_floats,
                &mut fg_flags,
            );
        }

        // Populate visible creatures with MORPHOS interpolation
        for cr in &self.ecosystem.creatures {
            if fg_flags.len() >= 1024 {
                break;
            }
            let pose = self.morphos.sample(cr.id, 1.0, pitch);
            let (wx, wy, flip, frame) = match pose {
                Some(p) => (p.x, p.y, p.facing_x < 0, p.frame),
                None => (cr.x, cr.y, cr.facing_x < 0, cr.anim_phase & 3),
            };
            let sx = origin_x + (wx - start_x as f32) * pitch;
            let sy = origin_y + (wy - start_y as f32) * pitch;
            if sx < -pitch || sy < -pitch || sx > view_w as f32 + pitch || sy > view_h as f32 + pitch {
                continue;
            }
            let half = (pitch * 0.65).max(8.0);
            let uv = crate::aesthera_atlas::species_uv(cr.species, frame, flip);
            fg_floats.extend_from_slice(&[sx - half, sy - half, sx + half, sy + half]);
            fg_floats.extend_from_slice(&uv);
            fg_floats.extend_from_slice(&[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0]);
            fg_flags.push(crate::aesthera_atlas::AESTHERA_TEX_SELECTOR);
        }

        emit_celestial_vfx(
            view_w as f32,
            view_h as f32,
            self.world.tick,
            atmo.daylight,
            self.storm_intensity,
            self.snow_mode,
            &self.vfx_events,
            origin_x - start_x as f32 * pitch,
            origin_y - start_y as f32 * pitch,
            pitch,
            self.engine.governor.decision().max_particles.min(256) as usize,
            &mut fg_floats,
            &mut fg_flags,
        );

        let neural_snap = self.anthropos.inspect(1);
        emit_sovereign_hud(
            &self.hud,
            view_w as f32,
            view_h as f32,
            neural_snap.as_ref(),
            Some(&self.ecosystem),
            &mut fg_floats,
            &mut fg_flags,
        );

        let bg_q = bg_flags.len().min(DMR3_MAX_BG_QUADS);
        let fg_q = fg_flags.len().min(DMR3_MAX_FG_QUADS);
        let total = DMR3_HEADER_BYTES + cell_count * 3 + (bg_q + fg_q) * 68;
        if out.len() < total {
            return 0;
        }
        out[0..4].copy_from_slice(DMR3_MAGIC);
        out[4..8].copy_from_slice(&(total as u32).to_le_bytes());
        out[8..12].copy_from_slice(&view_w.to_le_bytes());
        out[12..16].copy_from_slice(&view_h.to_le_bytes());
        out[16..20].copy_from_slice(&(cols as u32).to_le_bytes());
        out[20..24].copy_from_slice(&(rows as u32).to_le_bytes());
        out[24..28].copy_from_slice(&(bg_q as u32).to_le_bytes());
        out[28..32].copy_from_slice(&(fg_q as u32).to_le_bytes());
        out[32..36].copy_from_slice(&origin_x.to_le_bytes());
        out[36..40].copy_from_slice(&origin_y.to_le_bytes());
        out[40..44].copy_from_slice(&pitch.to_le_bytes());
        out[44..48].copy_from_slice(&atmo.sky_top_argb.to_le_bytes());
        out[48..52].copy_from_slice(&atmo.sky_horizon_argb.to_le_bytes());
        out[52..56].copy_from_slice(&atmo.daylight.to_le_bytes());
        out[56..64].copy_from_slice(&self.world.tick.to_le_bytes());

        let mut off = DMR3_HEADER_BYTES;
        for i in 0..cell_count {
            out[off] = terrain[i];
            out[off + 1] = 0;
            out[off + 2] = lights[i];
            off += 3;
        }
        for i in 0..bg_q {
            for j in 0..16 {
                out[off..off + 4].copy_from_slice(&bg_floats[i * 16 + j].to_le_bytes());
                off += 4;
            }
            out[off..off + 4].copy_from_slice(&(bg_flags[i] as u32).to_le_bytes());
            off += 4;
        }
        for i in 0..fg_q {
            for j in 0..16 {
                out[off..off + 4].copy_from_slice(&fg_floats[i * 16 + j].to_le_bytes());
                off += 4;
            }
            out[off..off + 4].copy_from_slice(&(fg_flags[i] as u32).to_le_bytes());
            off += 4;
        }
        total
    }
}

// ---------------------------------------------------------------------------
// C ABI Exports for Android / Native Hosts
// ---------------------------------------------------------------------------

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_make_apotheosis_terrain_atlas(out: *mut u8, len: i32) -> i32 {
    const EXPECTED: usize = 448 * 420 * 4;
    if out.is_null() || len as usize != EXPECTED { return 0; }
    compose_apotheosis_terrain_atlas(unsafe { core::slice::from_raw_parts_mut(out, EXPECTED) }) as i32
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_make_aesthera_atlas(out: *mut u8, len: i32) -> i32 {
    if out.is_null() || len as usize != AESTHERA_BYTES { return 0; }
    build_aesthera_atlas(unsafe { core::slice::from_raw_parts_mut(out, AESTHERA_BYTES) }) as i32
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_make_sovereign_ui_atlas(out: *mut u8, len: i32) -> i32 {
    if out.is_null() || len as usize != SOVEREIGN_UI_BYTES { return 0; }
    build_sovereign_ui_atlas(unsafe { core::slice::from_raw_parts_mut(out, SOVEREIGN_UI_BYTES) }) as i32
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_make_celestial_scene_atlas(out: *mut u8, len: i32) -> i32 {
    if out.is_null() || len as usize != CELESTIAL_BYTES { return 0; }
    build_celestial_atlas(unsafe { core::slice::from_raw_parts_mut(out, CELESTIAL_BYTES) }) as i32
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_cosmogenesis_preview(
    seed: u64,
    size_preset: u8,
    archetype: u8,
    land_ratio: u8,
    mountains: u8,
    temp_offset: i8,
    rain_offset: i8,
    width: i32,
    height: i32,
    out: *mut u8,
    cap: i32,
) -> i32 {
    if out.is_null() || width <= 0 || height <= 0 { return 0; }
    let need = (width as usize).saturating_mul(height as usize).saturating_mul(4);
    if (cap as usize) < need { return 0; }
    let s = WorldGenSettings {
        seed,
        size: WorldSizePreset::from_u8(size_preset).unwrap_or_default(),
        archetype: WorldArchetype::from_u8(archetype).unwrap_or_default(),
        land_water_ratio: land_ratio,
        mountain_intensity: mountains,
        temperature_offset: temp_offset,
        rainfall_offset: rain_offset,
        ..WorldGenSettings::default()
    };
    let rgba = render_world_preview_rgba(&s, width as usize, height as usize);
    unsafe { ptr::copy_nonoverlapping(rgba.as_ptr(), out, need) };
    need as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn dm_apotheosis_create(seed: u64, size_preset: u8, archetype: u8) -> *mut ApotheosisSession {
    let s = WorldGenSettings {
        seed,
        size: WorldSizePreset::from_u8(size_preset).unwrap_or_default(),
        archetype: WorldArchetype::from_u8(archetype).unwrap_or_default(),
        ..WorldGenSettings::default()
    };
    match ApotheosisSession::new(s) {
        Ok(session) => Box::into_raw(Box::new(session)),
        Err(_) => ptr::null_mut(),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_destroy(ptr_s: *mut ApotheosisSession) {
    if !ptr_s.is_null() {
        drop(unsafe { Box::from_raw(ptr_s) });
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_step(ptr_s: *mut ApotheosisSession) -> i32 {
    let Some(s) = (unsafe { ptr_s.as_mut() }) else { return 0 };
    s.step_tick();
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_select_power(
    ptr_s: *mut ApotheosisSession,
    power_id: u8,
    brush_size: u8,
    intensity: u8,
) -> i32 {
    let Some(s) = (unsafe { ptr_s.as_mut() }) else { return 0 };
    if let Some(p) = PowerId::from_u8(power_id) {
        s.hud.selected_power = p;
        s.hud.active_category = p.meta().category;
    }
    s.hud.brush = match brush_size {
        1 => BrushSize::Single,
        5 => BrushSize::Medium,
        9 => BrushSize::Large,
        15 => BrushSize::Colossal,
        _ => BrushSize::Small,
    };
    s.hud.intensity = match intensity {
        0 => PowerIntensity::Gentle,
        2 => PowerIntensity::Cataclysmic,
        _ => PowerIntensity::Standard,
    };
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_cast_at(ptr_s: *mut ApotheosisSession, wx: u16, wy: u16) -> i32 {
    let Some(s) = (unsafe { ptr_s.as_mut() }) else { return 0 };
    s.cast_selected_at(wx, wy);
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_set_drawer(ptr_s: *mut ApotheosisSession, drawer: u8) -> i32 {
    let Some(s) = (unsafe { ptr_s.as_mut() }) else { return 0 };
    s.hud.drawer = match drawer {
        1 => SovereignDrawer::PowerPalette,
        2 => SovereignDrawer::NeuralObservatory,
        3 => SovereignDrawer::SpeciesEncyclopedia,
        4 => SovereignDrawer::Timeline,
        5 => SovereignDrawer::Diagnostics,
        _ => SovereignDrawer::None,
    };
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_scene_v3(
    ptr_s: *const ApotheosisSession,
    view_w: u32,
    view_h: u32,
    out: *mut u8,
    cap: i32,
) -> i32 {
    let Some(s) = (unsafe { ptr_s.as_ref() }) else { return 0 };
    if out.is_null() || cap <= 0 { return 0; }
    s.build_dmr3_packet(view_w, view_h, unsafe { core::slice::from_raw_parts_mut(out, cap as usize) }) as i32
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_audio_pcm(
    ptr_s: *mut ApotheosisSession,
    out_i16: *mut i16,
    sample_count: i32,
) -> i32 {
    let Some(s) = (unsafe { ptr_s.as_mut() }) else { return 0 };
    if out_i16.is_null() || sample_count < 2 { return 0; }
    let slice = unsafe { core::slice::from_raw_parts_mut(out_i16, sample_count as usize) };
    s.euphonia.render_stereo_i16(slice) as i32
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_audio_volumes(
    ptr_s: *mut ApotheosisSession,
    master: f32,
    music: f32,
    ambient: f32,
    effects: f32,
    ui: f32,
    muted: i32,
) -> i32 {
    let Some(s) = (unsafe { ptr_s.as_mut() }) else { return 0 };
    s.euphonia.settings.master = master.clamp(0.0, 1.0);
    s.euphonia.settings.music = music.clamp(0.0, 1.0);
    s.euphonia.settings.ambient = ambient.clamp(0.0, 1.0);
    s.euphonia.settings.effects = effects.clamp(0.0, 1.0);
    s.euphonia.settings.ui = ui.clamp(0.0, 1.0);
    s.euphonia.settings.muted = muted != 0;
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_aegis_telemetry(
    ptr_s: *mut ApotheosisSession,
    now_us: u64,
    mem_permille: i32,
    cpu_us: i64,
    gpu_us: i64,
    thermal_level: i32,
    display_hz: i32,
) -> i32 {
    let Some(s) = (unsafe { ptr_s.as_mut() }) else { return 0 };
    let thermal = match thermal_level {
        0 => Some(ThermalState::Nominal),
        1 => Some(ThermalState::Light),
        2 => Some(ThermalState::Moderate),
        3 => Some(ThermalState::Severe),
        4 => Some(ThermalState::Critical),
        _ => None,
    };
    let dec = s.engine.governor.update_telemetry(
        now_us,
        (mem_permille >= 0).then_some(mem_permille.clamp(0, 1000) as u16),
        (cpu_us >= 0).then_some(cpu_us as u64),
        (gpu_us >= 0).then_some(gpu_us as u64),
        thermal,
        (display_hz > 0).then_some(display_hz as u32),
        0,
        s.world.cache.tracked_bytes() as u64,
    );
    dec.profile as i32
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_set_governor_mode(ptr_s: *mut ApotheosisSession, mode: u8) -> i32 {
    let Some(s) = (unsafe { ptr_s.as_mut() }) else { return 0 };
    if let Some(m) = GovernorMode::from_u8(mode) {
        s.engine.governor.set_mode(m);
        1
    } else {
        0
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_save_dme5(
    ptr_s: *const ApotheosisSession,
    out: *mut u8,
    cap: i32,
) -> i32 {
    let Some(s) = (unsafe { ptr_s.as_ref() }) else { return 0 };
    if out.is_null() || cap <= 0 { return 0; }
    let brain = s.anthropos.export_brains_and_memories();
    let Ok(bytes) = s.world.export_dme5(Vec::new(), brain) else { return 0 };
    if bytes.len() > cap as usize { return 0; }
    unsafe { ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len()) };
    bytes.len() as i32
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_load_dme5(
    ptr_s: *mut ApotheosisSession,
    data: *const u8,
    len: i32,
) -> i32 {
    let Some(s) = (unsafe { ptr_s.as_mut() }) else { return 0 };
    if data.is_null() || len <= 0 { return 0; }
    let slice = unsafe { core::slice::from_raw_parts(data, len as usize) };
    let Ok((world, _civ, brain)) = OmnisphereWorld::import_dme5(slice, 48) else { return 0 };
    s.world = world;
    if !brain.is_empty() {
        let _ = s.anthropos.import_brains_and_memories(&brain);
    }
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_oracle_json(
    ptr_s: *mut ApotheosisSession,
    out: *mut u8,
    cap: i32,
) -> i32 {
    let Some(s) = (unsafe { ptr_s.as_mut() }) else { return 0 };
    if out.is_null() || cap <= 0 { return 0; }
    let Ok(json) = s.engine.oracle.export_json(
        "demiurge-apotheosis",
        s.world.settings.seed,
        1,
        s.engine.governor.profile() as u8,
        "android_or_host",
    ) else { return 0 };
    let bytes = json.as_bytes();
    if bytes.len() > cap as usize { return 0; }
    unsafe { ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len()) };
    bytes.len() as i32
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_search_powers(query: *const c_char, out_ids: *mut u8, cap: i32) -> i32 {
    if out_ids.is_null() || cap <= 0 { return 0; }
    let q = if query.is_null() {
        ""
    } else {
        unsafe { CStr::from_ptr(query) }.to_str().unwrap_or("")
    };
    let hits = PowerId::search(q);
    let n = hits.len().min(cap as usize);
    for (i, p) in hits.into_iter().take(n).enumerate() {
        unsafe { *out_ids.add(i) = p as u8 };
    }
    n as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_four_atlases_and_dmr3_packet_build_cleanly() {
        let mut terrain = vec![0u8; 448 * 420 * 4];
        assert!(compose_apotheosis_terrain_atlas(&mut terrain));
        let mut aesthera = vec![0u8; AESTHERA_BYTES];
        assert!(build_aesthera_atlas(&mut aesthera));
        let mut ui = vec![0u8; SOVEREIGN_UI_BYTES];
        assert!(build_sovereign_ui_atlas(&mut ui));
        let mut celestial = vec![0u8; CELESTIAL_BYTES];
        assert!(build_celestial_atlas(&mut celestial));

        let mut sess = ApotheosisSession::new(WorldGenSettings::default()).unwrap();
        sess.hud.drawer = SovereignDrawer::NeuralObservatory;
        sess.cast_selected_at(256, 256);
        sess.step_tick();
        let mut pkt = vec![0u8; 512 * 1024];
        let written = sess.build_dmr3_packet(1080, 1920, &mut pkt);
        assert!(written > DMR3_HEADER_BYTES);
        assert_eq!(&pkt[0..4], b"DMR3");
    }
}
