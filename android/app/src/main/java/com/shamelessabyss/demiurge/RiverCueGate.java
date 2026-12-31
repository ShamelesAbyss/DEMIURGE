package com.shamelessabyss.demiurge;

/** Pure policy: consume each qualifying tick once even while muted or throttled. */
final class RiverCueGate {
    private static final long MIN_CUE_GAP_MS = 500L;
    private static final long FOCUS_BACKOFF_MS = 2_000L;
    boolean enabled, audible;
    private long lastTick, nextTimeMs;

    void setEnabled(boolean value) { enabled = value; }
    void setAudible(boolean value) { audible = value; }

    boolean consider(long tick, long nowMs) {
        if (tick == 0L || Long.compareUnsigned(tick, lastTick) <= 0) return false;
        lastTick = tick;
        if (!enabled || !audible || nowMs < nextTimeMs) return false;
        nextTimeMs = nowMs + MIN_CUE_GAP_MS;
        return true;
    }

    void backoff(long nowMs) {
        nextTimeMs = Math.max(nextTimeMs, nowMs + FOCUS_BACKOFF_MS);
    }
}
