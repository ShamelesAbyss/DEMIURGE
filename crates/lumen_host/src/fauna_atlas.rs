//! Original transparent east-facing fauna sprites for the EIDOLITH terrain atlas.
//! Render as overlay quads, not opaque terrain cells. Mirror the U coordinates
//! for west. Poses have a consistent baseline and no externally sourced pixels.

const WIDTH: usize = 448;
const HEIGHT: usize = 420;
const SIZE: usize = 24;
const STRIDE: usize = 28;
const COLS: usize = 16;

pub const FAUNA_ATLAS_FIRST_ID: i16 = 48;
pub const FAUNA_ATLAS_LAST_ID: i16 = 57;
pub const GRAZER_FEEDING_ATLAS_ID: i16 = 58;
pub const WILDLIFE_FOCUS_ATLAS_ID: i16 = 90;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaunaSprite {
    Grazer,
    Prowler,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaunaPose {
    Idle,
    Walk(u8),
    Feeding,
}

/// Walk phase wraps at four. The fifth cell of each block is independent idle.
pub const fn fauna_atlas_id(kind: FaunaSprite, pose: FaunaPose) -> i16 {
    if matches!(kind, FaunaSprite::Grazer) && matches!(pose, FaunaPose::Feeding) {
        return GRAZER_FEEDING_ATLAS_ID;
    }
    FAUNA_ATLAS_FIRST_ID
        + match kind {
            FaunaSprite::Grazer => 0,
            FaunaSprite::Prowler => 5,
        }
        + match pose {
            FaunaPose::Idle | FaunaPose::Feeding => 4,
            FaunaPose::Walk(phase) => (phase % 4) as i16,
        }
}

type Rgba = [u8; 4];
type Sprite = [[Rgba; SIZE]; SIZE];

const fn ink(r: u8, g: u8, b: u8) -> Rgba {
    [r, g, b, 255]
}

fn mark(s: &mut Sprite, x: i32, y: i32, c: Rgba) {
    if (0..SIZE as i32).contains(&x) && (0..SIZE as i32).contains(&y) {
        s[y as usize][x as usize] = c;
    }
}

fn stroke(s: &mut Sprite, from: (i32, i32), to: (i32, i32), c: Rgba) {
    let (mut x, mut y) = from;
    let dx = (to.0 - x).abs();
    let dy = -(to.1 - y).abs();
    let sx = if x < to.0 { 1 } else { -1 };
    let sy = if y < to.1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        mark(s, x, y, c);
        if (x, y) == to {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

/// Elliptical silhouette with a directional top highlight and lower rim.
fn mass(s: &mut Sprite, center: (i32, i32), radius: (i32, i32), colors: [Rgba; 4]) {
    let (cx, cy) = center;
    let (rx, ry) = radius;
    let limit = rx * rx * ry * ry;
    for y in cy - ry..=cy + ry {
        for x in cx - rx..=cx + rx {
            let dx = x - cx;
            let dy = y - cy;
            let d = dx * dx * ry * ry + dy * dy * rx * rx;
            if d <= limit {
                let shade = if d * 8 > limit * 6 {
                    0
                } else if dy * 2 <= -ry && dx >= -rx / 2 {
                    3
                } else if dy > 0 {
                    1
                } else {
                    2
                };
                mark(s, x, y, colors[shade]);
            }
        }
    }
}

fn limb(s: &mut Sprite, hip: (i32, i32), knee: (i32, i32), foot: (i32, i32), c: Rgba, hoof: Rgba) {
    stroke(s, hip, knee, c);
    stroke(s, knee, foot, c);
    stroke(s, (foot.0 - 1, foot.1), (foot.0 + 1, foot.1), hoof);
}

/// The paired feet have opposite phases. Lift is encoded in the actual foot
/// height, not fake whole-body bobbing. Pose 4 brings all feet back to rest.
fn toes(phase: usize, rear: i32, front: i32) -> [(i32, i32); 4] {
    const STEP: [(i32, i32); 4] = [(-2, 0), (0, -2), (2, 0), (0, 0)];
    if phase == 4 {
        return [(rear + 1, 20), (front + 1, 20), (rear - 1, 21), (front, 21)];
    }
    let at = |x, y, p: usize| (x + STEP[(phase + p) % 4].0, y + STEP[(phase + p) % 4].1);
    [at(rear, 20, 2), at(front, 20, 0), at(rear, 21, 0), at(front, 21, 2)]
}

fn grazer(phase: usize) -> Sprite {
    grazer_pose(phase,false)
}

fn grazer_pose(phase: usize, feeding: bool) -> Sprite {
    let mut s = [[[0; 4]; SIZE]; SIZE];
    let dark = ink(60, 32, 40);
    let shade = ink(119, 58, 45);
    let hide = ink(176, 99, 59);
    let sun = ink(231, 158, 89);
    let cream = ink(250, 205, 129);
    let antler = ink(239, 183, 113);
    let [a, b, c, d] = toes(phase, 7, 14);
    limb(&mut s, (8, 13), (8, 17), a, shade, dark);
    limb(&mut s, (14, 13), (14, 17), b, shade, dark);
    stroke(&mut s, (5, 12), (2, 10), dark);
    mark(&mut s, 2, 10, cream);
    mass(&mut s, (10, 13), (7, 4), [dark,shade,hide,sun]);
    limb(&mut s, (7, 14), (7, 17), c, hide, dark);
    limb(&mut s, (14, 14), (14, 17), d, sun, dark);
    if feeding {
        // Anchor the existing legs/torso and fold the neck forward.
        // Antlers rotate with the brow rather than floating above its head.
        mass(&mut s, (15, 12), (4, 3), [dark,shade,hide,sun]);
        stroke(&mut s, (14, 11), (19, 15), sun);
        stroke(&mut s, (15, 13), (20, 17), shade);
        mass(&mut s, (19, 17), (3, 3), [dark,shade,sun,cream]);
        stroke(&mut s, (17, 15), (15, 11), antler);
        stroke(&mut s, (16, 13), (13, 12), antler);
        mark(&mut s, 15, 10, cream);
        stroke(&mut s, (20, 15), (22, 13), antler);
        stroke(&mut s, (21, 14), (22, 11), antler);
        mark(&mut s, 22, 11, cream);
        stroke(&mut s, (21, 18), (22, 20), cream);
        mark(&mut s, 22, 20, dark);
        mark(&mut s, 20, 16, dark);
    } else {
        mass(&mut s, (15, 10), (3, 5), [dark,shade,hide,sun]);
        mass(&mut s, (18, 8), (3, 3), [dark,shade,sun,cream]);
        stroke(&mut s, (14, 8), (12, 7), hide);
        stroke(&mut s, (16, 6), (14, 3), antler);
        stroke(&mut s, (14, 4), (12, 3), antler);
        stroke(&mut s, (14, 3), (14, 2), cream);
        stroke(&mut s, (18, 6), (19, 3), antler);
        stroke(&mut s, (19, 4), (21, 3), antler);
        stroke(&mut s, (19, 3), (18, 2), cream);
        stroke(&mut s, (19, 10), (21, 10), cream);
        mark(&mut s, 21, 9, dark);
        mark(&mut s, 19, 8, dark);
    }
    for (x, y) in [(6,12),(9,11),(11,12),(8,13)] {
        mark(&mut s, x, y, cream);
    }
    s
}

fn prowler(phase: usize) -> Sprite {
    let mut s = [[[0; 4]; SIZE]; SIZE];
    let dark = ink(22, 27, 43);
    let shade = ink(47, 55, 75);
    let slate = ink(82, 98, 123);
    let frost = ink(127, 157, 165);
    let eye = ink(250, 197, 97);
    let [a, b, c, d] = toes(phase, 6, 15);
    limb(&mut s, (7, 14), (7, 17), a, shade, dark);
    limb(&mut s, (15, 14), (16, 17), b, shade, dark);
    let tail = if phase == 1 || phase == 3 { (1, 10) } else { (2, 9) };
    stroke(&mut s, (6, 13), (3, 12), dark);
    stroke(&mut s, (3, 12), tail, slate);
    mark(&mut s, tail.0, tail.1, frost);
    // A Prowler reaches on opposite extended steps and gathers its weight
    // on the high-foot step. Animate a separate shoulder/head mass, not the
    // entire sprite: all four existing foot positions and baseline stay fixed.
    let reach = match phase { 0 | 2 => 1, 1 => -1, _ => 0 };
    let crouch = match phase { 0 | 2 => 1, _ => 0 };
    mass(&mut s, (10, 13), (7, 4), [dark, shade, slate, frost]);
    mass(&mut s, (14 + reach, 12 + crouch), (4, 4 - crouch), [dark, shade, slate, frost]);
    stroke(&mut s, (9, 11), (13 + reach, 10 + crouch), frost);
    limb(&mut s, (6, 14), (7, 17), c, slate, dark);
    limb(&mut s, (16, 14), (16, 17), d, slate, dark);

    let head = |x, y| (x + reach, y + crouch);
    mass(&mut s, head(18, 11), (4 - reach.max(0), 3), [dark, shade, slate, frost]);
    stroke(&mut s, head(16, 10), head(15, 6), dark);
    stroke(&mut s, head(16, 9), head(16, 7), slate);
    stroke(&mut s, head(18, 9), head(19, 7), dark);
    // Quiet warm eye and a flat muzzle distinguish the predator at tile zoom.
    stroke(&mut s, head(20, 12), head(21, 12), shade);
    stroke(&mut s, head(20, 13), head(21, 13), dark);
    let (x, y) = head(21, 11);
    mark(&mut s, x, y, dark);
    let (x, y) = head(19, 10);
    mark(&mut s, x, y, eye);
    s
}

fn wildlife_focus() -> Sprite {
    let mut sprite = [[[0;4];SIZE];SIZE];
    // A slim warm ground ring with a dark keyline. Transparent middle keeps
    // paws, vegetation, and the selected silhouette readable beneath it.
    for (y,row) in sprite.iter_mut().enumerate() {
        for (x,px) in row.iter_mut().enumerate() {
            let dx = 2*x as i32 - 23;
            let dy = 2*y as i32 - 23;
            let oval = dx*dx*9 + dy*dy*16;
            *px = match oval {
                2790..=3220 => ink(89,54,33),
                3221..=3920 if y < 12 => ink(238,189,92),
                3221..=3920 => ink(252,217,133),
                3921..=4420 => ink(80,51,34),
                _ => [0;4],
            };
        }
    }
    sprite
}

fn write_sprite(rgba: &mut [u8], id: usize, sprite: Sprite) {
    let (ox, oy) = (id % COLS * STRIDE, id / COLS * STRIDE);
    for ay in 0..STRIDE {
        let y = ay.saturating_sub(2).min(SIZE - 1);
        for ax in 0..STRIDE {
            let x = ax.saturating_sub(2).min(SIZE - 1);
            let offset = ((oy + ay) * WIDTH + ox + ax) * 4;
            rgba[offset..offset + 4].copy_from_slice(&sprite[y][x]);
        }
    }
}

/// Write only slots 48–58 and 90, each with a 2 px nearest-edge gutter.
/// Returns false with no writes unless the packed RGBA buffer has the exact size.
pub fn compose_fauna_atlas(rgba: &mut [u8]) -> bool {
    if rgba.len() != WIDTH * HEIGHT * 4 {
        return false;
    }
    for kind in [FaunaSprite::Grazer, FaunaSprite::Prowler] {
        for frame in 0..5 {
            let pose = if frame == 4 { FaunaPose::Idle } else { FaunaPose::Walk(frame as u8) };
            let id = fauna_atlas_id(kind, pose) as usize;
            let sprite = match kind {
                FaunaSprite::Grazer => grazer(frame),
                FaunaSprite::Prowler => prowler(frame),
            };
            write_sprite(rgba,id,sprite);
        }
    }
    write_sprite(rgba,GRAZER_FEEDING_ATLAS_ID as usize,grazer_pose(4,true));
    write_sprite(rgba,WILDLIFE_FOCUS_ATLAS_ID as usize,wildlife_focus());
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walks_have_actual_different_feet_and_separate_idle() {
        for make in [grazer, prowler] {
            for a in 0..5 {
                let pa = make(a);
                assert!(pa[21].iter().any(|p| p[3] == 255));
                for b in a + 1..5 {
                    let pb = make(b);
                    assert_ne!(pa[18..22], pb[18..22]);
                }
            }
        }
        assert_ne!(grazer(4), prowler(4));
        assert_eq!(fauna_atlas_id(FaunaSprite::Prowler, FaunaPose::Walk(255)), 56);
        assert_eq!(fauna_atlas_id(FaunaSprite::Grazer, FaunaPose::Idle), 52);
    }

    #[test]
    fn grazing_uses_a_real_lowered_muzzle_and_unchanged_hooves() {
        let idle=grazer(4);
        let feeding=grazer_pose(4,true);
        assert_eq!(idle[21],feeding[21]);
        assert_eq!(feeding[20][22],ink(60,32,40));
        assert_eq!(idle[20][22],[0;4]);
        assert_eq!(feeding[2..9],[[[0;4];SIZE];7]);
        assert_eq!(fauna_atlas_id(FaunaSprite::Grazer,FaunaPose::Feeding),58);
        assert_eq!(fauna_atlas_id(FaunaSprite::Prowler,FaunaPose::Feeding),57);
    }

    #[test]
    fn prowler_reaches_and_recovers_without_moving_its_foot_baseline() {
        let eye = ink(250, 197, 97);
        for (phase, (x, y)) in [(20, 11), (18, 10), (20, 11), (19, 10), (19, 10)].into_iter().enumerate() {
            let sprite = prowler(phase);
            assert_eq!(sprite[y][x], eye, "eye silhouette phase {phase}");
            assert_eq!(sprite[22..], [[[0; 4]; SIZE]; 2]);
            assert!(sprite[21].iter().any(|p| p[3] == 255));
        }
    }

    #[test]
    fn slot_ownership_transparency_and_edge_extrusion() {
        let mut bytes = vec![0x35; WIDTH * HEIGHT * 4];
        assert!(compose_fauna_atlas(&mut bytes));
        for ay in 0..HEIGHT {
            for ax in 0..WIDTH {
                let id = ((ay / STRIDE) * COLS + ax / STRIDE) as i16;
                let at = (ay * WIDTH + ax) * 4;
                let p = &bytes[at..at + 4];
                if (FAUNA_ATLAS_FIRST_ID..=FAUNA_ATLAS_LAST_ID).contains(&id) || matches!(id,WILDLIFE_FOCUS_ATLAS_ID | GRAZER_FEEDING_ATLAS_ID) {
                    assert!(p[3] == 0 || p[3] == 255);
                    if p[3] == 0 {
                        assert_eq!(p, [0; 4]);
                    }
                    let x = (ax / STRIDE) * STRIDE + (ax % STRIDE).clamp(2, 25);
                    let y = (ay / STRIDE) * STRIDE + (ay % STRIDE).clamp(2, 25);
                    let center = (y * WIDTH + x) * 4;
                    assert_eq!(p, &bytes[center..center + 4]);
                } else {
                    assert_eq!(p, [0x35; 4], "foreign slot {id}");
                }
            }
        }
        for (g, p) in [(grazer(4), prowler(4))] {
            for s in [g, p] {
                let opaque = s.iter().flatten().filter(|p| p[3] == 255).count();
                assert!((90..=290).contains(&opaque), "silhouette coverage {opaque}");
            }
        }
    }

    #[test]
    fn repeat_is_exact_and_invalid_extent_preserved() {
        let mut a = vec![17; WIDTH * HEIGHT * 4];
        let mut b = a.clone();
        assert!(compose_fauna_atlas(&mut a));
        assert!(compose_fauna_atlas(&mut b));
        assert_eq!(a, b);
        assert!(!compose_fauna_atlas(&mut b[..20]));
        assert_eq!(a, b);
    }
}
