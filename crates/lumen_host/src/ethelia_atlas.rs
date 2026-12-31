//! Pre-baked Ethelia presentation for existing Biosphere species.
//! This module does not link the offline Ethelia crate into Android.
use demiurge_core::biosphere::{Creature, SpeciesId};

#[derive(Clone, Copy)]
pub(crate) struct Frame {
    pub(crate) uv: [f32; 4],
    pub(crate) pivot: [f32; 2],
}

impl Frame {
    const fn new(x: f32, y: f32, px: f32, py: f32) -> Self {
        Self {
            uv: [x / 2048.0, y / 2048.0, (x + 40.0) / 2048.0, (y + 40.0) / 2048.0],
            pivot: [px / 40.0, py / 40.0],
        }
    }
}

mod frames {
    use super::Frame;
    include!("ethelia_atlas_frames.rs");
}

pub(crate) fn sprite(creature: &Creature, tile_px: f32) -> Option<(Frame, f32)> {
    let phase = usize::from(creature.anim_phase & 7);
    let phase = if tile_px < 30.0 { phase & !1 } else { phase };
    let moving = creature.vx.abs() + creature.vy.abs() > 0.025;
    let (frames, tiles) = match (creature.species, moving) {
        (SpeciesId::AetherWisp, false) => (&frames::AETHER_WISP_IDLE, 1.52),
        (SpeciesId::AetherWisp, true) => (&frames::AETHER_WISP_WALK, 1.52),
        (SpeciesId::CanopyStag, false) => (&frames::CANOPY_STAG_IDLE, 1.65),
        (SpeciesId::CanopyStag, true) => (&frames::CANOPY_STAG_WALK, 1.65),
        _ => return None,
    };
    Some((frames[phase], tiles))
}
