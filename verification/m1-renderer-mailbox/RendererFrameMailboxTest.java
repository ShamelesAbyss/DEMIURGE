package com.shamelessabyss.demiurge;

import java.lang.reflect.Field;
import java.util.concurrent.atomic.AtomicReference;

public final class RendererFrameMailboxTest {
    private static void require(boolean condition, String reason) {
        if (!condition) throw new AssertionError(reason);
    }

    private static void coalescingAndBounds() {
        RendererFrameMailbox m = new RendererFrameMailbox();
        byte[] earliest = new byte[] {1};
        byte[] older = new byte[] {2};
        byte[] latest = new byte[RendererFrameMailbox.MAX_FRAME_BYTES];
        require(!m.offer(earliest) && m.take() == null, "inactive mailbox");
        require(m.begin(1, 1), "initial ticket");
        require(m.offer(earliest), "first offer");
        RendererFrameMailbox.Frame sent = m.take();
        require(sent != null && sent.payload == earliest, "transfer without copy");
        require(m.offer(older) && m.offer(latest), "replace pending");
        require(!m.offer(null) && !m.offer(new byte[0]), "invalid arrays");
        require(!m.offer(new byte[latest.length + 1]), "hard size cap");
        require(m.take() == null && m.isInFlight(sent), "one in flight");
        require(!m.ack(1, 1, sent.sequence + 1), "skipped token cannot acknowledge");
        require(m.ack(1, 1, sent.sequence), "exact completion");
        require(!m.ack(1, 1, sent.sequence) && !m.isInFlight(sent), "duplicate completion");
        RendererFrameMailbox.Frame newest = m.take();
        require(newest != null && newest.payload == latest && newest.sequence == sent.sequence + 2,
                "newest accepted pending frame wins");
        RendererFrameMailbox.Stats stats = m.stats();
        require(stats.dispatchAttempts == 2 && stats.dispatchAttemptBytes == latest.length + 1
                && stats.coalescedFrames == 1 && stats.staleAcks == 2
                && stats.maxOutstandingBytes == latest.length, "bounded transport counters");
        require(m.ack(newest.session, newest.surface, newest.sequence)
                && m.stats().dispatchAttempts == 2, "ack is not a dispatch or presentation");
    }

    private static void ticketsAndLateCallbacks() {
        RendererFrameMailbox m = new RendererFrameMailbox();
        require(m.begin(1, 2), "initial ticket");
        require(m.offer(new byte[] {1}), "first frame");
        RendererFrameMailbox.Frame old = m.take();
        require(m.offer(new byte[] {2}), "pending frame");
        require(!m.begin(1, 2) && m.isInFlight(old), "duplicate begin is harmless");
        require(!m.invalidate(1, 1) && m.isInFlight(old), "old invalidation is harmless");
        require(m.invalidate(1, 2), "current invalidation");
        require(!m.isInFlight(old) && m.take() == null, "scheduled stale dispatch and pending dropped");
        require(!m.begin(1, 2), "no token resurrection");
        require(m.begin(1, 3) && m.offer(new byte[] {3}), "new surface in same process");
        require(m.begin(2, 1) && m.offer(new byte[] {4}), "third ticket in replacement process");
        require(m.take() == null && m.take() == null, "no ambiguous retry while old attempt is outstanding");
        require(!m.ack(1, 3, old.sequence) && !m.ack(2, 1, old.sequence)
                && !m.onBinderDeath(3) && m.take() == null, "only exact old attempt may release capacity");
        require(!m.ack(1, 2, old.sequence), "exact stale completion releases slot but is not current");
        RendererFrameMailbox.Frame current = m.take();
        require(current != null && current.payload[0] == 4 && old.sequence == current.sequence,
                "third ticket receives only its newest payload with same sequence");
        require(!m.ack(1, 2, old.sequence) && m.isInFlight(current), "duplicate old ack is harmless");
        require(!m.begin(1, -1L), "old session remains stale");
        RendererFrameMailbox.Stats stats = m.stats();
        require(stats.dispatchAttempts == 2 && stats.dispatchAttemptBytes == 2
                && stats.coalescedFrames == 0 && stats.staleAcks == 4
                && stats.maxOutstandingBytes == 1, "stats count transport attempts and stale completions");
    }

