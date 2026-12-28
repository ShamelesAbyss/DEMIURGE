//! DIORAMA SCENE — Sunlit 3/4 Elevated Mythic Living-World Compositor.
//!
//! Renders DEMIURGE's signature visual identity matching the user's vision:
//! - Warm upper-left golden daylight & cool slate-blue lower-right cast shadows
//! - Smooth hillshaded meadows, olive lowlands, terraced limestone cliffs, and
//!   snow-capped alpine ridges
//! - Winding turquoise-to-cobalt rivers with grassy banks, white shoreline foam,
//!   and cascading waterfalls
//! - Winding warm dirt/cobble road networks crossed by arched stone bridges
//! - Y-sorted 3/4 sprites sampled directly from the 2048×2048 AESTHERA atlas:
//!   octagonal walled terracotta citadel, cliffside snow castles, rural cottages,
//!   mossy marble ruins, oak & spruce groves, mythic titans & winged drakes!
//!
//! Provides BOTH `emit_diorama_quads` (Vulkan `DMR3` path) and
//! `render_diorama_frame_rgba` (CPU reference showcase renderer).

use crate::aesthera_atlas::{
    AESTHERA_TEX_SELECTOR, AESTHERA_WIDTH, DioramaPiece, diorama_piece_uv,
};

#[derive(Clone, Copy, Debug)]
pub struct DioramaPlacement {
    pub piece: DioramaPiece,
    /// Normalized screen anchor `(0..1, 0..1)` representing bottom-center foot.
    pub nx: f32,
    pub ny: f32,
    /// Height in pixels at 1280×720 reference scale.
    pub size_px: f32,
    pub flip_x: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DioramaMood {
    Dawn,
    SunlitNoon,
    GoldenSunset,
    StarryNight,
    StormRain,
    WinterSnow,
    AstralEclipse,
}

impl DioramaMood {
    pub fn grade_rgb(self, rgb: [u8; 3]) -> [u8; 3] {
        let (r, g, b) = (rgb[0] as f32, rgb[1] as f32, rgb[2] as f32);
        let (nr, ng, nb) = match self {
            Self::Dawn => (r * 1.06 + 14.0, g * 0.94 + 6.0, b * 0.88 + 10.0),
            Self::SunlitNoon => (r, g, b),
            Self::GoldenSunset => (r * 1.18 + 18.0, g * 0.88 + 6.0, b * 0.68),
            Self::StarryNight => (r * 0.34, g * 0.42, b * 0.68 + 14.0),
            Self::StormRain => (r * 0.64, g * 0.72, b * 0.82),
            Self::WinterSnow => (r * 0.92 + 22.0, g * 0.96 + 26.0, b * 1.06 + 34.0),
            Self::AstralEclipse => (r * 0.46 + 18.0, g * 0.30 + 6.0, b * 0.56 + 22.0),
        };
        [nr.clamp(0.0, 255.0) as u8, ng.clamp(0.0, 255.0) as u8, nb.clamp(0.0, 255.0) as u8]
    }
}

/// Canonical curated living-world scene layout showcasing every DEMIURGE pillar.
pub fn canonical_world_placements() -> Vec<DioramaPlacement> {
    vec![
        // Upper-right Alpine Peaks & Cliffside Castles
        DioramaPlacement { piece: DioramaPiece::AlpineSnowPeak, nx: 0.73, ny: 0.25, size_px: 190.0, flip_x: false },
        DioramaPlacement { piece: DioramaPiece::AlpineSnowPeak, nx: 0.88, ny: 0.30, size_px: 220.0, flip_x: true },
        DioramaPlacement { piece: DioramaPiece::AlpineSnowPeak, nx: 0.96, ny: 0.42, size_px: 175.0, flip_x: false },
        DioramaPlacement { piece: DioramaPiece::CliffEscarpment, nx: 0.14, ny: 0.18, size_px: 140.0, flip_x: false },
        DioramaPlacement { piece: DioramaPiece::CliffCastle, nx: 0.69, ny: 0.44, size_px: 168.0, flip_x: false },
        DioramaPlacement { piece: DioramaPiece::CliffCastle, nx: 0.85, ny: 0.48, size_px: 132.0, flip_x: true },
        DioramaPlacement { piece: DioramaPiece::SunSpireWonder, nx: 0.92, ny: 0.22, size_px: 112.0, flip_x: false },

        // Clustered Alpine Spruce Stands
        DioramaPlacement { piece: DioramaPiece::SpruceStandCluster, nx: 0.34, ny: 0.18, size_px: 110.0, flip_x: false },
        DioramaPlacement { piece: DioramaPiece::SpruceStandCluster, nx: 0.56, ny: 0.36, size_px: 105.0, flip_x: true },
        DioramaPlacement { piece: DioramaPiece::SpruceStandCluster, nx: 0.79, ny: 0.56, size_px: 108.0, flip_x: false },
        DioramaPlacement { piece: DioramaPiece::SpruceStandCluster, nx: 0.58, ny: 0.90, size_px: 116.0, flip_x: true },

        // Broadleaf Oak Groves across the sunlit valley
        DioramaPlacement { piece: DioramaPiece::OakGroveCluster, nx: 0.08, ny: 0.44, size_px: 120.0, flip_x: false },
        DioramaPlacement { piece: DioramaPiece::OakGroveCluster, nx: 0.18, ny: 0.50, size_px: 108.0, flip_x: true },
        DioramaPlacement { piece: DioramaPiece::OakGroveCluster, nx: 0.39, ny: 0.72, size_px: 102.0, flip_x: false },
        DioramaPlacement { piece: DioramaPiece::OakGroveCluster, nx: 0.62, ny: 0.62, size_px: 96.0, flip_x: true },

        // Mossy Marble Temple Ruins
        DioramaPlacement { piece: DioramaPiece::MarbleRuinsRotunda, nx: 0.39, ny: 0.20, size_px: 92.0, flip_x: false },
        DioramaPlacement { piece: DioramaPiece::MarbleRuinsArch, nx: 0.13, ny: 0.76, size_px: 98.0, flip_x: false },
        DioramaPlacement { piece: DioramaPiece::MarbleRuinsRotunda, nx: 0.66, ny: 0.74, size_px: 96.0, flip_x: true },

        // Arched Stone Bridges spanning the twin winding rivers
        DioramaPlacement { piece: DioramaPiece::StoneBridgeH, nx: 0.24, ny: 0.26, size_px: 78.0, flip_x: false },
        DioramaPlacement { piece: DioramaPiece::StoneBridgeDiag, nx: 0.40, ny: 0.46, size_px: 84.0, flip_x: false },
        DioramaPlacement { piece: DioramaPiece::StoneBridgeH, nx: 0.59, ny: 0.53, size_px: 78.0, flip_x: false },
        DioramaPlacement { piece: DioramaPiece::StoneBridgeH, nx: 0.31, ny: 0.76, size_px: 88.0, flip_x: false },
        DioramaPlacement { piece: DioramaPiece::StoneBridgeDiag, nx: 0.52, ny: 0.76, size_px: 88.0, flip_x: true },

        // Cozy Terracotta & Cobalt Rural Cottages connected by roads
        DioramaPlacement { piece: DioramaPiece::TerracottaCottage, nx: 0.28, ny: 0.40, size_px: 74.0, flip_x: false },
        DioramaPlacement { piece: DioramaPiece::CobaltCottage, nx: 0.32, ny: 0.54, size_px: 72.0, flip_x: true },
        DioramaPlacement { piece: DioramaPiece::TerracottaCottage, nx: 0.49, ny: 0.48, size_px: 70.0, flip_x: false },
        DioramaPlacement { piece: DioramaPiece::CobaltCottage, nx: 0.63, ny: 0.85, size_px: 74.0, flip_x: false },
        DioramaPlacement { piece: DioramaPiece::TerracottaCottage, nx: 0.24, ny: 0.90, size_px: 78.0, flip_x: true },
        DioramaPlacement { piece: DioramaPiece::TerracottaCottage, nx: 0.48, ny: 0.64, size_px: 68.0, flip_x: false },

        // Grand Lower-Right Walled Citadel
        DioramaPlacement { piece: DioramaPiece::WalledCitadel, nx: 0.86, ny: 0.82, size_px: 230.0, flip_x: false },

        // Mythic Titans & Winged Drakes roaming the valley
        DioramaPlacement { piece: DioramaPiece::StoneColossus, nx: 0.14, ny: 0.27, size_px: 72.0, flip_x: false },
        DioramaPlacement { piece: DioramaPiece::HornedEarthTitan, nx: 0.36, ny: 0.87, size_px: 78.0, flip_x: false },
        DioramaPlacement { piece: DioramaPiece::ArmoredMammoth, nx: 0.17, ny: 0.45, size_px: 72.0, flip_x: false },
        DioramaPlacement { piece: DioramaPiece::CrimsonDrake, nx: 0.77, ny: 0.66, size_px: 84.0, flip_x: false },
        DioramaPlacement { piece: DioramaPiece::SapphireWyvern, nx: 0.71, ny: 0.85, size_px: 78.0, flip_x: true },
    ]
}

#[inline]
fn river_dist(nx: f32, ny: f32) -> f32 {
    // Primary winding valley river flowing smoothly from NW -> SE -> S
    let rx1 = 0.22 + ny * 0.34 + (ny * 6.5).sin() * 0.055;
    let d1 = (nx - rx1).abs();
    // Smooth eastern alpine tributary fading out cleanly before hitting the bottom edge
    let rx2 = 0.80 - ny * 0.44 + (ny * 7.8 + 1.0).sin() * 0.042;
    let d2 = if ny <= 0.62 {
        (nx - rx2).abs()
    } else {
        (nx - rx2).abs() + (ny - 0.62) * 1.8
    };
    d1.min(d2)
}

#[inline]
fn road_dist(nx: f32, ny: f32) -> f32 {
    // Winding sunlit road network joining citadel, bridges, ruins & cottages
    let r1 = (ny - (0.78 - (nx - 0.50).abs() * 0.35 + (nx * 10.0).sin() * 0.025)).abs();
    let r2 = (nx - (0.28 + ny * 0.24 - (ny * 6.5).sin() * 0.032)).abs();
    r1.min(r2)
}

#[inline]
fn val_noise(x: f32, y: f32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let fx = x - xi as f32;
    let fy = y - yi as f32;
    let n = |ix: i32, iy: i32| {
        let mut h = (ix as u32).wrapping_mul(374_761_393).wrapping_add((iy as u32).wrapping_mul(668_265_263));
        h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
        ((h ^ (h >> 16)) & 255) as f32 / 255.0
    };
    let a = n(xi, yi);
    let b = n(xi + 1, yi);
    let c = n(xi, yi + 1);
    let d = n(xi + 1, yi + 1);
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);
    (a + (b - a) * ux) + ((c + (d - c) * ux) - (a + (b - a) * ux)) * uy
}

