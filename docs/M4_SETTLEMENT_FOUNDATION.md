# First settlement simulation

This source milestone introduces a headless camp in the existing closed
32×32 Surface Lab. It is not yet an Android tool or a full civilization.
There is one fixed camp with two founders and room to construct three
shelters. It can work only within three tiles of the camp, along safe
four-connected routes.

- A camp must start on passable terrain. Flood, lava, and fire can cut access
  to resources or stop work at the camp itself.
- Food and wood stocks are finite, derived from the actual lab's starting
  biome and fuel. They are separate from wildlife forage and physical fuel;
  harvesting does not yet cut down the on-map tree. Fire can permanently
  reduce still-unharvested stock.
- Each lab tick can gather stock, feed people, construct a shelter from
  twelve units of stored wood, or increase population if food and beds allow.
  With no food, population falls. Rendering never advances the rules.
- The ledger distinguishes harvested, stored, consumed, remaining, and
  terrain-lost stock. Duplicated ticks and mismatched lab inputs do not
  advance the camp.

The camp and timber shelter visuals are generated as transparent 24×24
tiles with padded atlas slots. They are tested against the existing terrain
and fauna atlas layout but are **not drawn in Android yet**. This milestone
does not alter saves, APKs, the existing wildlife rules, or the renderer trial.

To run a fixed forest camp twice, once dry and once with a flood at turn 8:

```sh
cargo run --locked --offline -p demiurge-core --example settlement_trace -- 4507
```

The witness prints actual Rust state (population, shelters, harvest and stores)
and checks the ledger at every step. It is not a performance benchmark.

## Playable-host integration preview

The CAMP tool now calls the same Rust settlement model through the normal
tap dispatch. Founding on safe ground starts a Surface Lab if none is
active; in an existing lab it places one camp without advancing the clock.
Step and Time advance the camp with surface dynamics and wildlife. A
code-generated tent and up to three shelters use the existing EIDOLITH
Vulkan atlas and foreground draw path. Their arrangement depicts the camp
cluster, not individually accessible structure tiles.

A camp turns the existing save into DME3: a checked DME2 lab payload and a
bounded DMC1 record of the camp, remaining stocks and resource usage.
Old DME1 and DME2 remain readable and are still written without a camp.
A prior app release cannot read DME3. An invalid camp or lab does not
replace the current state. This is local autosave, not cloud sync.

### Real tool sequence vs. the stress fixture

At the default seed and fresh camera, select **STEP**, tap the center
tile (256,256), select **CAMP**, tap the same tile, then use **STEP** there
three more times. The camp has three residents, one shelter and 12 stored
food. Use **RAIN** once on that tile and **STEP** again: it feeds all three
from stores (12 → 9) instead of gathering. Leaving the camp dry reaches
18 food on the same tick. The automated host ABI test also restores the
same wet save bytes and rejects a corrupt checkpoint without replacing it.

The existing example's 300-unit Rain is a separate stress fixture, not a
phone input. Tool dispatch, Vulkan-bound quad data and native save/restore
are exercised in host tests. This branch by itself does not establish
Android presentation, Home-return, or physical foldable behavior.

## Camp inspector

Founding a camp opens its read-only Vulkan HUD. With **PAN** or **CAMP**
selected, tap the camp tile to reopen it; tap the panel to dismiss it.
With **RAIN**, **IGNITE**, or **STEP** selected, tapping the ground still
uses the selected world tool. The panel shows residents, shelters, food,
wood and the current camp or supply condition. Rain can show **FLOODED**
before Step: it reports current hazards, not a harvest that has already
happened. **ROUTE CUT** means stock survives somewhere in the nearby
field, but no stock-bearing tile is reachable now. **NO STOCKS** means
no useful harvest remains, not necessarily that stored supplies are gone.
Opening and closing the panel does not tick or write world state. It is
closed on reload, and the DME3 save format is unchanged.
