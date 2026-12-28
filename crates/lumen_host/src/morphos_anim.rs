//! MORPHOS — Smooth sub-tile visual interpolation & zoom-dependent animation LOD.
//!
//! Strictly presentation-only: never modifies authoritative simulation positions,
//! seeds, or replay hashes. Turns discrete tick steps into expressive, readable
//! walking, running, swimming, and flying motion across the map.

use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InterpolatedPose {
    pub x: f32,
    pub y: f32,
    pub facing_x: i8,
    pub bob_px: f32,
    pub frame: u8,
}

#[derive(Clone, Copy, Debug)]
struct TrackedEntity {
    prev_x: f32,
    prev_y: f32,
    curr_x: f32,
    curr_y: f32,
    facing_x: i8,
    phase: f32,
}

#[derive(Default)]
pub struct MorphosInterpolator {
    tracks: BTreeMap<u64, TrackedEntity>,
}

impl MorphosInterpolator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update_authoritative(&mut self, id: u64, x: f32, y: f32) {
        let entry = self.tracks.entry(id).or_insert(TrackedEntity {
            prev_x: x,
            prev_y: y,
            curr_x: x,
            curr_y: y,
            facing_x: 1,
            phase: (id as f32 * 0.618) % 4.0,
        });
        let dx = x - entry.curr_x;
        if dx.abs() > 0.01 {
            entry.facing_x = if dx >= 0.0 { 1 } else { -1 };
        }
        entry.prev_x = entry.curr_x;
        entry.prev_y = entry.curr_y;
        entry.curr_x = x;
        entry.curr_y = y;
        entry.phase = (entry.phase + 0.5) % 4.0;
    }

    pub fn sample(&self, id: u64, alpha: f32, tile_pitch: f32) -> Option<InterpolatedPose> {
        let t = self.tracks.get(&id)?;
        let a = alpha.clamp(0.0, 1.0);
        let x = t.prev_x + (t.curr_x - t.prev_x) * a;
        let y = t.prev_y + (t.curr_y - t.prev_y) * a;
        let moving = (t.curr_x - t.prev_x).abs() + (t.curr_y - t.prev_y).abs() > 0.02;
        // Zoom-dependent animation fidelity (skip bob/sub-frames when tiny on screen)
        let (frame, bob_px) = if tile_pitch < 8.0 {
            (0, 0.0)
        } else if moving {
            let f = ((t.phase + a * 2.0) as u8) % 4;
            let bob = -((f32::from(f % 2)) * (tile_pitch * 0.06).min(3.5));
            (f, bob)
        } else {
            ((t.phase as u8) % 2, 0.0)
        };
        Some(InterpolatedPose {
            x,
            y,
            facing_x: t.facing_x,
            bob_px,
            frame,
        })
    }

    pub fn prune_to(&mut self, live_max: usize) {
        if self.tracks.len() > live_max {
            let drop_n = self.tracks.len() - live_max;
            let keys: Vec<u64> = self.tracks.keys().take(drop_n).copied().collect();
            for k in keys {
                self.tracks.remove(&k);
            }
        }
    }
}
