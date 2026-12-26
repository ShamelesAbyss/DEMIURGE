//! Original settlement artwork for the existing procedural LUMEN atlas.
//! Each structure is an upright, transparent 24×24 pixel overlay.

use crate::{ATLAS_BYTES, ATLAS_HEIGHT, ATLAS_WIDTH, PADDING, STRIDE, TILE};

pub const SETTLEMENT_ATLAS_FIRST_ID: i16 = 60;
pub const SETTLEMENT_ATLAS_LAST_ID: i16 = 61;
// Noncontiguous: 62–73 belong to shoreline and forest art.
pub const RIDGE_COTTAGE_ATLAS_ID: i16 = 74;
pub const CAMP_TIMBER_ATLAS_ID: i16 = 75;
pub const ABANDONED_FIRST_ID: i16 = 113;
pub const ABANDONED_LAST_ID: i16 = 116;
const COLS: usize = ATLAS_WIDTH / STRIDE;
type Rgba = [u8; 4];
type Sprite = [[Rgba; TILE]; TILE];
const EMPTY: Rgba = [0; 4];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SettlementSprite {
    Camp,
    CampWithTimber,
    TimberShelter,
    RidgeCottage,
    EmptyCamp,
    EmptyCampWithTimber,
    UnlitTimberShelter,
    UnlitRidgeCottage,
}