    private static void binderDeathOnlyReleasesMatchingSession() {
        RendererFrameMailbox m = new RendererFrameMailbox();
        require(m.begin(1, 1) && m.offer(new byte[] {1}), "initial ticket");
        RendererFrameMailbox.Frame old = m.take();
        require(m.begin(2, 7) && m.offer(new byte[] {2}) && m.take() == null, "wait for old attempt");
        require(!m.onBinderDeath(7) && m.take() == null, "wrong Binder cannot release slot");
        require(m.onBinderDeath(2) && !m.begin(2, 8) && !m.offer(new byte[] {2}),
                "dead current session closes intake and cannot resurrect");
        require(m.begin(3, 1) && m.offer(new byte[] {3}) && m.take() == null,
                "death of newer Binder did not release older attempt");
        require(m.onBinderDeath(1), "older outstanding exact Binder death still releases");
        RendererFrameMailbox.Frame next = m.take();
        require(next != null && next.payload[0] == 3 && !m.onBinderDeath(1)
                && !m.ack(old.session, old.surface, old.sequence) && m.isInFlight(next),
                "duplicate old callback cannot retire replacement");
        require(m.onBinderDeath(next.session) && !m.isInFlight(next),
                "active Binder death releases own slot");
        require(m.begin(4, 1) && m.offer(new byte[] {4}) && m.take() != null,
                "a genuinely new session can dispatch after exact death");
    }

    private static void unsignedTicketsAndSequences() throws Exception {
        RendererFrameMailbox m = new RendererFrameMailbox();
        require(!m.begin(0, 7) && !m.begin(7, 0), "reserved zero");
        require(m.begin(Long.MAX_VALUE, Long.MAX_VALUE), "positive boundary ticket");
        require(m.begin(Long.MAX_VALUE, Long.MIN_VALUE), "unsigned newer surface");
        require(m.begin(Long.MIN_VALUE, 1), "unsigned newer session");
        require(!m.begin(Long.MAX_VALUE, -1L), "unsigned stale session");

        // Reach the unsigned boundary without billions of offers, then prove
        // exact matching and fail-closed behavior at the final representable ID.
        Field counter = RendererFrameMailbox.class.getDeclaredField("sequence");
        counter.setAccessible(true);
        counter.setLong(m, Long.MAX_VALUE);
        require(m.offer(new byte[] {1}), "unsigned sequence crosses sign bit");
        RendererFrameMailbox.Frame frame = m.take();
        require(frame.sequence == Long.MIN_VALUE
                && !m.ack(frame.session, frame.surface, Long.MAX_VALUE)
                && m.ack(frame.session, frame.surface, frame.sequence), "exact unsigned completion");
        counter.setLong(m, -2L);
        require(m.offer(new byte[] {2}) && !m.offer(new byte[] {3}), "no wrap/reuse at unsigned max");
        frame = m.take();
        require(frame.sequence == -1L && m.ack(frame.session, frame.surface, frame.sequence),
                "final representable sequence can complete");
    }

    private static void ownerThreadHandoffAndPresentation() throws Exception {
        RendererFrameMailbox m = new RendererFrameMailbox();
        require(m.begin(1, 1) && m.offer(new byte[] {1}), "valid before crossed-thread call");
        RendererFrameMailbox.Frame frame = m.take();
        AtomicReference<Throwable> exception = new AtomicReference<>();
        Thread binder = new Thread(() -> {
            try {
                m.ack(frame.session, frame.surface, frame.sequence);
            } catch (Throwable t) {
                exception.set(t);
            }
        });
        binder.start();
        binder.join();
        require(exception.get() instanceof IllegalStateException && m.isInFlight(frame),
                "Binder callback must post back to owner before acknowledging");
        RendererRecoveryGate proof = new RendererRecoveryGate();
        proof.setForeground(true);
        long surface = proof.changeSurface(true);
        require(proof.onConnected(1) && proof.onAttached(1, surface, 4), "armed render proof");
        require(m.ack(frame.session, frame.surface, frame.sequence), "completion on owner");
        require(!proof.mayInteract() && !proof.onPresent(1, surface, 5, false),
                "transport completion does not prove any rendering");
        require(proof.onPresent(1, surface, 5, true) && proof.mayInteract(),
                "independent native presentation proof is still required");
    }

    public static void main(String[] args) throws Exception {
        coalescingAndBounds();
        ticketsAndLateCallbacks();
        binderDeathOnlyReleasesMatchingSession();
        unsignedTicketsAndSequences();
        ownerThreadHandoffAndPresentation();
        System.out.println("Renderer frame mailbox tests passed");
    }
}
