//! OPERATION APOTHEOSIS — Visual Showcase Gallery Generator.
//!
//! Renders 10 genuine **CPU host-rendered preview** PNGs directly from
//! DEMIURGE's production `aesthera_atlas`, `diorama_scene`, `cosmogenesis`,
//! `celestial_atlas`, `sovereign_ui_atlas`, and `terrain_atlas` into
//! `docs/media/apotheosis/`. ZERO external crates; includes a minimal
//! RFC 1951 stored-block PNG writer (100% lossless, valid everywhere).

use std::fs;
use std::path::Path;

use demiurge_core::biosphere::SpeciesId;
use demiurge_core::cosmogenesis::{WorldArchetype, WorldGenSettings, WorldSizePreset, render_world_preview_rgba};
use demiurge_core::divinity::PowerCategory;
use demiurge_lumen_host::aesthera_atlas::{
    AESTHERA_BYTES, AESTHERA_WIDTH, DioramaPiece, build_aesthera_atlas, diorama_piece_uv, species_uv,
};
use demiurge_lumen_host::diorama_scene::{
    DioramaMood, DioramaPlacement, canonical_world_placements, render_diorama_frame_rgba,
};
use demiurge_lumen_host::sovereign_ui_atlas::{SOVEREIGN_UI_BYTES, SOVEREIGN_UI_WIDTH, build_sovereign_ui_atlas};
use demiurge_lumen_host::terrain_atlas::compose_terrain_atlas;

fn crc32(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in data {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = (c >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(c & 1));
        }
    }
    !c
}

fn adler32(data: &[u8]) -> u32 {
    let (mut s1, mut s2) = (1u32, 0u32);
    for &b in data {
        s1 = (s1 + u32::from(b)) % 65_521;
        s2 = (s2 + s1) % 65_521;
    }
    (s2 << 16) | s1
}

fn write_chunk(out: &mut Vec<u8>, tag: &[u8; 4], payload: &[u8]) {
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(tag);
    out.extend_from_slice(payload);
    let mut crc_in = Vec::with_capacity(4 + payload.len());
    crc_in.extend_from_slice(tag);
    crc_in.extend_from_slice(payload);
    out.extend_from_slice(&crc32(&crc_in).to_be_bytes());
}

