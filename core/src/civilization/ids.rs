//! Stable identifiers and deterministic procedural names for Operation Pantheon.

use crate::biome_field::Biome;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SettlementId(pub u32);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct InhabitantId(pub u64);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BuildingId(pub u32);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PolityId(pub u32);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChronicleEventId(pub u64);

pub const MAX_NAME_BYTES: usize = 24;

/// Fixed-capacity ASCII name (uppercase letters, digits, space, hyphen).
/// Avoids heap allocations and renders directly through procedural bitmap glyphs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FixedName {
    bytes: [u8; MAX_NAME_BYTES],
    len: u8,
}

impl Default for FixedName {
    fn default() -> Self {
        Self { bytes: [0; MAX_NAME_BYTES], len: 0 }
    }
}

impl FixedName {
    pub fn from_ascii(src: &[u8]) -> Self {
        let mut bytes = [0u8; MAX_NAME_BYTES];
        let mut len = 0usize;
        for &ch in src {
            if len >= MAX_NAME_BYTES { break; }
            let upper = if ch.is_ascii_lowercase() { ch.to_ascii_uppercase() } else { ch };
            if upper.is_ascii_uppercase() || upper.is_ascii_digit() || upper == b' ' || upper == b'-' {
                bytes[len] = upper;
                len += 1;
            }
        }
        while len > 0 && bytes[len - 1] == b' ' {
            len -= 1;
            bytes[len] = 0;
        }
        Self { bytes, len: len as u8 }
    }

    pub fn from_raw(bytes: [u8; MAX_NAME_BYTES], len: u8) -> Option<Self> {
        let n = usize::from(len);
        if n > MAX_NAME_BYTES { return None; }
        for &b in &bytes[..n] {
            if !(b.is_ascii_uppercase() || b.is_ascii_digit() || b == b' ' || b == b'-') {
                return None;
            }
        }
        if bytes[n..].iter().any(|&b| b != 0) {
            return None;
        }
        Some(Self { bytes, len })
    }

    pub fn as_bytes(&self) -> &[u8] { &self.bytes[..usize::from(self.len)] }
    pub fn raw_bytes(&self) -> [u8; MAX_NAME_BYTES] { self.bytes }
    pub fn len(&self) -> usize { usize::from(self.len) }
    pub fn is_empty(&self) -> bool { self.len == 0 }

    pub fn as_str(&self) -> &str {
        // SAFETY invariant: constructor admits only valid ASCII bytes.
        core::str::from_utf8(self.as_bytes()).unwrap_or("")
    }
}

pub fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

fn push_slice(buf: &mut [u8; MAX_NAME_BYTES], len: &mut usize, part: &[u8]) {
    for &b in part {
        if *len >= MAX_NAME_BYTES { break; }
        buf[*len] = b;
        *len += 1;
    }
}

/// Deterministic, biome-flavored settlement name unique per seed/id/coordinates.
pub fn procedural_settlement_name(seed: u64, id: SettlementId, x: u16, y: u16, biome: Biome) -> FixedName {
    let mut h = splitmix64(
        seed ^ (u64::from(id.0) << 32) ^ (u64::from(x) << 16) ^ u64::from(y) ^ 0x504f_4c49_5331,
    );
    let prefix: &[&[u8]] = match biome {
        Biome::Forest => &[b"OAK", b"ELM", b"PINE", b"FERN", b"BRIER", b"MOSS", b"ASH", b"THORN"],
        Biome::Grass => &[b"MEAD", b"VALE", b"SUN", b"GRAIN", b"LOAM", b"GREEN", b"STAR", b"WIND"],
        Biome::Hills => &[b"RIDGE", b"CRAG", b"STONE", b"HIGH", b"FLINT", b"KNOLL", b"IRON", b"CAIRN"],
        Biome::Mountain => &[b"PEAK", b"TOR", b"SLATE", b"APEX", b"GRAN", b"DUSK", b"ANVIL", b"SPIRE"],
        Biome::Sand | Biome::Shallows => &[b"DUNE", b"COVE", b"TIDE", b"SALT", b"REED", b"SHOAL", b"BAY", b"PORT"],
        Biome::Snow => &[b"FROST", b"RIME", b"ICE", b"PALE", b"NORTH", b"DRIFT", b"COLD", b"GLIM"],
        Biome::Lava => &[b"CINDER", b"BASALT", b"PYRE", b"FORGE", b"SCAR", b"EMBER", b"CHAR", b"KILN"],
        Biome::DeepOcean => &[b"DEEP", b"ABYSS", b"KELP", b"WAVE", b"BRINE", b"SURGE", b"MIST", b"TIDE"],
    };
    let suffix: &[&[u8]] = &[
        b"HAVEN", b"HOLD", b"WATCH", b"FORD", b"WICK", b"STEAD", b"MARK", b"DALE",
        b"REACH", b"GATE", b"HEARTH", b"CREST", b"TON", b"KEEP", b"BURG", b"FIELD",
    ];
    let mut buf = [0u8; MAX_NAME_BYTES];
    let mut len = 0usize;
    let p = prefix[(h as usize) % prefix.len()];
    h = splitmix64(h);
    let s = suffix[(h as usize) % suffix.len()];
    push_slice(&mut buf, &mut len, p);
    push_slice(&mut buf, &mut len, s);
    FixedName { bytes: buf, len: len as u8 }
}

