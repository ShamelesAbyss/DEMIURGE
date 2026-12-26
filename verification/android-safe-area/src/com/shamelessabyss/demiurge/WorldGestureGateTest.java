package com.shamelessabyss.demiurge;

public final class WorldGestureGateTest {
    private static void check(boolean condition) {
        if (!condition) throw new AssertionError("world touch geometry gate");
    }

    public static void main(String[] args) {
        WorldGestureGate gate = new WorldGestureGate();
        check(!gate.acceptsGeometry());             // MOVE without DOWN.
        gate.begin(false);                        // DOWN before Vulkan proof.
        check(!gate.acceptsGeometry());             // Newly proved frame alone cannot arm this contact.
        gate.begin(true);                         // Fresh DOWN on the cover display.
        check(gate.acceptsGeometry());              // First pan/draw.
        check(gate.acceptsGeometry());              // Subsequent gestures in the same geometry.
        gate.invalidate();                        // Fold changed the buffer dimensions.
        check(!gate.acceptsGeometry());             // Old two-finger MOVE arriving after new proof.
        check(!gate.acceptsGeometry());             // Old UP.
        gate.begin(true);                         // Fresh DOWN on inner display.
        check(gate.acceptsGeometry());              // New pinch is accepted.
        gate.invalidate();                        // CANCEL.
        check(!gate.acceptsGeometry());
        gate.begin(true);
        gate.invalidate();                        // Detach / pause/restore during contact.
        check(!gate.acceptsGeometry());
        System.out.println("PASS stale geometry contacts cannot pan, pinch or tap after resize");
    }
}
