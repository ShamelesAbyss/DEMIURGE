//! Deterministic brush footprints in world tile coordinates.
//! Enumerating a footprint neither allocates nor edits the simulation.

pub const MAX_RADIUS: u8 = 12;
pub const WORLD_SIDE: u16 = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrushMode {
    Single,
    Circle,
    /// All tiles in the clipped candidate rectangle.
    Square,
    /// Deterministic sampling within a circular footprint.
    ///
    /// The center is always selected. Other tiles depend only on the seed and
    /// absolute tile coordinates, so clipping cannot reshuffle the pattern.
    Scattered { seed: u64, density_percent: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Brush {
    radius: u8,
    mode: BrushMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrushError {
    RadiusOutOfRange,
    SingleRequiresZeroRadius,
    DensityOutOfRange,
    CenterOutOfBounds,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tile {
    pub x: u16,
    pub y: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileBounds {
    pub min_x: u16,
    pub min_y: u16,
    /// Exclusive maximum; may equal WORLD_SIDE.
    pub end_x: u16,
    /// Exclusive maximum; may equal WORLD_SIDE.
    pub end_y: u16,
}

impl Brush {
    pub fn new(mode: BrushMode, radius: u8) -> Result<Self, BrushError> {
        if radius > MAX_RADIUS {
            return Err(BrushError::RadiusOutOfRange);
        }
        match mode {
            BrushMode::Single if radius != 0 => return Err(BrushError::SingleRequiresZeroRadius),
            BrushMode::Scattered { density_percent, .. }
                if !(1..=100).contains(&density_percent) =>
            {
                return Err(BrushError::DensityOutOfRange);
            }
            _ => {}
        }
        Ok(Self { radius, mode })
    }

    /// Returns the clipped candidate rectangle, not a promise that each tile
    /// inside it is selected. A valid centered brush has a nonempty rectangle.
    pub fn bounds(self, center: Tile) -> Result<TileBounds, BrushError> {
        if center.x >= WORLD_SIDE || center.y >= WORLD_SIDE {
            return Err(BrushError::CenterOutOfBounds);
        }
        let r = u16::from(self.radius);
        Ok(TileBounds {
            min_x: center.x.saturating_sub(r),
            min_y: center.y.saturating_sub(r),
            end_x: (center.x + r + 1).min(WORLD_SIDE),
            end_y: (center.y + r + 1).min(WORLD_SIDE),
        })
    }

    /// Unique coordinates in strict row-major order, clipped to the field.
    /// At most (2*MAX_RADIUS+1)^2 candidate checks for one brush.
    pub fn tiles(self, center: Tile) -> Result<BrushTiles, BrushError> {
        let bounds = self.bounds(center)?;
        Ok(BrushTiles {
            brush: self,
            center,
            bounds,
            cursor: Tile { x: bounds.min_x, y: bounds.min_y },
        })
    }

    fn selects(self, center: Tile, tile: Tile) -> bool {
        if tile == center {
            return true;
        }
        let dx = i32::from(tile.x) - i32::from(center.x);
        let dy = i32::from(tile.y) - i32::from(center.y);
        let r = i32::from(self.radius);
        if self.mode != BrushMode::Square && dx * dx + dy * dy > r * r {
            return false;
        }
        match self.mode {
            BrushMode::Single => false,
            BrushMode::Circle | BrushMode::Square => true,
            BrushMode::Scattered { seed, density_percent } => {
                // Domain-pack coordinates unambiguously, then map a 32-bit
                // sample into 100 equal-width buckets using multiply-high.
                let coordinates = (u64::from(tile.y) << 32) | u64::from(tile.x);
                let sample = hash(seed ^ 0xab4e_9245_cc1e_8fe3 ^ coordinates) >> 32;
                ((sample * 100) >> 32) < u64::from(density_percent)
            }
        }
    }
}

fn hash(mut n: u64) -> u64 {
    n = (n ^ (n >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    n ^ (n >> 31)
}

#[derive(Debug, Clone)]
pub struct BrushTiles {
    brush: Brush,
    center: Tile,
    bounds: TileBounds,
    cursor: Tile,
}

impl Iterator for BrushTiles {
    type Item = Tile;

    fn next(&mut self) -> Option<Self::Item> {
        while self.cursor.y < self.bounds.end_y {
            let tile = self.cursor;
            self.cursor.x += 1;
            if self.cursor.x == self.bounds.end_x {
                self.cursor.x = self.bounds.min_x;
                self.cursor.y += 1;
            }
            if self.brush.selects(self.center, tile) {
                return Some(tile);
            }
        }
        None
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        if self.cursor.y >= self.bounds.end_y {
            return (0, Some(0));
        }
        let full_rows = usize::from(self.bounds.end_y - self.cursor.y - 1);
        let width = usize::from(self.bounds.end_x - self.bounds.min_x);
        let remaining_this_row = usize::from(self.bounds.end_x - self.cursor.x);
        (0, Some(full_rows * width + remaining_this_row))
    }
}

impl core::iter::FusedIterator for BrushTiles {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_radius_density_and_center_before_iteration() {
        assert_eq!(Brush::new(BrushMode::Circle, u8::MAX), Err(BrushError::RadiusOutOfRange));
        assert_eq!(Brush::new(BrushMode::Single, 1), Err(BrushError::SingleRequiresZeroRadius));
        for density in [0, 101, u8::MAX] {
            assert_eq!(
                Brush::new(BrushMode::Scattered { seed: 0, density_percent: density }, 12),
                Err(BrushError::DensityOutOfRange)
            );
        }
        let circle = Brush::new(BrushMode::Circle, MAX_RADIUS).unwrap();
        for center in [Tile { x: 512, y: 0 }, Tile { x: 0, y: 512 }, Tile { x: u16::MAX, y: u16::MAX }] {
            assert!(matches!(circle.tiles(center), Err(BrushError::CenterOutOfBounds)));
        }
    }

    #[test]
    fn zero_radius_in_any_mode_means_exactly_one_tile() {
        let center = Tile { x: 511, y: 511 };
        for mode in [BrushMode::Single, BrushMode::Circle, BrushMode::Scattered { seed: 5, density_percent: 1 }] {
            let brush = Brush::new(mode, 0).unwrap();
            let mut tiles = brush.tiles(center).unwrap();
            assert_eq!(tiles.size_hint().1, Some(1));
            assert_eq!(tiles.next(), Some(center));
            assert_eq!(tiles.next(), None);
            assert_eq!(tiles.next(), None);
            assert_eq!(tiles.size_hint(), (0, Some(0)));
        }
    }

    #[test]
    fn rectangle_is_clipped_and_circle_matches_exact_geometry() {
        let brush = Brush::new(BrushMode::Circle, 12).unwrap();
        for center in [
            Tile { x: 256, y: 256 },
            Tile { x: 0, y: 0 },
            Tile { x: 3, y: 508 },
            Tile { x: 511, y: 0 },
            Tile { x: 511, y: 511 },
        ] {
            let rect = brush.bounds(center).unwrap();
            let expected: Vec<_> = (0..WORLD_SIDE).flat_map(|y| {
                (0..WORLD_SIDE).filter_map(move |x| {
                    let sq = (i32::from(x) - i32::from(center.x)).pow(2)
                        + (i32::from(y) - i32::from(center.y)).pow(2);
                    (sq <= 144).then_some(Tile { x, y })
                })
            }).collect();
            let actual: Vec<_> = brush.tiles(center).unwrap().collect();
            assert_eq!(actual, expected);
            assert!(actual.iter().all(|t| (rect.min_x..rect.end_x).contains(&t.x)
                && (rect.min_y..rect.end_y).contains(&t.y)));
            assert!(actual.windows(2).all(|pair| (pair[0].y, pair[0].x) < (pair[1].y, pair[1].x)));
            assert!((1..=625).contains(&usize::from(rect.end_x - rect.min_x)
                .checked_mul(usize::from(rect.end_y - rect.min_y)).unwrap()));
        }
        assert_eq!(
            brush.bounds(Tile { x: 511, y: 0 }).unwrap(),
            TileBounds { min_x: 499, min_y: 0, end_x: 512, end_y: 13 }
        );
    }

    #[test]
    fn deterministic_scatter_contains_center_and_matches_overlapping_edge_patterns() {
        let a = Tile { x: 0, y: 0 };
        let b = Tile { x: 6, y: 6 };
        let circle = Brush::new(BrushMode::Circle, 12).unwrap();
        let tiles_a: Vec<_> = circle.tiles(a).unwrap().collect();
        let tiles_b: Vec<_> = circle.tiles(b).unwrap().collect();
        for seed in 0..64 {
            let scattered = Brush::new(BrushMode::Scattered { seed, density_percent: 33 }, 12).unwrap();
            let aa: Vec<_> = scattered.tiles(a).unwrap().collect();
            let aa_repeat: Vec<_> = scattered.tiles(a).unwrap().collect();
            let bb: Vec<_> = scattered.tiles(b).unwrap().collect();
            assert_eq!(aa, aa_repeat);
            assert!(aa.contains(&a) && bb.contains(&b));
            assert!(aa.len() > 1 && aa.len() < tiles_a.len());
            for point in &tiles_a {
                if *point != a && *point != b && tiles_b.contains(point) {
                    assert_eq!(aa.contains(point), bb.contains(point));
                }
            }
        }
    }

    #[test]
    fn full_density_matches_circle_and_different_seeds_vary_low_density() {
        let center = Tile { x: 0, y: 511 };
        let scattered = |seed, density_percent| {
            Brush::new(BrushMode::Scattered { seed, density_percent }, 12).unwrap()
                .tiles(center).unwrap().collect::<Vec<_>>()
        };
        assert_eq!(scattered(0, 100), Brush::new(BrushMode::Circle, 12).unwrap()
            .tiles(center).unwrap().collect::<Vec<_>>());
        assert_ne!(scattered(0, 33), scattered(u64::MAX, 33));
        let selected: usize = (0..64).map(|seed| scattered(seed, 33).len() - 1).sum();
        let opportunities = 64 * (scattered(0, 100).len() - 1);
        assert!((29..=37).contains(&(100 * selected / opportunities)));
    }
}

#[cfg(test)]
mod square_shape_tests {
    use super::*;

    #[test]
    fn square_edges_are_clipped_and_row_major() {
        let brush = Brush::new(BrushMode::Square, 2).unwrap();
        let actual: Vec<_> = brush.tiles(Tile { x: 0, y: WORLD_SIDE - 1 }).unwrap().collect();
        let expected: Vec<_> = (WORLD_SIDE-3..WORLD_SIDE)
            .flat_map(|y| (0..3).map(move |x| Tile { x, y })).collect();
        assert_eq!(actual, expected);
    }
}
