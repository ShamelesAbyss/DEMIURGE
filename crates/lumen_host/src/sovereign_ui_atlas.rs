//! SOVEREIGN UI Atlas — 1024×1024 RGBA atlas (`u_ui_atlas`, selector 3).
//!
//! Holds 48 crisp 32×32 original god-power icons grouped by category palette,
//! 5 category crest emblems, resource icons, and celestial bronze/gold nine-slice frames.

use demiurge_core::divinity::{POWER_COUNT, PowerCategory, PowerId};

pub const SOVEREIGN_UI_WIDTH: usize = 1024;
pub const SOVEREIGN_UI_HEIGHT: usize = 1024;
pub const SOVEREIGN_UI_BYTES: usize = SOVEREIGN_UI_WIDTH * SOVEREIGN_UI_HEIGHT * 4;
pub const SOVEREIGN_UI_SELECTOR: i32 = 3;

pub fn power_icon_uv(power: PowerId) -> [f32; 4] {
    let idx = power as usize;
    let x = (idx % 32) * 32;
    let y = (idx / 32) * 32;
    let inv = 1.0 / SOVEREIGN_UI_WIDTH as f32;
    [
        (x + 1) as f32 * inv,
        (y + 1) as f32 * inv,
        (x + 31) as f32 * inv,
        (y + 31) as f32 * inv,
    ]
}

pub fn category_icon_uv(cat: PowerCategory) -> [f32; 4] {
    let x = (cat as usize) * 32;
    let y = 128;
    let inv = 1.0 / SOVEREIGN_UI_WIDTH as f32;
    [
        (x + 1) as f32 * inv,
        (y + 1) as f32 * inv,
        (x + 31) as f32 * inv,
        (y + 31) as f32 * inv,
    ]
}

fn category_accent(cat: PowerCategory) -> [u8; 3] {
    match cat {
        PowerCategory::Creation => [116, 198, 128],
        PowerCategory::Life => [246, 196, 86],
        PowerCategory::Environment => [96, 198, 242],
        PowerCategory::Cataclysm => [242, 108, 72],
        PowerCategory::Mythology => [198, 146, 252],
    }
}

fn put(buf: &mut [u8], x: usize, y: usize, c: [u8; 4]) {
    if x < SOVEREIGN_UI_WIDTH && y < SOVEREIGN_UI_HEIGHT {
        let i = (y * SOVEREIGN_UI_WIDTH + x) * 4;
        buf[i..i + 4].copy_from_slice(&c);
    }
}

fn draw_icon_tile(buf: &mut [u8], ox: usize, oy: usize, accent: [u8; 3], glyph_seed: usize) {
    for ly in 2..30 {
        for lx in 2..30 {
            let border = lx == 2 || lx == 29 || ly == 2 || ly == 29;
            let fx = (lx as f32 - 15.5) / 11.0;
            let fy = (ly as f32 - 15.5) / 11.0;
            let r = (fx * fx + fy * fy).sqrt();
            let col = if border {
                [198, 162, 92, 245]
            } else {
                // Distinct geometric emblem per power/category
                let pat = match glyph_seed % 6 {
                    0 => r < 0.72 && r > 0.34,                           // Ring / halo
                    1 => fx.abs() + fy.abs() < 0.85,                     // Diamond / crystal
                    2 => (fy + 0.55 - fx.abs() * 1.1).abs() < 0.25 && r < 0.9, // Peak / chevron
                    3 => (fx * 2.8).sin().abs() < 0.42 && r < 0.85,      // Wave / bolt
                    4 => fx.abs() < 0.26 && r < 0.86 || fy.abs() < 0.26 && r < 0.86, // Cross / star
                    _ => r < 0.68,                                       // Orb / sun
                };
                if pat {
                    let bright = (1.15 - r * 0.35).clamp(0.7, 1.2);
                    [
                        (accent[0] as f32 * bright).min(255.0) as u8,
                        (accent[1] as f32 * bright).min(255.0) as u8,
                        (accent[2] as f32 * bright).min(255.0) as u8,
                        255,
                    ]
                } else {
                    [20, 26, 38, 228]
                }
            };
            put(buf, ox + lx, oy + ly, col);
        }
    }
}

pub fn build_sovereign_ui_atlas(out: &mut [u8]) -> bool {
    if out.len() != SOVEREIGN_UI_BYTES {
        return false;
    }
    out.fill(0);

    for idx in 0..POWER_COUNT {
        let p = PowerId::ALL[idx];
        let ox = (idx % 32) * 32;
        let oy = (idx / 32) * 32;
        draw_icon_tile(out, ox, oy, category_accent(p.meta().category), idx);
    }
    for &cat in &PowerCategory::ALL {
        let ox = (cat as usize) * 32;
        draw_icon_tile(out, ox, 128, category_accent(cat), cat as usize + 10);
    }
    true
}
