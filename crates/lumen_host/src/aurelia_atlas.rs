//! AURELIA — Original procedural 512×512 civilization atlas (`u_surveyor_atlas`, selector 2).
//!
//! Layout: 16×16 grid of 32×32 cells (28×28 interior + 2 px nearest-edge extruded gutter).
//! Zero external art assets. All buildings, variants, crops, stockpiles, banners, and
//! inhabitants across all 11 occupations × 9 animation states are synthesized purely in Rust.

use demiurge_core::civilization::{
    architekton::{BuildingKind, BuildingStage},
    hominis::{CitizenAnimState, Occupation},
    polis::ResourceKind,
};

pub const CIV_ATLAS_WIDTH: usize = 512;
pub const CIV_ATLAS_HEIGHT: usize = 512;
pub const CIV_COLS: usize = 16;
pub const CIV_STRIDE: usize = 32;
pub const CIV_TILE: usize = 28;
pub const CIV_PADDING: usize = 2;
pub const CIV_ATLAS_BYTES: usize = CIV_ATLAS_WIDTH * CIV_ATLAS_HEIGHT * 4;
pub const CIV_TEX_SELECTOR: i32 = 2;

const BUILDING_COMPLETE_BASE: usize = 0;   // 0..=16
const BUILDING_DAMAGED_BASE: usize = 17;   // 17..=33
const BUILDING_ABANDONED_BASE: usize = 34; // 34..=50
const STAGE_FOUNDATION_ID: usize = 51;
const STAGE_FRAMING_ID: usize = 52;
const FARM_STAGE_BASE: usize = 53;         // 53..=55 (growth 1..=3)
const STOCKPILE_BASE: usize = 56;          // 56..=60 (wood, stone, ore, food, goods)
const BANNER_BASE: usize = 61;             // 61..=64 (4 emblem silhouettes)
const CITIZEN_BASE: usize = 65;            // 65..=163 (11 occupations × 9 anim states)

type Rgba = [u8; 4];
type Sprite = [[Rgba; CIV_TILE]; CIV_TILE];
const EMPTY: Rgba = [0, 0, 0, 0];

const fn rgb(r: u8, g: u8, b: u8) -> Rgba { [r, g, b, 255] }

fn shift(c: Rgba, d: i16) -> Rgba {
    if c[3] == 0 { return c; }
    [
        (i16::from(c[0]) + d).clamp(0, 255) as u8,
        (i16::from(c[1]) + d).clamp(0, 255) as u8,
        (i16::from(c[2]) + d).clamp(0, 255) as u8,
        c[3],
    ]
}

fn rect(s: &mut Sprite, x0: i32, y0: i32, x1: i32, y1: i32, c: Rgba) {
    let lx = x0.max(0) as usize;
    let rx = x1.min(CIV_TILE as i32) as usize;
    let ty = y0.max(0) as usize;
    let by = y1.min(CIV_TILE as i32) as usize;
    for row in &mut s[ty..by] {
        for px in &mut row[lx..rx] {
            *px = c;
        }
    }
}

fn put(s: &mut Sprite, x: i32, y: i32, c: Rgba) {
    if (0..CIV_TILE as i32).contains(&x) && (0..CIV_TILE as i32).contains(&y) {
        s[y as usize][x as usize] = c;
    }
}

fn grain(x: usize, y: usize, seed: usize) -> i16 {
    (((x * 37 + y * 53 + x * y * 7 + seed * 19) % 15) as i16) - 7
}

pub const fn building_slot_id(kind: BuildingKind, stage: BuildingStage, crop_growth: u8) -> usize {
    if matches!(stage, BuildingStage::Foundation) {
        return STAGE_FOUNDATION_ID;
    }
    if matches!(stage, BuildingStage::Framing) {
        return STAGE_FRAMING_ID;
    }
    if matches!(kind, BuildingKind::Farm) && matches!(stage, BuildingStage::Complete) && crop_growth >= 1 {
        let g = if crop_growth > 3 { 3 } else { crop_growth } as usize;
        return FARM_STAGE_BASE + (g - 1);
    }
    let base = match stage {
        BuildingStage::Damaged => BUILDING_DAMAGED_BASE,
        BuildingStage::Abandoned => BUILDING_ABANDONED_BASE,
        _ => BUILDING_COMPLETE_BASE,
    };
    base + kind as usize
}

pub const fn stockpile_slot_id(kind: ResourceKind) -> usize {
    match kind {
        ResourceKind::Wood => STOCKPILE_BASE,
        ResourceKind::Stone => STOCKPILE_BASE + 1,
        ResourceKind::Ore => STOCKPILE_BASE + 2,
        ResourceKind::Food => STOCKPILE_BASE + 3,
        _ => STOCKPILE_BASE + 4,
    }
}