pub const fn settlement_atlas_id(kind: SettlementSprite) -> i16 {
    match kind {
        SettlementSprite::Camp => SETTLEMENT_ATLAS_FIRST_ID,
        SettlementSprite::CampWithTimber => CAMP_TIMBER_ATLAS_ID,
        SettlementSprite::TimberShelter => SETTLEMENT_ATLAS_LAST_ID,
        SettlementSprite::RidgeCottage => RIDGE_COTTAGE_ATLAS_ID,
        SettlementSprite::EmptyCamp => ABANDONED_FIRST_ID,
        SettlementSprite::EmptyCampWithTimber => ABANDONED_FIRST_ID + 1,
        SettlementSprite::UnlitTimberShelter => ABANDONED_FIRST_ID + 2,
        SettlementSprite::UnlitRidgeCottage => ABANDONED_LAST_ID,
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
    // Warm canvas front and russet side. Keep two broad planes readable at
    // map scale; stitched folds are shading, not a busy noise outline.
    for (y, row) in sprite.iter_mut().enumerate().take(21).skip(5) {
        let rise = y - 5;
        let left = 10 - rise * 8 / 15;
        let right = 11 + rise * 7 / 15;
        for (x, pixel) in row.iter_mut().enumerate().take(right + 1).skip(left) {
            let feed = ((x * 31 + y * 17) % 7) as i16 - 3;
            *pixel = if y == 20 {
                rgb(47, 36, 31)
            } else if x == left {
                rgb(66, 44, 37)
            } else if x == right {
                rgb(61, 39, 34)
            } else if y >= 13 && (9..=11 + (y - 13) / 3).contains(&x) {
                if x == 9 { rgb(135, 88, 53) } else { rgb(41, 34, 34) }
            } else if x == left + 1 {
                shifted(rgb(229, 188, 119), feed)
            } else if x == 10 {
                shifted(rgb(209, 151, 85), feed)
            } else if x < 10 {
                let fold = if (x + rise / 3) % 5 == 1 { -13 } else { 0 };
                shifted(rgb(190, 134, 73), feed + fold)
            } else {
                let fold = if (x + rise / 2) % 5 == 1 { -9 } else { 0 };
                shifted(rgb(133, 75, 53), feed + fold)
            };
        }
    }
    // Keep contact at row 20. A two-tone ember core stays separate from the canvas.
    for (x, y, color) in [
        (10, 3, rgb(51, 39, 33)), (10, 4, rgb(173, 133, 77)),
        (2, 20, rgb(133, 100, 62)), (17, 20, rgb(105, 78, 54)),
        (19, 20, rgb(86, 65, 49)), (20, 20, rgb(149, 94, 56)),
        (21, 20, rgb(79, 56, 44)), (19, 19, rgb(207, 82, 40)),
        (20, 19, rgb(246, 151, 61)), (21, 19, rgb(200, 74, 38)),
        (20, 18, rgb(255, 215, 124)), (20, 17, rgb(245, 132, 58)),
        (21, 18, rgb(241, 111, 49)), (21, 16, rgb(153, 89, 63)),
    ] {
        sprite[y][x] = color;
    }
    sprite
}

fn camp_with_timber() -> Sprite {
    let mut sprite = camp();
    // Cut pale end grain on a dark bark stack to the left of the tent.
    // A single stock silhouette indicates presence, never a count of timber.
    let bark = rgb(91, 62, 44);
    let rim = rgb(140, 99, 62);
    let end = rgb(206, 165, 101);
    let ring = rgb(163, 117, 67);
    let shadow = rgb(47, 36, 31);
    for (y, x, colors) in [
        (16, 2, [rim, bark, bark, bark, bark, shadow, EMPTY]),
        (17, 1, [rim, end, ring, rim, rim, rim, shadow]),
        (18, 0, [rim, end, ring, bark, bark, bark, bark]),
        (19, 0, [rim, ring, end, rim, rim, rim, shadow]),
        (20, 0, [shadow, shadow, shadow, shadow, shadow, shadow, shadow]),
    ] {
        for (offset, color) in colors.into_iter().enumerate() {
            if color != EMPTY { sprite[y][x + offset] = color; }
        }
    }
    sprite
}

fn timber_shelter() -> Sprite {
    let mut sprite = [[EMPTY; TILE]; TILE];
    // Squared timber wall, offset door and a small warm shutter. Pair side
    // shadows with wide light wood courses, so the building reads as solid.
    for (y, row) in sprite.iter_mut().enumerate().take(21).skip(9) {
        for (x, pixel) in row.iter_mut().enumerate().take(20).skip(4) {
            let grain = ((x * 13 + y * 19 + x * y) % 9) as i16 - 4;
            *pixel = if y == 20 || x == 4 || x == 19 {
                rgb(47, 35, 31)
            } else if (8..=11).contains(&x) && y >= 14 {
                if x == 8 { rgb(143, 96, 59) } else { rgb(43, 35, 33) }
            } else if (15..=17).contains(&x) && (13..=15).contains(&y) {
                match (x,y) {
                    (16,14) => rgb(224, 164, 82),
                    (15,14) | (16,15) => rgb(178, 109, 58),
                    (17,14) => rgb(99, 62, 41),
                    _ => rgb(69, 47, 37),
                }
            } else if x >= 14 {
                shifted(rgb(100, 68, 50), grain - if y % 3 == 1 { 12 } else { 0 })
            } else if y % 3 == 1 {
                shifted(rgb(95, 66, 46), grain)
            } else {
                shifted(rgb(170, 121, 76), grain + if y % 3 == 2 { 10 } else { 0 })
            };
        }
    }
    // One generous evergreen roof with a mossy sun edge, a deep side plane
    // and staggered shingle seams. The bevel is narrow and never fills alpha.
    for (y, row) in sprite.iter_mut().enumerate().take(13).skip(3) {
        let rise = y - 3;
        let left = 9 - rise * 7 / 9;
        let right = 14 + rise * 7 / 9;
        for (x, pixel) in row.iter_mut().enumerate().take(right + 1).skip(left) {
            let grain = ((x * 17 + y * 23) % 9) as i16 - 4;
            *pixel = if y == 12 {
                rgb(28, 43, 40)
            } else if x == left || x == right {
                rgb(30, 51, 43)
            } else if x == left + 1 || y == 4 && x < 13 {
                shifted(rgb(153, 163, 89), grain)
            } else if x < 13 {
                let seam = if y % 3 == 2 || (x + y / 3 * 2) % 5 == 1 { -10 } else { 0 };
                shifted(rgb(95, 123, 74), grain + seam)
            } else {
                let seam = if y % 3 == 2 { -10 } else { 0 };
                shifted(rgb(53, 83, 59), grain + seam)
            };
        }
    }
    // A chimney large enough to read at native map scale, with a stone cap,
    // cool lit face and softly shadowed return. No painted smoke: that would
    // imply an active simulation state the existing shelter does not report.
    for (y, row) in sprite.iter_mut().enumerate().take(7).skip(2) {
        row[15] = if y % 2 == 0 { rgb(125, 116, 100) } else { rgb(151, 139, 115) };
        row[16] = rgb(92, 83, 75);
        row[17] = rgb(57, 54, 50);
    }
    sprite[1][14..=17].copy_from_slice(&[
        rgb(79, 72, 65), rgb(165, 153, 132), rgb(140, 130, 115), rgb(63, 60, 55),
    ]);
    // Long eave, two broad exposed posts and a low foundation. Reserve
    // the existing amber window and row-20 feet as state/readability anchors.
    for x in 3..=20 {
        sprite[12][x] = if x < 13 { rgb(86, 69, 46) } else { rgb(47, 43, 38) };
    }
    for row in &mut sprite[13..20] {
        row[6] = rgb(193, 144, 89);
        row[7] = rgb(84, 58, 40);
        row[12] = rgb(154, 105, 67);
        row[13] = rgb(73, 49, 37);
    }
    for (x, pixel) in sprite[20][5..=18].iter_mut().enumerate() {
        *pixel = if x % 4 < 2 { rgb(91, 88, 75) } else { rgb(61, 58, 50) };
    }
    sprite
}

fn ridge_cottage() -> Sprite {
    let mut sprite = [[EMPTY; TILE]; TILE];
    // A pale plaster and timber house beneath a long slate shed roof. Its
    // asymmetric profile reads differently from the first shelter's high gable.
    for (y, row) in sprite.iter_mut().enumerate().take(21).skip(7) {
        for (x, pixel) in row.iter_mut().enumerate().take(20).skip(4) {
            if y < 9 + (x - 4) / 4 { continue; }
            let grain = ((x * 17 + y * 23 + x * y) % 9) as i16 - 4;
            *pixel = match (x, y) {
                (_, 20) => shifted(rgb(69, 66, 57), grain),
                (4 | 19, _) => rgb(61, 46, 38),
                (6 | 13 | 16, _) => shifted(rgb(113, 78, 55), grain),
                (9..=11, 15..=19) => rgb(51, 39, 34),
                (9..=11, 14) => rgb(97, 66, 47),
                (14..=15, 13..=15) => {
                    if y == 13 { rgb(242, 180, 97) } else { rgb(147, 89, 49) }
                }
                (_, 17) => shifted(rgb(152, 108, 73), grain),
                (17..=18, _) => shifted(rgb(119, 95, 73), grain),
                _ => shifted(rgb(202, 163, 113), grain),
            };
        }
    }
    // Cool broad facets and short staggered seams, without simulated lights.
    for x in 2..=21 {
        let high = 4 + (x - 2) * 6 / 19;
        for (y, row) in sprite.iter_mut().enumerate().skip(high).take(5) {
            let shade = if (x + (y - high) * 3) % 5 == 0 { -11 } else { 0 };
            row[x] = match y - high {
                0 => shifted(rgb(153, 172, 174), shade),
                4 => rgb(38, 49, 56),
                1 => shifted(rgb(97, 127, 139), shade),
                _ => shifted(rgb(65, 93, 106), shade),
            };
        }
    }
    sprite[19][8] = rgb(165, 127, 89);
    sprite
}

// An empty settlement keeps its standing architecture and real timber.
// Cool the structures and explicitly extinguish their light sources; no
// damage, smoke, scavenging or new game status is implied by these pixels.
fn cool_empty(mut sprite: Sprite, tent: bool, kept_timber: bool) -> Sprite {
    for (y,row) in sprite.iter_mut().enumerate() {
        for (x,pixel) in row.iter_mut().enumerate() {
            if *pixel == EMPTY || kept_timber && (16..=20).contains(&y) && x<=7 { continue; }
            let [r,g,b,_]=*pixel;
            let gray=(u16::from(r)*2+u16::from(g)*5+u16::from(b))/8;
            *pixel=rgb((gray*2/3+u16::from(r)/8) as u8,
                       (gray*2/3+u16::from(g)/7+6) as u8,
                       (gray*2/3+u16::from(b)/7+15) as u8);
            if tent && x>=19 && y<20 { *pixel=EMPTY; }
        }
    }
    if tent {
        // Flat pale ash, broken above the dark fire ring. Folded canvas
        // stays on its existing footprint; no extra structure is drawn.
        sprite[19][19..=21].copy_from_slice(&[rgb(54,53,56),rgb(117,123,119),rgb(68,70,73)]);
        sprite[20][20]=rgb(74,74,74);
    }
    sprite
}

/// Modify only settlement-owned slots, extending the nearest edge into each 2 px gutter.
/// Reject a wrong-size buffer without touching its contents.
pub fn compose_settlement_atlas(rgba: &mut [u8]) -> bool {
    if rgba.len() != ATLAS_BYTES {
        return false;
    }
    for (kind, sprite) in [
        (SettlementSprite::Camp, camp()),
        (SettlementSprite::CampWithTimber, camp_with_timber()),
        (SettlementSprite::TimberShelter, timber_shelter()),
        (SettlementSprite::RidgeCottage, ridge_cottage()),
        (SettlementSprite::EmptyCamp, cool_empty(camp(), true, false)),
        (SettlementSprite::EmptyCampWithTimber, cool_empty(camp_with_timber(), true, true)),
        (SettlementSprite::UnlitTimberShelter, cool_empty(timber_shelter(), false, false)),
        (SettlementSprite::UnlitRidgeCottage, cool_empty(ridge_cottage(), false, false)),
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
                if (SETTLEMENT_ATLAS_FIRST_ID..=SETTLEMENT_ATLAS_LAST_ID).contains(&id)
                    || matches!(id, RIDGE_COTTAGE_ATLAS_ID | CAMP_TIMBER_ATLAS_ID)
                    || (ABANDONED_FIRST_ID..=ABANDONED_LAST_ID).contains(&id) {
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
    fn empty_camp_keeps_real_logs_and_has_no_live_light() {
        let full=camp_with_timber();
        let empty=cool_empty(full,true,true);
        for y in 16..=20 { assert_eq!(&empty[y][..=7],&full[y][..=7]); }
        assert_eq!(empty[18][20], EMPTY);
        assert_eq!(empty[19][20], rgb(117,123,119));
        let house=timber_shelter();
        let unlit=cool_empty(house,false,false);
        assert_eq!(house.map(|row|row.map(|p|p[3])),unlit.map(|row|row.map(|p|p[3])));
        assert!(house[14][16][0] > unlit[14][16][0]+70);
    }

    #[test]
    fn camp_and_shelter_have_different_silhouettes_and_anchored_feet() {
        let camp = camp();
        let shelter = timber_shelter();
        assert_ne!(camp.map(|row| row.map(|p| p[3])), shelter.map(|row| row.map(|p| p[3])));
        let cottage = ridge_cottage();
        assert_ne!(shelter.map(|row| row.map(|p| p[3])), cottage.map(|row| row.map(|p| p[3])));
        for sprite in [camp, shelter, cottage] {
            let opaque = sprite.iter().flatten().filter(|p| p[3] == 255).count();
            assert!((100..350).contains(&opaque));
            assert_ne!(sprite[20][10], EMPTY);
            assert_eq!(sprite[21], [EMPTY; TILE]);
        }
        assert_eq!(camp[18][20], rgb(255, 215, 124));
        assert_eq!(shelter[14][16], rgb(224, 164, 82));
    }

    #[test]
    fn camp_silhouette_is_unchanged_and_shelter_keeps_its_anchored_footprint() {
        let masks = |sprite: Sprite| sprite.map(|row| row.into_iter().enumerate()
            .fold(0u32, |bits,(x,p)| bits | (u32::from(p[3] == 255) << x)));
        assert_eq!(masks(camp()), [
            0,0,0,0x400,0x400,0xc00,0xc00,0xe00,0x1e00,0x1f00,0x3f00,
            0x3f80,0x7f80,0x7fc0,0xffc0,0xffe0,0x21ffe0,0x11fff0,0x33fff0,
            0x3bfff8,0x3ffffc,0,0,0
        ]);
        assert_eq!(masks(timber_shelter()), [
            0,0x3c000,0x38000,0x3fe00,0x3fe00,0x3ff00,0x3ff80,0x3ffc0,0x3ffc0,
            0xffff0,0xffff0,0x1ffff8,0x3ffffc,0xffff0,0xffff0,0xffff0,0xffff0,
            0xffff0,0xffff0,0xffff0,0xffff0,0,0,0
        ]);
    }

    #[test]
    fn timber_stock_leaves_the_camp_silhouette_outside_its_corner_unchanged() {
        let dry = camp();
        let timber = camp_with_timber();
        assert_ne!(dry[17][2], timber[17][2]);
        for y in 0..TILE {
            for x in 0..TILE {
                if x > 7 || !(16..=20).contains(&y) { assert_eq!(dry[y][x], timber[y][x]); }
            }
        }
        assert_eq!(timber[21], [EMPTY; TILE]);
    }

    #[test]
    fn normalized_uvs_select_only_content_pixels() {
        for kind in [SettlementSprite::Camp, SettlementSprite::CampWithTimber,
            SettlementSprite::TimberShelter, SettlementSprite::RidgeCottage] {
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
