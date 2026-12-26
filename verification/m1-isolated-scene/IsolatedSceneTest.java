package com.shamelessabyss.demiurge;

import android.content.Context;
import android.os.Handler;
import android.view.SurfaceView;

import static com.shamelessabyss.demiurge.LumenClient.Event.*;

public final class IsolatedSceneTest {
    private static final byte[] FRAME = {1};
    static final class Observer implements IsolatedScene.Observer {
        int armed, presented, blocked;
        String failure;
        @Override public void armed(long epoch, long baseline) { armed++; }
        @Override public void presented(long epoch, long generation, long count) { presented++; }
        @Override public void blocked() { blocked++; }
        @Override public void failed(String why) { failure = why; }
    }

    static final class Hold implements IsolatedScene.RestoreHold {
        int ready, timedOut;
        @Override public void ready() { ready++; }
        @Override public void timedOut() { timedOut++; }
    }

    private static IsolatedScene start(Observer observer) {
        IsolatedScene s = new IsolatedScene(new Context(), new SurfaceView(), observer);
        s.surfaceSize(700, 850);
        s.activityState(true, true);
        return s;
    }

    public static void main(String[] args) {
        Observer o = new Observer();
        IsolatedScene scene = start(o);
        LumenClient old = LumenClient.newest;
        assert !scene.offer(FRAME);
        old.event(ATTACHED, 4, 0, 100);
        assert o.armed == 1 && scene.offer(FRAME) && !scene.offer(FRAME);
        old.event(PRESENT, 5, 1, 101);
        old.event(PRESENT, 4, 1, 100);
        assert o.presented == 0;
        old.event(PRESENT, 4, 1, 101);
        old.event(PRESENT, 4, 1, 102);
        assert o.presented == 1;
        scene.activityState(false, false);
        old.event(PRESENT, 4, 1, 103);
        assert o.presented == 1 && !scene.offer(FRAME);
        scene.activityState(true, true);
        assert LumenClient.starts == 1 && !scene.offer(FRAME);
        old.event(REARMED, 4, 0, 104);
        assert o.armed == 2 && scene.offer(FRAME);
        old.event(PRESENT, 4, 2, 105);
        assert o.presented == 2;
        assert scene.offer(FRAME); // queued at the old size
        scene.surfaceSize(1500, 850);
        scene.surfaceSize(0, 0); // transient destruction while resizing
        scene.surfaceSize(1280, 760);
        scene.surfaceSize(1280, 760);
        assert old.stopCount == 1 && LumenClient.starts == 1 && !scene.offer(FRAME);
        // An informational terminal message and queued stale proof do not permit reuse.
        old.event(FAILED, 0, 0, 0);
        old.event(PRESENT, 4, 2, 106);
        old.asBinder(new android.os.IBinder() {}, DEATH, 0, 0, 0);
        assert LumenClient.starts == 1 && o.presented == 2;
        old.event(DEATH, 0, 0, 0);
        assert LumenClient.starts == 2 && !scene.offer(FRAME);
        LumenClient replacement = LumenClient.newest;
        assert replacement.startedWidth == 1280 && replacement.startedHeight == 760;
        scene.surfaceSize(1280, 760);
        assert replacement.stopCount == 0;
        old.event(ATTACHED, 9, 0, 99);
        old.event(DEATH, 0, 0, 0);
        assert o.armed == 2 && LumenClient.starts == 2;
        replacement.event(ATTACHED, 1, 0, 0);
        assert scene.offer(FRAME);
        replacement.event(PRESENT, 1, 1, 1);
        assert o.presented == 3;
        scene.surfaceSize(700, 850); // a second planned resize in the same foreground
        assert replacement.stopCount == 1 && LumenClient.starts == 2;
        replacement.event(DEATH, 0, 0, 0);
        assert LumenClient.starts == 3 && o.failure == null;
        LumenClient resized = LumenClient.newest;
        assert resized.startedWidth == 700 && resized.startedHeight == 850;
        assert !scene.offer(FRAME); // fresh proof required at each new size
        resized.event(ATTACHED, 2, 0, 0);
        resized.event(DEATH, 0, 0, 0); // Unexpected exact death consumes failure budget.
        assert LumenClient.starts == 4 && o.failure == null;
        LumenClient recovered = LumenClient.newest;
        recovered.event(ATTACHED, 2, 0, 0);
        scene.surfaceSize(760, 850); // orderly resize is allowed even after actual recovery
        recovered.event(FAILED, 0, 0, 0);
        assert recovered.stopCount == 1 && LumenClient.starts == 4 && o.failure == null;
        recovered.event(DEATH, 0, 0, 0);
        assert LumenClient.starts == 5 && o.failure == null;
        LumenClient.newest.event(ATTACHED, 3, 0, 0);
        LumenClient.newest.event(DEATH, 0, 0, 0); // second unexpected death stops
        assert LumenClient.starts == 5 && "renderer_replacement_limit".equals(o.failure);
        scene.close();

        Observer pending = new Observer();
        IsolatedScene unretired = start(pending);
        LumenClient gone = LumenClient.newest;
        unretired.surfaceSize(0, 0);
        unretired.surfaceSize(700, 850);
        Handler.drain(); // Retire command never proved death.
        assert "renderer_death_unconfirmed".equals(pending.failure);
        unretired.close();
        Observer recreated = new Observer();
        IsolatedScene blocked = start(recreated);
        assert "previous_renderer_death_unconfirmed".equals(recreated.failure);
        blocked.close();
        gone.event(DEATH, 0, 0, 0);
        Observer finalObserver = new Observer();
        IsolatedScene afterDeath = start(finalObserver);
        assert finalObserver.failure == null && LumenClient.newest != gone;
        LumenClient beforeBackground = LumenClient.newest;
        beforeBackground.event(ATTACHED, 8, 0, 0);
        assert afterDeath.offer(FRAME);
        int beforeBackgroundStarts = LumenClient.starts;
        afterDeath.activityState(false, false);
        assert beforeBackground.stopCount > 0;
        beforeBackground.event(DEATH, 0, 0, 0);
        assert LumenClient.starts == beforeBackgroundStarts;
        afterDeath.activityState(true, true);
        assert LumenClient.starts == beforeBackgroundStarts + 1;
        assert !afterDeath.offer(FRAME); // No proof on the replacement yet.
        afterDeath.close();
        LumenClient.newest.event(DEATH, 0, 0, 0);
        // Exercise the production restore gate with the same parent view.
        Observer restoration = new Observer();
        IsolatedScene restore = start(restoration);
        LumenClient prior = LumenClient.newest;
        prior.event(ATTACHED, 6, 0, 30);
        assert restore.offer(FRAME);
        prior.event(PRESENT, 6, 1, 31);
        int oldStarts = LumenClient.starts;
        Hold held = new Hold();
        assert restore.beginRestoreHold(held);
        assert !restore.beginRestoreHold(new Hold());
        assert prior.stopCount == 1 && held.ready == 0 && !restore.offer(FRAME);
        restore.releaseRestoreHold(); // Can't release before the worker dies.
        restore.activityState(false, true);
        restore.activityState(true, true);
        restore.surfaceSize(900, 750);
        prior.event(PRESENT, 6, 1, 32);
        prior.asBinder(new android.os.IBinder() {}, DEATH, 0, 0, 0);
        assert held.ready == 0 && LumenClient.starts == oldStarts && restoration.presented == 1;
        prior.event(DEATH, 0, 0, 0);
        assert held.ready == 1 && !restore.offer(FRAME);
        assert LumenClient.starts == oldStarts;
        restore.surfaceSize(950, 800); // Later geometry while a disk transaction holds rebind.
        Handler.drain();
        assert held.timedOut == 0 && LumenClient.starts == oldStarts;
        restore.releaseRestoreHold();
        LumenClient next = LumenClient.newest;
        assert LumenClient.starts == oldStarts + 1 && next.parent == prior.parent
            && next.startedWidth == 950 && next.startedHeight == 800;
        assert next.s != prior.s && next.t != prior.t;
        prior.event(ATTACHED, 8, 0, 50);
        assert !restore.offer(FRAME);
        next.event(ATTACHED, 1, 0, 0);
        assert restore.offer(FRAME);
        prior.event(PRESENT, 6, 1, 60);
        assert restoration.presented == 1;
        next.event(PRESENT, 1, 1, 1);
        assert restoration.presented == 2;
        // Delayed readiness from the retired worker must not disarm
        // the now-live replacement or satisfy its next outstanding draw.
        final int newArmed = restoration.armed;
        assert restore.offer(FRAME);
        prior.event(ATTACHED, 6, 0, 500);
        prior.event(REARMED, 6, 0, 501);
        prior.event(PRESENT, 6, 1, 502);
        assert restoration.armed == newArmed && restoration.presented == 2
            && !restore.offer(FRAME);
        next.event(PRESENT, 1, 1, 2);
        assert restoration.presented == 3 && restore.offer(FRAME);
        restore.close();
        next.event(DEATH, 0, 0, 0);

        Observer timeout = new Observer();
        IsolatedScene aborted = start(timeout);
        LumenClient late = LumenClient.newest;
        late.event(ATTACHED, 11, 0, 0);
        final int beforeTimeout = LumenClient.starts;
        Hold timed = new Hold();
        assert aborted.beginRestoreHold(timed);
        Handler.drain();
        assert timed.timedOut == 1 && timed.ready == 0 && timeout.failure == null;
        assert !aborted.beginRestoreHold(new Hold());
        assert LumenClient.starts == beforeTimeout && !aborted.offer(FRAME);
        aborted.surfaceSize(1200, 800);
        late.event(FAILED, 0, 0, 0);
        late.event(DEATH, 0, 0, 0);
        assert timed.ready == 0 && LumenClient.starts == beforeTimeout + 1;
        assert LumenClient.newest.parent == late.parent && LumenClient.newest.startedWidth == 1200;
        aborted.close();
        LumenClient.newest.event(DEATH, 0, 0, 0);

        System.out.println("IsolatedScene: foreground gates, stale proof, coalesced resize, exact death, recovery budget and lease passed.");
    }
}
