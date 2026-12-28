//! Asset Manifest & Provenance Ledger for DEMIURGE OPERATION APOTHEOSIS.
//!
//! Tracks every runtime texture atlas, audio synthesis bank, dimensions, GPU
//! memory budget, license, and Chimera-Foundry studio evaluation status.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssetEntry {
    pub id: &'static str,
    pub path_or_generator: &'static str,
    pub tex_selector: u8,
    pub width: u32,
    pub height: u32,
    pub bytes_rgba: usize,
    pub tile_family: &'static str,
    pub origin: &'static str,
    pub license: &'static str,
}

pub const RUNTIME_ASSET_MANIFEST: [AssetEntry; 4] = [
    AssetEntry {
        id: "terrain_atlas_v2",
        path_or_generator: "crates/lumen_host/src/terrain_atlas.rs",
        tex_selector: 1,
        width: 448,
        height: 420,
        bytes_rgba: 448 * 420 * 4,
        tile_family: "24x24+2px gutter (240 slots, 16 biomes + autotile/emissive)",
        origin: "Original DEMIURGE procedural synthesis (AESTHERA)",
        license: "Project original (all rights reserved / repo license)",
    },
    AssetEntry {
        id: "aesthera_sprite_atlas_v1",
        path_or_generator: "crates/lumen_host/src/aesthera_atlas.rs",
        tex_selector: 2,
        width: 2048,
        height: 2048,
        bytes_rgba: 2048 * 2048 * 4,
        tile_family: "32x32, 48x48, 64x64 multi-resolution sprites & wonders",
        origin: "Original DEMIURGE procedural synthesis (AESTHERA/MORPHOS)",
        license: "Project original (all rights reserved / repo license)",
    },
    AssetEntry {
        id: "sovereign_ui_atlas_v1",
        path_or_generator: "crates/lumen_host/src/sovereign_ui_atlas.rs",
        tex_selector: 3,
        width: 1024,
        height: 1024,
        bytes_rgba: 1024 * 1024 * 4,
        tile_family: "32x32 power icons, crisp bitmap font, celestial frames",
        origin: "Original DEMIURGE procedural synthesis (SOVEREIGN)",
        license: "Project original (all rights reserved / repo license)",
    },
    AssetEntry {
        id: "celestial_scene_atlas_v1",
        path_or_generator: "crates/lumen_host/src/celestial_atlas.rs",
        tex_selector: 4,
        width: 512,
        height: 512,
        bytes_rgba: 512 * 512 * 4,
        tile_family: "32x32 & 64x64 VFX decals, meteors, guardians, caustics",
        origin: "Original DEMIURGE procedural synthesis (CELESTIAL)",
        license: "Project original (all rights reserved / repo license)",
    },
];

pub fn total_gpu_atlas_bytes() -> usize {
    RUNTIME_ASSET_MANIFEST.iter().map(|e| e.bytes_rgba).sum()
}
