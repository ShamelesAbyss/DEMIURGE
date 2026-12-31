# Living Kingdoms test gate

**Status:** test checklist, not a pass report. Run against the exact APK handed to the owner. Rust state, DMR3 packets, Android installation, and pixels on a physical Fold are different verification gates.

## Candidate and rollout isolation

1. Use the combined Living Kingdoms development branch. Freeze the full game SHA, engine tag and resolved commit, Android package/version/build, atlas digests, unsigned digest, and signed digest before handoff. The engine is EIDOLITH v0.8.0 at e35589df9d6f43b42ec987c7b088bde65bf0afd4.
2. Keep build 50 and main unchanged. Use a fresh version code above 50 for the changed APK. Never use force-push or publish a release as part of this gate.
3. Run the exact commit from a clean **Linux filesystem** checkout with a separate build-output directory. Preserve the completed build 50 output. Use Rust 1.100.1, Android Platform and Build Tools 35, NDK r27c, JDK 21, and the clean pinned engine checkout.
4. Stop on a provenance, package, signature, upgrade, or save failure. No key material belongs in a checkout, CI workflow, upload, or artifact. Copy only the production-signed verified APK to the owner's private Drive after the local signing ceremony.
5. Prefer a separate file for experimental world saves on first test, or a restorable user-visible backup before any new-format write. Build 50's older DME5 reader refuses a nonempty civilization payload; an app downgrade is **not** a save migration. A newer APK can be an in-place app update and still need a separate world-save rollback plan.

## Automated gates

- cargo test --locked --workspace. Keep existing legacy saves, engine identity, and build 50 world overview tests. New tests must drive native founder/lair actions and world ticks rather than pre-seeding a render fixture.
- Test the exact native sequence: place valid founders while paused; assert meaningful result, unchanged tick, founder identities, and settlement ownership; reject water/lava, bad coordinates, duplicate/overlap, and over-cap placement without mutating the authoritative settlement data. Verify inspect does not mutate it either.
- Compare human/dwarf development under documented comparable sites. Verify food consumption and losses, construction resource debits, and growth/failure conditions from state; no timer-only tier increment. Verify a lair changes a valid decision or route relative to an identical no-lair control. Every behavior claim needs an observable, reproducible state change.
- Compare resources, owners, founder kinds, citizen positions, lair state, and exact continuation across cold DME5 reopen. Test build 50 empty-civ archives, unrelated and malformed nonempty payloads, truncation, caps, and a rejected reload leaving the current session unchanged. Bringing the camera to a distant region must not alone starve, duplicate, or stop an existing settlement.
- Verify each portrait/settlement/lair draws from real authoritative records through the DMR3 packet and native decoder. Check finite positions, atlas slot and UV bounds, visibility under vegetation/particle load, and renderer cap (2,048 background / 4,096 foreground). At a distant zoom, avoid tiny duplicated art or a disappearing settlement: use bounded markers if the build ships them.
- Run python3 -m unittest discover -s android/tools -p test_verify_engine_apk.py under Linux with Info-ZIP installed. Run the repository's Android build script with DEMIURGE_ANDROID_OUT aimed at the new candidate directory. Verify production app ID, ARM64-only, no debug flag, exact embedded SPIR-V provenance, signed-to-unsigned content equivalence, and zipalign -c -P 16 4.

## Flood Refuge sandbox (build 55)

Choose **Living Kingdoms → Flood Refuge · Test sandbox**. This Tiny 4507 test
has two Human settlements with a peaceful treaty. The origin starts low on
food; the receiving town has stocked meals and an operational dry house.
These are authored starting conditions, not a forced migration script.

1. Use **Flood homes** at (112,112), then **Step**. Inspect the affected town
   and look for a relocation plan. The source site floods while the dry path
   east stays open.
2. Save and reopen **Flood Refuge** mid-walk. The traveler keeps their
   identity, health, ancestry, origin and existing plan. Ordinary realm and
   River Crossing files are never opened by this test slot.
3. Step until the resident reaches the receiving house near (121,112).
   Inspect both towns and follow the migration entry in their recent histories.
   Refuge arrival does not manufacture stock or people. Ordinary births and
   deaths can still alter total population and have separate history records.
