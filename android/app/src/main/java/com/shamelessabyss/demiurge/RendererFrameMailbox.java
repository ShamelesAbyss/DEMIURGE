package com.shamelessabyss.demiurge;

/**
 * Owner-thread coalescing for the renderer transport, not a presentation gate.
 *
 * The transport must guard its queued send with isInFlight() on this same
 * thread, immediately before dispatch. On changing tickets, already dispatched
 * work may still return but must not be replayed or accepted as proof. The
 * remote endpoint must independently gate execution by session and surface.
 */
final class RendererFrameMailbox {
    static final int MAX_FRAME_BYTES = 120 * 1024;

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

    private final Thread owner = Thread.currentThread();
    private long session;
    private long surface;
    private long sequence;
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
        if (newSession == 0 || newSurface == 0) return false;
        final int order = Long.compareUnsigned(newSession, session);
        if (order < 0 || (order == 0 && Long.compareUnsigned(newSurface, surface) <= 0)) {
            return false;
        }
        clear();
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
        clear();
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
        pending = new Frame(session, surface, ++sequence, payload);
        return true;
    }

    /** Consumes the newest pending frame if none is in flight. Does not copy. */
    Frame take() {
        checkOwner();
        if (!active || pending == null || inFlight != null) return null;
        inFlight = pending;
        pending = null;
        return inFlight;
    }

    /** Revalidate a scheduled dispatch immediately before sending it. */
    boolean isInFlight(Frame frame) {
        checkOwner();
        return frame != null && inFlight == frame;
    }

    /**
     * Acknowledgment releases capacity; it does not arm or grant input proof.
     * Exact equality rejects skipped, duplicate and stale completions without
     * signed-order pitfalls when sequence crosses Long.MAX_VALUE.
     */
    boolean ack(long eventSession, long eventSurface, long eventSequence) {
        checkOwner();
        if (!matches(eventSession, eventSurface) || inFlight == null
                || inFlight.sequence != eventSequence) return false;
        inFlight = null;
        return true;
    }

    private boolean matches(long eventSession, long eventSurface) {
        return active && session == eventSession && surface == eventSurface;
    }

    private void clear() {
        active = false;
        pending = null;
        inFlight = null;
    }

    private void checkOwner() {
        if (Thread.currentThread() != owner) {
            throw new IllegalStateException("RendererFrameMailbox accessed off its owner thread");
        }
    }
}
