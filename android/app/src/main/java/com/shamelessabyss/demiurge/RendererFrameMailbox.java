package com.shamelessabyss.demiurge;

/**
 * Owner-thread coalescing for the renderer transport, not a presentation gate.
 *
 * Call take() on the owner thread immediately before the dispatch attempt.
 * Changes of surface or session discard pending frames, never the outstanding
 * attempt. A failed or ambiguous send is not a retry permit: only its exact
 * completion or verified Binder death can release its slot. The receiver must
 * independently gate execution by session and surface.
 */
final class RendererFrameMailbox {
    static final int MAX_FRAME_BYTES = 328 * 1024; // Covers DMR2 (327,732 B) and DMR1

    static final class Frame {
        final long session;
        final long surface;
        final long sequence;
        final byte[] payload;

        private Frame(long session, long surface, long sequence, byte[] payload) {
            this.session = session;
            this.surface = surface;
            this.sequence = sequence;
            this.payload = payload;
        }
    }

    /** Saturating lifetime transport totals, not native acceptance or presentation. */
    static final class Stats {
        final long dispatchAttempts;
        final long dispatchAttemptBytes;
        final long coalescedFrames;
        final long staleAcks;
        final int maxOutstandingBytes;

        private Stats(long frames, long bytes, long coalesced, long stale, int highWater) {
            dispatchAttempts = frames;
            dispatchAttemptBytes = bytes;
            coalescedFrames = coalesced;
            staleAcks = stale;
            maxOutstandingBytes = highWater;
        }
    }

    private final Thread owner = Thread.currentThread();
    private long session;
    private long surface;
    private long sequence;
    // Session tokens are unsigned and strictly increase on replacement.
    private long retiredSession;
    private long dispatchAttempts;
    private long dispatchAttemptBytes;
    private long coalescedFrames;
    private long staleAcks;
    private int maxOutstandingBytes;
    private boolean active;
    private Frame pending;
    private Frame inFlight;

    /**
     * Install an unsigned lexicographically newer (session,surface) pair.
     * Zero is reserved. A duplicate cannot clear a live mailbox or resurrect
     * one that was invalidated. A new session can start with any surface.
     */
    boolean begin(long newSession, long newSurface) {
        checkOwner();
        if (newSurface == 0 || Long.compareUnsigned(newSession, retiredSession) <= 0) {
            return false;
        }
        final int order = Long.compareUnsigned(newSession, session);
        if (order < 0 || (order == 0 && Long.compareUnsigned(newSurface, surface) <= 0)) {
            return false;
        }
        clearPending();
        session = newSession;
        surface = newSurface;
        sequence = 0;
        active = true;
        return true;
    }

    /** Discard only the named ticket. Stale invalidations leave newer work alone. */
    boolean invalidate(long eventSession, long eventSurface) {
        checkOwner();
        if (!matches(eventSession, eventSurface)) return false;
        clearPending();
        return true;
    }

    /**
     * Transfers exclusive payload ownership on success (including arrays that
     * are later coalesced away). Do not mutate or reuse it after a true result.
     * Invalid input leaves the current pending frame intact.
     */
    boolean offer(byte[] payload) {
        checkOwner();
        if (!active || payload == null || payload.length == 0
                || payload.length > MAX_FRAME_BYTES || sequence == -1L) {
            return false;
        }
        if (pending != null) coalescedFrames = saturatingAdd(coalescedFrames, 1);
        pending = new Frame(session, surface, ++sequence, payload);
        return true;
    }

    /**
     * Claims the only outstanding slot and counts one dispatch attempt. Call
     * immediately before dispatch, never to peek or reserve a later send.
     */
    Frame take() {
        checkOwner();
        if (!active || pending == null || inFlight != null) return null;
        inFlight = pending;
        pending = null;
        dispatchAttempts = saturatingAdd(dispatchAttempts, 1);
        dispatchAttemptBytes = saturatingAdd(dispatchAttemptBytes, inFlight.payload.length);
        maxOutstandingBytes = Math.max(maxOutstandingBytes, inFlight.payload.length);
        return inFlight;
    }

    /** True only for the outstanding frame of the current active ticket. */
    boolean isInFlight(Frame frame) {
        checkOwner();
        return frame != null && inFlight == frame && matches(frame.session, frame.surface);
    }

    /**
     * Only an exact completion releases capacity. Returns true for current
     * ticket completion; an exact stale completion retires only its slot and
     * returns false. Neither result grants rendering or interaction proof.
     */
    boolean ack(long eventSession, long eventSurface, long eventSequence) {
        checkOwner();
        if (inFlight == null || inFlight.session != eventSession
                || inFlight.surface != eventSurface || inFlight.sequence != eventSequence) {
            staleAcks = saturatingAdd(staleAcks, 1);
            return false;
        }
        inFlight = null;
        boolean current = matches(eventSession, eventSurface);
        if (!current) staleAcks = saturatingAdd(staleAcks, 1);
        return current;
    }

    /**
     * Report death of the exact attempt's or current ticket's registered Binder,
     * not service disconnection, an exit request, or a timeout.
     */
    boolean onBinderDeath(long exactSession) {
        checkOwner();
        boolean newerDeath = Long.compareUnsigned(exactSession, retiredSession) > 0;
        boolean current = newerDeath && session == exactSession;
        boolean occupied = inFlight != null && inFlight.session == exactSession;
        if (!current && !occupied) return false;
        if (newerDeath) retiredSession = exactSession;
        if (occupied) inFlight = null;
        if (current) clearPending();
        return true;
    }

    Stats stats() {
        checkOwner();
        return new Stats(dispatchAttempts, dispatchAttemptBytes, coalescedFrames,
                staleAcks, maxOutstandingBytes);
    }

    private boolean matches(long eventSession, long eventSurface) {
        return active && session == eventSession && surface == eventSurface;
    }

    private void clearPending() {
        active = false;
        pending = null;
    }

    private static long saturatingAdd(long value, int increment) {
        return value > Long.MAX_VALUE - increment ? Long.MAX_VALUE : value + increment;
    }

    private void checkOwner() {
        if (Thread.currentThread() != owner) {
            throw new IllegalStateException("RendererFrameMailbox accessed off its owner thread");
        }
    }
}