pub const fn banner_slot_id(emblem: u8) -> usize {
    BANNER_BASE + (emblem as usize % 4)
}

pub const fn citizen_slot_id(occ: Occupation, anim: CitizenAnimState) -> usize {
    CITIZEN_BASE + (occ as usize) * 9 + (anim as usize)
}

pub fn slot_uv(slot: usize, flip_x: bool) -> [f32; 4] {
    let ox = (slot % CIV_COLS) * CIV_STRIDE + CIV_PADDING;
    let oy = (slot / CIV_COLS) * CIV_STRIDE + CIV_PADDING;
    let u0 = ox as f32 / CIV_ATLAS_WIDTH as f32;
    let u1 = (ox + CIV_TILE) as f32 / CIV_ATLAS_WIDTH as f32;
    let v0 = oy as f32 / CIV_ATLAS_HEIGHT as f32;
    let v1 = (oy + CIV_TILE) as f32 / CIV_ATLAS_HEIGHT as f32;
    if flip_x { [u1, v0, u0, v1] } else { [u0, v0, u1, v1] }
}

fn fill_timber_wall(s: &mut Sprite, x0: usize, y0: usize, x1: usize, y1: usize, base: Rgba, shade: Rgba) {
    for y in y0..y1 {
        for x in x0..x1 {
            let plank = if y % 3 == 0 { -16 } else if y % 3 == 1 { 6 } else { 0 };
            let col = if x == x0 || x + 1 == x1 || y + 1 == y1 {
                rgb(46, 34, 28)
            } else if x >= (x0 + x1) * 2 / 3 {
                shift(shade, plank + grain(x, y, 3))
            } else {
                shift(base, plank + grain(x, y, 7))
            };
            s[y][x] = col;
        }
    }
}

fn fill_stone_wall(s: &mut Sprite, x0: usize, y0: usize, x1: usize, y1: usize, lit: Rgba, dark: Rgba) {
    for y in y0..y1 {
        for x in x0..x1 {
            let mortar = y % 4 == 0 || ((x + (y / 4) * 3) % 5 == 0);
            let col = if x == x0 || x + 1 == x1 || y + 1 == y1 {
                rgb(42, 46, 52)
            } else if mortar {
                shift(dark, -18)
            } else if x >= (x0 + x1) * 2 / 3 {
                shift(dark, grain(x, y, 11))
            } else {
                shift(lit, grain(x, y, 13))
            };
            s[y][x] = col;
        }
    }
}

fn draw_window(s: &mut Sprite, x: usize, y: usize, w: usize, h: usize, lit: bool) {
    let frame = rgb(58, 42, 34);
    let pane = if lit { rgb(252, 204, 108) } else { rgb(38, 44, 54) };
    let core = if lit { rgb(255, 236, 174) } else { rgb(52, 58, 68) };
    rect(s, x as i32 - 1, y as i32 - 1, (x + w + 1) as i32, (y + h + 1) as i32, frame);
    rect(s, x as i32, y as i32, (x + w) as i32, (y + h) as i32, pane);
    if w >= 2 && h >= 2 {
        put(s, x as i32, y as i32, core);
    }
}

fn draw_door(s: &mut Sprite, x: usize, y: usize, w: usize, h: usize) {
    rect(s, x as i32, y as i32, (x + w) as i32, (y + h) as i32, rgb(62, 40, 28));
    rect(s, (x + 1) as i32, (y + 1) as i32, (x + w - 1) as i32, (y + h) as i32, rgb(92, 58, 38));
    if w >= 3 && h >= 3 {
        put(s, (x + w - 2) as i32, (y + h / 2) as i32, rgb(224, 184, 96));
    }
}

fn draw_pitched_roof(s: &mut Sprite, peak_y: usize, base_y: usize, center_x: usize, half_w: usize, lit: Rgba, dark: Rgba) {
    let height = (base_y - peak_y).max(1);
    for y in peak_y..=base_y {
        let frac = y - peak_y;
        let span = (half_w * frac / height).max(1);
        let x0 = center_x.saturating_sub(span);
        let x1 = (center_x + span + 1).min(CIV_TILE);
        for x in x0..x1 {
            let edge = x == x0 || x + 1 == x1 || y == base_y;
            let shingle = if y % 2 == 0 { -8 } else { 4 };
            s[y][x] = if edge {
                shift(dark, -24)
            } else if x <= center_x {
                shift(lit, shingle + grain(x, y, 21))
            } else {
                shift(dark, shingle + grain(x, y, 23))
            };
        }
    }
}

