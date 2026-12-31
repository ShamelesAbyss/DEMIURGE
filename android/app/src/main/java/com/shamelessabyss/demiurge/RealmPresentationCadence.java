package com.shamelessabyss.demiurge;

/** Allocation-free idle pacing. This schedules packets, not measured display FPS. */
final class RealmPresentationCadence {
    private static final long EARLY_TOLERANCE_NS = 1_000_000L;
    private static final int SLOW_TO_FALL_BACK = 3;
    private static final int FAST_TO_RECOVER = 60;

    private boolean smooth;
    private int targetHz = 30;
    private int slow, fast;
    private long nextFrameNs, nextUrgentFrameNs;
    private boolean hasDeadline;

    boolean smoothRequested() { return smooth; }
    int targetHz() { return targetHz; }

    void setSmooth(boolean enabled) {
        smooth = enabled;
        targetHz = enabled ? 60 : 30;
        clearDeadline();
    }

    void clearDeadline() {
        hasDeadline = false;
        slow = fast = 0;
    }

    boolean idleDue(long frameTimeNs) {
        return !hasDeadline || nextFrameNs - frameTimeNs <= EARLY_TOLERANCE_NS;
    }

    long idleDelayMs(long nowNs) {
        if (!hasDeadline) return 0;
        return Math.max(0L, nextFrameNs - nowNs - EARLY_TOLERANCE_NS) / 1_000_000L;
    }

    boolean urgentDue(long frameTimeNs) {
        return !hasDeadline || nextUrgentFrameNs - frameTimeNs <= EARLY_TOLERANCE_NS;
    }

    long urgentDelayMs(long nowNs) {
        if (!hasDeadline) return 0;
        return Math.max(0L, nextUrgentFrameNs - nowNs - EARLY_TOLERANCE_NS) / 1_000_000L;
    }

    void packetPosted(long frameTimeNs, long elapsedPacketNs) {
        final long slowThreshold = targetHz == 60 ? 10_000_000L : 18_000_000L;
        final long fastThreshold = targetHz == 20 ? 8_000_000L : 6_000_000L;
        if (elapsedPacketNs >= slowThreshold && targetHz > 20) {
            fast = 0;
            if (++slow >= SLOW_TO_FALL_BACK) {
                targetHz = targetHz == 60 ? 30 : 20;
                slow = 0;
            }
        } else if (elapsedPacketNs >= 0 && elapsedPacketNs <= fastThreshold
                && targetHz < (smooth ? 60 : 30)) {
            slow = 0;
            if (++fast >= FAST_TO_RECOVER) {
                targetHz = targetHz == 20 ? 30 : 60;
                fast = 0;
            }
        } else {
            slow = fast = 0;
        }
        // Rebase from the actual callback instead of trying to repay a late-frame backlog.
        nextFrameNs = frameTimeNs + 1_000_000_000L / targetHz;
        nextUrgentFrameNs = frameTimeNs + 1_000_000_000L / 60;
        hasDeadline = true;
    }
}
