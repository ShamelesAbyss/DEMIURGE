//! EUPHONIA — Deterministic, allocation-free stereo PCM audio synthesizer.
//!
//! Generates original living soundscapes, zoom-aware biome ambience, weather,
//! god-power SFX across all 5 categories, crisp UI feedback tones, and adaptive
//! Lydian/pentatonic instrumental music. Zero copyrighted melodies or external files.

use core::f32::consts::TAU;

use crate::cosmogenesis::BiomeKind;
use crate::divinity::PowerCategory;

pub const AUDIO_SAMPLE_RATE: u32 = 24_000;
pub const MAX_SFX_VOICES: usize = 24;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AudioSettings {
    pub master: f32,
    pub music: f32,
    pub ambient: f32,
    pub effects: f32,
    pub ui: f32,
    pub muted: bool,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            master: 0.80,
            music: 0.55,
            ambient: 0.70,
            effects: 0.85,
            ui: 0.65,
            muted: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundEvent {
    UiTap,
    UiOpen,
    UiConfirm,
    PowerCast(PowerCategory),
    Thunder,
    SettlementBell,
    MilestoneChime,
}

#[derive(Clone, Copy, Debug, Default)]
struct SfxVoice {
    active: bool,
    freq: f32,
    freq_end: f32,
    phase: f32,
    age: u32,
    duration: u32,
    gain: f32,
    pan: f32, // -1..=1
    noise_mix: f32,
    is_ui: bool,
}

/// Real-time safe procedural audio engine rendering interleaved stereo `i16` PCM.
pub struct EuphoniaEngine {
    pub settings: AudioSettings,
    sample_clock: u64,
    noise_state: u64,
    voices: [SfxVoice; MAX_SFX_VOICES],
    music_phase: [f32; 3],
    current_biome: BiomeKind,
    zoom_level: f32,      // 0 distant .. 1 close-up
    storm_intensity: f32, // 0 clear .. 1 heavy storm
    daylight: f32,        // 0 night .. 1 noon
    prosperity: f32,      // 0 wilderness .. 1 thriving metropolis
}

impl Default for EuphoniaEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl EuphoniaEngine {
    pub fn new() -> Self {
        Self {
            settings: AudioSettings::default(),
            sample_clock: 0,
            noise_state: 0xE0F0_1A2B_3C4D_5E6F,
            voices: [SfxVoice::default(); MAX_SFX_VOICES],
            music_phase: [0.0; 3],
            current_biome: BiomeKind::Grassland,
            zoom_level: 0.5,
            storm_intensity: 0.0,
            daylight: 1.0,
            prosperity: 0.2,
        }
    }

    pub fn set_environment(
        &mut self,
        biome: BiomeKind,
        zoom_level: f32,
        storm_intensity: f32,
        daylight: f32,
        prosperity: f32,
    ) {
        self.current_biome = biome;
        self.zoom_level = zoom_level.clamp(0.0, 1.0);
        self.storm_intensity = storm_intensity.clamp(0.0, 1.0);
        self.daylight = daylight.clamp(0.0, 1.0);
        self.prosperity = prosperity.clamp(0.0, 1.0);
    }

    pub fn trigger(&mut self, event: SoundEvent, pan: f32) {
        let p = pan.clamp(-1.0, 1.0);
        let (freq, freq_end, dur_ms, gain, noise_mix, is_ui) = match event {
            SoundEvent::UiTap => (620.0, 740.0, 48, 0.28, 0.05, true),
            SoundEvent::UiOpen => (420.0, 640.0, 95, 0.24, 0.02, true),
            SoundEvent::UiConfirm => (523.25, 783.99, 140, 0.30, 0.0, true),
            SoundEvent::PowerCast(PowerCategory::Creation) => (145.0, 95.0, 260, 0.42, 0.35, false),
            SoundEvent::PowerCast(PowerCategory::Life) => (392.0, 587.33, 360, 0.36, 0.05, false),
            SoundEvent::PowerCast(PowerCategory::Environment) => (220.0, 180.0, 420, 0.32, 0.72, false),
            SoundEvent::PowerCast(PowerCategory::Cataclysm) => (96.0, 38.0, 680, 0.58, 0.65, false),
            SoundEvent::PowerCast(PowerCategory::Mythology) => (293.66, 587.33, 760, 0.40, 0.12, false),
            SoundEvent::Thunder => (68.0, 28.0, 900, 0.60, 0.85, false),
            SoundEvent::SettlementBell => (659.25, 659.25, 420, 0.28, 0.0, false),
            SoundEvent::MilestoneChime => (523.25, 1046.5, 540, 0.34, 0.0, false),
        };
        let duration = (AUDIO_SAMPLE_RATE * dur_ms) / 1000;
        let slot = self
            .voices
            .iter()
            .position(|v| !v.active)
            .unwrap_or(0);
        self.voices[slot] = SfxVoice {
            active: true,
            freq,
            freq_end,
            phase: 0.0,
            age: 0,
            duration: duration.max(1),
            gain,
            pan: p,
            noise_mix,
            is_ui,
        };
    }

    #[inline]
    fn next_noise(&mut self) -> f32 {
        self.noise_state = self.noise_state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.noise_state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        ((z >> 40) as f32 / (1u32 << 24) as f32) * 2.0 - 1.0
    }

    /// Render `frames` interleaved stereo samples into `out` (`out.len() >= frames * 2`).
    pub fn render_stereo_i16(&mut self, out: &mut [i16]) -> usize {
        let frames = out.len() / 2;
        if self.settings.muted || self.settings.master <= 0.0001 {
            out[..frames * 2].fill(0);
            self.sample_clock = self.sample_clock.wrapping_add(frames as u64);
            return frames;
        }
        let sr = AUDIO_SAMPLE_RATE as f32;
        let master = self.settings.master.clamp(0.0, 1.0);
        let music_gain = self.settings.music.clamp(0.0, 1.0) * 0.22;
        let amb_gain = self.settings.ambient.clamp(0.0, 1.0) * (0.14 + 0.08 * self.zoom_level);
        let fx_gain = self.settings.effects.clamp(0.0, 1.0);
        let ui_gain = self.settings.ui.clamp(0.0, 1.0);

        // Original D Lydian scale for serene celestial atmosphere (shifts darker at night/storm)
        const DAY_SCALE: [f32; 7] = [293.66, 329.63, 369.99, 415.30, 440.00, 493.88, 554.37];
        const NIGHT_SCALE: [f32; 7] = [220.00, 261.63, 293.66, 329.63, 349.23, 392.00, 440.00];
        let scale = if self.daylight > 0.45 && self.storm_intensity < 0.6 {
            &DAY_SCALE
        } else {
            &NIGHT_SCALE
        };

        for f in 0..frames {
            let t = self.sample_clock as f32 / sr;
            let noise = self.next_noise();

            // 1. Adaptive generative instrumental pad + gentle harp arpeggio
            let chord_step = ((self.sample_clock / (AUDIO_SAMPLE_RATE as u64 * 4)) % 7) as usize;
            let root = scale[chord_step] * 0.5;
            let fifth = root * 1.5;
            let harp_note = scale[((self.sample_clock / (AUDIO_SAMPLE_RATE as u64 / 2)) % 7) as usize];
            let harp_env = 1.0 - (((self.sample_clock % (AUDIO_SAMPLE_RATE as u64 / 2)) as f32) / (sr * 0.5));
            self.music_phase[0] = (self.music_phase[0] + root / sr).fract();
            self.music_phase[1] = (self.music_phase[1] + fifth / sr).fract();
            self.music_phase[2] = (self.music_phase[2] + harp_note / sr).fract();
            let pad = (self.music_phase[0] * TAU).sin() * 0.5 + (self.music_phase[1] * TAU).sin() * 0.35;
            let harp = (self.music_phase[2] * TAU).sin() * harp_env.max(0.0).powi(3) * (0.25 + 0.45 * self.prosperity);
            let mut left = (pad + harp) * music_gain;
            let mut right = (pad * 0.94 + harp * 1.05) * music_gain;

            // 2. Biome-specific spatial ambience + storm rain layer
            let surf = ((t * 0.22).sin() * 0.5 + 0.5) * noise;
            let amb_sample = match self.current_biome {
                BiomeKind::DeepOcean | BiomeKind::Shallows => surf * 0.65,
                BiomeKind::VolcanicWasteland => (t * 48.0).sin() * 0.25 + noise * 0.18,
                BiomeKind::AetherGrove | BiomeKind::CrystalSteppe => (t * 523.25).sin() * 0.08 + noise * 0.10,
                BiomeKind::TemperateForest | BiomeKind::DenseJungle => noise * 0.22 * (0.7 + 0.3 * (t * 0.7).sin()),
                _ => noise * 0.14,
            } + self.storm_intensity * noise * 0.45;
            left += amb_sample * amb_gain;
            right += amb_sample * amb_gain * 0.92;

            // 3. Active SFX / UI voices with stereo panning
            for v in &mut self.voices {
                if !v.active {
                    continue;
                }
                let prog = v.age as f32 / v.duration as f32;
                let cur_freq = v.freq + (v.freq_end - v.freq) * prog;
                v.phase = (v.phase + cur_freq / sr).fract();
                let env = (1.0 - prog).powf(1.6) * (prog * 30.0).min(1.0);
                let tone = (v.phase * TAU).sin();
                let sample = (tone * (1.0 - v.noise_mix) + noise * v.noise_mix) * env * v.gain;
                let bus = if v.is_ui { ui_gain } else { fx_gain };
                let l_pan = ((1.0 - v.pan) * 0.5).sqrt();
                let r_pan = ((1.0 + v.pan) * 0.5).sqrt();
                left += sample * bus * l_pan;
                right += sample * bus * r_pan;
                v.age += 1;
                if v.age >= v.duration {
                    v.active = false;
                }
            }

            // Soft limiter preventing clipping
            let l_out = (left * master).tanh().clamp(-0.98, 0.98);
            let r_out = (right * master).tanh().clamp(-0.98, 0.98);
            out[f * 2] = (l_out * 32_767.0) as i16;
            out[f * 2 + 1] = (r_out * 32_767.0) as i16;
            self.sample_clock = self.sample_clock.wrapping_add(1);
        }
        frames
    }
}