fn build_sprite(kind: BuildingKind, crop_growth: u8) -> Sprite {
    let mut s = [[EMPTY; CIV_TILE]; CIV_TILE];
    match kind {
        BuildingKind::Tent => {
            for y in 7..25 {
                let rise = y - 7;
                let lx = 13 - rise * 9 / 17;
                let rx = 14 + rise * 9 / 17;
                for x in lx..=rx {
                    let fold = if (x + rise / 3) % 4 == 0 { -12 } else { 0 };
                    s[y][x] = if y == 24 || x == lx || x == rx {
                        rgb(58, 40, 32)
                    } else if y >= 16 && (12..=15).contains(&x) {
                        rgb(38, 30, 28)
                    } else if x < 14 {
                        shift(rgb(218, 174, 112), fold + grain(x, y, 1))
                    } else {
                        shift(rgb(154, 96, 62), fold + grain(x, y, 2))
                    };
                }
            }
            put(&mut s, 13, 5, rgb(92, 62, 42));
            put(&mut s, 13, 6, rgb(186, 138, 82));
            put(&mut s, 3, 24, rgb(118, 88, 56));
            put(&mut s, 24, 24, rgb(118, 88, 56));
        }
        BuildingKind::Campfire => {
            // Ash pit + chunky cobble stone ring
            rect(&mut s, 9, 19, 19, 25, rgb(64, 56, 52));
            for (x, y) in [
                (8,21),(8,22),(9,23),(10,24),(11,24),(12,25),(13,25),(14,25),(15,25),
                (16,24),(17,24),(18,23),(19,22),(19,21),(18,19),(17,18),(10,18),(9,19),
                (12,18),(13,18),(14,18),(15,18),(9,20),(18,20),
            ] {
                put(&mut s, x, y, shift(rgb(122, 118, 110), grain(x as usize, y as usize, 5)));
            }
            // Crossed firewood logs & ember bed
            rect(&mut s, 10, 21, 18, 24, rgb(108, 66, 38));
            rect(&mut s, 11, 20, 17, 23, rgb(146, 94, 52));
            rect(&mut s, 11, 22, 17, 24, rgb(198, 72, 26));
            // Layered animated-style flame silhouette
            for (x, y, c) in [
                (11,19,rgb(212,72,28)),(12,19,rgb(232,96,34)),(13,19,rgb(246,126,42)),
                (14,19,rgb(246,126,42)),(15,19,rgb(232,96,34)),(16,19,rgb(212,72,28)),
                (12,18,rgb(244,122,38)),(13,18,rgb(252,168,58)),(14,18,rgb(252,158,52)),(15,18,rgb(240,116,36)),
                (12,17,rgb(236,112,38)),(13,17,rgb(255,216,116)),(14,17,rgb(255,204,96)),
                (13,16,rgb(255,246,188)),(14,16,rgb(255,212,102)),
                (13,15,rgb(255,196,84)),(14,15,rgb(242,138,48)),
                (13,14,rgb(224,102,38)),(15,13,rgb(255,214,110)),(12,14,rgb(250,152,58)),
            ] { put(&mut s, x, y, c); }
        }
        BuildingKind::PrimitiveHut => {
            fill_timber_wall(&mut s, 6, 14, 22, 25, rgb(172, 126, 78), rgb(118, 82, 52));
            draw_pitched_roof(&mut s, 6, 14, 14, 10, rgb(188, 158, 82), rgb(134, 104, 52));
            draw_door(&mut s, 11, 18, 5, 7);
            draw_window(&mut s, 17, 17, 3, 3, true);
        }
        BuildingKind::TimberHouse => {
            rect(&mut s, 4, 23, 24, 25, rgb(92, 88, 82));
            fill_timber_wall(&mut s, 5, 13, 23, 24, rgb(182, 132, 84), rgb(120, 82, 54));
            draw_pitched_roof(&mut s, 4, 13, 14, 11, rgb(96, 138, 84), rgb(52, 86, 62));
            // Stone chimney
            rect(&mut s, 18, 3, 21, 9, rgb(136, 128, 118));
            rect(&mut s, 17, 2, 22, 4, rgb(96, 92, 86));
            draw_door(&mut s, 9, 17, 5, 7);
            draw_window(&mut s, 16, 16, 4, 3, true);
            draw_window(&mut s, 6, 16, 2, 3, true);
        }
        BuildingKind::StoneHouse => {
            rect(&mut s, 3, 23, 25, 25, rgb(76, 78, 84));
            fill_stone_wall(&mut s, 4, 12, 24, 24, rgb(174, 178, 182), rgb(112, 118, 126));
            draw_pitched_roof(&mut s, 3, 12, 14, 12, rgb(104, 138, 162), rgb(58, 84, 108));
            rect(&mut s, 18, 2, 22, 9, rgb(118, 118, 124));
            draw_door(&mut s, 11, 17, 5, 7);
            draw_window(&mut s, 6, 15, 3, 4, true);
            draw_window(&mut s, 18, 15, 3, 4, true);
        }
        BuildingKind::Farm => {
            // Tilled soil bed with wooden fence edge
            rect(&mut s, 2, 6, 26, 25, rgb(88, 62, 42));
            for y in (8..24).step_by(3) {
                rect(&mut s, 3, y, 25, y + 1, rgb(64, 44, 30));
                rect(&mut s, 3, y + 1, 25, y + 2, rgb(116, 82, 54));
                if crop_growth >= 1 {
                    let c = match crop_growth {
                        1 => rgb(96, 166, 74),
                        2 => rgb(194, 196, 82),
                        _ => rgb(238, 196, 76),
                    };
                    for x in (4..24).step_by(3) {
                        put(&mut s, x, y, c);
                        if crop_growth >= 2 { put(&mut s, x + 1, y - 1, shift(c, 16)); }
                        if crop_growth >= 3 { put(&mut s, x, y - 1, rgb(252, 224, 118)); }
                    }
                }
            }
            // Fence corners
            for (x, y) in [(2,6),(25,6),(2,24),(25,24),(13,6),(13,24)] {
                put(&mut s, x, y, rgb(146, 108, 68));
            }
        }
        BuildingKind::Granary => {
            // Raised timber stilts + cylindrical silo body + domed thatch cap
            rect(&mut s, 6, 22, 8, 25, rgb(92, 62, 38));
            rect(&mut s, 20, 22, 22, 25, rgb(92, 62, 38));
            fill_timber_wall(&mut s, 6, 11, 22, 23, rgb(202, 162, 98), rgb(146, 108, 62));
            draw_pitched_roof(&mut s, 3, 11, 14, 10, rgb(214, 174, 88), rgb(156, 118, 48));
            // Grain bands
            rect(&mut s, 6, 15, 22, 16, rgb(104, 72, 42));
            rect(&mut s, 6, 19, 22, 20, rgb(104, 72, 42));
            draw_door(&mut s, 12, 17, 4, 5);
        }
        BuildingKind::Warehouse => {
            rect(&mut s, 2, 23, 26, 25, rgb(76, 72, 66));
            fill_timber_wall(&mut s, 3, 11, 25, 24, rgb(164, 118, 76), rgb(108, 74, 48));
            draw_pitched_roof(&mut s, 5, 11, 14, 12, rgb(124, 96, 74), rgb(78, 56, 44));
            // Wide cargo double-door
            rect(&mut s, 9, 15, 19, 24, rgb(54, 36, 26));
            rect(&mut s, 10, 16, 13, 24, rgb(122, 84, 52));
            rect(&mut s, 15, 16, 18, 24, rgb(108, 74, 46));
            // Stacked crates beside door
            rect(&mut s, 4, 20, 8, 24, rgb(198, 152, 92));
            rect(&mut s, 20, 20, 24, 24, rgb(172, 132, 82));
        }
        BuildingKind::Workshop => {
            rect(&mut s, 3, 23, 25, 25, rgb(84, 78, 74));
            fill_stone_wall(&mut s, 4, 13, 16, 24, rgb(156, 152, 148), rgb(104, 102, 100));
            fill_timber_wall(&mut s, 16, 13, 24, 24, rgb(172, 122, 78), rgb(118, 82, 52));
            draw_pitched_roof(&mut s, 6, 13, 14, 11, rgb(146, 86, 62), rgb(96, 52, 40));
            // Forge chimney & glowing forge hearth
            rect(&mut s, 5, 3, 9, 11, rgb(92, 86, 82));
            rect(&mut s, 6, 18, 12, 23, rgb(246, 142, 48));
            rect(&mut s, 7, 19, 11, 22, rgb(255, 218, 118));
            draw_window(&mut s, 18, 16, 4, 3, true);
        }
        BuildingKind::Market => {
            // Striped awning stalls + merchant crates
            for x in 3..25 {
                let stripe = if ((x - 3) / 3) % 2 == 0 {
                    rgb(208, 78, 62)
                } else {
                    rgb(242, 224, 184)
                };
                rect(&mut s, x as i32, 8, (x + 1) as i32, 13, stripe);
                put(&mut s, x as i32, 13, shift(stripe, -36));
            }
            // Posts
            rect(&mut s, 4, 13, 6, 25, rgb(96, 66, 40));
            rect(&mut s, 22, 13, 24, 25, rgb(96, 66, 40));
            rect(&mut s, 13, 13, 15, 25, rgb(96, 66, 40));
            // Counter & colorful goods
            rect(&mut s, 5, 19, 23, 24, rgb(148, 106, 66));
            rect(&mut s, 6, 16, 10, 19, rgb(232, 188, 78));
            rect(&mut s, 11, 16, 14, 19, rgb(116, 184, 96));
            rect(&mut s, 17, 16, 21, 19, rgb(198, 118, 86));
        }
        BuildingKind::Road => {
            // Winding flagstone path
            for y in 9..19 {
                for x in 1..27 {
                    let stone = ((x * 5 + y * 9) % 13) < 10;
                    if stone {
                        s[y][x] = shift(rgb(154, 142, 122), grain(x, y, 31));
                    } else {
                        s[y][x] = rgb(104, 88, 68);
                    }
                }
            }
            rect(&mut s, 1, 8, 27, 9, rgb(96, 84, 66));
            rect(&mut s, 1, 19, 27, 20, rgb(96, 84, 66));
        }
        BuildingKind::Bridge => {
            // Arched timber & stone span with handrails
            rect(&mut s, 0, 11, 28, 20, rgb(156, 114, 72));
            for x in (0..28).step_by(3) {
                rect(&mut s, x, 11, x + 1, 20, rgb(102, 70, 44));
                rect(&mut s, x, 8, x + 2, 12, rgb(118, 82, 50));
                rect(&mut s, x, 19, x + 2, 23, rgb(118, 82, 50));
            }
            rect(&mut s, 0, 9, 28, 10, rgb(194, 148, 96));
            rect(&mut s, 0, 20, 28, 21, rgb(194, 148, 96));
            // Support piers
            rect(&mut s, 5, 21, 9, 27, rgb(96, 98, 102));
            rect(&mut s, 19, 21, 23, 27, rgb(96, 98, 102));
        }
        BuildingKind::Dock => {
            // Wooden pier planking extending over pilings
            rect(&mut s, 2, 10, 26, 20, rgb(146, 108, 68));
            for x in (2..26).step_by(3) {
                rect(&mut s, x, 10, x + 1, 20, rgb(92, 64, 38));
            }
            for (x, y) in [(3,19),(9,19),(18,19),(24,19)] {
                rect(&mut s, x, y, x + 2, 26, rgb(78, 52, 34));
                put(&mut s, x, 9, rgb(186, 144, 96));
            }
            // Mooring rope & lantern post
            rect(&mut s, 22, 6, 24, 12, rgb(84, 58, 38));
            put(&mut s, 23, 6, rgb(252, 214, 112));
        }
        BuildingKind::GuardTower => {
            fill_stone_wall(&mut s, 8, 7, 20, 25, rgb(168, 172, 176), rgb(104, 110, 118));
            // Battlements / merlons
            for x in (6..22).step_by(4) {
                rect(&mut s, x, 4, x + 2, 8, rgb(184, 188, 190));
            }
            rect(&mut s, 6, 7, 22, 10, rgb(138, 144, 152));
            draw_window(&mut s, 12, 12, 3, 3, true);
            draw_door(&mut s, 11, 19, 5, 6);
            // Small brazier atop tower
            put(&mut s, 13, 3, rgb(252, 178, 68));
            put(&mut s, 14, 2, rgb(255, 224, 118));
        }
        BuildingKind::DefensiveWall => {
            fill_stone_wall(&mut s, 0, 11, 28, 24, rgb(166, 170, 176), rgb(102, 108, 118));
            for x in (1..27).step_by(5) {
                rect(&mut s, x, 8, x + 3, 12, rgb(186, 190, 194));
            }
        }
        BuildingKind::CivicHall => {
            // Grand hall with stone base, colonnade, pitched roof, golden dome/spire
            rect(&mut s, 2, 23, 26, 25, rgb(82, 84, 92));
            fill_stone_wall(&mut s, 3, 13, 25, 24, rgb(206, 198, 182), rgb(146, 138, 124));
            draw_pitched_roof(&mut s, 5, 13, 14, 13, rgb(76, 118, 158), rgb(44, 72, 106));
            // Gold spire crest
            rect(&mut s, 12, 2, 16, 6, rgb(232, 188, 76));
            put(&mut s, 13, 1, rgb(255, 228, 132));
            put(&mut s, 14, 1, rgb(255, 228, 132));
            // Columns & glowing arched doors
            for x in [6, 10, 17, 21] {
                rect(&mut s, x, 14, x + 1, 23, rgb(232, 224, 206));
            }
            draw_door(&mut s, 12, 17, 4, 7);
            draw_window(&mut s, 7, 16, 2, 3, true);
            draw_window(&mut s, 18, 16, 2, 3, true);
        }
        BuildingKind::Fortress => {
            // Keep center + twin corner turrets + royal banners
            fill_stone_wall(&mut s, 6, 8, 22, 25, rgb(164, 168, 176), rgb(100, 106, 118));
            fill_stone_wall(&mut s, 2, 10, 8, 25, rgb(178, 182, 188), rgb(112, 118, 128));
            fill_stone_wall(&mut s, 20, 10, 26, 25, rgb(178, 182, 188), rgb(112, 118, 128));
            for x in (1..27).step_by(3) {
                rect(&mut s, x, 6, x + 2, 10, rgb(192, 196, 202));
            }
            rect(&mut s, 11, 2, 17, 7, rgb(196, 82, 62));
            rect(&mut s, 12, 3, 16, 6, rgb(238, 194, 86));
            // Heavy gatehouse
            rect(&mut s, 11, 18, 17, 25, rgb(44, 40, 42));
            for x in [12, 14, 16] {
                rect(&mut s, x, 18, x + 1, 25, rgb(118, 122, 130));
            }
            draw_window(&mut s, 4, 14, 2, 3, true);
            draw_window(&mut s, 22, 14, 2, 3, true);
            draw_window(&mut s, 12, 11, 4, 3, true);
        }
    }
    s
}

