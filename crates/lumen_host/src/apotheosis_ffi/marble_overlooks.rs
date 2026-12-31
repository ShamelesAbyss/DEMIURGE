//! Presentation-only permanent marble overlooks. No collision, gameplay or save state.
use std::collections::VecDeque;

const REGION: u16 = 32;
const PAD: u16 = 6;
const WIDTH: u16 = REGION + PAD * 2;
const SAMPLE_BUDGET: usize = 96;
const CACHE_CAPACITY: usize = 64;
const MAX_VISIBLE: usize = 12;
pub(super) const HEIGHT_TILES: f32 = 3.7;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Ground {
    pub elevation: u8,
    pub rocky_foothill: bool,
    pub wet: bool,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct Anchor {
    pub x: u16,
    pub y: u16,
}

// Full fixed-region collar, never cropped or scored relative to the camera.
struct Pending {
    region: Anchor,
    cells: Vec<Ground>,
}

impl Pending {
    fn at(&self, x: u16, y: u16) -> Ground {
        self.cells[y as usize * WIDTH as usize + x as usize]
    }

    fn choose(&self, side: u16, salt: u64) -> Option<Anchor> {
        let mut best = None;
        for dy in PAD..PAD + REGION {
            for dx in PAD..PAD + REGION {
                let p = Anchor {
                    x: self.region.x * REGION + dx - PAD,
                    y: self.region.y * REGION + dy - PAD,
                };
                if p.x < PAD || p.y < PAD || p.x + PAD >= side || p.y + PAD >= side {
                    continue;
                }
                let center = self.at(dx, dy);
                if !center.rocky_foothill || center.wet || !(155..=174).contains(&center.elevation) {
                    continue;
                }
                let mut low = center.elevation;
                let mut high = center.elevation;
                let mut dry = true;
                for [ox, oy] in FOOTPRINT {
                    let g = self.at((dx as i32 + ox) as u16, (dy as i32 + oy) as u16);
                    dry &= !g.wet;
                    low = low.min(g.elevation);
                    high = high.max(g.elevation);
                }
                if !dry || high - low > 6 {
                    continue;
                }
                let drop = center.elevation.saturating_sub(
                    self.at(dx, dy + 2).elevation.min(self.at(dx, dy + 3).elevation)
                );
                if !(8..=22).contains(&drop) {
                    continue;
                }
                let mut wet: u8 = 0;
                for oy in 1..=PAD {
                    for ox in 0..=PAD - oy {
                        wet += u8::from(self.at(dx + ox, dy + oy).wet);
                        if ox != 0 {
                            wet += u8::from(self.at(dx - ox, dy + oy).wet);
                        }
                    }
                }
                if wet == 0 {
                    continue;
                }
                // River outlook first, then suitable slope, then world-keyed tie-break.
                let z = (salt ^ (u64::from(p.x) << 32) ^ u64::from(p.y))
                    .wrapping_mul(0x9e37_79b9_7f4a_7c15);
                let rank = (wet, u8::MAX - 14u8.abs_diff(drop), z ^ (z >> 29), p);
                if best.is_none_or(|b| rank > b) {
                    best = Some(rank);
                }
            }
        }
        best.map(|(_, _, _, p)| p)
    }
}

const FOOTPRINT: [[i32; 2]; 6] = [[-1,-1],[0,-1],[1,-1],[-1,0],[0,0],[1,0]];

#[derive(Default)]
pub(super) struct MarbleOverlooks {
    key: Option<(u64, u16)>,
    completed: VecDeque<(Anchor, Option<Anchor>)>,
    pending: Option<Pending>,
}

impl MarbleOverlooks {
    /// 'visible' is the inclusive native-detail tile rectangle [left, top, right, bottom].
    /// 'baseline' must read seeded terrain, never subsequent mutable world overlays.
    /// 'is_safe' reads live terrain/occupancy; it runs only for completed visible footprints.
    pub(super) fn visible(
        &mut self, world_key: u64, side: u16, visible: [u16; 4],
        mut baseline: impl FnMut(u16, u16) -> Ground,
        mut is_safe: impl FnMut(u16, u16) -> bool,
    ) -> Vec<Anchor> {
        if self.key != Some((world_key, side)) {
            *self = Self { key: Some((world_key, side)), ..Self::default() };
        }
        if side == 0 {
            return Vec::new();
        }
        let [x0, y0, x1, y1] = visible.map(|v| v.min(side - 1));
        if x0 > x1 || y0 > y1 {
            return Vec::new();
        }
        let regions = [x0 / REGION, y0 / REGION, x1 / REGION, y1 / REGION];
        let [l, t, r, b] = regions;
        if self.pending.as_ref().is_some_and(|p| {
            !(l..=r).contains(&p.region.x) || !(t..=b).contains(&p.region.y)
        }) {
            self.pending = None;
        }
        if self.pending.is_none() {
            let center = [(x0 + (x1 - x0) / 2) / REGION, (y0 + (y1 - y0) / 2) / REGION];
            self.pending = (t..=b).flat_map(|y| (l..=r).map(move |x| Anchor { x, y }))
                .filter(|coord| !self.completed.iter().any(|(r, _)| r == coord))
                .min_by_key(|p| (p.x.abs_diff(center[0]) + p.y.abs_diff(center[1]), p.y, p.x))
                .map(|region| Pending { region, cells: Vec::with_capacity(usize::from(WIDTH * WIDTH)) });
        }
        if let Some(p) = &mut self.pending {
            let limit = (p.cells.len() + SAMPLE_BUDGET).min(usize::from(WIDTH * WIDTH));
            for i in p.cells.len()..limit {
                let x = i as i32 % i32::from(WIDTH) + i32::from(p.region.x * REGION) - i32::from(PAD);
                let y = i as i32 / i32::from(WIDTH) + i32::from(p.region.y * REGION) - i32::from(PAD);
                p.cells.push(if (0..i32::from(side)).contains(&x) && (0..i32::from(side)).contains(&y) {
                    baseline(x as u16, y as u16)
                } else { Ground::default() });
            }
            if p.cells.len() == usize::from(WIDTH * WIDTH) {
                let picked = p.choose(side, world_key);
                if self.completed.len() == CACHE_CAPACITY {
                    self.completed.pop_front();
                }
                self.completed.push_back((p.region, picked));
                self.pending = None;
            }
        }
        let mut shown = self.completed.iter().filter_map(|(_, p)| *p)
            .filter(|p| (x0..=x1).contains(&p.x) && (y0..=y1).contains(&p.y))
            .collect::<Vec<_>>();
        shown.sort_unstable_by_key(|p| (p.y, p.x));
        shown.into_iter().filter(|p| {
            FOOTPRINT.into_iter().all(|[ox, oy]| {
                is_safe((i32::from(p.x) + ox) as u16, (i32::from(p.y) + oy) as u16)
            })
        }).take(MAX_VISIBLE).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn terraced(x: u16, y: u16) -> Ground {
        Ground {
            elevation: if y <= 16 { 164 } else { 150 },
            rocky_foothill: (x, y) == (16, 16),
            wet: y >= 20,
        }
    }

    #[test]
    fn bounded_and_stable_on_live_hazard_camera_revisit_and_cache_reset() {
        assert_eq!(HEIGHT_TILES, 3.7);
        let mut cache = MarbleOverlooks::default();
        let visible = [12, 12, 19, 19];
        let expected = vec![Anchor { x: 16, y: 16 }];
        let mut calls = 0;
        for _ in 0..21 {
            let mut frame_calls = 0;
            cache.visible(11, 64, visible, |x, y| {
                frame_calls += 1; terraced(x, y)
            }, |_, _| true);
            calls += frame_calls;
            assert!(frame_calls <= SAMPLE_BUDGET);
        }
        assert_eq!(calls, usize::from((REGION + PAD) * (REGION + PAD)));
        let no_refresh = |_, _| panic!("completed region sampled again");
        assert_eq!(cache.visible(11, 64, visible, no_refresh, |_, _| true), expected);
        assert!(cache.visible(11, 64, visible, no_refresh, |x, y| (x,y) != (15,15)).is_empty());
        cache.visible(11, 64, [46,46,50,50], terraced, |_,_| true);
        assert_eq!(cache.visible(11, 64, visible, no_refresh, |_, _| true), expected);
        assert!(cache.visible(12, 64, visible, terraced, |_, _| true).is_empty());
        for _ in 0..21 { cache.visible(12, 64, visible, terraced, |_, _| true); }
        assert_eq!(cache.visible(12, 64, visible, no_refresh, |_, _| true), expected);
    }

    #[test]
    fn rejects_flat_flooded_and_exposed_terrain() {
        for rejection in 0..3 {
            let mut cache = MarbleOverlooks::default();
            for _ in 0..22 {
                let shown = cache.visible(11, 64, [12,12,19,19], |x,y| {
                    let mut c = terraced(x,y);
                    match rejection {
                        0 => c.elevation = 164,
                        1 if (x,y)==(15,15) => c.wet = true,
                        2 => c.wet = false,
                        _ => {}
                    }
                    c
                }, |_,_| true);
                assert!(shown.is_empty());
            }
        }
    }

    #[test]
    fn fixture_if_requested() {
        let Some(path) = std::env::var_os("DEMIURGE_MARBLE_FIXTURE") else { return; };
        let bytes = std::fs::read(path).unwrap();
        assert_eq!(bytes.len(), 256*256*3);
        let mut cache = MarbleOverlooks::default();
        let view = [96, 128, 127, 159];
        let mut shown = Vec::new();
        for _ in 0..22 {
            shown = cache.visible(4507, 256, view, |x,y| {
                let off = (usize::from(y)*256 + usize::from(x))*3;
                Ground { rocky_foothill: bytes[off] == 9, wet: bytes[off+1] != 0, elevation: bytes[off+2] }
            }, |_,_| true);
        }
        eprintln!("Fjordlands 4507: {shown:?}");
        assert_eq!(shown, [Anchor { x:107, y:156 }]);
    }
}