/// Deterministic polity name derived from its capital name or heraldic rank root.
pub fn procedural_polity_name(seed: u64, id: PolityId) -> FixedName {
    const ROOTS: &[&[u8]] = &[
        b"AUREL", b"SOLAR", b"VERD", b"CAEL", b"THAL", b"ORIN", b"BREN", b"LYR",
        b"KEST", b"TARN", b"Vael", b"NOR", b"SABLE", b"ARID", b"CORV", b"HALD",
    ];
    const ENDS: &[&[u8]] = &[
        b"IA", b"OR", b"AN", b"OS", b"EN", b"UM", b"AR", b"IS",
    ];
    let mut h = splitmix64(seed ^ u64::from(id.0).wrapping_mul(0x517c_c1b7_2722_0a95) ^ 0x494d_5045_5249);
    let mut buf = [0u8; MAX_NAME_BYTES];
    let mut len = 0usize;
    push_slice(&mut buf, &mut len, ROOTS[(h as usize) % ROOTS.len()]);
    h = splitmix64(h);
    push_slice(&mut buf, &mut len, ENDS[(h as usize) % ENDS.len()]);
    FixedName::from_ascii(&buf[..len])
}

/// Deterministic personal name for an individual inhabitant.
pub fn procedural_person_name(seed: u64, id: InhabitantId) -> FixedName {
    const FIRST: &[&[u8]] = &[
        b"AL", b"BR", b"CL", b"DA", b"EL", b"FA", b"GA", b"HA",
        b"IR", b"JO", b"KA", b"LI", b"MA", b"NA", b"OR", b"PE",
        b"QU", b"RA", b"SE", b"TA", b"UL", b"VA", b"WE", b"ZE",
    ];
    const MID: &[&[u8]] = &[
        b"AN", b"EN", b"IN", b"ON", b"AR", b"ER", b"OR", b"EL",
        b"IL", b"AL", b"IS", b"OS", b"US", b"EM", b"AT", b"ED",
    ];
    const LAST: &[&[u8]] = &[
        b"A", b"E", b"O", b"N", b"R", b"S", b"T", b"D",
        b"L", b"K", b"V", b"TH", b"ND", b"RN", b"ST", b"LD",
    ];
    let mut h = splitmix64(seed ^ id.0.wrapping_mul(0xd6e8_feb8_6659_fd93) ^ 0x484f_4d49_4e49);
    let mut buf = [0u8; MAX_NAME_BYTES];
    let mut len = 0usize;
    push_slice(&mut buf, &mut len, FIRST[(h as usize) % FIRST.len()]);
    h = splitmix64(h);
    push_slice(&mut buf, &mut len, MID[(h as usize) % MID.len()]);
    h = splitmix64(h);
    push_slice(&mut buf, &mut len, LAST[(h as usize) % LAST.len()]);
    FixedName { bytes: buf, len: len as u8 }
}