fn damaged_variant(mut s: Sprite) -> Sprite {
    for (y, row) in s.iter_mut().enumerate() {
        for (x, p) in row.iter_mut().enumerate() {
            if *p == EMPTY { continue; }
            if (x * 7 + y * 13) % 19 == 0 {
                *p = rgb(58, 42, 36); // scorch/crack mark
            } else {
                *p = shift(*p, -22);
            }
            if (x + y) % 11 == 0 && p[0] > 220 && p[1] > 180 {
                *p = rgb(92, 74, 58); // flicker/broken window
            }
        }
    }
    s
}

fn abandoned_variant(mut s: Sprite) -> Sprite {
    for (y, row) in s.iter_mut().enumerate() {
        for (x, p) in row.iter_mut().enumerate() {
            if *p == EMPTY { continue; }
            let [r, g, b, _] = *p;
            let lum = (u16::from(r) * 3 + u16::from(g) * 5 + u16::from(b) * 2) / 10;
            *p = rgb(
                (lum * 3 / 4 + 12).min(255) as u8,
                (lum * 3 / 4 + 18).min(255) as u8,
                (lum * 3 / 4 + 24).min(255) as u8,
            );
            // Quiet mossy specks along roofs
            if y < 13 && (x * 11 + y * 7) % 17 == 0 {
                *p = rgb(78, 102, 74);
            }
        }
    }
    s
}

