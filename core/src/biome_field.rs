//! Seeded, bounded climate sampling for future DEMIURGE world generation.
//! Dependency-free, fixed-point and callable without allocating a world grid.

pub const MAX_COORD: u16 = 511;

#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Biome {
    DeepOcean,
    Shallows,
    Sand,
    Grass,
    Forest,
    Hills,
    Mountain,
    Snow,
    Lava,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Climate {
    /// Normalized elevation (0 = deepest basin, 255 = highest peak).
    pub elevation: u8,
    /// Effective soil moisture / air humidity proxy.
    pub moisture: u8,
    /// Fixed normalized climate scale, not degrees.
    pub temperature: u8,
    pub biome: Biome,
}

const ELEVATION: u64 = 0x4953_4c45_5f45_4c56;
const MOISTURE: u64 = 0x434c_494d_5f4d_4f49;
const THERMAL: u64 = 0x434c_494d_5f54_4d50;
const VOLCANIC: u64 = 0x564f_4c43_5f48_4541;
const FRACTION_BITS: u32 = 16;
const ONE: u32 = 1 << FRACTION_BITS;

fn mix(mut n: u64) -> u64 {
    n = (n ^ (n >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    n ^ (n >> 31)
}

fn knot(seed: u64, x: u32, y: u32) -> u32 {
    (mix(seed ^ (u64::from(x) << 32) ^ u64::from(y)) >> 56) as u32
}

// Smooth cubic blend with a zero derivative at lattice boundaries. All
// multiplies in this path stay within u64 for Q16 positions and u8 samples.
fn eased(remainder: u32, spacing: u32) -> u32 {
    let t = u64::from(remainder * ONE / spacing);
    let q = u64::from(ONE);
    ((t * t * (3 * q - 2 * t) + (q * q) / 2) / (q * q)) as u32
}

fn lerp(a: u32, b: u32, u: u32) -> u32 {
    (a * (ONE - u) + b * u + ONE / 2) >> FRACTION_BITS
}

fn noise(seed: u64, x: u32, y: u32, spacing: u32) -> u32 {
    let ix = x / spacing;
    let iy = y / spacing;
    let ux = eased(x % spacing, spacing);
    let uy = eased(y % spacing, spacing);
    let north = lerp(knot(seed, ix, iy), knot(seed, ix + 1, iy), ux);
    let south = lerp(knot(seed, ix, iy + 1), knot(seed, ix + 1, iy + 1), ux);
    lerp(north, south, uy)
}

fn layered(seed: u64, x: u32, y: u32) -> u32 {
    let a = noise(seed, x, y, 128);
    let b = noise(seed ^ 0xd7_c8, x, y, 64);
    let c = noise(seed ^ 0x84_f3, x, y, 32);
    let d = noise(seed ^ 0x19_02, x, y, 16);
    (13 * a + 7 * b + 3 * c + d + 12) / 24
}

fn biome(elevation: u8, moisture: u8, temperature: u8, volcano: bool) -> Biome {
    match elevation {
        0..=88 => Biome::DeepOcean,
        89..=105 => Biome::Shallows,
        106..=112 => Biome::Sand,
        _ if volcano && elevation >= 166 => Biome::Lava,
        _ if temperature <= 69 && (elevation >= 162 || temperature <= 40) => Biome::Snow,
        193..=255 => Biome::Mountain,
        164..=192 => Biome::Hills,
        _ if moisture >= 134 && temperature >= 56 => Biome::Forest,
        _ => Biome::Grass,
    }
}

/// Samples a reproducible 512×512 reference climate. Edits and local weather
/// are intentionally not represented here. Use fixed world coordinates:
/// cropping a viewport or growing a world does not rescale the climate.
pub fn sample(seed: u64, x: u16, y: u16) -> Option<Climate> {
    if x > MAX_COORD || y > MAX_COORD {
        return None;
    }
    let (x, y) = (u32::from(x), u32::from(y));
    let elevation = layered(seed ^ ELEVATION, x, y) as i32;
    let wet = layered(seed ^ MOISTURE, x, y) as i32;
    let thermal = noise(seed ^ THERMAL, x, y, 96) as i32;
    let polar = ((2 * y as i32 - i32::from(MAX_COORD)).abs() * 106 + 255) / 511;
    let lapse = (elevation - 104).max(0) / 2;
    let temperature = (185 - polar - lapse + (thermal - 127) / 3).clamp(0, 255) as u8;
    // The mesoscale cloud field dominates inland. Coasts retain a broad,
    // deterministic moisture uplift; high land dries proportionally.
    let shore = (35 - (elevation - 106).abs()).max(0) * 2 / 3;
    let alpine = (elevation - 155).max(0) / 3;
    let moisture = (wet + shore - alpine).clamp(0, 255) as u8;
    let volcano = noise(seed ^ VOLCANIC, x, y, 64) >= 233;
    let elevation = elevation as u8;
    Some(Climate {
        elevation,
        moisture,
        temperature,
        biome: biome(elevation, moisture, temperature, volcano),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_and_repeatable_seed_domain() {
        assert!(sample(0, 512, 0).is_none());
        assert!(sample(0, 0, 512).is_none());
        assert!(sample(u64::MAX, 511, 511).is_some());
        for seed in 0..64 {
            let a: Vec<_> = (0..64).map(|i| sample(seed, i * 7, i * 8)).collect();
            let b: Vec<_> = (0..64).map(|i| sample(seed, i * 7, i * 8)).collect();
            let c: Vec<_> = (0..64).map(|i| sample(seed + 1, i * 7, i * 8)).collect();
            assert_eq!(a, b);
            assert_ne!(a, c);
        }
    }

    #[test]
    fn contiguous_fields_and_category_coverage_across_64_seeds() {
        let mut counts = [0_u32; 9];
        let mut total = 0_u32;
        let mut same = 0_u32;
        for seed in 0..64 {
            for y in (0..511).step_by(8) {
                for x in (0..511).step_by(8) {
                    let a = sample(seed, x, y).unwrap();
                    let east = sample(seed, x + 1, y).unwrap();
                    let south = sample(seed, x, y + 1).unwrap();
                    counts[a.biome as usize] += 1;
                    for b in [east, south] {
                        total += 1;
                        same += u32::from(a.biome == b.biome);
                        assert!(a.elevation.abs_diff(b.elevation) <= 10);
                        assert!(a.temperature.abs_diff(b.temperature) <= 9);
                        assert!(a.moisture.abs_diff(b.moisture) <= 17);
                    }
                }
            }
        }
        assert!(counts.iter().all(|&count| count >= 20), "{counts:?}");
        assert!(same * 100 / total >= 93, "{same}/{total}");
        assert!(counts[Biome::DeepOcean as usize] > counts[Biome::Lava as usize] * 20);
    }

    #[test]
    fn broad_latitude_temperature_gradient_survives_local_noise() {
        let mut poles = 0_u64;
        let mut midline = 0_u64;
        let mut pairs = 0_u64;
        for seed in 0..64 {
            for x in (0..512).step_by(13) {
                let north = u64::from(sample(seed, x, 0).unwrap().temperature);
                let south = u64::from(sample(seed, x, 511).unwrap().temperature);
                poles += (north + south) / 2;
                midline += u64::from(sample(seed, x, 255).unwrap().temperature);
                pairs += 1;
            }
        }
        assert!(midline > poles + 90 * pairs);
    }
}
