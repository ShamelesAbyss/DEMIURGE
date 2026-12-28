//! CELESTIAL — 512×512 atmospheric & god-power VFX atlas (`u_scene_atlas`, selector 4).
//!
//! Contains 16×16 grid of 32×32 decals (plus 64×64 mythic aura/eclipse/colossus cards):
//! meteor core, lightning arc, tornado vortex, tsunami crest, blessing halo,
//! blight miasma, eclipse corona, cloud shadow, water caustics, and fire embers.

use demiurge_core::biosphere::SpeciesId;

pub const CELESTIAL_WIDTH: usize = 512;
pub const CELESTIAL_HEIGHT: usize = 512;
pub const CELESTIAL_BYTES: usize = CELESTIAL_WIDTH * CELESTIAL_HEIGHT * 4;
pub const CELESTIAL_TEX_SELECTOR: i32 = 4;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CelestialDecal {
    GlowOrb = 0,
    MeteorCore = 1,
    LightningBolt = 2,
    TornadoSwirl = 3,
    TsunamiCrest = 4,
    BlessingHalo = 5,
    BlightMiasma = 6,
    CloudShadow = 7,
    WaterCaustic = 8,
    EmberSpark = 9,
    SnowFlake = 10,
    RainStreak = 11,
    EclipseCorona = 12,
    AetherRing = 13,
    SmokePuff = 14,
    RelicStar = 15,
}

pub fn decal_uv(decal: CelestialDecal) -> [f32; 4] {
    let idx = decal as usize;
    let x = (idx % 16) * 32;
    let y = (idx / 16) * 32;
    let inv = 1.0 / CELESTIAL_WIDTH as f32;
    [
        (x + 1) as f32 * inv,
        (y + 1) as f32 * inv,
        (x + 31) as f32 * inv,
        (y + 31) as f32 * inv,
    ]
}

fn put(buf: &mut [u8], x: usize, y: usize, c: [u8; 4]) {
    if x < CELESTIAL_WIDTH && y < CELESTIAL_HEIGHT {
        let i = (y * CELESTIAL_WIDTH + x) * 4;
        buf[i..i + 4].copy_from_slice(&c);
    }
}

pub fn build_celestial_atlas(out: &mut [u8]) -> bool {
    if out.len() != CELESTIAL_BYTES {
        return false;
    }
    out.fill(0);

    for slot in 0..16usize {
        let ox = (slot % 16) * 32;
        let oy = (slot / 16) * 32;
        for ly in 0..32usize {
            let fy = (ly as f32 - 15.5) / 15.5;
            for lx in 0..32usize {
                let fx = (lx as f32 - 15.5) / 15.5;
                let r = (fx * fx + fy * fy).sqrt();
                let c = match slot {
                    0 => { // GlowOrb
                        let a = (1.0 - r).max(0.0).powi(2);
                        [255, 240, 196, (a * 255.0) as u8]
                    }
                    1 => { // MeteorCore
                        let a = (1.0 - r).max(0.0).powf(1.3);
                        [255, (180.0 * a + 55.0) as u8, (60.0 * a) as u8, (a * 255.0) as u8]
                    }
                    2 => { // LightningBolt
                        let zig = ((fy * 5.0).sin() * 0.25 - fx).abs();
                        let a = (1.0 - zig * 5.0).max(0.0);
                        [210, 238, 255, (a * 255.0) as u8]
                    }
                    3 => { // TornadoSwirl
                        let band = ((r * 14.0 - fy.atan2(fx) * 2.0).sin() * 0.5 + 0.5) * (1.0 - r).max(0.0);
                        [188, 202, 214, (band * 220.0) as u8]
                    }
                    4 => { // TsunamiCrest
                        let wave = (-(fy - (fx * 3.0).sin() * 0.22).abs() * 4.5).exp();
                        [112, 218, 248, (wave * 240.0) as u8]
                    }
                    5 => { // BlessingHalo
                        let ring = (1.0 - ((r - 0.72).abs() * 5.5)).max(0.0);
                        [252, 226, 128, (ring * 255.0) as u8]
                    }
                    6 => { // BlightMiasma
                        let a = (1.0 - r).max(0.0).powf(1.5);
                        [134, 62, 162, (a * 195.0) as u8]
                    }
                    7 => { // CloudShadow
                        let a = (1.0 - r).max(0.0).powf(1.6);
                        [14, 18, 28, (a * 110.0) as u8]
                    }
                    8 => { // WaterCaustic
                        let v = ((fx * 9.0).sin() * (fy * 9.0).cos()).abs();
                        [170, 236, 255, (v * (1.0 - r).max(0.0) * 180.0) as u8]
                    }
                    9 => { // EmberSpark
                        let a = (1.0 - r * 1.4).max(0.0);
                        [255, 148, 44, (a * 255.0) as u8]
                    }
                    10 => { // SnowFlake
                        let cross = (1.0 - fx.abs().min(fy.abs()) * 5.0).max(0.0) * (1.0 - r).max(0.0);
                        [236, 246, 255, (cross * 255.0) as u8]
                    }
                    11 => { // RainStreak
                        let a = (1.0 - fx.abs() * 7.0).max(0.0) * (1.0 - fy.abs()).max(0.0);
                        [170, 214, 248, (a * 220.0) as u8]
                    }
                    12 => { // EclipseCorona
                        let ring = (1.0 - ((r - 0.62).abs() * 4.5)).max(0.0);
                        if r < 0.56 { [8, 8, 16, 255] } else { [248, 184, 96, (ring * 255.0) as u8] }
                    }
                    13 => { // AetherRing
                        let ring = (1.0 - ((r - 0.68).abs() * 5.0)).max(0.0);
                        [112, 246, 232, (ring * 255.0) as u8]
                    }
                    14 => { // SmokePuff
                        let a = (1.0 - r).max(0.0).powf(1.8);
                        [118, 114, 124, (a * 165.0) as u8]
                    }
                    _ => { // RelicStar
                        let star = (1.0 - (fx.abs() * fy.abs() * 14.0).min(1.0)) * (1.0 - r).max(0.0);
                        [255, 244, 186, (star * 255.0) as u8]
                    }
                };
                put(out, ox + lx, oy + ly, c);
            }
        }
    }
    // The authored surveyor atlas replaces the old procedural wildlife strip.
    // Keep the 16×4 actual fallback animation frames in unused celestial rows.
    let stride = crate::aesthera_atlas::AESTHERA_WIDTH * 4;
    let mut strip = vec![0; stride * 32];
    for species in SpeciesId::ALL {
        for frame in 0..4 {
            let index = species as usize * 4 + frame;
            crate::aesthera_atlas::paint_species_sprite(&mut strip, index * 32, 0, species, frame);
            let sx = index * 32 * 4;
            let dx = (index % 16) * 32 * 4;
            let dy = 64 + (index / 16) * 32;
            for row in 0..32 {
                let source = row * stride + sx;
                let dest = (dy + row) * CELESTIAL_WIDTH * 4 + dx;
                out[dest..dest + 128].copy_from_slice(&strip[source..source + 128]);
            }
        }
    }
    true
}


pub fn fallback_species_uv(species: SpeciesId, frame: u8, flip: bool) -> [f32; 4] {
    let index = species as usize * 4 + usize::from(frame.min(3));
    let x = (index % 16) * 32;
    let y = 64 + (index / 16) * 32;
    let mut uv = [x as f32 + 1.0, y as f32 + 1.0, x as f32 + 31.0, y as f32 + 31.0];
    if flip { uv.swap(0, 2); }
    uv.map(|pixel| pixel / CELESTIAL_WIDTH as f32)
}