fn write_png(path: &Path, width: usize, height: usize, rgba: &[u8]) {
    assert_eq!(rgba.len(), width * height * 4);
    let mut raw = Vec::with_capacity((width * 4 + 1) * height);
    for y in 0..height {
        raw.push(0); // filter type None
        let start = y * width * 4;
        raw.extend_from_slice(&rgba[start..start + width * 4]);
    }
    // Uncompressed zlib stream (stored DEFLATE blocks)
    let mut z = Vec::with_capacity(raw.len() + 64 + (raw.len() / 65535 + 1) * 5);
    z.extend_from_slice(&[0x78, 0x01]);
    let mut off = 0usize;
    while off < raw.len() {
        let len = (raw.len() - off).min(65_535);
        let is_final = u8::from(off + len >= raw.len());
        z.push(is_final);
        z.extend_from_slice(&(len as u16).to_le_bytes());
        z.extend_from_slice(&(!(len as u16)).to_le_bytes());
        z.extend_from_slice(&raw[off..off + len]);
        off += len;
    }
    z.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut png = Vec::with_capacity(z.len() + 128);
    png.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&(width as u32).to_be_bytes());
    ihdr.extend_from_slice(&(height as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    write_chunk(&mut png, b"IHDR", &ihdr);
    write_chunk(&mut png, b"IDAT", &z);
    write_chunk(&mut png, b"IEND", &[]);
    fs::write(path, png).expect("write png");
    println!("  wrote {} ({}x{})", path.display(), width, height);
}

fn blit_atlas_scaled(
    dst: &mut [u8], dst_w: usize, dst_h: usize,
    atlas: &[u8], atlas_w: usize, uv: [f32; 4],
    dx: usize, dy: usize, dw: usize, dh: usize,
) {
    for py in 0..dh {
        if dy + py >= dst_h { break; }
        let v = uv[1] + (uv[3] - uv[1]) * (py as f32 / dh as f32);
        let ay = ((v * atlas_w as f32) as usize).min(atlas_w - 1);
        for px in 0..dw {
            if dx + px >= dst_w { break; }
            let u = uv[0] + (uv[2] - uv[0]) * (px as f32 / dw as f32);
            let ax = ((u * atlas_w as f32) as usize).min(atlas_w - 1);
            let si = (ay * atlas_w + ax) * 4;
            let sa = atlas[si + 3];
            if sa == 0 { continue; }
            let di = ((dy + py) * dst_w + (dx + px)) * 4;
            let a = u32::from(sa);
            let ia = 255 - a;
            dst[di] = ((u32::from(atlas[si]) * a + u32::from(dst[di]) * ia) / 255) as u8;
            dst[di + 1] = ((u32::from(atlas[si + 1]) * a + u32::from(dst[di + 1]) * ia) / 255) as u8;
            dst[di + 2] = ((u32::from(atlas[si + 2]) * a + u32::from(dst[di + 2]) * ia) / 255) as u8;
            dst[di + 3] = 255;
        }
    }
}

fn fill_bg(w: usize, h: usize, rgb: [u8; 3]) -> Vec<u8> {
    let mut out = vec![0u8; w * h * 4];
    for px in out.chunks_exact_mut(4) {
        px[0] = rgb[0];
        px[1] = rgb[1];
        px[2] = rgb[2];
        px[3] = 255;
    }
    out
}

fn blit_sub(dst: &mut [u8], dst_w: usize, src: &[u8], src_w: usize, src_h: usize, ox: usize, oy: usize) {
    for y in 0..src_h {
        let s = y * src_w * 4;
        let d = ((oy + y) * dst_w + ox) * 4;
        dst[d..d + src_w * 4].copy_from_slice(&src[s..s + src_w * 4]);
    }
}

fn main() {
    let dir = Path::new("docs/media/apotheosis");
    fs::create_dir_all(dir).expect("mkdir");
    println!("Rendering Operation Apotheosis visual proof gallery (CPU host-rendered previews)...");

    let mut aesthera = vec![0u8; AESTHERA_BYTES];
    assert!(build_aesthera_atlas(&mut aesthera));
    let mut ui_atlas = vec![0u8; SOVEREIGN_UI_BYTES];
    assert!(build_sovereign_ui_atlas(&mut ui_atlas));
    let mut legacy_terrain = vec![0u8; 448 * 420 * 4];
    assert!(compose_terrain_atlas(&mut legacy_terrain));

    // 00. Hero Living-World Diorama Showcase (1280x720)
    let hero = render_diorama_frame_rgba(&aesthera, 1280, 720, DioramaMood::SunlitNoon, None);
    write_png(&dir.join("00_demiurge_diorama_showcase.png"), 1280, 720, &hero);

    // 01. Before (Pantheon tile atlas) vs After (Apotheosis Diorama) comparison (1024x384)
    let mut cmp = fill_bg(1024, 384, [18, 24, 34]);
    let after_half = render_diorama_frame_rgba(&aesthera, 504, 368, DioramaMood::SunlitNoon, None);
    blit_sub(&mut cmp, 1024, &after_half, 504, 368, 512, 8);
    // Left half: sample legacy 24x24 tiled biomes
    for ty in 0..15 {
        for tx in 0..21 {
            let slot = [32usize, 33, 34, 35, 36, 37, 38, 39][(tx / 3 + ty / 5) % 8];
            let sx = (slot % 16) * 28 + 2;
            let sy = (slot / 16) * 28 + 2;
            for py in 0..24 {
                for px in 0..24 {
                    let si = ((sy + py) * 448 + (sx + px)) * 4;
                    let di = ((8 + ty * 24 + py) * 1024 + (8 + tx * 24 + px)) * 4;
                    cmp[di..di + 4].copy_from_slice(&legacy_terrain[si..si + 4]);
                }
            }
        }
    }
    write_png(&dir.join("01_terrain_biomes_comparison.png"), 1024, 384, &cmp);

    // 02. Close-up architectural landmarks sheet (1024x512)
    let mut arch = fill_bg(1024, 512, [28, 38, 48]);
    let pieces = [
        DioramaPiece::WalledCitadel, DioramaPiece::CliffCastle,
        DioramaPiece::SunSpireWonder, DioramaPiece::GrandArchiveWonder,
        DioramaPiece::TerracottaCottage, DioramaPiece::CobaltCottage,
        DioramaPiece::StoneBridgeH, DioramaPiece::MarbleRuinsRotunda,
    ];
    for (i, &p) in pieces.iter().enumerate() {
        let cx = (i % 4) * 248 + 24;
        let cy = (i / 4) * 248 + 20;
        blit_atlas_scaled(&mut arch, 1024, 512, &aesthera, AESTHERA_WIDTH, diorama_piece_uv(p), cx, cy, 200, 200);
    }
    write_png(&dir.join("02_closeup_citadel_castle_ruins.png"), 1024, 512, &arch);

    // 03. Mythic Titans, Drakes & 16 BIOSPHERE Species sheet (1024x512)
    let mut fauna = fill_bg(1024, 512, [24, 32, 42]);
    let titans = [
        DioramaPiece::StoneColossus, DioramaPiece::HornedEarthTitan,
        DioramaPiece::CrimsonDrake, DioramaPiece::SapphireWyvern, DioramaPiece::ArmoredMammoth,
    ];
    for (i, &t) in titans.iter().enumerate() {
        blit_atlas_scaled(&mut fauna, 1024, 512, &aesthera, AESTHERA_WIDTH, diorama_piece_uv(t), 32 + i * 192, 24, 168, 168);
    }
    for (i, &sp) in SpeciesId::ALL.iter().enumerate() {
        let fx = (i % 8) * 120 + 40;
        let fy = 240 + (i / 8) * 120;
        blit_atlas_scaled(&mut fauna, 1024, 512, &aesthera, AESTHERA_WIDTH, species_uv(sp, 0, false), fx, fy, 96, 96);
    }
    write_png(&dir.join("03_morphos_animation_and_beasts.png"), 1024, 512, &fauna);

    // 04. Settlement Progression (4 stages side-by-side)
    let mut prog = fill_bg(1024, 320, [34, 48, 42]);
    let stages = [
        vec![DioramaPlacement { piece: DioramaPiece::TerracottaCottage, nx: 0.5, ny: 0.72, size_px: 190.0, flip_x: false }],
        vec![DioramaPlacement { piece: DioramaPiece::TerracottaCottage, nx: 0.35, ny: 0.65, size_px: 150.0, flip_x: false }, DioramaPlacement { piece: DioramaPiece::CobaltCottage, nx: 0.68, ny: 0.72, size_px: 155.0, flip_x: true }],
        vec![DioramaPlacement { piece: DioramaPiece::CliffCastle, nx: 0.5, ny: 0.78, size_px: 230.0, flip_x: false }],
        vec![DioramaPlacement { piece: DioramaPiece::WalledCitadel, nx: 0.5, ny: 0.80, size_px: 250.0, flip_x: false }],
    ];
    for (i, list) in stages.iter().enumerate() {
        let panel = render_diorama_frame_rgba(&aesthera, 248, 304, DioramaMood::SunlitNoon, Some(list));
        blit_sub(&mut prog, 1024, &panel, 248, 304, 8 + i * 252, 8);
    }
    write_png(&dir.join("04_settlement_progression.png"), 1024, 320, &prog);

    // 05. Day / Sunset / Night / Dawn Mood Quad (1280x720)
    let mut moods = fill_bg(1280, 720, [10, 12, 18]);
    for (i, &m) in [DioramaMood::Dawn, DioramaMood::SunlitNoon, DioramaMood::GoldenSunset, DioramaMood::StarryNight].iter().enumerate() {
        let p = render_diorama_frame_rgba(&aesthera, 632, 352, m, None);
        blit_sub(&mut moods, 1280, &p, 632, 352, 4 + (i % 2) * 640, 4 + (i / 2) * 360);
    }
    write_png(&dir.join("05_day_sunset_night_lumen.png"), 1280, 720, &moods);

    // 06. Dynamic Weather & Winter (1280x360)
    let mut weather = fill_bg(1280, 360, [12, 16, 22]);
    let rain = render_diorama_frame_rgba(&aesthera, 632, 352, DioramaMood::StormRain, None);
    let snow = render_diorama_frame_rgba(&aesthera, 632, 352, DioramaMood::WinterSnow, None);
    blit_sub(&mut weather, 1280, &rain, 632, 352, 4, 4);
    blit_sub(&mut weather, 1280, &snow, 632, 352, 644, 4);
    write_png(&dir.join("06_dynamic_weather_and_cataclysm.png"), 1280, 360, &weather);

    // 07. Mythological Eclipse Showcase (1280x720)
    let ecl = render_diorama_frame_rgba(&aesthera, 1280, 720, DioramaMood::AstralEclipse, Some(&canonical_world_placements()));
    write_png(&dir.join("07_mythological_powers.png"), 1280, 720, &ecl);

    // 08. Cosmogenesis World Maps (4 archetypes, 512x512)
    let mut maps = fill_bg(512, 512, [12, 16, 24]);
    for (i, &arch) in [WorldArchetype::Continents, WorldArchetype::Archipelago, WorldArchetype::InlandSea, WorldArchetype::VolcanicRift].iter().enumerate() {
        let s = WorldGenSettings { seed: 4507 + i as u64 * 17, size: WorldSizePreset::Medium, archetype: arch, ..WorldGenSettings::default() };
        let preview = render_world_preview_rgba(&s, 248, 248);
        blit_sub(&mut maps, 512, &preview, 248, 248, 4 + (i % 2) * 256, 4 + (i / 2) * 256);
    }
    write_png(&dir.join("08_cosmogenesis_world_maps.png"), 512, 512, &maps);

    // 09. Sovereign UI Icon Library & Categories (1024x256)
    let mut ui_show = fill_bg(1024, 256, [14, 19, 30]);
    for idx in 0..48usize {
        let x = (idx % 32) * 32;
        let y = (idx / 32) * 32;
        let inv = 1.0 / SOVEREIGN_UI_WIDTH as f32;
        blit_atlas_scaled(&mut ui_show, 1024, 256, &ui_atlas, SOVEREIGN_UI_WIDTH,
            [x as f32 * inv, y as f32 * inv, (x + 32) as f32 * inv, (y + 32) as f32 * inv],
            (idx % 16) * 60 + 36, 20 + (idx / 16) * 58, 48, 48);
    }
    for (i, _) in PowerCategory::ALL.iter().enumerate() {
        let inv = 1.0 / SOVEREIGN_UI_WIDTH as f32;
        blit_atlas_scaled(&mut ui_show, 1024, 256, &ui_atlas, SOVEREIGN_UI_WIDTH,
            [(i * 32) as f32 * inv, 128.0 * inv, ((i + 1) * 32) as f32 * inv, 160.0 * inv],
            320 + i * 76, 198, 48, 48);
    }
    write_png(&dir.join("09_sovereign_ui_and_neural_observatory.png"), 1024, 256, &ui_show);
    println!("Gallery complete.");
}