4. Flood the trail rather than the homes in a separate experiment. A traveler
   may wait instead of taking an impossible route. Clear it and step again.

## Wilds (build 54)

- A new Tiny Archipelago with seed **4507** and roughly 24% land is a useful
  fish-start fixture. Fresh ecology seeds animals into fitting terrain, zero
  wildlife density stays empty, and no existing save is repopulated.
- Use **Life → Inspect a wild creature** near a visible animal. An initial
  stock of coastal food grows slowly on suitable wet shallow tiles. Animals
  feed on finite forage and magic; there is no direct energy grant from those
  terrain-bound roles. Existing scavenger behavior is not a carcass ledger.
- Try flooding a meadow with pollinators nearby. The wet tile no longer feeds
  them and the same scene still advances only when you press Play or Step.
  Newly drained shallow beds turn to visible sand rather than continuing to
  show surface current.
- Simulate multiple remote wildlife groups and move the camera away. The
  wildlife frontier is scheduled from occupied regions and protects the
  civilization working set. Animals outside that bounded tick go dormant, not
  extinct because the viewport moved.

## Frontiers (build 53)

- **Life → Found a goblin settlement** on viable dry land. One founder is a
  real trader. No treaty, cargo, or stock is granted beyond normal founding.
- **Life → Found a demon settlement** on dry Aether Grove with at least 64
  magic. Celestial Anomaly can create an eligible tile; a successful founding
  uses 48 magic. Rejection must not spend magic or alter settlements.
- Use **Life → Inspect** to read an individual animal on an unclaimed tile,
  scout accessible resource stocks, or see settlement and caravan causes.
- In **Powers**, use the grouped catalog; **Brush** opens both footprint and
  intensity controls. Zoom close to a wet/dry bank or ridge to inspect subtle
  topographic shading. Overview and emergency hazard markers remain readable.
- Up to six settlements share one realm. At most 48 working regions across
  claims and lairs are admitted. This is a bounded milestone, not limitless
  independent simulations.

## River Crossing sandbox (build 52 onward)

From the main screen choose **Living Kingdoms → River Crossing · Test sandbox**.
This authored Tiny seed-4507 scenario has its own DME5 file; it does not open or
write the ordinary Living Kingdoms slot. Its starter treaty and cargo stocks
are deliberately pre-seeded. Town actions, bridge/path decisions, shipment
debits, and deliveries still run on the ordinary simulation.

1. Leave the world paused. Step once so a caravan can load. Use the Life inspector
   in the home town at (112,112) to check its cargo and destination (120,112).
2. Press **Flood crossing** and then **Step**. Inspect the same trader: the
   crossing at (116,112) should be impassable and cargo should still be in transit.
   The southern alternate at (112,120) must not steal a loaded shipment.
3. **Save**, close the realm, reopen the River Crossing sandbox, and inspect
   again. The normal Living Kingdoms realm should be unchanged.
4. While paused, press **Dry crossing** until the route reopens (four presses
   remove one standard authored Flood if no other water has arrived). Step to
   watch the original shipment continue, and inspect both towns for delivery
   and the return shipment. Water can continue to move between steps.
5. On the Fold, also try World → pinch back to the crossing and rotate with the
   world paused. Coast animation should continue without advancing the trade
   simulation. Record the build and separate host tests from device observations.

## Physical Android: one focused test route

Use a signed candidate and a fresh disposable Apotheosis world. Record APK build, Android version, device, seed, world size, archetype and initial generation settings. Never clear the user's existing app data just to obtain a fixture.

1. **Placement:** Pause the realm. Open Life; select Human Founders and tap viable dry ground. Record the confirmation and a close-up. Select Dwarf Founders at a second dry site far enough away. Inspect both and record their actual initial people, stage and inventory. Try a duplicate placement in the first site and then a water tile; neither may create a new settlement.
2. **Viewport:** Tap World. Capture the four terrain edges, then pinch directly onto each town and confirm the same site stays under the gesture. Fold, unfold and rotate while zoomed out, then pinch toward a settlement again. The map should remain interactive and a pinch/drag must not inadvertently cast or place founders.
3. **Consequence:** Place a monster lair near a relevant land route, without overlapping either town. Record the inspector before and after ticks. Advance only as far as the fixture calls for. Capture native evidence of the affected decision and correlate it with visible motion or status; compare a separate control world with the same seed and no lair. If trade, wars or migration aren't in the candidate, record them as untested/not shipped rather than passing them from icons.
4. **Persistence:** Save, return Home, then cold-reopen the realm. Reinspect both settlements and lair. Compare IDs, populations, stage/inventory, and visible location to the pre-close notes. Resume the world and show it continues normally rather than resetting. Separately confirm the previous release's world opens or stays intact via the intended compatibility path.
5. **Evidence:** Report per gate as PASS, FAIL, or UNMEASURED, with build number and exact reproduction steps. A host-generated PNG or a successful APK package is not proof of device rendering. No FPS claims without device telemetry.