fn foundation_sprite() -> Sprite {
    let mut s = [[EMPTY; CIV_TILE]; CIV_TILE];
    rect(&mut s, 4, 17, 24, 25, rgb(124, 104, 78));
    rect(&mut s, 5, 18, 23, 24, rgb(146, 126, 98));
    for (x, y) in [(4,16),(23,16),(4,23),(23,23)] {
        rect(&mut s, x, y, x + 2, y + 3, rgb(104, 72, 42));
    }
    // Starter timber stack
    rect(&mut s, 7, 20, 15, 22, rgb(172, 124, 72));
    rect(&mut s, 8, 19, 14, 20, rgb(198, 150, 92));
    s
}

fn framing_sprite() -> Sprite {
    let mut s = foundation_sprite();
    // Vertical wall studs & horizontal rafters
    for x in [5, 10, 17, 22] {
        rect(&mut s, x, 11, x + 2, 23, rgb(176, 128, 76));
    }
    rect(&mut s, 5, 11, 24, 13, rgb(196, 148, 92));
    rect(&mut s, 8, 7, 20, 9, rgb(154, 110, 66));
    for i in 0..5 {
        put(&mut s, 6 + i, 11 - i, rgb(186, 140, 84));
        put(&mut s, 21 - i, 11 - i, rgb(146, 102, 58));
    }
    s
}