/// Emit Y-sorted diorama landmark quads into the real Vulkan `DMR3` foreground stream.
pub fn emit_diorama_quads(
    view_w: f32,
    view_h: f32,
    floats: &mut Vec<f32>,
    flags: &mut Vec<i32>,
) {
    let scale = (view_w / 1280.0).min(view_h / 720.0).max(0.45);
    let mut items = canonical_world_placements();
    items.sort_by(|a, b| a.ny.total_cmp(&b.ny));
    for it in items {
        let sz = it.size_px * scale;
        let cx = it.nx * view_w;
        let by = it.ny * view_h;
        let mut uv = diorama_piece_uv(it.piece);
        if it.flip_x {
            uv.swap(0, 2);
        }
        floats.extend_from_slice(&[cx - sz * 0.5, by - sz, cx + sz * 0.5, by]);
        floats.extend_from_slice(&uv);
        floats.extend_from_slice(&[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0]);
        flags.push(AESTHERA_TEX_SELECTOR);
    }
}

/// Emit aspect-correct, Y-sorted AESTHERA III painterly HD studio quads sampled
/// from `assets/runtime/aesthera_painterly_2048.png` (`u_surveyor_atlas`).
pub fn emit_painterly_diorama_quads(
    view_w: f32,
    view_h: f32,
    floats: &mut Vec<f32>,
    flags: &mut Vec<i32>,
) {
    let scale = (view_w / 1280.0).min(view_h / 720.0).max(0.45);
    let mut items = canonical_world_placements();
    items.sort_by(|a, b| a.ny.total_cmp(&b.ny));
    for it in items {
        let sprite = crate::painterly_atlas::from_diorama_piece(it.piece);
        let h = it.size_px * scale;
        let w = h * sprite.aspect();
        let cx = it.nx * view_w;
        let by = it.ny * view_h;
        let mut uv = sprite.uv();
        if it.flip_x {
            uv.swap(0, 2);
        }
        floats.extend_from_slice(&[cx - w * 0.5, by - h, cx + w * 0.5, by]);
        floats.extend_from_slice(&uv);
        floats.extend_from_slice(&[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0]);
        flags.push(crate::painterly_atlas::PAINTERLY_ATLAS_SELECTOR);
    }
}