## Bestiary (build 56)

Choose a new Living Kingdoms world to set land balance and starting wildlife.
The preview shows terrain only. Set starting wildlife to 0 for a controlled
empty start, or leave it on for habitat-selected populations.

Pause and zoom into the coast. Choose **Life → Species → Water → Shoal Glimmer**.
A tap on dry soil must reject placement without editing the world; a suitable
shallow tile should accept it. Resume to watch the articulated swim frames,
then save and reopen to verify the same population survives the round trip.
Abyss Leviathan requires deep water and uses a distinct serpentine swim cycle.
The same placement menu provides land, bird and mystic species with their own
habitat checks. Device visual and performance validation remain open.

## Watercourse (build 57)

Choose **Living Kingdoms → Watercourse · Test sandbox**. This separate save
opens on a dry downhill channel. Tap **Release spring** once, then tap **Step**
repeatedly. The button places one ordinary Flood Surge pulse at (123,128);
it is not an infinite water source. Watch the pulse move east across the
region edge at x=128 toward the lower basin at (133,128). Use Inspect to
compare tile water values. The thinnest runoff keeps the ground texture
visible; higher water deepens to a stream. **Drain source** only removes water
from the starting tile and does not teleport downstream water away.

Save partway, go Home, reopen the Watercourse sandbox and continue stepping.
The equivalent host path verifies exact DME5 replay, destination capacity and
conservation (excluding explicit sources/sinks such as powers and fire).
Marine reservoirs and unloaded chunks are closed boundaries in this first
inland pass. Background ocean graphics are presentation-only. River Crossing
and Flood Refuge retain their earlier fixture rules. On a physical Fold,
record device visuals separately; package checks are not GPU/FPS validation.

## Border Accord (build 58)

Open **Living Kingdoms → Border Accord · Test sandbox**. The scenario starts
with an openly preset dispute already at war, two provisioned towns and a
flooded ford. Its save slot is independent of all other realms.

1. Leave the ford flooded and step eight times. Using **Life → Inspect** on
   either town, check that the relation still reads WAR and there is no
   confirmed foot route.
2. In a fresh copy of the trial, press **Drain ford** once, then step eight
   times. Inspect both sides for PEACE and the **Border accord negotiated**
   chronicle entry. Opening the ford is necessary but not sufficient:
   each town also needs two meals per resident, safe ground and a real
   walking route. The previous end-of-war timeout remains a distinct fallback.
3. Save before draining and cold-reopen. Repeat the same input sequence and
   compare the treaty tick and expiry. The host test compares complete DME5
   save bytes. Ordinary-world tests cover sustained shortages escalating
   contested borders; existing traders keep their cargo rules.

## Painted Ground (build 59)

Zoom into a broad meadow or temperate woodland and pan across it. The ground
pigment now spans four cells in both directions instead of choosing an
independent repeated swatch for each tile. Each detail texture is anchored
to world coordinates, including across region edges. The World view keeps
its cheaper overview sampling; this pass does not reshape coastlines,
change terrain simulation or touch save schemas.

The packaged Vulkan atlas and native fallback use the same swatches.
`python3 tools/bake-world-aligned-materials.py` rebuilds them from existing
in-house art (Pillow, offline). The packer preserves every terrain slot
outside 208–239. Tests check exact pixels and guard texels, plus the detail
IDs emitted by the live host when panning and switching to World view.

## Wetland Nursery (build 60)