fn stockpile_sprite(kind: ResourceKind) -> Sprite {
    let mut s = [[EMPTY; CIV_TILE]; CIV_TILE];
    match kind {
        ResourceKind::Wood => {
            for (x, y) in [(6,20),(10,20),(14,20),(8,17),(12,17),(10,14)] {
                rect(&mut s, x, y, x + 6, y + 3, rgb(102, 68, 42));
                rect(&mut s, x, y, x + 2, y + 3, rgb(212, 168, 104));
            }
        }
        ResourceKind::Stone => {
            for (x, y) in [(6,20),(12,20),(18,20),(9,16),(15,16),(12,12)] {
                rect(&mut s, x, y, x + 5, y + 4, rgb(158, 162, 168));
                rect(&mut s, x, y, x + 5, y + 1, rgb(198, 202, 206));
            }
        }
        ResourceKind::Ore => {
            rect(&mut s, 6, 16, 22, 24, rgb(118, 86, 56));
            rect(&mut s, 7, 17, 21, 23, rgb(76, 80, 92));
            for (x, y) in [(10,18),(14,19),(17,17),(12,21)] {
                put(&mut s, x, y, rgb(142, 214, 244));
            }
        }
        ResourceKind::Food => {
            for (x, y) in [(7,17),(14,17),(10,13)] {
                rect(&mut s, x, y, x + 6, y + 7, rgb(214, 182, 118));
                rect(&mut s, x + 1, y + 1, x + 5, y + 2, rgb(146, 108, 62));
            }
        }
        _ => {
            rect(&mut s, 7, 16, 15, 24, rgb(196, 146, 86));
            rect(&mut s, 14, 14, 22, 24, rgb(164, 112, 68));
            rect(&mut s, 8, 18, 14, 19, rgb(242, 214, 118));
        }
    }
    s
}

