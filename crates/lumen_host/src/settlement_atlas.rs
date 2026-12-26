//! Original settlement artwork for the existing procedural LUMEN atlas.
//! Each structure is an upright, transparent 24×24 pixel overlay.

use crate::{ATLAS_BYTES, ATLAS_HEIGHT, ATLAS_WIDTH, PADDING, STRIDE, TILE};

pub const SETTLEMENT_ATLAS_FIRST_ID: i16 = 60;
pub const SETTLEMENT_ATLAS_LAST_ID: i16 = 61;
const COLS: usize = ATLAS_WIDTH / STRIDE;
type Rgba = [u8; 4];
type Sprite = [[Rgba; TILE]; TILE];
const EMPTY: Rgba = [0; 4];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SettlementSprite {
    Camp,
    TimberShelter,
}

pub const fn settlement_atlas_id(kind: SettlementSprite) -> i16 {
    match kind {
        SettlementSprite::Camp => SETTLEMENT_ATLAS_FIRST_ID,
        SettlementSprite::TimberShelter => SETTLEMENT_ATLAS_LAST_ID,
    }
}

/// UV endpoints use the same interior-edge convention as fauna. A structure
/// quad can use the existing foreground texture selector 1.
pub fn texturing_uv(kind: SettlementSprite) -> [f32; 4] {
    let (left, top) = origin(settlement_atlas_id(kind));
    let left = left + PADDING;
    let top = top + PADDING;
    [
        left as f32 / ATLAS_WIDTH as f32,
        top as f32 / ATLAS_HEIGHT as f32,
        (left + TILE) as f32 / ATLAS_WIDTH as f32,
        (top + TILE) as f32 / ATLAS_HEIGHT as f32,
    ]
}

const fn origin(id: i16) -> (usize, usize) {
    let id = id as usize;
    (id % COLS * STRIDE, id / COLS * STRIDE)
}

const fn rgb(r: u8, g: u8, b: u8) -> Rgba {
    [r, g, b, 255]
}

fn shifted(pixel: Rgba, value: i16) -> Rgba {
    rgb(
        (i16::from(pixel[0]) + value).clamp(0, 255) as u8,
        (i16::from(pixel[1]) + value).clamp(0, 255) as u8,
        (i16::from(pixel[2]) + value).clamp(0, 255) as u8,
    )
}

fn camp() -> Sprite {
    let mut sprite = [[EMPTY; TILE]; TILE];
    // Salt-blue wool stretched over an ash frame; overlap the right slope
    // with a separate orange cooking fire to keep the two elements readable.
    for (y, row) in sprite.iter_mut().enumerate().take(21).skip(5) {
        let rise = y - 5;
        let left = 10 - rise * 8 / 15;
        let right = 11 + rise * 7 / 15;
        for (x, pixel) in row.iter_mut().enumerate().take(right + 1).skip(left) {
            *pixel = if x == left || x == right || y == 20 {
                rgb(21, 31, 34)
            } else if y >= 13 && (9..=11 + (y - 13) / 3).contains(&x) {
                // The dark opening is offset slightly from the ridge.
                rgb(36, 37, 39)
            } else if x == 10 || x == left + 1 {
                rgb(135, 185, 174)
            } else if x < 10 {
                shifted(rgb(77, 135, 135), ((x * 31 + y * 17) % 9) as i16 - 4)
            } else {
                shifted(rgb(55, 91, 102), ((x * 17 + y * 29) % 11) as i16 - 5)
            };
        }
    }
    for (x, y, color) in [
        (10, 3, rgb(42, 31, 26)), (10, 4, rgb(148, 112, 72)),
        (2, 20, rgb(111, 83, 53)), (17, 20, rgb(118, 87, 50)),
        (19, 20, rgb(90, 57, 37)), (20, 20, rgb(130, 79, 41)),
        (21, 20, rgb(90, 57, 37)), (19, 19, rgb(198, 77, 39)),
        (20, 19, rgb(242, 153, 64)), (21, 19, rgb(185, 65, 38)),
        (20, 18, rgb(255, 215, 124)), (20, 17, rgb(240, 137, 59)),
        (21, 18, rgb(228, 103, 40)), (21, 16, rgb(145, 73, 51)),
    ] {
        sprite[y][x] = color;
    }
    sprite
}