Open **Living Kingdoms → Wetland Nursery · Test sandbox**. The test save
starts with one real Shoal Glimmer and a prepared pond. Let the world play
for about 20 seconds at 1× or step it. Inspect the fish for health and
energy and an adjacent tile for wetland forage. In active wildlife and
settlement regions, standing inland water grows finite forage only when
depth, substrate and neighboring water support it. The fish must withdraw
real stock to eat. Nothing adds fish or food directly to settlements.

From a fresh trial, press **Drain basin** twice and compare after the same
number of ticks. The water depth drops from 90 to 42 to 0; the starter fish
loses its habitat. Two **Rain on basin** presses can restore a drained
basin to 44 depth. Rain does not resurrect a fish: place a new one through
**Life → Species → Water** if needed. The full host path verifies the
wet and drained controls plus exact DME5 replay in the same working set.

## World Chronicle (build 61)

Tap **Chronicle** near **World** in any Living Kingdoms realm. The latest
24 recorded settlement receipts are shown newest-first, including births,
building completions, deliveries, shortages, refuge arrivals and negotiated
accords. It is a window into the real world history, not a new simulation.

Try **Border Accord**, negotiate the treaty, pause, then tap its chronicle
receipt. The map moves to an involved town without playing time, casting
your selected power or changing region residency. Old entries whose
settlements no longer exist show **No map location**. Save and reopen:
recorded events remain visible. Host checks cover exact DME5 listing parity,
deduplication, rejected/stale jumps, and camera-only mutation.

## Living Coast (build 62)

Use **Fjordlands**, **Tiny**, seed **4507**, and zoom in near (149,192).
Rounded wet-silt and water edges soften opposing land/sea corners on the
native Vulkan atlas. Ice, hazards, runoff, steep ledges and diagonal
saddles remain unrounded. This is a visual layer: the same brush tile is
picked and the same water simulation applies. Docks now show pier art
rather than using a house sprite.

At **World** zoom, one bounded, per-world presentation cache reuses only
sampled procedural baselines. Resident and archived edits still take
precedence. A warm/cold/uncached full-packet comparison is byte-exact;
folded, unfolded and landscape-sized packet tests check layout, not
physical hardware. The optional benchmark is:
```sh
cargo test --locked --offline --release -p demiurge-lumen-host overview_cache_host_benchmark -- --ignored --nocapture
```
On the cloud host, a Titanic 1076×1635 overview benchmark (24 interleaved
samples per mode) measured 3.358 ms median uncached and 0.179 ms median
warm cached. This is **CPU frame packet construction only**, not GPU,
panel timing, or a prediction of Pixel Fold frame rate.

Run **River Crossing** and let a loaded caravan cross. Close-up footpath
marks appear only where people actually traveled; repeated traffic darkens
them and only a completed road adds pavement. Flooding hides the mark
without deleting its recorded wear, and draining reveals it again. No
wildlife tracks or projected route lines are generated.

## Founders' Road (build 63)

Open **Living Kingdoms → Founders' Road · Test sandbox**. A provisioned
sponsor town is placed at (112,112). Choose **Life → Send outpost expedition**
and tap the prepared dry site at (120,112), eight tiles east. Step or run.
Two existing adults, marked with teal bedrolls, assemble and walk the
actual terrain with a small supply escrow. On arrival they build a paid
tent and become the new camp's first residents under the same polity.
Their real movement contributes to footpath wear.

A flooded crossing stops departure; cutting a route in transit may send
the party back on foot. It never creates a second party, conjures missing
supplies or transfers adults across a blocked route. Four **Drain
crossing** presses remove one standard Flood pulse in the prepared ford.
Try a save mid-trip and cold-reopen, then inspect the destination.
The normal realm supports one active expedition at a time, within 5–10
tiles of a prosperous, provisioned town; demon outposts are not enabled
in this pass. Active expedition state is added to the optional Living
Kingdoms checkpoint without changing DME5 or the DMCV citizen schema.

## Living Atlas (build 64)

Tap **World** to open the full-world Atlas. Gold pins are existing occupied
settlements; grey pins are retained abandoned sites. **Places** lists real
sites even when nearby pins overlap. Tap a pin, tap an unmarked spot on the
map, or pinch in to inspect that location. **Return** restores your exact
previous detail view when you haven't chosen a destination.