fn banner_sprite(emblem: usize) -> Sprite {
    let mut s = [[EMPTY; CIV_TILE]; CIV_TILE];
    // Pole
    rect(&mut s, 7, 3, 9, 26, rgb(120, 88, 56));
    put(&mut s, 7, 2, rgb(232, 198, 96));
    put(&mut s, 8, 2, rgb(232, 198, 96));
    // Neutral white/gray cloth so instance vertex color tints cleanly to settlement heraldry!
    rect(&mut s, 9, 4, 22, 15, rgb(236, 236, 236));
    rect(&mut s, 9, 13, 21, 15, rgb(196, 196, 196));
    // Emblem cutout in bright ivory
    match emblem % 4 {
        0 => rect(&mut s, 14, 6, 16, 13, rgb(255, 255, 255)), // bar
        1 => {
            rect(&mut s, 12, 8, 18, 10, rgb(255, 255, 255));
            rect(&mut s, 14, 6, 16, 12, rgb(255, 255, 255));
        } // cross
        2 => rect(&mut s, 13, 7, 17, 11, rgb(255, 255, 255)), // diamond/square crest
        _ => {
            for y in 6..13 {
                put(&mut s, 11 + (y - 6), y, rgb(255, 255, 255));
            }
        } // diagonal chevron
    }
    s
}

fn citizen_sprite(occ: Occupation, anim: CitizenAnimState) -> Sprite {
    let mut s = [[EMPTY; CIV_TILE]; CIV_TILE];
    let outline = rgb(32, 26, 28);
    let skin = rgb(232, 192, 152);
    // Distinct base tunic palette per occupation (modulated gently by instance color).
    let tunic = match occ {
        Occupation::Farmer => rgb(138, 176, 82),
        Occupation::Forager => rgb(86, 158, 92),
        Occupation::Hunter => rgb(124, 96, 62),
        Occupation::Woodcutter => rgb(186, 108, 56),
        Occupation::Miner => rgb(118, 128, 144),
        Occupation::Builder => rgb(206, 156, 68),
        Occupation::Trader => rgb(146, 98, 176),
        Occupation::Healer => rgb(228, 224, 214),
        Occupation::Guard => rgb(188, 66, 62),
        Occupation::Leader => rgb(228, 184, 64),
        Occupation::Explorer => rgb(68, 158, 172),
    };
    let shade = shift(tunic, -38);
    let bob: i32 = match anim {
        CitizenAnimState::Walk => -1,
        CitizenAnimState::EatRest => 2,
        CitizenAnimState::Harvest | CitizenAnimState::Farm | CitizenAnimState::Mine => 1,
        _ => 0,
    };

    // Legs (with animated stride for Walk)
    let stride = if anim == CitizenAnimState::Walk { 2 } else { 0 };
    rect(&mut s, 11 - stride, 20, 13 - stride, 25, rgb(62, 52, 48));
    rect(&mut s, 15 + stride, 20, 17 + stride, 25, rgb(48, 40, 38));

    // Torso
    rect(&mut s, 10, 13 + bob, 18, 21 + bob, outline);
    rect(&mut s, 11, 14 + bob, 15, 20 + bob, tunic);
    rect(&mut s, 15, 14 + bob, 17, 20 + bob, shade);

    // Head
    rect(&mut s, 11, 7 + bob, 17, 13 + bob, outline);
    rect(&mut s, 12, 8 + bob, 16, 12 + bob, skin);
    put(&mut s, 15, 10 + bob, outline); // eye

    // Occupation headgear / silhouette marker
    match occ {
        Occupation::Leader => rect(&mut s, 11, 5 + bob, 17, 8 + bob, rgb(252, 214, 72)),
        Occupation::Guard => {
            rect(&mut s, 11, 6 + bob, 17, 8 + bob, rgb(176, 182, 192));
            put(&mut s, 14, 4 + bob, rgb(212, 72, 62));
        }
        Occupation::Farmer => rect(&mut s, 9, 6 + bob, 19, 8 + bob, rgb(224, 192, 108)),
        Occupation::Miner => {
            rect(&mut s, 11, 6 + bob, 17, 8 + bob, rgb(92, 98, 112));
            put(&mut s, 16, 7 + bob, rgb(255, 232, 132)); // headlamp
        }
        Occupation::Healer => {
            rect(&mut s, 11, 6 + bob, 17, 8 + bob, rgb(244, 240, 232));
            put(&mut s, 14, 16 + bob, rgb(218, 68, 68)); // cross emblem
        }
        _ => rect(&mut s, 11, 6 + bob, 17, 8 + bob, rgb(84, 58, 42)),
    }

    // Carried resource bundle or occupation tool
    match anim {
        CitizenAnimState::Carry => {
            rect(&mut s, 18, 12 + bob, 23, 17 + bob, rgb(214, 168, 98));
        }
        CitizenAnimState::Harvest | CitizenAnimState::Mine | CitizenAnimState::Construct => {
            rect(&mut s, 18, 9 + bob, 20, 19 + bob, rgb(124, 86, 52));
            rect(&mut s, 17, 8 + bob, 23, 11 + bob, rgb(196, 204, 212));
        }
        CitizenAnimState::GuardTrade => {
            if occ == Occupation::Guard {
                rect(&mut s, 19, 6 + bob, 21, 23 + bob, rgb(192, 200, 210));
                rect(&mut s, 8, 14 + bob, 11, 20 + bob, rgb(186, 72, 62));
            } else {
                rect(&mut s, 6, 13 + bob, 10, 19 + bob, rgb(184, 132, 74)); // pack
            }
        }
        _ => {}
    }
    s
}

