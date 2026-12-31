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
use demiurge_core::biosphere::{BiosphereEcosystem, SpeciesId};
use demiurge_core::cosmogenesis::{
    BiomeKind, WorldArchetype, WorldGenSettings, WorldSizePreset, render_world_preview_rgba,
};
use demiurge_core::divinity::{
    BrushSize, DivineVfxEvent, PowerId, PowerIntensity, cast_power,
};
use demiurge_core::engine_bridge::{GovernorMode, SubsystemTimingsUs, ThermalState, TitanheartRuntime};
use demiurge_core::euphonia::{EuphoniaEngine, SoundEvent};
use demiurge_core::omnisphere::{OmnisphereWorld, region_cache::RegionCoord};
use demiurge_core::realm_habitat::RealmHabitat;
use demiurge_core::realm_seasons::{SeasonState, season_at, turn_season};
use std::collections::BTreeSet;
use demiurge_core::living_kingdoms::LivingKingdoms;

use crate::aesthera_atlas::{AESTHERA_BYTES, build_aesthera_atlas};
use crate::aesthera_terrain::compose_apotheosis_terrain_atlas;
use crate::celestial_atlas::{CELESTIAL_BYTES, build_celestial_atlas};
use crate::celestial_fx::{atmosphere_for_state, emit_celestial_vfx};
use crate::morphos_anim::MorphosInterpolator;
use crate::painterly_atlas::{PainterlySprite, PAINTERLY_ATLAS_SELECTOR};
use crate::sovereign_ui::{SovereignDrawer, SovereignHudState, emit_sovereign_hud};
use crate::sovereign_ui_atlas::{SOVEREIGN_UI_BYTES, build_sovereign_ui_atlas};

mod checkpoint;
mod chronicle;
mod cascade_audio;
mod marble_overlooks;
mod world_atlas;
mod political_atlas;
mod realm_render;
#[cfg(test)]
mod overview_cache_tests;

pub const DMR3_MAGIC: &[u8; 4] = b"DMR3";
pub const DMR3_HEADER_BYTES: usize = 64;
const MIN_REALM_PITCH: f32 = 0.125;
const MAX_REALM_PITCH: f32 = 320.0;
const CITIZEN_TRACK: u64 = 1 << 63;
const REALM_STEP_SECONDS: f32 = 0.25;

fn presentation_time() -> f32 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_secs_f32()
}

pub const DMR3_MAX_BG_QUADS: usize = 2048;
pub const DMR3_MAX_FG_QUADS: usize = 4096;

/// Unified host runtime for an Operation Apotheosis living world.
pub struct ApotheosisSession {
    pub world: OmnisphereWorld,
    pub ecosystem: BiosphereEcosystem,
    pub kingdoms: LivingKingdoms,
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
    atlas_open: bool,
    atlas_claims: bool,
    painterly: bool,
    season_offset: u8,
    last_visual_tick: f32,
    marble_overlooks: std::sync::Mutex<marble_overlooks::MarbleOverlooks>,
}

impl ApotheosisSession {
    pub fn new(settings: WorldGenSettings) -> Result<Self, String> {
        let s = settings.sanitized();
        let side = s.size.side();
        let world = OmnisphereWorld::new(s.clone(), 48);
        let mut ecosystem = BiosphereEcosystem::new(s.seed, side, 2048);
        let center = (side / 2) as f32;
        demiurge_core::realm_wildlife_seed::seed_natural(&world, &mut ecosystem, s.starting_wildlife);
        let mut anthropos = AnthroposEngine::new(s.seed, 256).map_err(|e| format!("{e:?}"))?;
        let _ = anthropos.ensure_agent(1, CognitiveTier::SovereignMind, [550; 6], true);
        let engine = TitanheartRuntime::new(s.seed, i32::from(side), i32::from(side), GovernorMode::AutoAdaptive)?;
        let mut session = Self {
            world,
            ecosystem,
            kingdoms: LivingKingdoms::new(s.seed),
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
            atlas_open: false,
            atlas_claims: false,
            painterly: false,
            season_offset: 0,
            last_visual_tick: 0.0,
            marble_overlooks: Default::default(),
        };
        session.world.stream_around_camera(side / 2, side / 2, 2);
        Ok(session)
    }