fn timber_shelter() -> Sprite {
    let mut sprite = [[EMPTY; TILE]; TILE];
    // Dovetailed wood courses with a narrow dark entrance and two gables.
    for (y, row) in sprite.iter_mut().enumerate().take(21).skip(9) {
        for (x, pixel) in row.iter_mut().enumerate().take(20).skip(4) {
            let grain = ((x * 13 + y * 19 + x * y) % 11) as i16 - 5;
            *pixel = if y == 20 || x == 4 || x == 19 {
                rgb(42, 32, 31)
            } else if (10..=13).contains(&x) && y >= 14 {
                if x == 10 { rgb(101, 69, 49) } else { rgb(48, 35, 33) }
            } else if (16..=17).contains(&x) && (13..=15).contains(&y) {
                rgb(224, 164, 82)
            } else if x >= 15 {
                shifted(rgb(110, 72, 47), grain)
            } else if y % 3 == 0 {
                shifted(rgb(107, 71, 47), grain)
            } else {
                shifted(rgb(155, 110, 67), grain)
            };
        }
    }
    // Staggered evergreen shingles; gold sun-edge only on the front gable.
    for (y, row) in sprite.iter_mut().enumerate().take(13).skip(3) {
        let rise = y - 3;
        let left = 9 - rise * 7 / 9;
        let right = 14 + rise * 7 / 9;
        for (x, pixel) in row.iter_mut().enumerate().take(right + 1).skip(left) {
            let shade = ((x * 17 + y * 23) % 13) as i16 - 6;
            *pixel = if x == left || x == right || y == 12 {
                rgb(26, 39, 34)
            } else if x == left + 1 || (y == 4 && x <= 13) {
                rgb(161, 161, 95)
            } else if x < 13 && y % 3 != 0 {
                shifted(rgb(90, 113, 73), shade)
            } else {
                shifted(rgb(57, 76, 59), shade)
            };
        }
    }
    sprite[2][14] = rgb(53, 42, 33);
    sprite[1][14] = rgb(146, 122, 86);
    sprite
}

/// Modify only slots 60–61, extending the nearest edge into each 2 px gutter.
/// Reject a wrong-size buffer without touching its contents.
pub fn compose_settlement_atlas(rgba: &mut [u8]) -> bool {
    if rgba.len() != ATLAS_BYTES {
        return false;
    }
    for (kind, sprite) in [
        (SettlementSprite::Camp, camp()),
        (SettlementSprite::TimberShelter, timber_shelter()),
    ] {
        let (left, top) = origin(settlement_atlas_id(kind));
        for ay in 0..STRIDE {
            let y = ay.saturating_sub(PADDING).min(TILE - 1);
            for ax in 0..STRIDE {
                let x = ax.saturating_sub(PADDING).min(TILE - 1);
                let i = ((top + ay) * ATLAS_WIDTH + left + ax) * 4;
                rgba[i..i + 4].copy_from_slice(&sprite[y][x]);
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settlement_ids_are_distinct_and_do_not_touch_existing_art() {
        use crate::{fauna_atlas::*, surface_overlay::*, terrain_atlas::*};
        let mut atlas = vec![0xa5; ATLAS_BYTES];
        assert!(compose_terrain_atlas(&mut atlas));
        assert!(compose(&mut atlas));
        assert!(compose_fauna_atlas(&mut atlas));
        let before = atlas.clone();
        assert!(compose_settlement_atlas(&mut atlas));
        for y in 0..ATLAS_HEIGHT {
            for x in 0..ATLAS_WIDTH {
                let id = (y / STRIDE * COLS + x / STRIDE) as i16;
                let at = (y * ATLAS_WIDTH + x) * 4;
                let pixel = &atlas[at..at + 4];
                if (SETTLEMENT_ATLAS_FIRST_ID..=SETTLEMENT_ATLAS_LAST_ID).contains(&id) {
                    let px = x / STRIDE * STRIDE + (x % STRIDE).clamp(2, 25);
                    let py = y / STRIDE * STRIDE + (y % STRIDE).clamp(2, 25);
                    let edge = (py * ATLAS_WIDTH + px) * 4;
                    assert_eq!(pixel, &atlas[edge..edge + 4]);
                    assert!(pixel == EMPTY || pixel[3] == 255);
                } else {
                    assert_eq!(pixel, &before[at..at + 4]);
                }
            }
        }
        let expected = atlas.clone();
        assert!(compose_settlement_atlas(&mut atlas));
        assert_eq!(atlas, expected);
        assert!(!compose_settlement_atlas(&mut atlas[..ATLAS_BYTES - 1]));
        assert_eq!(atlas, expected);
    }

    #[test]
    fn camp_and_shelter_have_different_silhouettes_and_anchored_feet() {
        let camp = camp();
        let shelter = timber_shelter();
        assert_ne!(camp.map(|row| row.map(|p| p[3])), shelter.map(|row| row.map(|p| p[3])));
        for sprite in [camp, shelter] {
            let opaque = sprite.iter().flatten().filter(|p| p[3] == 255).count();
            assert!((100..350).contains(&opaque));
            assert_ne!(sprite[20][10], EMPTY);
            assert_eq!(sprite[21], [EMPTY; TILE]);
        }
        assert_eq!(camp[18][20], rgb(255, 215, 124));
        assert_eq!(shelter[14][16], rgb(224, 164, 82));
    }

    #[test]
    fn normalized_uvs_select_only_content_pixels() {
        for kind in [SettlementSprite::Camp, SettlementSprite::TimberShelter] {
            let (left, top) = origin(settlement_atlas_id(kind));
            let [u, v, end_u, end_v] = texturing_uv(kind);
            for (part, size, expected) in [
                (u, ATLAS_WIDTH, left + 2),
                (v, ATLAS_HEIGHT, top + 2),
                (end_u, ATLAS_WIDTH, left + 26),
                (end_v, ATLAS_HEIGHT, top + 26),
            ] {
                assert_eq!((part * size as f32).round() as usize, expected);
            }
        }
    }
}
