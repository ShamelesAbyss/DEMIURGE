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
