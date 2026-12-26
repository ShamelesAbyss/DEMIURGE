//! Camp-only checkpoint. Embed only alongside a matching restored Surface Lab.
//! Coordinates and initial stocks are derived from the validated lab baseline.
use super::{capacity, Biome, Settlement, SiteCell, Stock, SurfaceRegion, CELLS};

const MAGIC: &[u8; 4] = b"DMC1";
const HEADER: usize = 24;
const ENTRY: usize = 20;
/// Exact size of a DMC1 camp checkpoint; there is no variable-sized allocation.
pub const SETTLEMENT_CHECKPOINT_BYTES: usize = HEADER + ENTRY * CELLS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettlementCheckpointError {
    InvalidFormat,
    WrongLab,
    InvalidStocks,
}

impl Settlement {
    /// Records the camp's baseline binding and all spent or lost stocks.
    /// This does not include live lab tiles; save the paired lab separately.
    pub fn checkpoint_bytes(&self) -> [u8; SETTLEMENT_CHECKPOINT_BYTES] {
        let mut out = [0; SETTLEMENT_CHECKPOINT_BYTES];
        out[..4].copy_from_slice(MAGIC);
        for (i, n) in [self.site.0, self.site.1, self.origin.0, self.origin.1]
            .into_iter()
            .enumerate()
        {
            put(&mut out, 4 + 2 * i, n);
        }
        out[12..20].copy_from_slice(&self.tick.to_le_bytes());
        out[20] = self.population;
        out[21] = self.houses;
        put(&mut out, 22, self.food_used);
        for (slot, cell) in out[HEADER..].chunks_exact_mut(ENTRY).zip(&self.cells) {
            if let Some(cell) = cell {
                slot[..12].copy_from_slice(&baseline(cell));
                put(slot, 12, cell.food.lost);
                put(slot, 14, cell.food.gathered);
                put(slot, 16, cell.wood.lost);
                put(slot, 18, cell.wood.gathered);
            }
        }
        out
    }

    /// Atomically restore saved stocks against a previously restored lab.
    /// A flooded or burning camp remains valid; only new founding needs safety.
    pub fn from_checkpoint_bytes(
        region: &SurfaceRegion,
        bytes: &[u8],
    ) -> Result<Self, SettlementCheckpointError> {
        use SettlementCheckpointError::{InvalidFormat, InvalidStocks, WrongLab};
        if bytes.len() != SETTLEMENT_CHECKPOINT_BYTES || &bytes[..4] != MAGIC {
            return Err(InvalidFormat);
        }
        let (x, y) = (get(bytes, 4), get(bytes, 6));
        let origin = (get(bytes, 8), get(bytes, 10));
        let tick = u64::from_le_bytes(bytes[12..20].try_into().expect("fixed width"));
        if origin != region.origin() || tick != region.tick_count() || !region.contains(x, y) {
            return Err(WrongLab);
        }
        let mut camp = Self::from_baseline(region, x, y);
        camp.population = bytes[20];
        camp.houses = bytes[21];
        camp.food_used = get(bytes, 22);
        for (slot, cell) in bytes[HEADER..].chunks_exact(ENTRY).zip(&mut camp.cells) {
            let Some(cell) = cell else {
                if slot != [0; ENTRY] {
                    return Err(InvalidFormat);
                }
                continue;
            };
            if slot[..12] != baseline(cell) {
                return Err(WrongLab);
            }
            cell.food.lost = get(slot, 12);
            cell.food.gathered = get(slot, 14);
            cell.wood.lost = get(slot, 16);
            cell.wood.gathered = get(slot, 18);
            let live = region.tile(cell.x, cell.y).ok_or(WrongLab)?;
            let (food_now, wood_now) = capacity(cell.biome, live);
            if !consistent(cell.food, food_now) || !consistent(cell.wood, wood_now) {
                return Err(InvalidStocks);
            }
        }
        if !camp.validate() {
            return Err(InvalidStocks);
        }
        Ok(camp)
    }
}

fn consistent(stock: Stock, current: u16) -> bool {
    let Some(unharvested) = stock.initial.checked_sub(stock.gathered) else {
        return false;
    };
    // Live fuel cannot increase; spent material cannot be lost again to fire.
    stock.lost == stock.initial.saturating_sub(current).min(unharvested)
}

fn put(bytes: &mut [u8], offset: usize, value: u16) {
    bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn get(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(bytes[offset..offset + 2].try_into().expect("fixed width"))
}

fn baseline(cell: &SiteCell) -> [u8; 12] {
    let mut bytes = [0; 12];
    bytes[0] = match cell.biome {
        Biome::DeepOcean => 1,
        Biome::Shallows => 2,
        Biome::Sand => 3,
        Biome::Grass => 4,
        Biome::Forest => 5,
        Biome::Hills => 6,
        Biome::Mountain => 7,
        Biome::Snow => 8,
        Biome::Lava => 9,
    };
    let t = cell.activation;
    bytes[1] = u8::from(t.burning);
    bytes[2..4].copy_from_slice(&t.elevation.to_le_bytes());
    for (i, value) in [t.water, t.lava, t.fuel, t.stone].into_iter().enumerate() {
        put(&mut bytes, 4 + 2 * i, value);
    }
    bytes
}
