package com.shamelessabyss.demiurge;

import android.content.Context;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.util.Log;
import android.view.SurfaceView;

/** Main-looper lifetime of one experimental renderer, independent of the Rust world. */
final class IsolatedScene implements LumenClient.Listener {
    interface Observer {
        void armed(long epoch, long baseline);
        void presented(long epoch, long generation, long count);
        void blocked();
        void failed(String reason);
    }

    interface RestoreHold {
        void ready();
        void timedOut();
    }

    private static final long RETIRE_TIMEOUT_MS = 3000;
    // Main-looper process-wide lease; a recreated Activity must not implicitly
    // attach to a still-live child from the previous Activity instance.
    private static Object liveOwner;
    private final Object ownership = new Object();
    private final Context context;
    private final SurfaceView owner;
    private final Observer observer;
    private final RendererFrameMailbox mailbox = new RendererFrameMailbox();
    private final Handler main = new Handler(Looper.getMainLooper());
    private LumenClient client;
    private IBinder childBinder;
    private int wantedWidth, wantedHeight, clientWidth, clientHeight;
    private long session, ticket, epoch, generation, baseline;
    private boolean active, resumed, retiring, closed, stopped, replacementSpent, replacementDue;
    private boolean armed, requestOutstanding;
    private Runnable retirementDeadline;
    private RestoreHold restoreHold;
    private boolean restoreHoldReady;

    IsolatedScene(Context context, SurfaceView owner, Observer observer) {
        this.context = context;
        this.owner = owner;
        this.observer = observer;
    }

    void activityState(boolean nextActive, boolean nextResumed) {
        if (closed || stopped) return;
        if (nextResumed && !resumed) replacementSpent = false;
        resumed = nextResumed;
        if (active == nextActive) return;
        boolean canRetain = armed && !requestOutstanding;
        active = nextActive;
        invalidateProof();
        if (restoreHold != null) return;
        if (!active) {
            if (client != null && !retiring) {
                // A just-fed native frame can still present after RESUME's
                // counter baseline. Keep only a fully proved retained session;
                // otherwise retire instead of mistaking that old frame for new.
                if (canRetain) client.suspend();
                else {
                    replacementDue = true;
                    retire();
                }
            }
        } else if (client != null && !retiring) {
            client.resume();
        } else {
            ensureStarted();
        }
    }

    void surfaceSize(int w, int h) {
        if (closed || stopped || (wantedWidth == w && wantedHeight == h)) return;
        wantedWidth = w;
        wantedHeight = h;
        invalidateProof();
        if (client != null && (w != clientWidth || h != clientHeight)) {
            // A known resize needs a new SurfaceControlViewHost, not failure
            // recovery. While retirement is pending only wantedSize changes;
            // the exact prior Binder must still die before the latest size opens.
            retire();
        } else if (client == null) {
            ensureStarted();
        }
    }

    boolean offer(byte[] frame) {
        if (frame == null || !active || !armed || requestOutstanding || client == null
                || clientWidth != wantedWidth || clientHeight != wantedHeight
                || retiring || closed || stopped || restoreHold != null) return false;
        requestOutstanding = true;
        if (client.offer(frame)) return true;
        requestOutstanding = false;
        return false;
    }

    void drawTimedOut() {
        if (!requestOutstanding || !active || retiring || closed || stopped) return;
        recover("present_timeout");
    }

    void frameRejected() {
        if (active && !retiring && !closed && !stopped) recover("frame_not_queued");
    }

    /** Exclusive main-looper barrier for the existing World Copies restore. */
    boolean beginRestoreHold(RestoreHold callbacks) {
        if (callbacks == null || restoreHold != null || closed || stopped
                || (retiring && retirementDeadline == null)) return false;
        restoreHold = callbacks;
        restoreHoldReady = false;
        invalidateProof();
        if (client == null) signalRestoreReady();
        else retire(); // Even a healthy, fully proved child must retire.
        return true;
    }

    private void signalRestoreReady() {
        if (restoreHold == null || restoreHoldReady || client != null || retiring) return;
        restoreHoldReady = true;
        restoreHold.ready();
    }

    void releaseRestoreHold() {
        if (!restoreHoldReady) return;
        restoreHold = null;
        restoreHoldReady = false;
        ensureStarted();
    }

    void close() {
        if (closed) return;
        closed = true;
        active = false;
        restoreHold = null;
        restoreHoldReady = false;
        cancelDeadline();
        if (client != null) client.retire();
        // Retain the exact reference while its death callback can still release
        // the process lease. Neither Activity destruction nor unbind is proof.
    }

    private void ensureStarted() {
        if (!active || retiring || closed || stopped || restoreHold != null || client != null || wantedWidth <= 0
                || wantedHeight <= 0 || !owner.getHolder().getSurface().isValid()) return;
        if (liveOwner != null && liveOwner != ownership) {
            stop("previous_renderer_death_unconfirmed");
            return;
        }
        if (replacementDue) {
            if (replacementSpent) {
                stop("renderer_replacement_limit");
                return;
            }
            replacementSpent = true;
            replacementDue = false;
        }
        clientWidth = wantedWidth;
        clientHeight = wantedHeight;
        session = Math.addExact(session, 1L);
        ticket = Math.addExact(ticket, 1L);
        LumenClient opening = new LumenClient(context, mailbox, this);
        client = opening; // Catches an immediate CLOSED_BEFORE_OPEN callback.
        liveOwner = ownership;
        if (!opening.start(owner, clientWidth, clientHeight, session, ticket)) {
            releaseLease(); // start(false) never dispatched OPEN.
            stop("renderer_bind_failed");
        }
    }

