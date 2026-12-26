#!/usr/bin/env bash
# Exercises the actual coordinator against direct, SDK-free lifecycle doubles.
set -euo pipefail
cd "$(dirname "$0")/../.."
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
s="$tmp/src"
p="$s/com/shamelessabyss/demiurge"
mkdir -p "$p" "$s/android/content" "$s/android/os" "$s/android/util" "$s/android/view"
cat >"$s/android/content/Context.java" <<'JAVA'
package android.content;
public final class Context {}
JAVA
cat >"$s/android/os/IBinder.java" <<'JAVA'
package android.os;
public interface IBinder {}
JAVA
cat >"$s/android/os/Looper.java" <<'JAVA'
package android.os;
public final class Looper { public static Looper getMainLooper() { return new Looper(); } }
JAVA
cat >"$s/android/os/Handler.java" <<'JAVA'
package android.os;
import java.util.ArrayList;
public final class Handler {
    public static final ArrayList<Runnable> pending = new ArrayList<>();
    public Handler(Looper looper) {}
    public void postDelayed(Runnable runnable, long delay) { pending.add(runnable); }
    public void removeCallbacks(Runnable runnable) { pending.remove(runnable); }
    public static void drain() {
        for (Runnable job : new ArrayList<>(pending)) {
            if (pending.remove(job)) job.run();
        }
    }
}
JAVA
cat >"$s/android/util/Log.java" <<'JAVA'
package android.util;
public final class Log {
    public static int w(String tag, String message) { return 0; }
    public static int i(String tag, String message) { return 0; }
}
JAVA
cat >"$s/android/view/SurfaceView.java" <<'JAVA'
package android.view;
public final class SurfaceView {
    public SurfaceView getHolder() { return this; }
    public SurfaceView getSurface() { return this; }
    public boolean isValid() { return true; }
}
JAVA
cat >"$p/LumenClient.java" <<'JAVA'
package com.shamelessabyss.demiurge;
import android.content.Context;
import android.os.IBinder;
import android.view.SurfaceView;
final class LumenClient {
    enum Event { ATTACHED, REARMED, PRESENT, FAILED, DEATH, CLOSED_BEFORE_OPEN }
    interface Listener {
        void onEvent(LumenClient source, IBinder binder, long session, long ticket, Event event,
                     long epoch, long generation, long count, String reason);
    }
    static LumenClient newest;
    static int starts;
    final IBinder binder = new IBinder() {};
    private final Listener listener;
    long s, t;
    SurfaceView parent;
    int width,height;
    int stopCount, startedWidth, startedHeight;
    LumenClient(Context c, RendererFrameMailbox m, Listener listener) { this.listener = listener; }
    boolean start(SurfaceView v, int w, int h, long session, long ticket) {
        starts++; newest = this; s = session; t = ticket; parent=v;
        startedWidth = w; startedHeight = h;
        return true;
    }
    boolean offer(byte[] bytes) { return stopCount == 0; }
    void suspend() {}
    void resume() {}
    void retire() { stopCount++; }
    long sentFrames() { return 0; }
    long sentBytes() { return 0; }
    void event(Event event, long epoch, long generation, long count) {
        asBinder(binder, event, epoch, generation, count);
    }
    void asBinder(IBinder source, Event event, long epoch, long generation, long count) {
        listener.onEvent(this, source, s, t, event, epoch, generation, count, "fixture");
    }
}
JAVA
app=android/app/src/main/java/com/shamelessabyss/demiurge
j="${JAVA_HOME:+$JAVA_HOME/bin/}javac"
"$j" -d "$tmp/out" $(find "$s" -name '*.java') "$app/IsolatedScene.java" \
    "$app/RendererFrameMailbox.java" verification/m1-isolated-scene/IsolatedSceneTest.java
"${JAVA_HOME:+$JAVA_HOME/bin/}java" -ea -cp "$tmp/out" com.shamelessabyss.demiurge.IsolatedSceneTest