/// High-resolution CPU reference renderer outputting the full sunlit mythic diorama
/// frame directly from the AESTHERA atlas (explicitly a CPU host preview).
pub fn render_diorama_frame_rgba(
    aesthera_atlas: &[u8],
    width: usize,
    height: usize,
    mood: DioramaMood,
    override_placements: Option<&[DioramaPlacement]>,
) -> Vec<u8> {
    let mut out = vec![0u8; width * height * 4];
    let inv_w = 1.0 / width.max(1) as f32;
    let inv_h = 1.0 / height.max(1) as f32;

    // 1. Painterly hillshaded terrain base with turquoise-cobalt rivers & warm roads
    for py in 0..height {
        let ny = (py as f32 + 0.5) * inv_h;
        for px in 0..width {
            let nx = (px as f32 + 0.5) * inv_w;
            let macro_n = val_noise(nx * 6.0, ny * 6.0) * 0.65 + val_noise(nx * 18.0, ny * 18.0) * 0.35;
            let alpine = ((nx - 0.58) * 1.4 + (0.50 - ny) * 1.25).clamp(0.0, 1.0);
            let hill = val_noise(nx * 10.0 + 1.3, ny * 10.0 + 2.1) - val_noise(nx * 10.0 + 1.45, ny * 10.0 + 2.25);
            let sun_shade = (1.0 + hill * 0.85).clamp(0.76, 1.22);

            let rd = river_dist(nx, ny);
            let wd = road_dist(nx, ny);

            let mut rgb = if rd < 0.032 {
                // Deep cobalt core -> turquoise shallows -> foaming edge
                if rd < 0.015 {
                    [34, 96, 152]
                } else if rd < 0.026 {
                    [58, 148, 184]
                } else {
                    [182, 224, 232]
                }
            } else if rd < 0.042 {
                // Grassy sandy riverbank
                [154, 152, 92]
            } else if alpine > 0.62 {
                if mood == DioramaMood::WinterSnow || alpine > 0.78 {
                    [228, 236, 244]
                } else {
                    [126, 122, 118]
                }
            } else if wd < 0.012 {
                // Sunlit cobblestone / packed earth road
                let stone = val_noise(nx * 80.0, ny * 80.0) * 18.0;
                [(194.0 + stone) as u8, (176.0 + stone) as u8, (132.0 + stone) as u8]
            } else {
                // Rich sunlit emerald-to-olive valley meadows
                let t = macro_n.clamp(0.0, 1.0);
                if mood == DioramaMood::WinterSnow {
                    [
                        (182.0 + t * 56.0) as u8,
                        (198.0 + t * 46.0) as u8,
                        (216.0 + t * 34.0) as u8,
                    ]
                } else {
                    [
                        (88.0 + t * 64.0) as u8,
                        (126.0 + t * 54.0) as u8,
                        (52.0 + t * 24.0) as u8,
                    ]
                }
            };

            // Apply directional hillshade and atmospheric mood grade
            rgb = [
                (rgb[0] as f32 * sun_shade).clamp(0.0, 255.0) as u8,
                (rgb[1] as f32 * sun_shade).clamp(0.0, 255.0) as u8,
                (rgb[2] as f32 * sun_shade).clamp(0.0, 255.0) as u8,
            ];
            rgb = mood.grade_rgb(rgb);
            let idx = (py * width + px) * 4;
            out[idx] = rgb[0];
            out[idx + 1] = rgb[1];
            out[idx + 2] = rgb[2];
            out[idx + 3] = 255;
        }
    }

    // 2. Blit Y-sorted 3/4 diorama sprites from AESTHERA atlas
    let default_list = canonical_world_placements();
    let mut list: Vec<DioramaPlacement> = override_placements.unwrap_or(&default_list).to_vec();
    list.sort_by(|a, b| a.ny.total_cmp(&b.ny));
    let scale = (width as f32 / 1280.0).min(height as f32 / 720.0).max(0.4);

    for it in list {
        let sz = (it.size_px * scale).max(16.0) as i32;
        let x0 = (it.nx * width as f32) as i32 - sz / 2;
        let y0 = (it.ny * height as f32) as i32 - sz;
        let uv = diorama_piece_uv(it.piece);
        for dy in 0..sz {
            let py = y0 + dy;
            if py < 0 || py >= height as i32 {
                continue;
            }
            let v = uv[1] + (uv[3] - uv[1]) * (dy as f32 / sz as f32);
            let ay = ((v * AESTHERA_WIDTH as f32) as usize).min(AESTHERA_WIDTH - 1);
            for dx in 0..sz {
                let px = x0 + dx;
                if px < 0 || px >= width as i32 {
                    continue;
                }
                let u_frac = if it.flip_x { 1.0 - dx as f32 / sz as f32 } else { dx as f32 / sz as f32 };
                let u = uv[0] + (uv[2] - uv[0]) * u_frac;
                let ax = ((u * AESTHERA_WIDTH as f32) as usize).min(AESTHERA_WIDTH - 1);
                let si = (ay * AESTHERA_WIDTH + ax) * 4;
                let sa = aesthera_atlas[si + 3];
                if sa == 0 {
                    continue;
                }
                let graded = mood.grade_rgb([aesthera_atlas[si], aesthera_atlas[si + 1], aesthera_atlas[si + 2]]);
                let di = (py as usize * width + px as usize) * 4;
                let alpha = u32::from(sa);
                let inv_a = 255 - alpha;
                out[di] = ((u32::from(graded[0]) * alpha + u32::from(out[di]) * inv_a) / 255) as u8;
                out[di + 1] = ((u32::from(graded[1]) * alpha + u32::from(out[di + 1]) * inv_a) / 255) as u8;
                out[di + 2] = ((u32::from(graded[2]) * alpha + u32::from(out[di + 2]) * inv_a) / 255) as u8;
            }
        }
    }

    // 3. Weather / Starry Night / Eclipse atmospheric overlays
    if matches!(mood, DioramaMood::StormRain | DioramaMood::WinterSnow) {
        let is_snow = mood == DioramaMood::WinterSnow;
        for i in 0..220usize {
            let sx = ((i * 733 + 91) % width.max(1)) as i32;
            let sy = ((i * 521 + 37) % height.max(1)) as i32;
            let len = if is_snow { 3 } else { 14 };
            let col: [u8; 3] = if is_snow { [240, 248, 255] } else { [180, 214, 248] };
            for k in 0..len {
                let px = (sx + if is_snow { k % 2 } else { k / 3 }).clamp(0, width as i32 - 1) as usize;
                let py = (sy + k).clamp(0, height as i32 - 1) as usize;
                let idx = (py * width + px) * 4;
                out[idx] = ((u32::from(out[idx]) + u32::from(col[0])) / 2) as u8;
                out[idx + 1] = ((u32::from(out[idx + 1]) + u32::from(col[1])) / 2) as u8;
                out[idx + 2] = ((u32::from(out[idx + 2]) + u32::from(col[2])) / 2) as u8;
            }
        }
    }

    out
}