    private void invalidateProof() {
        armed = false;
        epoch = 0;
        generation = 0;
        baseline = 0;
        requestOutstanding = false;
        observer.blocked();
    }

    private void recover(String why) {
        Log.w("DEMIURGE", "Isolated renderer paused: " + why);
        invalidateProof();
        if (replacementSpent && active) {
            stop("renderer_replacement_limit");
            return;
        }
        replacementDue = true;
        retire();
    }

    private void retire() {
        if (client == null || retiring) return;
        final LumenClient previous = client;
        retiring = true;
        retirementDeadline = new Runnable() {
            @Override public void run() {
                if (!retiring || client != previous) return;
                if (restoreHold != null && !restoreHoldReady) {
                    // No storage or native replacement has begun. Never resume a
                    // possibly retired worker; let exact late death reopen the
                    // unchanged world with the current geometry.
                    final RestoreHold expired = restoreHold;
                    restoreHold = null;
                    retirementDeadline = null;
                    expired.timedOut();
                } else {
                    stop("renderer_death_unconfirmed");
                }
            }
        };
        main.postDelayed(retirementDeadline, RETIRE_TIMEOUT_MS);
        previous.retire();
    }

    private void cancelDeadline() {
        if (retirementDeadline != null) main.removeCallbacks(retirementDeadline);
        retirementDeadline = null;
    }

    private void stop(String why) {
        if (stopped || closed) return;
        stopped = true;
        cancelDeadline();
        invalidateProof();
        if (client != null) client.retire();
        observer.failed(why);
    }

    @Override
    public void onEvent(LumenClient source, IBinder binder, long s, long t, LumenClient.Event event,
                        long newEpoch, long newGeneration, long count, String reason) {
        if (source != client || s != session || t != ticket) return;
        if (binder != null) {
            if (childBinder != null && !childBinder.equals(binder)) return;
            childBinder = binder;
        } else if (event != LumenClient.Event.CLOSED_BEFORE_OPEN
                && event != LumenClient.Event.FAILED) {
            return;
        }
        if (event == LumenClient.Event.DEATH || event == LumenClient.Event.CLOSED_BEFORE_OPEN) {
            releaseLease();
            if (closed || stopped) {
                client = null;
                childBinder = null;
                return;
            }
        }
        if (closed || stopped) return;
        switch (event) {
            case ATTACHED:
            case REARMED:
                if (!active || retiring || clientWidth != wantedWidth || clientHeight != wantedHeight
                        || newEpoch <= 0 || count < 0) return;
                armed = true;
                epoch = newEpoch;
                generation = 0;
                baseline = count;
                observer.armed(epoch, baseline);
                break;
            case PRESENT:
                if (!active || retiring || !armed || !requestOutstanding || epoch != newEpoch
                        || newGeneration <= 0 || (generation != 0 && generation != newGeneration)
                        || count <= baseline || clientWidth != wantedWidth || clientHeight != wantedHeight) return;
                requestOutstanding = false;
                baseline = count;
                generation = newGeneration;
                observer.presented(epoch, generation, baseline);
                break;
            case FAILED:
                // Failure may be delivered before or after exact Binder death.
                // Never advance the session from this informational message.
                // If retirement was already requested, the terminal message
                // cannot turn that orderly transition into a recovery attempt.
                if (!retiring) recover(reason != null ? reason : "renderer_failed");
                break;
            case DEATH:
            case CLOSED_BEFORE_OPEN:
                if (event == LumenClient.Event.DEATH && (binder == null || !binder.equals(childBinder))) return;
                logMetrics(source);
                if (!retiring && event == LumenClient.Event.CLOSED_BEFORE_OPEN && active) {
                    stop("renderer_not_started");
                    return;
                }
                boolean unexpected = !retiring && event == LumenClient.Event.DEATH;
                invalidateProof();
                cancelDeadline();
                client = null;
                childBinder = null;
                retiring = false;
                replacementDue |= unexpected;
                if (restoreHold != null) signalRestoreReady();
                else ensureStarted();
                break;
            default:
                break;
        }
    }

    private void releaseLease() {
        if (liveOwner == ownership) liveOwner = null;
    }

    void logMetrics() {
        if (client != null) logMetrics(client);
    }

    private void logMetrics(LumenClient source) {
        RendererFrameMailbox.Stats stats = mailbox.stats();
        Log.i("DEMIURGE", "Isolated renderer session=" + session + " ticket=" + ticket
                + " sentFrames=" + source.sentFrames() + " sentBytes=" + source.sentBytes()
                + " dispatchAttempts=" + stats.dispatchAttempts + " attemptedBytes=" + stats.dispatchAttemptBytes
                + " coalesced=" + stats.coalescedFrames + " staleAcks=" + stats.staleAcks
                + " peakOutstandingBytes=" + stats.maxOutstandingBytes);
    }
}
