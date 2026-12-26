package com.shamelessabyss.demiurge;

/** Pins a contact to its accepted geometry epoch, not to individual redraws. */
final class WorldGestureGate {
    private boolean accepted;

    void begin(boolean ready) {
        accepted = ready;
    }

    void invalidate() {
        accepted = false;
    }

    boolean acceptsGeometry() {
        return accepted;
    }
}
