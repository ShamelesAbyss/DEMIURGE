package com.shamelessabyss.demiurge;

/** Owner-looper visual refresh for controls that may change on an in-flight scene. */
final class WorldControlRefresh {
    private boolean queued;

    void beforeFiles(boolean wasSowArmed, Runnable refresh, Runnable openFiles) {
        // Native Files already disarmed the tool. Files may only show a Toast;
        // refreshing cannot be contingent on a system picker or focus changes.
        if (wasSowArmed) refresh.run();
        openFiles.run();
    }

    void request(boolean drawable, boolean isolatedProofPending, Runnable draw) {
        if (!drawable) return;
        if (isolatedProofPending) queued = true;
        else draw.run();
    }

    boolean consumeQueued() {
        boolean prior = queued;
        queued = false;
        return prior;
    }

    void clear() { queued = false; }
}