World edits are disabled in Atlas; a letterbox tap does nothing. Opening,
returning and listing do not alter saved state or region residency. The map
mode itself is transient: reloading starts in the previously saved detail
view. On a Fold, begin a pinch or cast gesture, fold/unfold or rotate
mid-gesture, and verify the old touch cannot cast on the rebuilt surface.
These gestures on real hardware are unmeasured.

For a scenic test, choose **Fjordlands**, **Tiny**, seed **4507**, and zoom
to about (107,156). A terrain-qualified Marble Overlook appears on a dry
bench overlooking the water after its region's small presentation cache
warms. Flooding the footprint hides the ruin. Overlooks are scenic,
not settlements or interactable Atlas pins; they do not alter terrain,
picking, simulation or saves.

## Living Rivers (build 65)

**Watercourse:** release water and Step. A low rapid appears only where the
solver actually accepted an inland transfer across the qualifying downhill
edge on the latest tick and both ends are still wet. Pausing freezes the
simulation but not the animation. This is not tall waterfall geometry.
Evidence is presentation-only and clears on reload until the next flow tick.
No extra render pass or unbounded particles are needed.

**Dusk Prowler Den:** in a dry forest with enough timber, select
**Life → Place a Dusk Prowler Den**. It consumes eight actual timber and
establishes one identified Dusk Prowler. Its hunt uses existing wildlife and
live passability; there's no passive forage penalty. Flood the shelter and
inspect the same resident ID. Drying can bring a living resident's den back
into service, but will never respawn a dead animal. Save and reopen to
compare the original ID and den status. Mixed saves preserve existing Wisp
lairs and in-flight founder expeditions.

**Motion:** open the motion setting from the gameplay tools. Balanced aims
to schedule 30 native draw packets per second; Smooth opts into a target
of up to 60. If packet preparation stays expensive, the schedule backs off.
These are planning targets, not measured display FPS. The authoritative
simulation remains on its original tick; no paid device session was used.

## First Nations (build 66)

Create a new Living Kingdoms realm with **Starting settlements** above zero.
The generator looks for bounded, separated, habitable sites and founds up
to six real starter camps. Sparse or hostile seeds may get fewer; an
uninhabitable map is not “fixed” by painting settler tiles onto it. Set the
slider to **No camps** for a blank world, independently of wildlife. The
terrain preview does not display camps. Older saves and test sandboxes do
not gain new starter camps when loading.

For a repeatable check, choose **Fjordlands**, **Tiny**, seed **4507**, land
balance **74**, wildlife **0**, and settlement density **100**. After
creating the world, tap **World → Places**, jump to a camp and inspect its
real residents. Compare the same settings with density zero. Save and
reopen the populated world; the existing residents and their founding
records should remain, without a second seeding pass.

## Open Frontier (build 67)

Under **Tools → Autonomous outposts**, opt into growth beyond starting
camps. The default is off, including on old saves. An eligible Human or
Dwarf town with at least eight residents, sustained prosperity and enough
food/timber can occasionally survey nearby dry ground. It uses the same
bounded, paid expedition as the manual tool: two existing adults actually
carry the supplies and build a tent. The realm checks at most once every
128 ticks, admits one party at a time and keeps the total camp cap.

Flooded or unknown routes do not start a new expedition or take payment.
Turning the setting off prevents new expeditions, but does not cancel one
already traveling. The choice is saved per world, even in an empty realm.
To test manual controls and interrupted travel without waiting for a city
to mature, use **Founders' Road**. Paired host tests exercise the autonomous
flood and drought outcomes, cold-reopened continuation and exact custody.

## River Voice (build 68)

Enable **Tools → River audio** (off by default). Open **Watercourse**,
release the spring, and let the simulation run while zoomed into the
wet downstream tiles. A short original rushing-water sound is offered
only after a nearby, visible cascade actually moved water. It is not
music and does not play on boot, for static painted water, on the Atlas,
or in the background. It is rate-limited and skips playback when Android
denies or removes audio focus. Turn the setting off to silence it.

The PCM shape, Java playback decisions and exact ARM64 packaging are
testable without a speaker. Actual handset sound, focus interaction
with other apps and fold/unfold audio behavior require a signed build
and physical test.

## Firebreak (build 69)