    pub fn step_tick(&mut self) {
        let start = std::time::Instant::now();
        self.kingdoms.refresh_residency(&mut self.world);
        let wildlife_regions = self.schedule_wildlife_regions();
        let _ = if matches!(self.world.settings.name.as_str(), "River Crossing QA" | "Flood Refuge") {
            // These two existing QA saves are controlled route/migration
            // experiments. Keep their terrain fixture behavior intact.
            self.world.step_tick(Some(&mut self.engine))
        } else {
            self.world.step_tick_with_inland_flow(Some(&mut self.engine))
        };
        let season = self.season().season;
        let season_shift = season.temperature_shift();
        let forage_used = {
            let mut habitat = RealmHabitat::restricted(&mut self.world, wildlife_regions);
            habitat.grow_coastal_forage();
            habitat.grow_wetland_forage_for_season(season);
            self.ecosystem.step_tick_with_habitat(season_shift, &mut habitat);
            habitat.into_forage_debits()
        };
        for ((x,y), amount) in forage_used {
            self.kingdoms.record_ecological_food_loss(x, y, amount);
        }
        let _ = self.kingdoms.step_with_season(&mut self.world, &self.ecosystem, season);
        for c in self.ecosystem.creatures.iter().take(256) {
            self.morphos.update_authoritative(c.id, c.x, c.y);
        }
        for c in self.kingdoms.civilization().inhabitants.iter().filter(|c| c.health != 0).take(256) {
            self.morphos.update_authoritative(c.id.0 | CITIZEN_TRACK, f32::from(c.x), f32::from(c.y));
        }
        self.last_visual_tick = presentation_time();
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

    /// Camera residency is never a wildlife tick eligibility rule.
    /// Preserve the village working set, then rotate a capped wildlife frontier.
    fn schedule_wildlife_regions(&mut self) -> BTreeSet<RegionCoord> {
        let mut pinned = self.kingdoms.pinned_regions(self.world.side());
        let occupied: BTreeSet<_> = self.ecosystem.creatures.iter().filter(|c| c.health > 0)
            .map(|c| RegionCoord::from_tile(c.x as u16,c.y as u16))
            .filter(|coord| !pinned.contains(coord)).collect();
        let extra = (self.world.cache.max_resident().saturating_sub(pinned.len())).min(12).min(occupied.len());
        if extra > 0 {
            let start = ((self.world.tick / 6) as usize).wrapping_mul(extra) % occupied.len();
            for coord in occupied.iter().cycle().skip(start).take(extra) {
                self.world.cache.ensure_resident(&self.world.settings, *coord);
                pinned.insert(*coord);
            }
        }
        pinned
    }

    fn set_camera(&mut self, x: f32, y: f32, pitch: f32) -> bool {
        if world_atlas::is_open(self) || !x.is_finite() || !y.is_finite() || !pitch.is_finite() || pitch <= 0.0 {
            return false;
        }
        let old = (self.camera_x as u16 / 32, self.camera_y as u16 / 32);
        let max = f32::from(self.world.side()) - 0.5;
        self.camera_x = x.clamp(0.5, max);
        self.camera_y = y.clamp(0.5, max);
        self.tile_pitch = pitch.clamp(MIN_REALM_PITCH, MAX_REALM_PITCH);
        let (tx, ty) = (self.camera_x as u16, self.camera_y as u16);
        if old != (tx / 32, ty / 32) {
            self.world.stream_around_camera(tx, ty, 2);
        }
        true
    }

    fn season(&self) -> SeasonState {
        season_at(self.world.tick, self.season_offset).expect("validated season code")
    }

    fn fit_pitch(&self, w: u32, h: u32) -> f32 {
        w.min(h) as f32 * 0.94 / f32::from(self.world.side())
    }

    fn view_pitch(&self, w: u32, h: u32) -> f32 {
        if world_atlas::is_open(self) || self.tile_pitch == MIN_REALM_PITCH { self.fit_pitch(w, h) } else { self.tile_pitch.max(self.fit_pitch(w, h)) }
    }

    fn view_center(&self, w: u32, h: u32) -> (f32, f32) {
        if world_atlas::is_open(self) || self.tile_pitch <= self.fit_pitch(w, h) || self.tile_pitch == MIN_REALM_PITCH {
            let center = f32::from(self.world.side()) * 0.5;
            (center, center)
        } else {
            (self.camera_x, self.camera_y)
        }
    }

    fn screen_to_world(&self, x: f32, y: f32, w: u32, h: u32) -> (f32, f32) {
        let pitch = self.view_pitch(w, h);
        let (cx, cy) = self.view_center(w, h);
        (cx + (x - w as f32 * 0.5) / pitch,
         cy + (y - h as f32 * 0.5) / pitch)
    }

    pub fn cast_selected_at(&mut self, wx: u16, wy: u16) -> bool {
        if world_atlas::is_open(self) || !self.world.in_bounds(wx, wy) {
            return false;
        }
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
        if out.advance_season {
            self.season_offset = turn_season(self.world.tick, self.season_offset).expect("validated season code");
        }
        if matches!(p, PowerId::Rain | PowerId::LightningStorm | PowerId::Tornado) {
            self.storm_intensity = 0.8;
        } else if p == PowerId::Snowfall {
            self.snow_mode = true;
        } else if matches!(p, PowerId::Drought | PowerId::HeatWave) {
            self.storm_intensity = 0.0;
            self.snow_mode = false;
        }
        self.euphonia.trigger(SoundEvent::PowerCast(p.meta().category), 0.0);
        true
    }

    /// Build a complete `DMR3` wire frame ready for native Vulkan submission.
    pub fn build_dmr3_packet(&self, view_w: u32, view_h: u32, out: &mut [u8]) -> usize {
        self.build_dmr3_packet_for_display(view_w, view_h, 0.0, out)
    }

    fn build_dmr3_packet_for_display(&self, view_w: u32, view_h: u32, phase: f32, out: &mut [u8]) -> usize {
        self.build_dmr3_packet_inner(view_w, view_h, phase, out, true)
    }

    fn build_dmr3_packet_inner(
        &self, view_w: u32, view_h: u32, phase: f32, out: &mut [u8], use_overview_cache: bool,
    ) -> usize {
        if view_w == 0 || view_h == 0 || view_w > 8192 || view_h > 8192 {
            return 0;
        }
        let pitch = self.view_pitch(view_w, view_h);
        let side = usize::from(self.world.side());
        let stride = (((view_w.max(view_h) as f32 / pitch / 120.0).ceil() as usize)
            .clamp(1, side)).next_power_of_two();
        let slots = side / stride;
        let overview_pitch = pitch * stride as f32;
        let cols = ((view_w as f32 / overview_pitch).ceil() as usize + 2).clamp(1, 128).min(slots);
        let rows = ((view_h as f32 / overview_pitch).ceil() as usize + 2).clamp(1, 128).min(slots);
        let (cx, cy) = self.view_center(view_w, view_h);
        let start_x = ((cx / stride as f32 - cols as f32 * 0.5).floor().max(0.0) as usize)
            .min(slots.saturating_sub(cols)) * stride;
        let start_y = ((cy / stride as f32 - rows as f32 * 0.5).floor().max(0.0) as usize)
            .min(slots.saturating_sub(rows)) * stride;
        let origin_x = (view_w as f32 * 0.5) - (cx - start_x as f32) * pitch;
        let origin_y = (view_h as f32 * 0.5) - (cy - start_y as f32) * pitch;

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
        let mut water = vec![0u8; cell_count];
        let mut heads = vec![0i32; cell_count];
        let mut elevation = vec![0u8; cell_count];
        let mut protected = vec![true; cell_count];
        let mut fire = if self.painterly && stride == 1 && pitch >= 13.0 {
            vec![0; cell_count]
        } else { Vec::new() };
        let mut sprites = Vec::new();
        use crate::realm_season_visual::{RealmSeason, canopy_rgb, queue_autumn_litter};
        use demiurge_core::realm_seasons::Season;
        let season_visual = match self.season().season {
            Season::Spring => Some(RealmSeason::Spring),
            Season::Summer => Some(RealmSeason::Summer),
            Season::Autumn => Some(RealmSeason::Autumn),
            Season::Winter => Some(RealmSeason::Winter),
            Season::LegacyCool | Season::LegacyWarm => None,
        };
        let mut litter_count = 0;
        let mut overview = if use_overview_cache && stride > 1 {
            self.world.overview_sampler([start_x, start_y], cols, rows, stride)
        } else {
            None
        };
        let light_rgb = (atmo.daylight * 0.55 + 0.45).clamp(0.45, 1.0);
        for r in 0..rows {
            for c in 0..cols {
                // Sample the cell at the center of each aligned overview block.
                // At native detail the same sampler reads every visible tile.
                let (wx, wy) = (start_x + c * stride + stride / 2, start_y + r * stride + stride / 2);
                let sampled = match overview.as_mut() {
                    Some(cache) => cache.sample(c, r),
                    None => self.world.sample_or_cached(wx as u16, wy as u16),
                };
                if let Some(cell) = sampled {
                    let i = r * cols + c;
                    let thin_runoff = stride == 1 && cell.modified && (5..=15).contains(&cell.water)
                        && !matches!(cell.biome, BiomeKind::DeepOcean | BiomeKind::FrozenLake);
                    let visual_biome = if cell.biome == BiomeKind::Shallows
                        && (cell.water <= u16::from(demiurge_core::WADE_MAX) || thin_runoff)
                    {
                        // A drained river bed should not keep drawing waves.
                        BiomeKind::Beach
                    } else if !thin_runoff && cell.water > u16::from(demiurge_core::WADE_MAX) && !matches!(cell.biome, BiomeKind::DeepOcean | BiomeKind::FrozenLake) {
                        BiomeKind::Shallows
                    } else {
                        cell.biome
                    };
                    // Same head units used by Omnisphere's cross-region fluid solver.
                    heads[i] = i32::from(cell.elevation) + i32::from(cell.water / 4);
                    elevation[i] = cell.elevation;
                    protected[i] = cell.fire > 0 || cell.lava > 0 || cell.magic > 120;
                    if !fire.is_empty() && cell.water <= 12 && cell.lava == 0 && !cell.biome.is_water() {
                        fire[i] = cell.fire;
                    }
                    water[i] = if cell.lava != 0 { 0 } else if thin_runoff { 4 } else { match visual_biome {
                        BiomeKind::DeepOcean => 2,
                        BiomeKind::Shallows if cell.biome == BiomeKind::Shallows => 1,
                        BiomeKind::Shallows => 3,
                        _ => 0,
                    }};
                    terrain[i] = if self.painterly {
                        let seed = self.world.settings.seed ^ ((wx as u64) << 32) ^ wy as u64;
                        let variation = demiurge_core::engine_bridge::DeterministicRng::new(seed)
                            .next_bounded(24) as u8;
                        if cell.lava > 0 {
                            41
                        } else if cell.fire > 0 {
                            42
                        } else if cell.ash >= 45 && !visual_biome.is_water() {
                            43
                        } else {
                            match visual_biome {
                                BiomeKind::Beach => 62 + variation % 8,
                                BiomeKind::Grassland if stride == 1 =>
                                    crate::aesthera_terrain::world_ground_id(false, wx, wy),
                                BiomeKind::TemperateForest if stride == 1 =>
                                    crate::aesthera_terrain::world_ground_id(true, wx, wy),
                                BiomeKind::Grassland => [35, 104, 105, 106][usize::from(variation % 4)],
                                BiomeKind::TemperateForest => [36, 44, 45, 46][usize::from(variation % 4)],
                                BiomeKind::RockyFoothills => [37, 76, 77, 78][usize::from(variation % 4)],
                                BiomeKind::SnowPeak => [39, 107, 108, 109][usize::from(variation % 4)],
                                BiomeKind::VolcanicWasteland => 135,
                                _ => visual_biome.base_atlas_id() as u8,
                            }
                        }
                    } else {
                        visual_biome.base_atlas_id() as u8
                    };
                    if stride == 1 && self.painterly && cell.fire == 0 && cell.lava == 0 && cell.ash < 45 {
                        let mut rng = demiurge_core::engine_bridge::DeterministicRng::new(
                            self.world.settings.seed ^ ((wx as u64) << 32) ^ wy as u64);
                        let n = rng.next_bounded(100);
                        let prop = match visual_biome {
                            BiomeKind::TemperateForest | BiomeKind::DenseJungle if cell.timber > 3 && n < 16 => Some((PainterlySprite::OakGrove, 2.0)),
                            BiomeKind::Marshland if cell.timber > 3 && n < 13 => Some((PainterlySprite::RiverWillow, 1.7)),
                            BiomeKind::SnowPeak if n < 8 => Some((PainterlySprite::SnowPeaks, 2.9)),
                            BiomeKind::Mountain if n < 10 => Some((PainterlySprite::AlpineSpruce, 1.7)),
                            BiomeKind::RockyFoothills if n < 10 => Some((PainterlySprite::AlpineSpruce, 1.5)),
                            BiomeKind::FlowerMeadow if n < 19 => Some((PainterlySprite::MeadowFlowers, 0.7)),
                            BiomeKind::Grassland if n < 3 => Some((PainterlySprite::MeadowFlowers, 0.6)),
                            BiomeKind::AetherGrove if n < 15 && cell.water <= 5 && cell.moisture >= 105 => {
                                // The same persistent site sprouts taller under sustained moisture
                                // and fertility; a flood or fire hides it without inventing save data.
                                if cell.moisture >= 172 && cell.fertility >= 100 {
                                    Some((PainterlySprite::AetherLanternMature, 2.1))
                                } else {
                                    Some((PainterlySprite::AetherLanternYoung, 1.55))
                                }
                            }
                            BiomeKind::CrystalSteppe | BiomeKind::AetherGrove if n < 11 => Some((PainterlySprite::AetherCrystal, 1.3)),
                            _ => None,
                        };
                        if let Some((sprite, height)) = prop {
                            let sx = origin_x + (c as f32 + 0.5 + rng.next_signed_f32() * 0.3) * pitch;
                            let sy = origin_y + (r as f32 + 0.78 + rng.next_signed_f32() * 0.18) * pitch;
                            queue_painterly(&mut sprites, sprite, sx, sy, height * pitch, false, light_rgb);
                            if let Some(season) = season_visual
                                && sprite == PainterlySprite::OakGrove && visual_biome == BiomeKind::TemperateForest
                                && cell.water <= 5
                            {
                                let rgb = canopy_rgb(season, true, sprite, light_rgb, [wx,wy]);
                                if let Some((_,quad,_)) = sprites.last_mut() {
                                    quad[8..11].copy_from_slice(&rgb);
                                    quad[12..15].copy_from_slice(&rgb);
                                }
                                queue_autumn_litter(season,[wx,wy],[sx,sy],pitch,light_rgb,
                                    &mut litter_count,&mut sprites);
                            }
                        }
                    }
                    if cell.fire > 0 || cell.lava > 0 || cell.magic > 120 {
                        lights[i] = 15;
                    }
                }
            }
        }

        drop(overview);

        let bg_floats: Vec<f32> = Vec::new();
        let bg_flags: Vec<i32> = Vec::new();
        let mut fg_floats: Vec<f32> = Vec::new();
        let mut fg_flags: Vec<i32> = Vec::new();

        crate::realm_relief::apply_relief(
            &water, &elevation, &protected, &mut lights, cols, rows, [origin_x, origin_y],
            overview_pitch, stride, &mut fg_floats, &mut fg_flags,
        );
        if self.painterly && stride == 1 {
            crate::realm_footpaths::emit_footpaths(
                &self.world, self.kingdoms.civilization(), cols, rows, [start_x,start_y],
                [origin_x,origin_y], overview_pitch, stride, &mut fg_floats, &mut fg_flags,
            );
        }
        crate::realm_water::emit_realm_water(
            &water, &heads, cols, rows, [origin_x, origin_y], overview_pitch, [start_x / stride, start_y / stride],
            phase, atmo.daylight, &mut fg_floats, &mut fg_flags,
        );

        if self.painterly && stride == 1 {
            crate::realm_shoreline::emit_rounded_shores(
                &water, &elevation, &protected, &terrain, cols, rows, [origin_x, origin_y],
                overview_pitch, atmo.daylight, &mut fg_floats, &mut fg_flags,
            );
        }

        if self.painterly && stride == 1 {
            use crate::realm_cascades::{CascadeGrid, emit_cascades};
            emit_cascades(CascadeGrid { water:&water, elevation:&elevation, heads:&heads,
                protected:&protected, terrain:&terrain, cols, rows }, self.world.last_inland_cascades(),
                [origin_x,origin_y], overview_pitch, [start_x,start_y], phase, atmo.daylight,
                &mut fg_floats, &mut fg_flags);
        }

        let alpha = if phase <= 0.0 { 1.0 } else {
            ((phase - self.last_visual_tick) / REALM_STEP_SECONDS).clamp(0.0, 1.0)
        };
        realm_render::emit_borders(self, [view_w as f32, view_h as f32],
            [origin_x - start_x as f32 * pitch, origin_y - start_y as f32 * pitch],
            pitch, &mut fg_floats, &mut fg_flags);
        // Populate visible creatures with MORPHOS interpolation
        for cr in self.ecosystem.creatures.iter().filter(|_| pitch >= 4.0) {
            let pose = self.morphos.sample(cr.id, alpha, pitch);
            let (wx, wy, flip, frame) = match pose {
                Some(p) => (p.x, p.y, p.facing_x < 0, p.frame),
                None => (cr.x, cr.y, cr.facing_x < 0, cr.anim_phase & 3),
            };
            let sx = origin_x + (wx - start_x as f32) * pitch;
            let sy = origin_y + (wy - start_y as f32) * pitch;
            if sx < -pitch || sy < -pitch || sx > view_w as f32 + pitch || sy > view_h as f32 + pitch {
                continue;
            }
            if self.painterly && let Some((frame, size_tiles)) = crate::ethelia_atlas::sprite(cr, pitch) {
                // World motion belongs to Biosphere. Use the authored pivot
                // (mirrored with the UVs); never add a second root displacement.
                let mut uv = frame.uv;
                let [mut px, py] = frame.pivot;
                let flip = cr.facing_x < 0;
                if flip {
                    uv.swap(0, 2);
                    px = 1.0 - px;
                }
                let size = size_tiles * pitch;
                let x = sx - px * size;
                let y = sy - py * size;
                let light = if cr.species == SpeciesId::AetherWisp {
                    light_rgb.max(0.76)
                } else {
                    light_rgb
                };
                sprites.push((sy, [x, y, x + size, y + size,
                    uv[0], uv[1], uv[2], uv[3], light, light, light, 1.0,
                    light, light, light, 1.0], PAINTERLY_ATLAS_SELECTOR));
                continue;
            }
            let authored = if self.painterly {
                match cr.species {
                    SpeciesId::CanopyStag => Some((PainterlySprite::CanopyStag, 1.15)),
                    SpeciesId::DuskProwler => Some((PainterlySprite::DuskProwler, 0.82)),
                    SpeciesId::EmberDrake => Some((PainterlySprite::CrimsonDrake, 1.75)),
                    _ => None,
                }
            } else {
                None
            };
            if let Some((sprite, tiles)) = authored {
                queue_painterly(&mut sprites, sprite, sx, sy, pitch * tiles, flip, light_rgb);
            } else {
                let half = pitch * 0.65;
                let uv = crate::celestial_atlas::fallback_species_uv(cr.species, frame, flip);
                sprites.push((sy, [sx - half, sy - half, sx + half, sy + half,
                    uv[0], uv[1], uv[2], uv[3], light_rgb, light_rgb, light_rgb, 1.0,
                    light_rgb, light_rgb, light_rgb, 1.0], crate::celestial_atlas::CELESTIAL_TEX_SELECTOR));
            }
        }
        // Reserve a bounded foreground budget for actual settlements, independent
        // of the number of nearby cosmetic trees and critters.
        sprites.truncate(1524);
        if self.painterly && stride == 1 && pitch >= 14.0
            && let Ok(mut cache) = self.marble_overlooks.try_lock()
        {
            use marble_overlooks::{Ground, HEIGHT_TILES};
            let bounds = [start_x as u16, start_y as u16,
                (start_x + cols - 1) as u16, (start_y + rows - 1) as u16];
            let occupied = std::cell::OnceCell::<BTreeSet<(u16,u16)>>::new();
            let anchors = cache.visible(self.world.settings.settings_hash(), self.world.side(), bounds,
                |x, y| {
                    let base = demiurge_core::cosmogenesis::sample_tile(&self.world.settings, x, y);
                    Ground { elevation: base.elevation, rocky_foothill: base.biome == BiomeKind::RockyFoothills,
                        wet: base.biome.is_water() || base.biome == BiomeKind::FrozenLake || base.river_flow >= 120 }
                },
                |x,y| self.world.sample_or_cached(x, y).is_some_and(|c| {
                    let dry = !c.biome.is_water() && c.biome != BiomeKind::FrozenLake && c.water <= u16::from(demiurge_core::WADE_MAX)
                        && c.fire == 0 && c.lava == 0;
                    dry && !occupied.get_or_init(|| self.kingdoms.civilization().buildings.iter()
                        .map(|b| (b.x,b.y)).collect()).contains(&(x,y))
                }),
            );
            for a in anchors {
                let x = origin_x + (f32::from(a.x) - start_x as f32 + 0.5) * pitch;
                let y = origin_y + (f32::from(a.y) - start_y as f32 + 0.78) * pitch;
                queue_painterly(&mut sprites, PainterlySprite::MarbleRuins, x, y, HEIGHT_TILES * pitch, false, light_rgb);
            }
        }

        realm_render::queue_kingdoms(
            self, [view_w as f32, view_h as f32],
            [origin_x - start_x as f32 * pitch, origin_y - start_y as f32 * pitch],
            pitch, light_rgb, alpha, &mut sprites,
        );
        sprites.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, floats, flag) in sprites.into_iter().take(2048) {
            fg_floats.extend_from_slice(&floats);
            fg_flags.push(flag);
        }

        if !fire.is_empty() {
            use crate::realm_brushfire::{BrushfireView, emit_brushfire};
            emit_brushfire(BrushfireView { fire:&fire, cols,rows, world:[start_x,start_y],
                origin:[origin_x,origin_y], pitch,phase,daylight:atmo.daylight,storm:self.storm_intensity },
                &mut fg_floats,&mut fg_flags);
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

        if self.hud.drawer != SovereignDrawer::None {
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
        }

        let bg_q = bg_flags.len().min(DMR3_MAX_BG_QUADS);
        if self.atlas_claims {
            political_atlas::emit(self, view_w, view_h, &mut fg_floats, &mut fg_flags);
        }
        world_atlas::emit(self, view_w, view_h, &mut fg_floats, &mut fg_flags);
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
        out[40..44].copy_from_slice(&overview_pitch.to_le_bytes());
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

fn queue_painterly(
    sprites: &mut Vec<(f32, [f32; 16], i32)>, sprite: PainterlySprite,
    x: f32, y: f32, height: f32, flip: bool, light: f32,
) {
    let half = height * sprite.aspect() / 2.0;
    let mut uv = sprite.uv();
    if flip { uv.swap(0, 2); }
    sprites.push((y, [x - half, y - height, x + half, y,
        uv[0], uv[1], uv[2], uv[3], light, light, light, 1.0,
        light, light, light, 1.0], PAINTERLY_ATLAS_SELECTOR));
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

/// A dedicated authored sandbox, separate from the owner's ordinary realm.
#[unsafe(no_mangle)]
pub extern "C" fn dm_apotheosis_create_river_scenario() -> *mut ApotheosisSession {
    use demiurge_core::living_kingdoms::river_scenario as scenario;
    let Ok((world, kingdoms)) = scenario::build() else { return ptr::null_mut(); };
    let Ok(mut session) = ApotheosisSession::new(world.settings.clone()) else { return ptr::null_mut(); };
    session.world = world;
    session.kingdoms = kingdoms;
    session.set_camera(f32::from(scenario::CROSSING.0), f32::from(scenario::CROSSING.1), 34.0);
    Box::into_raw(Box::new(session))
}

#[unsafe(no_mangle)]
pub extern "C" fn dm_apotheosis_create_refuge_scenario() -> *mut ApotheosisSession {
    use demiurge_core::living_kingdoms::refuge_scenario as scenario;
    let Ok((world, kingdoms)) = scenario::build() else { return ptr::null_mut(); };
    let Ok(mut session) = ApotheosisSession::new(world.settings.clone()) else { return ptr::null_mut(); };
    session.world = world;
    session.kingdoms = kingdoms;
    session.set_camera(f32::from(scenario::PRESSURE.0), f32::from(scenario::PRESSURE.1), 34.0);
    Box::into_raw(Box::new(session))
}

#[unsafe(no_mangle)]
pub extern "C" fn dm_apotheosis_create_watercourse_scenario() -> *mut ApotheosisSession {
    use demiurge_core::living_kingdoms::watercourse_scenario as scenario;
    let Ok(world) = scenario::build() else { return ptr::null_mut(); };
    let Ok(mut session) = ApotheosisSession::new(world.settings.clone()) else { return ptr::null_mut(); };
    session.world = world;
    session.set_camera(scenario::CAMERA.0, scenario::CAMERA.1, 46.0);
    Box::into_raw(Box::new(session))
}

#[unsafe(no_mangle)]
pub extern "C" fn dm_apotheosis_create_accord_scenario() -> *mut ApotheosisSession {
    use demiurge_core::living_kingdoms::accord_scenario as scenario;
    let Ok((world, kingdoms)) = scenario::build() else { return ptr::null_mut(); };
    let Ok(mut session) = ApotheosisSession::new(world.settings.clone()) else { return ptr::null_mut(); };
    session.world = world;
    session.kingdoms = kingdoms;
    session.set_camera(f32::from(scenario::FORD.0), f32::from(scenario::FORD.1), 36.0);
    Box::into_raw(Box::new(session))
}

#[unsafe(no_mangle)]
pub extern "C" fn dm_apotheosis_create_wetland_scenario() -> *mut ApotheosisSession {
    use demiurge_core::living_kingdoms::wetland_scenario as scenario;
    let Ok(world) = scenario::build() else { return ptr::null_mut(); };
    let Ok(mut session) = ApotheosisSession::new(world.settings.clone()) else { return ptr::null_mut(); };
    session.world = world;
    let (x,y) = (f32::from(scenario::CENTER.0) + 0.5, f32::from(scenario::CENTER.1) + 0.5);
    if session.ecosystem.spawn(SpeciesId::ShoalGlimmer, x, y, None).is_none() {
        return ptr::null_mut();
    }
    session.set_camera(x, y, 44.0);
    Box::into_raw(Box::new(session))
}

#[unsafe(no_mangle)]
pub extern "C" fn dm_apotheosis_create_expedition_scenario() -> *mut ApotheosisSession {
    use demiurge_core::living_kingdoms::expedition_scenario as scenario;
    let Ok((world, kingdoms)) = scenario::build() else { return ptr::null_mut(); };
    let Ok(mut session) = ApotheosisSession::new(world.settings.clone()) else { return ptr::null_mut(); };
    session.world = world;
    session.kingdoms = kingdoms;
    session.set_camera(f32::from(scenario::FORD.0) + 0.5, f32::from(scenario::FORD.1) + 0.5, 34.0);
    Box::into_raw(Box::new(session))
}

#[unsafe(no_mangle)]
pub extern "C" fn dm_apotheosis_create_firebreak_scenario() -> *mut ApotheosisSession {
    use demiurge_core::living_kingdoms::firebreak_scenario as scenario;
    let Ok(world) = scenario::build() else { return ptr::null_mut(); };
    let Ok(mut session) = ApotheosisSession::new(world.settings.clone()) else { return ptr::null_mut(); };
    session.world = world;
    session.set_camera(f32::from(scenario::BREAK.0), f32::from(scenario::BREAK.1), 35.0);
    Box::into_raw(Box::new(session))
}

#[unsafe(no_mangle)]
pub extern "C" fn dm_apotheosis_create_season_scenario() -> *mut ApotheosisSession {
    use demiurge_core::living_kingdoms::season_scenario as scenario;
    let Ok(world) = scenario::build() else { return ptr::null_mut(); };
    let Ok(mut session) = ApotheosisSession::new(world.settings.clone()) else { return ptr::null_mut(); };
    session.world = world;
    session.season_offset = 3; // Summer at tick zero.
    for (x,y) in [scenario::COOL,scenario::WARM] {
        if session.ecosystem.spawn(SpeciesId::ShoalGlimmer,f32::from(x)+0.5,f32::from(y)+0.5,None).is_none() {
            return ptr::null_mut();
        }
    }
    session.set_camera(144.5,144.5,40.0);
    Box::into_raw(Box::new(session))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_trial_power(ptr_s: *mut ApotheosisSession, flood: i32, refuge: i32) -> i32 {
    unsafe { dm_apotheosis_trial_power_v2(ptr_s, flood, if refuge != 0 { 2 } else { 1 }) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_trial_power_v2(ptr_s: *mut ApotheosisSession, flood: i32, trial: i32) -> i32 {
    use demiurge_core::living_kingdoms::{river_scenario::CROSSING, refuge_scenario::PRESSURE, watercourse_scenario::SOURCE, accord_scenario::FORD, wetland_scenario::CENTER};
    use demiurge_core::living_kingdoms::firebreak_scenario;
    let tile = match trial {
        1 => CROSSING, 2 => PRESSURE, 3 => SOURCE, 4 => FORD, 5 => CENTER,
        6 => demiurge_core::living_kingdoms::expedition_scenario::FORD,
        7 if flood != 0 => firebreak_scenario::IGNITION,
        7 => firebreak_scenario::BREAK,
        8 if flood != 0 => demiurge_core::living_kingdoms::season_scenario::COOL,
        _ => return 0,
    };
    let Some(s) = (unsafe { ptr_s.as_mut() }) else { return 0; };
    let old = (s.hud.selected_power, s.hud.brush, s.hud.intensity);
    s.hud.selected_power = match (trial,flood != 0) {
        (8,true) => PowerId::ShiftSeason,
        (7,true) => PowerId::Wildfire,
        (7,false) | (5,true) => PowerId::Rain,
        (_,true) => PowerId::Flood,
        (_,false) => PowerId::Drought,
    };
    s.hud.brush = if trial == 5 { BrushSize::Large }
        else if trial == 7 && flood == 0 { BrushSize::Medium } else { BrushSize::Single };
    s.hud.intensity = if trial == 5 { PowerIntensity::Gentle }
        else if trial == 7 && flood == 0 { PowerIntensity::Cataclysmic } else { PowerIntensity::Standard };
    let ok = s.cast_selected_at(tile.0, tile.1);
    (s.hud.selected_power, s.hud.brush, s.hud.intensity) = old;
    i32::from(ok)
}

#[unsafe(no_mangle)]
pub extern "C" fn dm_apotheosis_create(seed: u64, size_preset: u8, archetype: u8) -> *mut ApotheosisSession {
    let defaults = WorldGenSettings::default();
    dm_apotheosis_create_configured(seed, size_preset, archetype, defaults.land_water_ratio, defaults.starting_wildlife)
}

#[unsafe(no_mangle)]
pub extern "C" fn dm_apotheosis_create_configured(
    seed: u64, size_preset: u8, archetype: u8, land: u8, wildlife: u8,
) -> *mut ApotheosisSession {
    let s = WorldGenSettings {
        seed,
        size: WorldSizePreset::from_u8(size_preset).unwrap_or_default(),
        archetype: WorldArchetype::from_u8(archetype).unwrap_or_default(),
        land_water_ratio: land,
        starting_wildlife: wildlife,
        ..WorldGenSettings::default()
    };
    match ApotheosisSession::new(s) {
        Ok(session) => Box::into_raw(Box::new(session)),
        Err(_) => ptr::null_mut(),
    }
}

/// Android configured creation opts into real starter settlements. The
/// historical constructors and save restoration deliberately do not seed.
#[unsafe(no_mangle)]
pub extern "C" fn dm_apotheosis_create_populated(
    seed: u64, size_preset: u8, archetype: u8, land: u8, wildlife: u8, civ_density: u8,
) -> *mut ApotheosisSession {
    let settings = WorldGenSettings {
        seed,
        size: WorldSizePreset::from_u8(size_preset).unwrap_or_default(),
        archetype: WorldArchetype::from_u8(archetype).unwrap_or_default(),
        land_water_ratio: land,
        starting_wildlife: wildlife,
        starting_civ_density: civ_density,
        ..WorldGenSettings::default()
    };
    let Ok(mut session) = ApotheosisSession::new(settings) else { return ptr::null_mut(); };
    session.season_offset = 2;
    let density = session.world.settings.starting_civ_density;
    demiurge_core::living_kingdoms::seed_early_kingdoms(&mut session.world, &mut session.kingdoms, density);
    Box::into_raw(Box::new(session))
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
    i32::from(s.cast_selected_at(wx, wy))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_set_camera(
    ptr_s: *mut ApotheosisSession, x: f32, y: f32, pitch: f32,
) -> i32 {
    let Some(s) = (unsafe { ptr_s.as_mut() }) else { return 0 };
    i32::from(s.set_camera(x, y, pitch))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_pan(
    ptr_s: *mut ApotheosisSession, dx_px: f32, dy_px: f32, w: u32, h: u32,
) -> i32 {
    let Some(s) = (unsafe { ptr_s.as_mut() }) else { return 0 };
    if w == 0 || h == 0 || !dx_px.is_finite() || !dy_px.is_finite() { return 0; }
    let p = s.view_pitch(w, h);
    if s.tile_pitch <= s.fit_pitch(w, h) || s.tile_pitch == MIN_REALM_PITCH { return 0; }
    i32::from(s.set_camera(s.camera_x - dx_px / p, s.camera_y - dy_px / p, s.tile_pitch))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_zoom(
    ptr_s: *mut ApotheosisSession, factor: f32, x: f32, y: f32, w: u32, h: u32,
) -> i32 {
    let Some(s) = (unsafe { ptr_s.as_mut() }) else { return 0 };
    if !factor.is_finite() || factor <= 0.0 || w == 0 || h == 0 { return 0; }
    let (wx, wy) = s.screen_to_world(x, y, w, h);
    if !(0.0..=w as f32).contains(&x) || !(0.0..=h as f32).contains(&y) { return 0; }
    if world_atlas::is_open(s) { return i32::from(world_atlas::pinch(s, factor, x, y, w, h)); }
    let p = (s.view_pitch(w, h) * factor).min(MAX_REALM_PITCH);
    if p <= s.fit_pitch(w, h).max(MIN_REALM_PITCH) {
        return unsafe { dm_apotheosis_fit_world(ptr_s) };
    }
    i32::from(s.set_camera(wx - (x - w as f32 * 0.5) / p,
                           wy - (y - h as f32 * 0.5) / p, p))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_fit_world(ptr_s: *mut ApotheosisSession) -> i32 {
    let Some(s) = (unsafe { ptr_s.as_mut() }) else { return 0 };
    let center = f32::from(s.world.side()) * 0.5;
    i32::from(s.set_camera(center, center, MIN_REALM_PITCH))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_atlas_claims(ptr_s: *const ApotheosisSession) -> i32 {
    unsafe { ptr_s.as_ref() }.map_or(0, |s| i32::from(s.atlas_claims && world_atlas::is_open(s)))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_set_atlas_claims(ptr_s: *mut ApotheosisSession, enabled: i32) -> i32 {
    let Some(s) = (unsafe { ptr_s.as_mut() }) else { return 0; };
    if !world_atlas::is_open(s) || !matches!(enabled,0|1) { return 0; }
    s.atlas_claims = enabled != 0;
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_atlas_claim_summary(
    ptr_s: *const ApotheosisSession, view_w:u32, view_h:u32, out:*mut c_char, cap:i32,
) -> i32 {
    let Some(s) = (unsafe { ptr_s.as_ref() }) else { return 0; };
    if !world_atlas::is_open(s) || out.is_null() || cap <= 0 { return 0; }
    let summary = political_atlas::summary(s,view_w,view_h);
    if summary.len() >= cap as usize { return 0; }
    unsafe { ptr::copy_nonoverlapping(summary.as_ptr(),out.cast::<u8>(),summary.len()); *out.add(summary.len())=0; }
    summary.len() as i32
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_atlas_open(ptr_s: *const ApotheosisSession) -> i32 {
    unsafe { ptr_s.as_ref() }.map_or(0, |s| i32::from(world_atlas::is_open(s)))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_atlas_toggle(ptr_s: *mut ApotheosisSession) -> i32 {
    unsafe { ptr_s.as_mut() }.map_or(0, |s| i32::from(world_atlas::toggle(s)))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_atlas_places(
    ptr_s: *const ApotheosisSession, out: *mut c_char, cap: i32,
) -> i32 {
    let Some(s) = (unsafe { ptr_s.as_ref() }) else { return -1; };
    if out.is_null() || cap <= 0 { return -1; }
    let listing = world_atlas::snapshot(s);
    let len = listing.len();
    if len >= cap as usize || len > 6144 { return -1; }
    unsafe { ptr::copy_nonoverlapping(listing.as_ptr(), out.cast::<u8>(), len); *out.add(len) = 0; }
    len as i32
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_atlas_focus(ptr_s: *mut ApotheosisSession, id: u32) -> i32 {
    unsafe { ptr_s.as_mut() }.map_or(0, |s| i32::from(world_atlas::focus(s, id)))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_atlas_touch(
    ptr_s: *mut ApotheosisSession, x: f32, y: f32, w: u32, h: u32,
) -> i32 {
    unsafe { ptr_s.as_mut() }.map_or(0, |s| i32::from(world_atlas::focus_screen(s, x, y, w, h)))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_autonomous_outposts(ptr_s: *const ApotheosisSession) -> i32 {
    unsafe { ptr_s.as_ref() }.map_or(0, |s| i32::from(s.kingdoms.autonomous_outposts()))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_set_autonomous_outposts(ptr_s: *mut ApotheosisSession, enabled: i32) -> i32 {
    let Some(s) = (unsafe { ptr_s.as_mut() }) else { return 0; };
    if world_atlas::is_open(s) || !matches!(enabled,0|1) { return 0; }
    s.kingdoms.set_autonomous_outposts(enabled != 0);
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_season_label(
    ptr_s: *const ApotheosisSession, out: *mut c_char, cap: i32,
) -> i32 {
    let Some(s) = (unsafe { ptr_s.as_ref() }) else { return 0; };
    if out.is_null() || cap <= 0 { return 0; }
    let state = s.season();
    let label = if s.season_offset <= 1 {
        format!("Legacy climate | {}", state.season.label())
    } else {
        format!("Year {} | {} | {} ticks left", state.year,state.season.label(),state.remaining_ticks)
    };
    if label.len() >= cap as usize { return 0; }
    unsafe { ptr::copy_nonoverlapping(label.as_ptr(),out.cast::<u8>(),label.len()); *out.add(label.len())=0; }
    label.len() as i32
}

/// A bounded non-musical sample, synthesized without an active session.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_river_rush_pcm(out: *mut i16, cap: i32) -> i32 {
    if out.is_null() || cap < cascade_audio::CASCADE_SAMPLES as i32 { return 0; }
    let buf = unsafe { core::slice::from_raw_parts_mut(out, cascade_audio::CASCADE_SAMPLES) };
    (cascade_audio::render(cascade_audio::CascadeCue { tick:1, amount:12, pan_q8:0 },buf) * 2) as i32
}

/// Read on the owning activity thread only. Does not render, advance or
/// acquire a mutable session on an Android audio thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_audible_cascade_tick(
    ptr_s: *const ApotheosisSession, view_w: u32, view_h: u32,
) -> u64 {
    unsafe { ptr_s.as_ref() }.and_then(|s| cascade_audio::cue(s,view_w,view_h)).map_or(0,|c|c.tick)
}

/// Read-only chronicle. A zero-length snapshot is valid, -1 rejects an
/// invalid pointer/capacity. No partial records are written.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_chronicle(
    ptr_s: *const ApotheosisSession, out: *mut c_char, cap: i32,
) -> i32 {
    let Some(s) = (unsafe { ptr_s.as_ref() }) else { return -1; };
    if out.is_null() || cap <= 0 { return -1; }
    let snapshot = chronicle::snapshot(s);
    if snapshot.len() >= cap as usize || snapshot.len() > 6144 { return -1; }
    let len = snapshot.len();
    unsafe {
        ptr::copy_nonoverlapping(snapshot.as_ptr(), out.cast::<u8>(), len);
        *out.add(len) = 0;
    }
    len as i32
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_focus_chronicle(
    ptr_s: *mut ApotheosisSession, event_id: u64,
) -> i32 {
    let Some(s) = (unsafe { ptr_s.as_mut() }) else { return 0; };
    i32::from(!world_atlas::is_open(s) && chronicle::focus(s, event_id))
}

/// Read or act on the exact world tile under a physical Android surface pixel.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_life_screen(
    ptr_s: *mut ApotheosisSession, action: i32, x: f32, y: f32, w: u32, h: u32,
    out: *mut c_char, cap: i32,
) -> i32 {
    let Some(s) = (unsafe { ptr_s.as_mut() }) else { return 0 };
    let wildlife = (32..48).contains(&action);
    if world_atlas::is_open(s) || out.is_null() || cap < 768 || (!(0..=10).contains(&action) && !wildlife) ||
        !(1..=8192).contains(&w) || !(1..=8192).contains(&h) ||
        !(0.0..w as f32).contains(&x) || !(0.0..h as f32).contains(&y) { return 0; }
    let (wx, wy) = s.screen_to_world(x, y, w, h);
    let limit = f32::from(s.world.side());
    let message = if !(0.0..limit).contains(&wx) || !(0.0..limit).contains(&wy) {
        "That point is outside the world.".to_owned()
    } else if action == 8 {
        if s.view_pitch(w,h) < 7.0 {
            "Zoom in to inspect individual wildlife.".to_owned()
        } else {
            realm_render::inspect_creature(s, (wx,wy), 1.2)
                .unwrap_or_else(|| "No wildlife close to that spot.".to_owned())
        }
    } else if action == 0 {
        realm_render::inspect(s, wx as u16, wy as u16)
    } else if s.view_pitch(w, h) < 5.0 {
        "Zoom in before placing life or a settlement.".to_owned()
    } else if action == 9 {
        s.kingdoms.launch_expedition(&s.world, wx as u16, wy as u16)
    } else if action == 10 {
        s.kingdoms.place_prowler_den(&mut s.world,&mut s.ecosystem,wx as u16,wy as u16)
    } else if wildlife {
        let Some(species) = SpeciesId::from_u8((action - 32) as u8) else { return 0; };
        demiurge_core::realm_wildlife_tools::place_wildlife(
            &s.world, &mut s.ecosystem, species, wx as u16, wy as u16,
        )
    } else {
        s.kingdoms.action(&mut s.world, &mut s.ecosystem, action as u8 - 1, wx as u16, wy as u16)
    };
    // Fixed ASCII for JNI's NewStringUTF status lane, never a partial code point.
    let len = message.len().min((cap as usize - 1).min(2047));
    for (i, b) in message.bytes().take(len).enumerate() {
        unsafe { *out.add(i) = if b.is_ascii() && b != 0 { b } else { b'?' } as c_char };
    }
    unsafe { *out.add(len) = 0; }
    len as i32
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_cast_screen(
    ptr_s: *mut ApotheosisSession, x: f32, y: f32, w: u32, h: u32,
) -> i32 {
    let Some(s) = (unsafe { ptr_s.as_mut() }) else { return 0 };
    if !(0.0..w as f32).contains(&x) || !(0.0..h as f32).contains(&y) { return 0; }
    let (wx, wy) = s.screen_to_world(x, y, w, h);
    let limit = f32::from(s.world.side());
    if !(0.0..limit).contains(&wx) || !(0.0..limit).contains(&wy) { return 0; }
    i32::from(s.cast_selected_at(wx as u16, wy as u16))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_apotheosis_set_painterly(
    ptr_s: *mut ApotheosisSession, enabled: i32,
) -> i32 {
    let Some(s) = (unsafe { ptr_s.as_mut() }) else { return 0 };
    s.painterly = enabled != 0;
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
    let phase = presentation_time();
    s.build_dmr3_packet_for_display(view_w, view_h, phase, unsafe {
        core::slice::from_raw_parts_mut(out, cap as usize)
    }) as i32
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
    let Some(bytes) = s.snapshot() else { return 0 };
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
    let Some(replacement) = ApotheosisSession::restore(slice, s.painterly) else { return 0 };
    *s = replacement;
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
    fn life_taps_render_real_residents_and_lair_and_inspect_without_edits() {
        let mut s = ApotheosisSession::new(WorldGenSettings::default()).unwrap();
        s.painterly = true;
        let (w,h) = (1200,900);
        let center = (s.camera_x as u16, s.camera_y as u16);
        for dy in -15..=15 {
            for dx in -20..=20 {
                let c = s.world.cell_mut(center.0.checked_add_signed(dx).unwrap(),
                    center.1.checked_add_signed(dy).unwrap()).unwrap();
                c.biome = BiomeKind::Grassland;
                c.water = 0;
                c.fire = 0;
                c.lava = 0;
                c.forage = 20;
                c.magic = 96;
            }
        }
        let mut status = [0 as c_char; 768];
        let mut tap = |session: &mut ApotheosisSession, action, x, y| {
            let n = unsafe { dm_apotheosis_life_screen(session, action, x, y, w, h,
                status.as_mut_ptr(), status.len() as i32) };
            assert!(n > 0);
            unsafe { CStr::from_ptr(status.as_ptr()) }.to_str().unwrap().to_owned()
        };
        assert!(tap(&mut s,1,600.0 - 9.0*24.0,450.0).contains("Human founded"));
        assert!(tap(&mut s,2,600.0 + 9.0*24.0,450.0).contains("Dwarf founded"));
        assert!(tap(&mut s,3,600.0,450.0 + 6.0*24.0).starts_with("Wisp Lair"));
        assert!(tap(&mut s,4,600.0 - 8.0*24.0,450.0 - 7.0*24.0).contains("Elf founded"));
        assert!(tap(&mut s,5,600.0 + 8.0*24.0,450.0 - 7.0*24.0).contains("Orc founded"));
        assert!(tap(&mut s,6,600.0 - 12.0*24.0,450.0 + 8.0*24.0).contains("Goblin founded"));
        let (dx, dy) = (center.0 + 12, center.1 + 8);
        s.world.cell_mut(dx,dy).unwrap().biome = BiomeKind::AetherGrove;
        assert!(tap(&mut s,7,600.0 + 12.0*24.0,450.0 + 8.0*24.0).contains("Demon founded"));
        assert_eq!(s.world.sample_or_cached(dx,dy).unwrap().magic,
            96 - demiurge_core::living_kingdoms::DEMON_MAGIC_COST);
        let before = s.snapshot().unwrap();
        let reopened = ApotheosisSession::restore(&before, true).unwrap();
        assert_eq!(reopened.kingdoms.encode_checkpoint(), s.kingdoms.encode_checkpoint());
        let status = tap(&mut s,0,600.0 - 9.0*24.0,450.0);
        assert!(status.contains("Population 3/") && status.contains("Food"));
        assert_eq!(before,s.snapshot().unwrap(), "inspect must not mutate authoritative state");
        let mut packet=vec![0u8;512*1024];
        let len=s.build_dmr3_packet(w,h,&mut packet);
        let u32_at=|off|u32::from_le_bytes(packet[off..off+4].try_into().unwrap()) as usize;
        let start=DMR3_HEADER_BYTES+u32_at(16)*u32_at(20)*3+u32_at(24)*68;
        for (lesser, row) in [(1026.0,1922.0),(1346.0,1922.0),(1666.0,1922.0),(1026.0,1986.0),(1346.0,1986.0),(1730.0,1922.0),(1730.0,1986.0)] {
            assert!(packet[start..len].chunks_exact(68).any(|raw| {
                let f=|n| f32::from_le_bytes(raw[n..n+4].try_into().unwrap());
                let u=2048.0*f(16);
                (u == lesser || u == lesser+60.0) && 2048.0*f(20) == row
            }), "missing placed actor atlas UV {lesser}");
        }
    }

    #[test]
    fn custom_creation_settings_reach_realm_and_checkpoint() {
        let ptr = dm_apotheosis_create_configured(4507, 0, 1, 24, 0);
        assert!(!ptr.is_null());
        let s = unsafe { Box::from_raw(ptr) };
        assert_eq!(s.world.settings.land_water_ratio, 24);
        assert_eq!(s.world.settings.starting_wildlife, 0);
        assert!(s.ecosystem.creatures.is_empty());
        let saved = s.snapshot().unwrap();
        let reopened = ApotheosisSession::restore(&saved, false).unwrap();
        assert_eq!(reopened.world.settings, s.world.settings);
        assert!(reopened.ecosystem.creatures.is_empty());
    }

    #[test]
    fn political_atlas_ffi_is_transient_and_keeps_pins_above_claim_geometry() {
        let raw = dm_apotheosis_create_river_scenario();
        assert!(!raw.is_null());
        let mut s = unsafe { Box::from_raw(raw) };
        let before = s.snapshot().unwrap();
        assert_eq!(unsafe { dm_apotheosis_set_atlas_claims(&mut *s,1) },0);
        assert_eq!(unsafe { dm_apotheosis_atlas_toggle(&mut *s) },1);
        let mut pkt = vec![0;512*1024];
        let normal = s.build_dmr3_packet(900,700,&mut pkt);
        assert_eq!(unsafe { dm_apotheosis_set_atlas_claims(&mut *s,1) },1);
        assert_eq!(unsafe { dm_apotheosis_atlas_claims(&*s) },1);
        let political = s.build_dmr3_packet(900,700,&mut pkt);
        assert!(political > normal);
        let mut status = [0 as c_char;512];
        assert!(unsafe { dm_apotheosis_atlas_claim_summary(&*s,900,700,status.as_mut_ptr(),512) } > 0);
        assert_eq!(s.snapshot().unwrap(),before);
        assert_eq!(unsafe { dm_apotheosis_atlas_toggle(&mut *s) },0);
        assert_eq!(unsafe { dm_apotheosis_atlas_claims(&*s) },0);
        assert_eq!(s.snapshot().unwrap(),before);
    }

    #[test]
    fn turning_year_uses_real_wetland_stock_and_cold_reopen_without_advancing_time_on_turn() {
        use demiurge_core::{living_kingdoms::season_scenario::COOL, realm_seasons::Season};
        use demiurge_core::omnisphere::persistence::{decode_dme5_bundle, encode_dme5_bundle};
        let raw = dm_apotheosis_create_season_scenario();
        assert!(!raw.is_null());
        let mut summer = unsafe { Box::from_raw(raw) };
        let original = summer.snapshot().unwrap();
        let mut winter = ApotheosisSession::restore(&original,false).unwrap();
        assert_eq!(summer.season().season,Season::Summer);
        assert_eq!(&decode_dme5_bundle(&original).unwrap().neural_brain_blob[..4],b"APH2");
        for target in [Season::Autumn,Season::Winter] {
            assert_eq!(unsafe { dm_apotheosis_trial_power_v2(&mut winter,1,8) },1);
            assert_eq!(winter.season().season,target);
            assert_eq!(winter.world.tick,0);
        }
        let mut restored = ApotheosisSession::restore(&winter.snapshot().unwrap(),false).unwrap();
        for _ in 0..24 { summer.step_tick(); winter.step_tick(); restored.step_tick(); }
        let stock = |a: &ApotheosisSession| {
            (COOL.1-2..=COOL.1+2).flat_map(|y| (COOL.0-2..=COOL.0+2).map(move|x| (x,y)))
                .map(|(x,y)| u16::from(a.world.sample_or_cached(x,y).unwrap().forage)).sum::<u16>()
        };
        assert!(stock(&summer) > 0);
        assert_eq!(stock(&winter),0);
        assert_eq!(winter.snapshot(),restored.snapshot());
        assert!(realm_render::inspect(&winter,COOL.0-2,COOL.1).contains("winter renewal paused"));
        let mut legacy = ApotheosisSession::new(WorldGenSettings::default()).unwrap();
        assert_eq!(legacy.season().season,Season::LegacyCool);
        let old = legacy.snapshot().unwrap();
        let mut bad = decode_dme5_bundle(&old).unwrap();
        assert_eq!(&bad.neural_brain_blob[..4],b"APH1");
        bad.neural_brain_blob[..4].copy_from_slice(b"APH2"); // old 0 is invalid under APH2
        assert!(ApotheosisSession::restore(&encode_dme5_bundle(&bad).unwrap(),false).is_none());
        assert_eq!(ApotheosisSession::restore(&old,false).unwrap().snapshot().unwrap(),old);
        legacy.hud.selected_power=PowerId::ShiftSeason;
        assert!(legacy.cast_selected_at(128,128));
        assert_eq!(legacy.season().season,Season::Spring);
    }

    #[test]
    fn firebreak_live_tile_smoke_and_embers_disappear_without_a_separate_effect_state() {
        use crate::celestial_atlas::{decal_uv, CelestialDecal, CELESTIAL_TEX_SELECTOR};
        let raw = dm_apotheosis_create_firebreak_scenario();
        assert!(!raw.is_null());
        let mut s = unsafe { Box::from_raw(raw) };
        s.painterly = true;
        let mut packet = vec![0;512*1024];
        let count = |pkt: &[u8]| {
            let at = |o| u32::from_le_bytes(pkt[o..o+4].try_into().unwrap()) as usize;
            let start = DMR3_HEADER_BYTES + at(16)*at(20)*3 + at(24)*68;
            let uv = decal_uv(CelestialDecal::SmokePuff);
            pkt[start..at(4)].chunks_exact(68).filter(|q| {
                let flag = i32::from_le_bytes(q[64..68].try_into().unwrap());
                flag == CELESTIAL_TEX_SELECTOR && (0..4).all(|j|
                    f32::from_le_bytes(q[16+j*4..20+j*4].try_into().unwrap()) == uv[j])
            }).count()
        };
        assert!(s.build_dmr3_packet_for_display(800,600,1.7,&mut packet) > DMR3_HEADER_BYTES);
        assert_eq!(count(&packet),0);
        assert_eq!(unsafe { dm_apotheosis_trial_power_v2(&mut *s,1,7) },1);
        s.step_tick();
        let before = s.snapshot().unwrap();
        assert!(s.build_dmr3_packet_for_display(800,600,1.7,&mut packet) > DMR3_HEADER_BYTES);
        assert!(count(&packet)>0);
        assert_eq!(s.snapshot().unwrap(),before);
        s.hud.selected_power = PowerId::Quench;
        s.hud.brush = BrushSize::Colossal;
        assert!(s.cast_selected_at(128,128));
        assert!(s.build_dmr3_packet_for_display(800,600,1.7,&mut packet) > DMR3_HEADER_BYTES);
        assert_eq!(count(&packet),0);
    }

    #[test]
    fn firebreak_ffi_compares_live_dry_spread_to_rain_and_exact_reload() {
        use demiurge_core::living_kingdoms::firebreak_scenario::{IGNITION, BREAK, EAST};
        let raw = dm_apotheosis_create_firebreak_scenario();
        assert!(!raw.is_null());
        let mut dry = unsafe { Box::from_raw(raw) };
        let mut wet = ApotheosisSession::restore(&dry.snapshot().unwrap(),false).unwrap();
        let cell = |s: &ApotheosisSession, (x,y)| s.world.sample_or_cached(x,y).unwrap();
        assert_eq!(unsafe { dm_apotheosis_trial_power_v2(&mut wet,0,7) },1);
        assert!(cell(&wet,BREAK).water >= 24);
        for s in [&mut *dry,&mut wet] {
            assert_eq!(unsafe { dm_apotheosis_trial_power_v2(s,1,7) },1);
            assert!(cell(s,IGNITION).fire > 0);
            assert_eq!(cell(s,EAST).fire,0);
            s.step_tick();
            assert_eq!(cell(s,(IGNITION.0+2,IGNITION.1)).fire,0,"one generation per tick");
        }
        let mut cold = ApotheosisSession::restore(&dry.snapshot().unwrap(),false).unwrap();
        for _ in 0..13 { dry.step_tick(); wet.step_tick(); cold.step_tick(); }
        assert!(cell(&dry,EAST).fire > 0);
        assert_eq!(cell(&wet,EAST).fire,0);
        assert_eq!(cell(&wet,EAST).timber,42);
        assert_eq!(cold.snapshot(),dry.snapshot());
    }

    #[test]
    fn river_rush_ffi_returns_stereo_sample_count_and_leaves_tail_intact() {
        const N: usize = cascade_audio::CASCADE_SAMPLES;
        let mut pcm = vec![17i16;N+4];
        assert_eq!(unsafe { dm_apotheosis_river_rush_pcm(pcm.as_mut_ptr(),(N-1) as i32) },0);
        assert!(pcm.iter().all(|&x| x == 17));
        assert_eq!(unsafe { dm_apotheosis_river_rush_pcm(pcm.as_mut_ptr(), (N+4) as i32) },N as i32);
        assert!(pcm[..N].iter().any(|&x|x!=0));
        assert_eq!(&pcm[N..], &[17;4]);
    }

    #[test]
    fn autonomous_outpost_preference_round_trips_on_empty_realms_and_atlas_is_read_only() {
        let mut s = ApotheosisSession::new(WorldGenSettings {
            size: WorldSizePreset::Tiny, starting_wildlife: 0, ..WorldGenSettings::default()
        }).unwrap();
        let original = s.snapshot().unwrap();
        assert_eq!(unsafe { dm_apotheosis_autonomous_outposts(&s) }, 0);
        assert_eq!(unsafe { dm_apotheosis_set_autonomous_outposts(&mut s,1) }, 1);
        assert_eq!(unsafe { dm_apotheosis_autonomous_outposts(&s) }, 1);
        assert_eq!(s.kingdoms.civilization().polis.len(),0);
        let armed = s.snapshot().unwrap();
        assert_ne!(armed, original);
        let mut restored = ApotheosisSession::restore(&armed,false).unwrap();
        assert_eq!(restored.snapshot().unwrap(),armed);
        assert_eq!(unsafe { dm_apotheosis_autonomous_outposts(&restored) }, 1);
        assert_eq!(unsafe { dm_apotheosis_atlas_toggle(&mut restored) }, 1);
        assert_eq!(unsafe { dm_apotheosis_set_autonomous_outposts(&mut restored,0) }, 0);
        assert_eq!(restored.snapshot().unwrap(),armed);
        assert_eq!(unsafe { dm_apotheosis_atlas_toggle(&mut restored) }, 0);
        assert_eq!(unsafe { dm_apotheosis_set_autonomous_outposts(&mut restored,0) }, 1);
        assert_eq!(restored.snapshot().unwrap(),original);
    }

    #[test]
    fn android_opt_in_starting_settlements_are_live_deterministic_and_never_reseed_on_restore() {
        use demiurge_core::civilization::memoria::EventKind;
        let size = WorldSizePreset::Tiny as u8;
        let arch = WorldArchetype::Fjordlands as u8;
        let blank = dm_apotheosis_create_populated(4507,size,arch,74,0,0);
        let real = dm_apotheosis_create_populated(4507,size,arch,74,0,100);
        let repeat = dm_apotheosis_create_populated(4507,size,arch,74,0,100);
        assert!(!blank.is_null() && !real.is_null() && !repeat.is_null());
        let (blank, mut real, repeat) = unsafe { (Box::from_raw(blank),Box::from_raw(real),Box::from_raw(repeat)) };
        assert_eq!(blank.kingdoms.civilization().polis.len(),0);
        let count = real.kingdoms.civilization().polis.len();
        assert!((1..=6).contains(&count));
        let owned = real.kingdoms.civilization().inhabitants.len();
        assert!(owned >= count * 3);
        assert_eq!(real.kingdoms.civilization().chronicle.epoch_events().iter()
            .filter(|e| e.kind == EventKind::SettlementFounded).count(),count);
        assert_eq!(real.world.tick,0);
        let checkpoint = real.snapshot().unwrap();
        assert_eq!(checkpoint,repeat.snapshot().unwrap());
        let mut restored = ApotheosisSession::restore(&checkpoint,false).unwrap();
        assert_eq!(checkpoint,restored.snapshot().unwrap());
        real.step_tick(); restored.step_tick();
        assert_eq!(restored.snapshot(),real.snapshot());
        assert_eq!(restored.world.settings.starting_civ_density,100);
    }

    #[test]
    fn prowler_den_life_action_spends_timber_draws_shelter_and_reopens_original_resident() {
        use demiurge_core::living_kingdoms::LairKind;
        let mut s = ApotheosisSession::new(WorldGenSettings {
            seed: 4507, size: WorldSizePreset::Tiny, starting_wildlife: 0,
            ..WorldGenSettings::default()
        }).unwrap();
        s.painterly = true;
        assert!(s.set_camera(128.5,128.5,42.0));
        let tile = s.world.cell_mut(128,128).unwrap();
        tile.biome = BiomeKind::TemperateForest;
        tile.temperature = 140;
        tile.timber = 12;
        tile.water = 0;
        tile.fire = 0;
        tile.lava = 0;
        let mut buf = [0 as c_char; 768];
        assert!(unsafe { dm_apotheosis_life_screen(&mut s,10,400.0,300.0,800,600,
            buf.as_mut_ptr(),768) } > 0);
        let den = s.kingdoms.lairs().first().expect("the den was placed");
        assert_eq!(den.kind,LairKind::ProwlerDen);
        let id = den.guardian_id();
        let dwelt = s.ecosystem.creatures.iter().find(|c| c.id==id).unwrap();
        assert_eq!(dwelt.species,SpeciesId::DuskProwler);
        assert_eq!(s.world.sample_or_cached(128,128).unwrap().timber,4);
        assert!(realm_render::inspect(&s,128,128).contains(&format!("#{}",id)));

        let mut pkt = vec![0u8;512*1024];
        let end = s.build_dmr3_packet(800,600,&mut pkt);
        let at = |off| u32::from_le_bytes(pkt[off..off+4].try_into().unwrap()) as usize;
        let start = DMR3_HEADER_BYTES + at(16)*at(20)*3 + at(24)*68;
        assert!(pkt[start..end].chunks_exact(68).any(|q| {
            let flag = i32::from_le_bytes(q[64..68].try_into().unwrap());
            flag == PAINTERLY_ATLAS_SELECTOR && PainterlySprite::DuskProwlerDen.uv().iter().enumerate()
                .all(|(i,x)| f32::from_le_bytes(q[16+4*i..20+4*i].try_into().unwrap()) == *x)
        }));
        let original = s.snapshot().unwrap();
        let reopened = ApotheosisSession::restore(&original,true).unwrap();
        assert_eq!(reopened.kingdoms.lairs()[0].guardian_id(),id);
        assert_eq!(reopened.snapshot().unwrap(), original);
    }

    #[test]
    fn watercourse_renders_animated_rapids_only_after_a_real_transfer() {
        let raw = dm_apotheosis_create_watercourse_scenario();
        assert!(!raw.is_null());
        let mut s = unsafe { Box::from_raw(raw) };
        s.painterly = true;
        let mut packet = vec![0u8; 512 * 1024];
        let band = |data: &[u8]| {
            let u32at = |off| u32::from_le_bytes(data[off..off+4].try_into().unwrap()) as usize;
            let start = DMR3_HEADER_BYTES + u32at(16)*u32at(20)*3 + u32at(24)*68;
            data[start..u32at(4)].chunks_exact(68).filter(|q| {
                let green = f32::from_le_bytes(q[36..40].try_into().unwrap());
                let blue = f32::from_le_bytes(q[40..44].try_into().unwrap());
                let red = f32::from_le_bytes(q[32..36].try_into().unwrap());
                let flag = i32::from_le_bytes(q[64..68].try_into().unwrap());
                flag == 0 && (red/green - 0.16/0.56).abs()<0.0001 && (blue/green - 0.64/0.56).abs()<0.0001
            }).count()
        };
        assert!(s.build_dmr3_packet_for_display(760,680,0.0,&mut packet) > DMR3_HEADER_BYTES);
        assert_eq!(band(&packet),0);
        assert_eq!(unsafe { dm_apotheosis_trial_power_v2(&mut *s, 1, 3) },1);
        assert!(s.world.last_inland_cascades().is_empty());
        let mut seen = false;
        for _ in 0..12 {
            s.step_tick();
            if s.world.last_inland_cascades().is_empty() { continue; }
            assert!(s.build_dmr3_packet_for_display(760,680,1.1,&mut packet) > DMR3_HEADER_BYTES);
            if band(&packet) == 0 { continue; }
            let before = s.snapshot().unwrap();
            let copy = packet.clone();
            assert!(s.build_dmr3_packet_for_display(760,680,1.47,&mut packet) > DMR3_HEADER_BYTES);
            assert_ne!(copy,packet);
            assert_eq!(s.snapshot().unwrap(),before);
            seen = true;
            break;
        }
        assert!(seen, "no live accepted Watercourse rapid emitted");
    }

    #[test]
    fn real_marble_overlook_warms_up_without_editing_and_hides_on_flood() {
        let mut s = ApotheosisSession::new(WorldGenSettings {
            seed: 4507, size: WorldSizePreset::Tiny, archetype: WorldArchetype::Fjordlands,
            starting_wildlife: 0, ..WorldGenSettings::default()
        }).unwrap();
        s.painterly = true;
        assert!(s.set_camera(107.5, 156.5, 24.0));
        let before = s.snapshot().unwrap();
        let mut packet = vec![0u8; 512 * 1024];
        let ruin = |pkt: &[u8]| {
            let u32at = |off| u32::from_le_bytes(pkt[off..off+4].try_into().unwrap()) as usize;
            let begin = DMR3_HEADER_BYTES + u32at(16) * u32at(20) * 3 + u32at(24) * 68;
            let uv = PainterlySprite::MarbleRuins.uv();
            pkt[begin..u32at(4)].chunks_exact(68).any(|q| {
                let f = |off| f32::from_le_bytes(q[off..off+4].try_into().unwrap());
                let at_x = (f(0) + f(8)) * 0.5;
                let at_y = f(12);
                let mark = i32::from_le_bytes(q[64..68].try_into().unwrap());
                mark == PAINTERLY_ATLAS_SELECTOR && (at_x-380.0).abs() < 1.0 &&
                    (at_y-(340.0 + 0.28 * 24.0)).abs() < 1.0 &&
                    (0..4).all(|j| f(16+j*4) == uv[j])
            })
        };
        assert!(s.build_dmr3_packet(760,680,&mut packet) > DMR3_HEADER_BYTES);
        assert!(!ruin(&packet));
        for _ in 0..32 { s.build_dmr3_packet(760,680,&mut packet); }
        assert!(ruin(&packet));
        assert_eq!(s.snapshot().unwrap(), before);
        s.world.cell_mut(107,156).unwrap().water = 90;
        assert!(s.build_dmr3_packet(760,680,&mut packet) > DMR3_HEADER_BYTES);
        assert!(!ruin(&packet));
    }

    #[test]
    fn founders_road_ffi_moves_real_residents_without_minting_a_polity() {
        use demiurge_core::living_kingdoms::expedition_scenario::{HOME, SITE};
        let raw = dm_apotheosis_create_expedition_scenario();
        assert!(!raw.is_null());
        let mut s = unsafe { Box::from_raw(raw) };
        let baseline = s.snapshot().unwrap();
        let mut diversion = ApotheosisSession::restore(&baseline, false).unwrap();
        let tap = |realm: &mut ApotheosisSession| {
            let mut receipt = [0 as c_char; 768];
            let sx = 400.0 + (f32::from(SITE.0) + 0.5 - realm.camera_x) * realm.tile_pitch;
            let sy = 300.0 + (f32::from(SITE.1) + 0.5 - realm.camera_y) * realm.tile_pitch;
            let n = unsafe { dm_apotheosis_life_screen(realm, 9, sx, sy, 800, 600,
                receipt.as_mut_ptr(), receipt.len() as i32) };
            assert!(n > 0);
            unsafe { std::ffi::CStr::from_ptr(receipt.as_ptr()) }.to_str().unwrap().to_owned()
        };
        assert_eq!(unsafe { dm_apotheosis_trial_power_v2(&mut diversion, 1, 6) }, 1);
        let flood = diversion.snapshot().unwrap();
        let refused = tap(&mut diversion);
        assert_eq!(diversion.snapshot().unwrap(), flood, "unexpected reservation when flooded: {refused}");
        let population = s.kingdoms.civilization().inhabitants.iter().map(|p| p.id).collect::<BTreeSet<_>>();
        let polities = s.kingdoms.civilization().polities.len();
        let admitted = tap(&mut s);
        assert_eq!(s.kingdoms.civilization().polis.len(), 1);
        let movers = s.kingdoms.civilization().inhabitants.iter().filter(|p| s.kingdoms.is_expedition_member(p.id))
            .map(|p| p.id).collect::<BTreeSet<_>>();
        assert_eq!(movers.len(), 2, "{admitted}");
        for _ in 0..4 { s.step_tick(); }
        assert_eq!(s.kingdoms.civilization().polis.len(), 1);
        let mut reopened = ApotheosisSession::restore(&s.snapshot().unwrap(), false).unwrap();
        for _ in 0..48 {
            s.step_tick();
            reopened.step_tick();
            if s.kingdoms.civilization().polis.len() == 2 { break; }
        }
        assert_eq!(s.snapshot(), reopened.snapshot());
        let civ = s.kingdoms.civilization();
        let home = civ.polis.iter().find(|t| t.site == HOME).expect("old town still exists");
        let new = civ.polis.iter().find(|t| t.site == SITE).expect("new outpost founded at destination");
        assert_eq!(home.polity_id, new.polity_id);
        assert_eq!(civ.polities.len(), polities);
        let transferred = civ.inhabitants.iter().filter(|p| p.settlement_id == new.id).map(|p| p.id).collect::<BTreeSet<_>>();
        assert_eq!(transferred, movers);
        assert!(civ.ledger.get(SITE.0,SITE.1).is_some_and(|stock| stock.traffic_wear >= 2));
        assert_eq!(civ.inhabitants.iter().map(|p| p.id).collect::<BTreeSet<_>>(), population);
    }

    #[test]
    fn real_fjord_coast_emits_guarded_atlas_corners_without_an_edit() {
        let mut s = ApotheosisSession::new(WorldGenSettings {
            seed: 4507, size: WorldSizePreset::Tiny, archetype: WorldArchetype::Fjordlands,
            starting_wildlife: 0, ..WorldGenSettings::default()
        }).unwrap();
        s.painterly = true;
        assert!(s.set_camera(149.0, 192.0, 20.0));
        let before = s.snapshot().unwrap();
        let mut packet = vec![0u8; 512 * 1024];
        let size = s.build_dmr3_packet(1000, 720, &mut packet);
        let u32at = |off| u32::from_le_bytes(packet[off..off + 4].try_into().unwrap()) as usize;
        let start = DMR3_HEADER_BYTES + u32at(16) * u32at(20) * 3 + u32at(24) * 68;
        let corners = packet[start..size].chunks_exact(68).filter(|quad| {
            let flag = i32::from_le_bytes(quad[64..68].try_into().unwrap());
            let u = f32::from_le_bytes(quad[16..20].try_into().unwrap()) * 2048.0;
            let v = f32::from_le_bytes(quad[20..24].try_into().unwrap()) * 2048.0;
            flag == PAINTERLY_ATLAS_SELECTOR && (1514.0..=1618.0).contains(&u) && (2.0..=34.0).contains(&v)
        }).count();
        assert!((1..=128).contains(&corners), "coast corner count: {corners}");
        assert_eq!(s.snapshot().unwrap(), before);
    }

    #[test]
    fn chronicle_ffi_does_not_emit_a_short_buffer_record_or_advance_the_world() {
        let raw = dm_apotheosis_create_accord_scenario();
        assert!(!raw.is_null());
        let mut s = unsafe { Box::from_raw(raw) };
        let before = s.snapshot().unwrap();
        let mut tiny = [77 as c_char; 4];
        assert_eq!(unsafe { dm_apotheosis_chronicle(&*s, tiny.as_mut_ptr(), 4) }, -1);
        assert_eq!(tiny, [77 as c_char; 4]);
        let mut bounded = [0 as c_char; 6145];
        let n = unsafe { dm_apotheosis_chronicle(&*s, bounded.as_mut_ptr(), bounded.len() as i32) };
        assert!(n > 0);
        let rows = unsafe { std::ffi::CStr::from_ptr(bounded.as_ptr()) }.to_str().unwrap();
        assert_eq!(rows.len(), n as usize);
        let id = rows.split('\t').next().unwrap().parse::<u64>().unwrap();
        assert_eq!(s.snapshot().unwrap(), before);
        assert_eq!(unsafe { dm_apotheosis_focus_chronicle(&mut *s, u64::MAX) }, 0);
        assert_eq!(s.snapshot().unwrap(), before);
        assert_eq!(unsafe { dm_apotheosis_focus_chronicle(&mut *s, id) }, 1);
        assert_eq!(s.world.tick, 0);
    }

    #[test]
    fn wetland_nursery_sustains_a_shoal_until_the_real_pond_is_drained() {
        use demiurge_core::living_kingdoms::wetland_scenario::CENTER;
        use demiurge_core::realm_habitat::{WetlandReport, inspect_wetland};
        let raw = dm_apotheosis_create_wetland_scenario();
        assert!(!raw.is_null());
        let mut wet = unsafe { Box::from_raw(raw) };
        let mut dry = ApotheosisSession::restore(&wet.snapshot().unwrap(), false).unwrap();
        assert_eq!(wet.ecosystem.creatures.len(), 1);
        let depth = |s: &ApotheosisSession| s.world.sample_or_cached(CENTER.0,CENTER.1).unwrap().water;
        assert_eq!(depth(&wet), 90);
        for expected in [42,0] {
            assert_eq!(unsafe { dm_apotheosis_trial_power_v2(&mut dry, 0, 5) }, 1);
            assert_eq!(depth(&dry), expected);
        }
        assert_eq!(inspect_wetland(&dry.world, CENTER.0, CENTER.1), WetlandReport::TooShallowOrDeep);
        for _ in 0..40 { wet.step_tick(); dry.step_tick(); }
        let mut reopened = ApotheosisSession::restore(&wet.snapshot().unwrap(), false).unwrap();
        for _ in 0..40 { wet.step_tick(); dry.step_tick(); reopened.step_tick(); }
        let alive = |s: &ApotheosisSession| s.ecosystem.creatures.iter().any(|c| c.health > 0);
        assert!(alive(&wet));
        assert!(!alive(&dry));
        assert!(realm_render::inspect(&wet, CENTER.0 - 3, CENTER.1).contains("Wetland"));
        assert_eq!(wet.snapshot(), reopened.snapshot());
        for expected in [22,44] {
            assert_eq!(unsafe { dm_apotheosis_trial_power_v2(&mut dry, 1, 5) }, 1);
            assert_eq!(depth(&dry), expected);
        }
        assert!(matches!(inspect_wetland(&dry.world, CENTER.0, CENTER.1), WetlandReport::Forage { .. }));
        assert!(!alive(&dry)); // Rain does not resurrect the original shoal.
    }

    #[test]
    fn painterly_packet_keeps_ground_anchored_through_pan_and_overview() {
        let mut s = ApotheosisSession::new(WorldGenSettings {
            size: WorldSizePreset::Tiny, starting_wildlife: 0, ..WorldGenSettings::default()
        }).unwrap();
        s.painterly = true;
        let (wx, wy) = (128,128);
        for y in 125..133 {
            for x in 125..133 {
                let cell = s.world.cell_mut(x, y).unwrap();
                cell.biome = if x <= wx { BiomeKind::Grassland } else { BiomeKind::TemperateForest };
                cell.water = 0;
                cell.ash = 0;
                cell.fire = 0;
                cell.lava = 0;
            }
        }
        let before = s.snapshot().unwrap();
        let mut pkt = vec![0; 512 * 1024];
        for (cx, cy) in [(128.5, 128.5), (129.5, 127.5)] {
            assert!(s.set_camera(cx, cy, 34.0));
            assert!(s.build_dmr3_packet(500, 620, &mut pkt) > DMR3_HEADER_BYTES);
            let read = |off| u32::from_le_bytes(pkt[off..off+4].try_into().unwrap());
            let (origin_x, origin_y) = (f32::from_bits(read(32)), f32::from_bits(read(36)));
            for x in [wx, wx+1] {
                let sx = 250.0 + (f32::from(x) + 0.5 - cx) * 34.0;
                let sy = 310.0 + (f32::from(wy) + 0.5 - cy) * 34.0;
                let index = ((sy - origin_y) / 34.0) as usize * read(16) as usize
                    + ((sx - origin_x) / 34.0) as usize;
                assert_eq!(pkt[DMR3_HEADER_BYTES + index * 3],
                    crate::aesthera_terrain::world_ground_id(x != wx, x as usize, wy as usize));
            }
        }
        assert!(s.set_camera(128.0, 128.0, MIN_REALM_PITCH));
        assert!(s.build_dmr3_packet(500, 620, &mut pkt) > DMR3_HEADER_BYTES);
        let read = |off| u32::from_le_bytes(pkt[off..off+4].try_into().unwrap()) as usize;
        assert!(pkt[DMR3_HEADER_BYTES..DMR3_HEADER_BYTES+read(16)*read(20)*3]
            .chunks_exact(3).all(|c| !(208..=239).contains(&c[0])));
        let restored = ApotheosisSession::restore(&before, false).unwrap();
        assert_eq!(s.world.tick, restored.world.tick);
        assert_eq!(s.world.sample_or_cached(wx, wy), restored.world.sample_or_cached(wx, wy));
    }

    #[test]
    fn border_accord_depends_on_the_live_ford_and_replays_from_save() {
        use demiurge_core::civilization::concordia::{TreatyKind, is_negotiated_accord};
        use demiurge_core::living_kingdoms::accord_scenario::{WEST, EAST, FORD};
        let raw = dm_apotheosis_create_accord_scenario();
        assert!(!raw.is_null());
        let mut wet = unsafe { Box::from_raw(raw) };
        let save = wet.snapshot().unwrap();
        let mut dry = ApotheosisSession::restore(&save, false).unwrap();
        let mut cold = ApotheosisSession::restore(&save, false).unwrap();
        let ids: Vec<_> = dry.kingdoms.civilization().polis.iter().map(|t| t.id).collect();
        assert_eq!(ids.len(), 2);
        let treaty = |s: &ApotheosisSession| s.kingdoms.civilization().diplomacy.get(ids[0], ids[1]).unwrap().treaty;
        let accords = |s: &ApotheosisSession| s.kingdoms.civilization().chronicle.epoch_events().iter()
            .filter(|e| is_negotiated_accord(e)).count();
        assert_eq!(treaty(&dry), TreatyKind::Conflict);
        assert_eq!(wet.world.sample_or_cached(FORD.0, FORD.1).unwrap().water, 48);
        assert_ne!(wet.kingdoms.trade_route_status(&wet.world, WEST, EAST),
            demiurge_core::civilization::oikonomia::TradeRouteStatus::Reachable);
        for s in [&mut dry, &mut cold] {
            assert_eq!(unsafe { dm_apotheosis_trial_power_v2(s, 0, 4) }, 1);
            assert_eq!(s.world.sample_or_cached(FORD.0, FORD.1).unwrap().water, 0);
        }
        for _ in 0..8 { wet.step_tick(); dry.step_tick(); cold.step_tick(); }
        assert_eq!(treaty(&wet), TreatyKind::Conflict);
        assert_eq!(treaty(&dry), TreatyKind::PeaceTreaty { until_tick: 48 });
        assert_eq!((accords(&wet), accords(&dry)), (0, 1));
        assert!(realm_render::inspect(&dry, WEST.0, WEST.1).contains("Border accord negotiated"));
        assert_eq!(dry.snapshot(), cold.snapshot());
    }

    #[test]
    fn watercourse_buttons_drive_downhill_water_across_the_seam_and_survive_reopen() {
        use demiurge_core::living_kingdoms::watercourse_scenario::{SOURCE, BASIN};
        let raw = dm_apotheosis_create_watercourse_scenario();
        assert!(!raw.is_null());
        let mut s = unsafe { Box::from_raw(raw) };
        let tile = |s: &ApotheosisSession, x: u16| s.world.sample_or_cached(x, SOURCE.1).unwrap().water;
        let across = (SOURCE.0 / 32 + 1) * 32;
        assert_eq!(tile(&s, SOURCE.0), 0);
        assert_eq!(tile(&s, across), 0);
        assert_eq!(unsafe { dm_apotheosis_trial_power_v2(&mut *s, 1, 3) }, 1);
        assert!(tile(&s, SOURCE.0) > 0);
        assert_eq!(s.world.tick, 0);
        for _ in 0..6 { s.step_tick(); }
        let save = s.snapshot().unwrap();
        let mut reopened = ApotheosisSession::restore(&save, false).unwrap();
        for _ in 0..20 {
            s.step_tick();
            reopened.step_tick();
            for x in SOURCE.0..=BASIN.0 { assert_eq!(tile(&s, x), tile(&reopened, x)); }
        }
        assert!(tile(&s, across) > 0 || tile(&s, BASIN.0) > 0);
        assert_eq!(s.snapshot(), reopened.snapshot());
    }

    #[test]
    fn bestiary_tap_is_species_exact_and_rejects_dry_waterlife_without_editing() {
        let mut s = ApotheosisSession::new(WorldGenSettings {
            starting_wildlife: 0, ..WorldGenSettings::default()
        }).unwrap();
        let at = (s.camera_x as u16, s.camera_y as u16);
        let cell = s.world.cell_mut(at.0,at.1).unwrap();
        cell.biome = BiomeKind::Grassland;
        cell.water = 0;
        cell.fire = 0;
        cell.lava = 0;
        cell.temperature = 130;
        let mut receipt = [0 as c_char; 768];
        let before = s.snapshot().unwrap();
        let tap = |s: &mut ApotheosisSession, buf: &mut [c_char;768]| {
            assert!(unsafe { dm_apotheosis_life_screen(s, 40, 400.0, 300.0, 800, 600, buf.as_mut_ptr(), 768) } > 0);
            unsafe { CStr::from_ptr(buf.as_ptr()) }.to_str().unwrap().to_owned()
        };
        assert!(tap(&mut s,&mut receipt).contains("not placed"));
        assert_eq!(s.snapshot().unwrap(),before);
        let tile = s.world.cell_mut(at.0,at.1).unwrap();
        tile.biome = BiomeKind::Shallows;
        tile.water = 140;
        assert!(tap(&mut s,&mut receipt).starts_with("Spawned Shoal Glimmer"));
        assert_eq!(s.ecosystem.creatures.len(),1);
        assert_eq!(s.ecosystem.creatures[0].species,SpeciesId::ShoalGlimmer);
        assert_eq!(s.world.tick,0);
    }

    #[test]
    fn realm_wildlife_feeds_from_finite_stock_and_flood_removes_that_access() {
        fn fixture(flooded: bool) -> ApotheosisSession {
            let mut s = ApotheosisSession::new(WorldGenSettings {
                starting_wildlife: 0, ..WorldGenSettings::default()
            }).unwrap();
            let (x,y) = (s.camera_x as u16,s.camera_y as u16);
            for dy in -6..=6 { for dx in -6..=6 {
                let cell = s.world.cell_mut(x.checked_add_signed(dx).unwrap(),y.checked_add_signed(dy).unwrap()).unwrap();
                cell.biome = BiomeKind::FlowerMeadow;
                cell.forage = 22;
                cell.temperature = 150;
                cell.fire = 0;
                cell.lava = 0;
                cell.water = if flooded { 160 } else { 0 };
            }}
            assert!(s.ecosystem.spawn(SpeciesId::AmberPollinator, f32::from(x)+0.5, f32::from(y)+0.5, None).is_some());
            s
        }
        let mut dry = fixture(false);
        let mut wet = fixture(true);
        let start = dry.ecosystem.creatures[0].energy;
        for _ in 0..4 { dry.step_tick(); wet.step_tick(); }
        assert_eq!(dry.ecosystem.pollination_events, 4);
        assert_eq!(wet.ecosystem.pollination_events, 0);
        assert_eq!(dry.ecosystem.creatures[0].energy, start+8);
        assert_eq!(wet.ecosystem.creatures[0].energy, start-4);
        let checkpoint = dry.snapshot().unwrap();
        let mut reopened = ApotheosisSession::restore(&checkpoint, false).unwrap();
        dry.step_tick();
        reopened.step_tick();
        assert_eq!(dry.snapshot().unwrap(),reopened.snapshot().unwrap());
    }

    #[test]
    fn presentation_phase_animates_water_without_simulation_or_checkpoint_changes() {
        let mut s=ApotheosisSession::new(WorldGenSettings::default()).unwrap();
        let (wx,wy)=(s.camera_x as u16,s.camera_y as u16);
        for dy in -10..=10 {
            for dx in -10..=10 {
                let c=s.world.cell_mut(wx.checked_add_signed(dx).unwrap(),wy.checked_add_signed(dy).unwrap()).unwrap();
                c.biome = if dx < 2 { BiomeKind::Shallows } else { BiomeKind::Beach };
                c.water=if dx < 2 {120} else {0};
                c.lava=0;
                c.fire=0;
            }
        }
        let saved=s.snapshot().unwrap();
        let mut a=vec![0;512*1024];
        let mut b=vec![0;512*1024];
        let n=s.build_dmr3_packet_for_display(480,360,0.0,&mut a);
        let m=s.build_dmr3_packet_for_display(480,360,0.84,&mut b);
        assert!(n>64 && m>64);
        assert_ne!(&a[..n],&b[..m]);
        assert_eq!(&a[56..64],&b[56..64]);
        assert_eq!(saved,s.snapshot().unwrap());
    }

    #[test]
    fn painterly_packets_follow_real_edited_tiles_and_camera() {
        let mut s = ApotheosisSession::new(WorldGenSettings::default()).unwrap();
        s.painterly = true;
        let (w, h) = (480u32, 360u32);
        let mut a = vec![0u8; 512 * 1024];
        let mut b = vec![0u8; 512 * 1024];
        let wx = s.camera_x as u16;
        let wy = s.camera_y as u16;
        for dy in 0..5 {
            for dx in 0..5 {
                let cell = s.world.cell_mut(wx + dx, wy + dy).unwrap();
                cell.biome = BiomeKind::TemperateForest;
                cell.water = 0;
                cell.timber = 20;
                cell.lava = 0;
            }
        }
        let find_quads = |pkt: &[u8], len: usize| {
            let cols = u32::from_le_bytes(pkt[16..20].try_into().unwrap()) as usize;
            let rows = u32::from_le_bytes(pkt[20..24].try_into().unwrap()) as usize;
            pkt[DMR3_HEADER_BYTES + cols * rows * 3..len].chunks_exact(68)
                .filter(|quad| i32::from_le_bytes(quad[64..68].try_into().unwrap()) == PAINTERLY_ATLAS_SELECTOR)
                .count()
        };
        let a_len = s.build_dmr3_packet(w, h, &mut a);
        assert!(find_quads(&a, a_len) > 0, "live green grove was not emitted");
        s.hud.selected_power = PowerId::GenerateLake;
        s.hud.brush = BrushSize::Single;
        assert_eq!(unsafe { dm_apotheosis_cast_screen(&mut s, w as f32 / 2.0, h as f32 / 2.0, w, h) }, 1);
        assert_eq!(s.world.sample_or_cached(wx, wy).unwrap().biome, BiomeKind::Shallows);
        let b_len = s.build_dmr3_packet(w, h, &mut b);
        let terrain_size = (w.div_ceil(24) + 2) as usize * (h.div_ceil(24) + 2) as usize * 3;
        assert_ne!(&a[64..64 + terrain_size], &b[64..64 + terrain_size]);
        let before = s.screen_to_world(120.0, 160.0, w, h);
        assert_eq!(unsafe { dm_apotheosis_zoom(&mut s, 2.0, 120.0, 160.0, w, h) }, 1);
        assert_eq!(before, s.screen_to_world(120.0, 160.0, w, h));
        assert_eq!(unsafe { dm_apotheosis_pan(&mut s, 64.0, -41.0, w, h) }, 1);
        let c_len = s.build_dmr3_packet(w, h, &mut a);
        assert_ne!(&a[..c_len], &b[..b_len]);
        assert_eq!(unsafe { dm_apotheosis_cast_screen(&mut s, -1.0, 0.0, w, h) }, 0);
    }

    #[test]
    fn titanic_overview_fits_every_edge_and_pinches_back_to_exact_tiles() {
        let mut s = ApotheosisSession::new(WorldGenSettings {
            size: WorldSizePreset::Titanic,
            ..WorldGenSettings::default()
        }).unwrap();
        assert_eq!(unsafe { dm_apotheosis_fit_world(&mut s) }, 1);
        let mut packet = vec![0u8; 512 * 1024];
        for (w, h) in [(1080, 2200), (2076, 2152), (2152, 1076)] {
            let len = s.build_dmr3_packet(w, h, &mut packet);
            assert!(len > DMR3_HEADER_BYTES);
            let u32at = |off| u32::from_le_bytes(packet[off..off + 4].try_into().unwrap());
            let f32at = |off| f32::from_bits(u32at(off));
            let (cols, rows) = (u32at(16), u32at(20));
            assert!((1..=128).contains(&cols) && (1..=128).contains(&rows));
            assert!(f32at(32) > 0.0 && f32at(36) > 0.0);
            assert!(f32at(32) + f32at(40) * (cols as f32) < w as f32);
            assert!(f32at(36) + f32at(40) * (rows as f32) < h as f32);
        }
        let (w, h) = (2076, 2152);
        let anchor = (1200.0, 900.0);
        let before = s.screen_to_world(anchor.0, anchor.1, w, h);
        assert_eq!(unsafe { dm_apotheosis_zoom(&mut s, 2000.0, anchor.0, anchor.1, w, h) }, 1);
        let after = s.screen_to_world(anchor.0, anchor.1, w, h);
        assert!((before.0 - after.0).abs() < 0.001 && (before.1 - after.1).abs() < 0.001);
        assert_eq!(s.view_pitch(w, h), MAX_REALM_PITCH);
        assert!(s.build_dmr3_packet(w, h, &mut packet) > DMR3_HEADER_BYTES);
        assert_eq!(f32::from_le_bytes(packet[40..44].try_into().unwrap()), MAX_REALM_PITCH);
        let saved = s.snapshot().unwrap();
        assert!(ApotheosisSession::restore(&saved, false).is_some());
    }

    #[test]
    fn prometheus_lantern_caps_follow_moisture_and_disappear_when_flooded() {
        let mut s = ApotheosisSession::new(WorldGenSettings::default()).unwrap();
        s.painterly = true;
        let (wx, wy) = (s.camera_x as u16, s.camera_y as u16);
        let mut packet = vec![0u8; 512 * 1024];
        for (water, moisture, expected) in [
            (0, 125, Some(PainterlySprite::AetherLanternYoung)),
            (0, 200, Some(PainterlySprite::AetherLanternMature)),
            (110, 200, None),
        ] {
            for dy in 0..8 {
                for dx in 0..8 {
                    let cell = s.world.cell_mut(wx + dx, wy + dy).unwrap();
                    cell.biome = BiomeKind::AetherGrove;
                    cell.moisture = moisture;
                    cell.fertility = 130;
                    cell.water = water;
                    cell.fire = 0;
                    cell.lava = 0;
                    cell.ash = 0;
                }
            }
            // Compare quads anchored inside the fixture, ignoring unrelated world sites.
            let len = s.build_dmr3_packet(720, 540, &mut packet);
            assert!(len > DMR3_HEADER_BYTES);
            let u32_at = |i: usize| u32::from_le_bytes(packet[i..i+4].try_into().unwrap());
            let count = (u32_at(16) * u32_at(20)) as usize;
            let read_quad = |sprite: PainterlySprite| {
                let uv = sprite.uv();
                packet[DMR3_HEADER_BYTES + count * 3..len].chunks_exact(68).filter(|quad| {
                    if i32::from_le_bytes(quad[64..68].try_into().unwrap()) != PAINTERLY_ATLAS_SELECTOR {
                        return false;
                    }
                    let f = |offset: usize| f32::from_le_bytes(quad[offset..offset+4].try_into().unwrap());
                    let (x, y) = ((f(0) + f(8)) / 2.0, f(12));
                    let (tx, ty) = s.screen_to_world(x, y, 720, 540);
                    (f32::from(wx)..f32::from(wx + 8)).contains(&tx) && (f32::from(wy)..f32::from(wy + 8)).contains(&ty)
                        && uv.iter().enumerate().all(|(i, value)| value.to_bits() == f(16 + 4*i).to_bits())
                }).count()
            };
            for sprite in [PainterlySprite::AetherLanternYoung, PainterlySprite::AetherLanternMature] {
                assert_eq!(read_quad(sprite) > 0, Some(sprite) == expected, "{water}, {moisture}: {sprite:?}");
            }
        }
    }

    #[test]
    fn dme5_cold_reopen_preserves_player_changes_and_next_ecosystem_tick() {
        let mut s = ApotheosisSession::new(WorldGenSettings::default()).unwrap();
        s.painterly = true;
        assert!(s.set_camera(191.25, 175.0, 43.0));
        s.hud.selected_power = PowerId::PaintForest;
        s.hud.brush = BrushSize::Single;
        assert!(s.cast_selected_at(191, 175));
        let creature = s.ecosystem.spawn(SpeciesId::DuskProwler, 191.5, 175.5, None).unwrap();
        for _ in 0..8 { s.step_tick(); }
        let bytes = s.snapshot().unwrap();
        assert_eq!(&bytes[..4], b"DME5");
        let mut different = ApotheosisSession::new(WorldGenSettings { seed: 34223, ..WorldGenSettings::default() }).unwrap();
        let before = different.snapshot().unwrap();
        let mut bad = bytes.clone();
        bad[10] ^= 0x80;
        assert_eq!(unsafe { dm_apotheosis_load_dme5(&mut different, bad.as_ptr(), bad.len() as i32) }, 0);
        assert_eq!(before, different.snapshot().unwrap());
        let mut reopened = ApotheosisSession::restore(&bytes, true).expect("valid full snapshot");
        assert_eq!(reopened.snapshot().unwrap(), bytes);
        assert_eq!(reopened.world.sample_or_cached(191, 175), s.world.sample_or_cached(191, 175));
        assert_eq!(reopened.ecosystem.creatures, s.ecosystem.creatures);
        assert!(reopened.ecosystem.creatures.iter().any(|c| c.id == creature));
        assert_eq!(reopened.tile_pitch, 43.0);
        reopened.step_tick();
        s.step_tick();
        assert_eq!(reopened.snapshot(), s.snapshot());
    }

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
