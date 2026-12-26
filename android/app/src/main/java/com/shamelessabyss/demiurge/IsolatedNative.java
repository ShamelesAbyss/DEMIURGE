package com.shamelessabyss.demiurge;

import android.view.Surface;

/**
 * Package-private native endpoints for the isolated renderer. Handles are
 * process-local and belong to one looper. Never put a handle into a Parcel.
 * Only the authoritative world process owns world handles. Only the
 * renderer process owns renderer handles. A renderer submit or detach return
 * is not presentation or native-window retirement proof.
 */
final class IsolatedNative {
    static { System.loadLibrary("demiurge"); }

    private IsolatedNative() {}

    static native long createWorld();
    static native void destroyWorld(long world);
    static native void worldPan(long world, float dx, float dy, int width, int height);
    static native void worldZoom(long world, float factor, float x, float y, int width, int height);
    static native int worldTap(long world, int width, int height, float x, float y);
    static native int worldPump(long world, long nowNs);
    static native void worldResetElapsed(long world);
    static native int worldRate(long world);
    static native byte[] worldSnapshot(long world);
    static native boolean worldRestore(long world, byte[] bytes);
    static native byte[] worldFrame(long world, int width, int height);

    static native long createRenderer();
    static native void destroyRenderer(long renderer);
    static native boolean attachRenderer(long renderer, Surface surface, int width, int height);
    static native boolean resizeRenderer(long renderer, int width, int height);
    static native void detachRenderer(long renderer);
    static native void pauseRenderer(long renderer, boolean paused);
    static native boolean submitRenderer(long renderer, byte[] bytes);
    static native long[] rendererProof(long renderer);
    static native String rendererStatus(long renderer);
}
