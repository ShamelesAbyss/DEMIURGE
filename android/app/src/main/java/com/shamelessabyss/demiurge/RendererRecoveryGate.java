package com.shamelessabyss.demiurge;

/**
 * Main-looper state only. A renderer session identifies one exact Binder/service
 * instance; a surface ticket identifies one exact attach/size request. Transport
 * must capture these tokens when callbacks are registered, not when delivered.
 */
final class RendererRecoveryGate {
    enum Phase { STARTING, ATTACHING, PROVING, READY, WAITING_FOR_DEATH, STOPPED }

    private long session = 1;
    private long surface;
    private long presentBaseline;
    private boolean foreground;
    private boolean replacementSpent;
    private boolean surfacePresent;
    private boolean proofArmed;
    private Phase phase = Phase.STARTING;

    long session() { return session; }
    long surface() { return surface; }
    Phase phase() { return phase; }
    boolean mayInteract() {
        return foreground && surfacePresent && phase == Phase.READY;
    }

    void setForeground(boolean value) {
        if (foreground == value) return;
        foreground = value;
        if (value) replacementSpent = false;
        proofArmed = false;
        if (phase == Phase.READY) phase = Phase.PROVING;
    }

    /** New valid holder, or invalidation while waiting for a new holder. */
    long changeSurface(boolean valid) {
        surface = Math.addExact(surface, 1);
        surfacePresent = valid;
        proofArmed = false;
        if (phase != Phase.STARTING && phase != Phase.WAITING_FOR_DEATH
                && phase != Phase.STOPPED) {
            phase = Phase.ATTACHING;
        }
        return surface;
    }

    boolean onConnected(long eventSession) {
        if (eventSession != session || phase != Phase.STARTING) return false;
        phase = Phase.ATTACHING;
        return true;
    }

    /**
     * Acknowledge an exact attach with its proof counter captured before the
     * first draw. For a retained surface use armProof() before the next draw.
     */
    boolean onAttached(long eventSession, long eventSurface, long baseline) {
        if (phase != Phase.ATTACHING || !matches(eventSession, eventSurface)
                || baseline < 0) return false;
        presentBaseline = baseline;
        proofArmed = foreground;
        phase = Phase.PROVING;
        return true;
    }

    boolean armProof(long eventSession, long eventSurface, long baseline) {
        if (!foreground || !matches(eventSession, eventSurface) || baseline < 0
                || (phase != Phase.PROVING && phase != Phase.READY)) return false;
        presentBaseline = Math.max(presentBaseline, baseline);
        proofArmed = true;
        phase = Phase.PROVING;
        return true;
    }

    boolean onPresent(long eventSession, long eventSurface, long counter, boolean proven) {
        if (!foreground || !proofArmed || phase != Phase.PROVING || !matches(eventSession, eventSurface)
                || !proven || counter <= presentBaseline) return false;
        presentBaseline = counter;
        proofArmed = false;
        phase = Phase.READY;
        return true;
    }

    /**
     * Called only for an exact session and current surface with a terminal native
     * result (not for ordinary slow frames). A true result requests one child
     * self-exit; the caller must still wait for exact Binder death.
     */
    boolean requestReplacement(long eventSession, long eventSurface) {
        if (!foreground || !matches(eventSession, eventSurface)
                || (phase != Phase.ATTACHING && phase != Phase.PROVING && phase != Phase.READY)) {
            return false;
        }
        if (replacementSpent) {
            phase = Phase.STOPPED;
            return false;
        }
        replacementSpent = true;
        phase = Phase.WAITING_FOR_DEATH;
        return true;
    }

    /**
     * Only the exact Binder's DeathRecipient may authorize rotation. Service
     * disconnect, timeout, and an exit-request acknowledgment are not death proof.
     */
    boolean onDeath(long eventSession) {
        if (eventSession != session || phase != Phase.WAITING_FOR_DEATH) return false;
        session = Math.addExact(session, 1);
        presentBaseline = 0;
        phase = Phase.STARTING;
        return true;
    }

    /** Timeout belongs to the exact session, phase and surface ticket it watched. */
    void stop(long eventSession, long eventSurface, Phase watchedPhase) {
        if (eventSession != session || watchedPhase != phase) return;
        if (watchedPhase == Phase.WAITING_FOR_DEATH || eventSurface == surface) {
            phase = Phase.STOPPED;
        }
    }

    private boolean matches(long eventSession, long eventSurface) {
        return surfacePresent && eventSession == session && eventSurface == surface;
    }
}
