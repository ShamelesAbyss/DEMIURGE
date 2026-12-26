# M9: Drain a Surface Lab

Choose **Drain** (the funnel) on the native toolbar and tap inside the amber
Surface Lab boundary. Each tap removes up to 64 water units from the selected
tile and its four cardinal neighbors, clipped to the lab. A tap outside
the lab, or before starting one, leaves the world alone. Drain does not advance
time, repaint the seed, or remove lava, fuel, fire, or cooled stone.

To try it, start a lab with **Step**, use **Rain** on a dry working camp, then
use **Drain** on the same spot. While paused, the camp report can go from
**Flooded** back to **Camp safe** without any extra tick or resource expenditure.
It can gather again on the next normal step if its stock and access permit.
Draining cannot revive a lost camp.

Before the first simulation Step, original activation water is protected so
older checkpoint readers can still load the world. You can drain rain added
above that level immediately; step once to drain the original pool. A dry tap
doesn't queue a save. A successful one persists through the current DME2/DME3
formats and updates the native terrain packet and wet glints.

Host tests exercise exact cross bounds, valid/invalid input, the drawn toolbar
hit coordinates, wet-to-dry terrain IDs, the camp's condition, and saved
continuation. Vulkan pixels, touch and lifecycle on a device remain separate
verification gates.