fn write_slot(rgba: &mut [u8], slot: usize, sprite: &Sprite) {
    let ox = (slot % CIV_COLS) * CIV_STRIDE;
    let oy = (slot / CIV_COLS) * CIV_STRIDE;
    for ay in 0..CIV_STRIDE {
        let y = ay.saturating_sub(CIV_PADDING).min(CIV_TILE - 1);
        for ax in 0..CIV_STRIDE {
            let x = ax.saturating_sub(CIV_PADDING).min(CIV_TILE - 1);
            let off = ((oy + ay) * CIV_ATLAS_WIDTH + ox + ax) * 4;
            rgba[off..off + 4].copy_from_slice(&sprite[y][x]);
        }
    }
}

/// Synthesizes the complete 512×512 Aurelia Civilization Atlas into `rgba`.
pub fn compose_civilization_atlas(rgba: &mut [u8]) -> bool {
    if rgba.len() != CIV_ATLAS_BYTES {
        return false;
    }
    rgba.fill(0);
    for &kind in &BuildingKind::ALL {
        let complete = build_sprite(kind, 1);
        let damaged = damaged_variant(complete);
        let abandoned = abandoned_variant(complete);
        write_slot(rgba, BUILDING_COMPLETE_BASE + kind as usize, &complete);
        write_slot(rgba, BUILDING_DAMAGED_BASE + kind as usize, &damaged);
        write_slot(rgba, BUILDING_ABANDONED_BASE + kind as usize, &abandoned);
    }
    write_slot(rgba, STAGE_FOUNDATION_ID, &foundation_sprite());
    write_slot(rgba, STAGE_FRAMING_ID, &framing_sprite());
    for g in 1u8..=3 {
        write_slot(rgba, FARM_STAGE_BASE + usize::from(g - 1), &build_sprite(BuildingKind::Farm, g));
    }
    for k in [ResourceKind::Wood, ResourceKind::Stone, ResourceKind::Ore, ResourceKind::Food, ResourceKind::Goods] {
        write_slot(rgba, stockpile_slot_id(k), &stockpile_sprite(k));
    }
    for e in 0..4 {
        write_slot(rgba, BANNER_BASE + e, &banner_sprite(e));
    }
    for &occ in &Occupation::ALL {
        for anim_i in 0u8..9 {
            let anim = CitizenAnimState::from_u8(anim_i).unwrap();
            write_slot(rgba, citizen_slot_id(occ, anim), &citizen_sprite(occ, anim));
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atlas_is_deterministic_valid_size_and_populates_all_slots() {
        let mut a = vec![0u8; CIV_ATLAS_BYTES];
        let mut b = vec![0xffu8; CIV_ATLAS_BYTES];
        assert!(compose_civilization_atlas(&mut a));
        assert!(compose_civilization_atlas(&mut b));
        assert_eq!(a, b);
        assert!(!compose_civilization_atlas(&mut a[..128]));

        // Verify all 17 building complete slots contain opaque pixels.
        for &kind in &BuildingKind::ALL {
            let slot = building_slot_id(kind, BuildingStage::Complete, 1);
            let ox = (slot % CIV_COLS) * CIV_STRIDE + CIV_PADDING;
            let oy = (slot / CIV_COLS) * CIV_STRIDE + CIV_PADDING;
            let mut opaque = 0usize;
            for y in 0..CIV_TILE {
                for x in 0..CIV_TILE {
                    let off = ((oy + y) * CIV_ATLAS_WIDTH + ox + x) * 4;
                    if a[off + 3] == 255 { opaque += 1; }
                }
            }
            assert!(opaque >= 40, "building {kind:?} had too few opaque pixels: {opaque}");
        }
    }
}