Open **Living Kingdoms → Firebreak · Test sandbox**. In the dry control,
tap **Ignite west grove** and Step. Fire advances through real dry timber
tiles instead of appearing all at once, including across the loaded
region boundary. Each tick plans one generation of spread; fire in newly
ignited tiles cannot propagate again in that tick. Flames consume the
existing tile resource and leave ash.

Compare a fresh trial: use **Wet the break** first, then ignite the grove.
The Rain power wets the timber lane at the middle, leaving the origin
outside the brush. The host test confirms the far side stays unburned
over the same 14 ticks that carry the dry fire across. Save mid-spread
and cold-reopen to repeat the same outcome. In freeform worlds, **Quench**
puts out fire under the brush; another active neighboring flame can
return through unbroken dry fuel.

Smoke and embers read live fire, animate during pause, and disappear when
the source goes out or submerges. No extra save field or native texture
is needed. On-device visibility and frame timing are unmeasured.

## Turning Year (build 70)

A new configured Living Kingdoms realm starts with a four-season calendar.
Each season lasts 96 simulation ticks (about 24 seconds at an
uninterrupted 1× pace). Pausing stops the calendar. **Weather and fire →
Turn Season** moves one season forward without taking a simulation step.

Try **Living Kingdoms → Turning Year**. It starts in summer with real
Shoal Glimmers in a cool pond and a warm comparison pond. Run or step to
let freshwater forage accumulate, and use **Life → Inspect** on the pond.
Then use **Advance Season** twice to reach winter. Freshwater forage
renews more slowly in autumn and stops renewing in winter without losing
existing stock. A cold-rim fish can be too cold to feed while its warm-pond
counterpart remains thermally able to eat the stock that is there.
The displayed warmth index is the internal simulation scale, not °C.

New calendar saves use an explicit APH2 inner envelope. Existing APH1
worlds load and retain the old warm/cool climate timing until the player
explicitly uses Turn Season. The outer DME5 format is unchanged; an older
APK should not be used to open a newer APH2 save. Tests cover codec
rejection, real forage and feeding, exact replay, and the manual turn
leaving the world tick unchanged.

At detail zoom, actual temperate oak canopies change palette with the
calendar and drop a few autumn leaf flecks. Jungle, snow peaks, terrain,
picking and resources are unchanged by that dressing. Winter color does
not imply the ground froze or snow fell.

## Crownlands (build 71)

Open **World → Places → Show claims**. Colors follow actual political
heraldry. A tile contributes color only when the simulation assigns it to
a settlement; gaps between settlements remain unpainted. Small neutral
pips mark real cardinal contacts between distinct polities. They do not
mark war, alliances, or a claim to all the surrounding land. Neighboring
towns within the same polity do not count as international contact.

On Titanic worlds thin subpixel ownership stays faint; use **Places** or
tap a marker to close in. A fixed draw budget prioritizes bounded use
of the Vulkan packet and retains room for town pins. The summary reports
the layer's standard budget and notes if marks are omitted. Showing and
hiding the layer does not change ownership, advance time, stream any
terrain, or alter saves. No physical render timings were measured.

## Realm Shelf (build 72)

Open **Living Kingdoms → Realm Shelf** to keep separate worlds. **New
named realm** runs the ordinary seed setup and uses a fresh private slot;
a name is a label, never a filename. Exit and reopen two different slots
to confirm changes in one never change the other. The original personal
realm appears as **My realm (legacy)** when present and stays at its
original path. Test sandboxes are under **Experiments** and keep their
former slots. Nothing is deleted or replaced by creating a new name.

The shelf holds up to 32 named entries without eviction. Recovery-marked
or malformed saves are preserved instead of silently regenerated; this
build does not repair them. The separately compiled Java shelf test
checks path validation, symlink rejection, missing/corrupt inputs,
Unicode names, and old and new file isolation. Physical Android recreation
and install-over-old-save validation are still pending.

Calendar-enabled realms also apply the season to working farms. Summer
crops mature sooner; winter pauses growth without destroying ripe crops.
A flooded field cannot be harvested until it drains. Check a town's
inspector for real crop stage and blocker; town food only arrives when a
farmer delivers it. Older two-phase climates keep their previous growth cadence.
