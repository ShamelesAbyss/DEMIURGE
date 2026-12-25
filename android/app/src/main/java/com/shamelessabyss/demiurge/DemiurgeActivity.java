package com.shamelessabyss.demiurge;

import android.app.Activity;
import android.graphics.Rect;
import android.os.Build;
import android.os.Bundle;
import android.os.SystemClock;
import android.util.Log;
import android.view.Choreographer;
import android.view.GestureDetector;
import android.view.MotionEvent;
import android.view.ScaleGestureDetector;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;

/** UI-thread host only. EIDOLITH owns the Vulkan worker; Rust owns the camera. */
public final class DemiurgeActivity extends Activity implements SurfaceHolder.Callback {
    private static final String TAG = "DEMIURGE";
    private static final int RETRY_DELAY_MS = 125;
    private static final int REQUEST_TIMEOUT_MS = 2500;

    static {
        System.loadLibrary("demiurge");
    }

    private static native long create();
    private static native void destroy(long host);
    private static native boolean attach(long host, Surface surface, int width, int height);
    private static native boolean resize(long host, int width, int height);
    private static native void detach(long host);
    private static native void pause(long host, boolean paused);
    private static native boolean draw(long host);
    private static native void pan(long host, float dx, float dy);
    private static native void zoom(long host, float factor, float anchorX, float anchorY);
    private static native long[] proof(long host);
    private static native String backendStatus(long host);

    private SurfaceView view;
    private Choreographer choreographer;
    private long host;
    private int width;
    private int height;
    private boolean resumed;
    private boolean focused;
    private boolean attached;
    private int attachedWidth;
    private int attachedHeight;
    private boolean surfaceSyncPending;
    private long surfaceSyncAtMs;
    private long surfaceSyncDeadlineMs;
    private long attachNotBeforeMs;
    private boolean posted;
    private boolean submitNeeded;
    private boolean proofPending;
    private long baselinePresent;
    private long retryAtMs;
    private long deadlineMs;
    private long reportedEpoch = -1;
    private long reportedGeneration = -1;
    private final Choreographer.FrameCallback frameCallback = new Choreographer.FrameCallback() {
        @Override
        public void doFrame(long frameTimeNanos) {
            onFrame();
        }
    };

    @Override
    public void onCreate(Bundle savedState) {
        super.onCreate(savedState);
        choreographer = Choreographer.getInstance();
        view = new SurfaceView(this);
        if (Build.VERSION.SDK_INT >= 34) {
            // Keep the same Android surface through visibility-only Home/return.
            view.setSurfaceLifecycle(SurfaceView.SURFACE_LIFECYCLE_FOLLOWS_ATTACHMENT);
        }
        view.setContentDescription("DEMIURGE world surface");
        host = create();
        if (host == 0) {
            view.setContentDescription("DEMIURGE: native renderer unavailable");
            Log.e(TAG, "Native host creation failed; no renderer fallback");
        }

        ScaleGestureDetector scale = new ScaleGestureDetector(this,
                new ScaleGestureDetector.SimpleOnScaleGestureListener() {
                    @Override
                    public boolean onScale(ScaleGestureDetector detector) {
                        if (!drawable()) return false;
                        zoom(host, detector.getScaleFactor(),
                                detector.getFocusX() * surfaceScaleX(),
                                detector.getFocusY() * surfaceScaleY());
                        requestDraw();
                        return true;
                    }
                });
        scale.setQuickScaleEnabled(false);
        GestureDetector scroll = new GestureDetector(this,
                new GestureDetector.SimpleOnGestureListener() {
                    @Override
                    public boolean onDown(MotionEvent event) {
                        return true;
                    }

                    @Override
                    public boolean onScroll(MotionEvent start, MotionEvent current,
                                            float distanceX, float distanceY) {
                        if (!drawable() || scale.isInProgress()
                                || current.getPointerCount() != 1) {
                            return false;
                        }
                        pan(host, -distanceX * surfaceScaleX(), -distanceY * surfaceScaleY());
                        requestDraw();
                        return true;
                    }
                });
        view.setOnTouchListener(new View.OnTouchListener() {
            @Override
            public boolean onTouch(View v, MotionEvent event) {
                scale.onTouchEvent(event);
                scroll.onTouchEvent(event);
                return true;
            }
        });
        view.getHolder().addCallback(this);
        setContentView(view);
    }

    private float surfaceScaleX() {
        return view.getWidth() > 0 ? (float) width / view.getWidth() : 1f;
    }

    private float surfaceScaleY() {
        return view.getHeight() > 0 ? (float) height / view.getHeight() : 1f;
    }

    private boolean foreground() {
        return host != 0 && resumed && focused;
    }

    private boolean drawable() {
        return foreground() && attached && !surfaceSyncPending && width > 0 && height > 0;
    }

    private void updateActivityGate() {
        // On the pinned renderer, native unpause regenerates the swapchain even when
        // Android kept its existing surface. Just stop posting frames while inactive.
        if (host == 0) return;
        if (!foreground()) {
            cancelFrames();
            view.setContentDescription("DEMIURGE world surface inactive");
            return;
        }
        scheduleSurfaceSync();
    }

    private void scheduleSurfaceSync() {
        if (!foreground() || width <= 0 || height <= 0) return;
        if (attached && attachedWidth == width && attachedHeight == height) {
            surfaceSyncPending = false;
            requestDraw();
            return;
        }
        if (!surfaceSyncPending) {
            long now = SystemClock.uptimeMillis();
            surfaceSyncAtMs = Math.max(now, attachNotBeforeMs);
            surfaceSyncDeadlineMs = now + REQUEST_TIMEOUT_MS;
            surfaceSyncPending = true;
        }
        postFrame();
    }

    private boolean syncSurface() {
        SurfaceHolder holder = view.getHolder();
        Surface surface = holder.getSurface();
        if (surface == null || !surface.isValid()) return false;
        Rect frame = holder.getSurfaceFrame();
        int currentWidth = frame.width();
        int currentHeight = frame.height();
        if (currentWidth <= 0 || currentHeight <= 0) return false;
        boolean configured;
        if (attached) {
            configured = (attachedWidth == currentWidth && attachedHeight == currentHeight)
                    || resize(host, currentWidth, currentHeight);
        } else {
            configured = attach(host, surface, currentWidth, currentHeight);
        }
        if (!configured) return false;
        attached = true;
        attachedWidth = width = currentWidth;
        attachedHeight = height = currentHeight;
        return true;
    }

    @Override
    protected void onResume() {
        super.onResume();
        resumed = true;
        focused = hasWindowFocus();
        updateActivityGate();
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        focused = hasFocus;
        updateActivityGate();
    }

    @Override
    protected void onPause() {
        resumed = false;
        // A retained surface can prove a new present without changing generation.
        reportedEpoch = -1;
        reportedGeneration = -1;
        updateActivityGate();
        super.onPause();
    }

    @Override
    protected void onDestroy() {
        cancelFrames();
        if (view != null) view.getHolder().removeCallback(this);
        if (host != 0) {
            long oldHost = host;
            attached = false;
            host = 0;
            destroy(oldHost);
        }
        super.onDestroy();
    }

    @Override
    public void surfaceCreated(SurfaceHolder holder) {
        // surfaceChanged supplies actual buffer dimensions before first submission.
    }

    @Override
    public void surfaceChanged(SurfaceHolder holder, int format, int w, int h) {
        width = w;
        height = h;
        if (width <= 0 || height <= 0) {
            cancelFrames();
            return;
        }
        scheduleSurfaceSync();
    }

    @Override
    public void surfaceDestroyed(SurfaceHolder holder) {
        cancelFrames();
        if (host != 0 && attached) {
            detach(host);
            // detach() has a bounded acknowledgement wait. Don't enqueue a new
            // attachment in this callback or the immediately following UI event.
            attachNotBeforeMs = SystemClock.uptimeMillis() + RETRY_DELAY_MS;
        }
        attached = false;
        attachedWidth = 0;
        attachedHeight = 0;
        width = 0;
        height = 0;
        if (host != 0) view.setContentDescription("DEMIURGE world surface unavailable");
    }

    private void requestDraw() {
        if (!drawable()) return;
        submitNeeded = true;
        if (!proofPending) {
            long[] p = proof(host);
            baselinePresent = (p != null && p.length == 4) ? p[3] : 0;
            proofPending = true;
        }
        deadlineMs = SystemClock.uptimeMillis() + REQUEST_TIMEOUT_MS;
        postFrame();
    }

    private void postFrame() {
        if (!posted) {
            posted = true;
            choreographer.postFrameCallback(frameCallback);
        }
    }

    private void cancelFrames() {
        if (posted) choreographer.removeFrameCallback(frameCallback);
        posted = false;
        submitNeeded = false;
        proofPending = false;
        surfaceSyncPending = false;
    }

    private void onFrame() {
        posted = false;
        if (!foreground()) return;
        long now = SystemClock.uptimeMillis();
        if (surfaceSyncPending) {
            if (now >= surfaceSyncDeadlineMs) {
                surfaceSyncPending = false;
                proofPending = false;
                submitNeeded = false;
                view.setContentDescription("DEMIURGE: Vulkan surface unavailable");
                Log.w(TAG, "Vulkan surface setup timed out; backend=" + backendStatus(host));
                return;
            }
            if (now >= surfaceSyncAtMs && syncSurface()) {
                surfaceSyncPending = false;
                requestDraw();
                return;
            }
            if (now >= surfaceSyncAtMs) surfaceSyncAtMs = now + RETRY_DELAY_MS;
            postFrame();
            return;
        }
        if (!drawable() || !proofPending) return;
        long[] p = proof(host);
        if (submitNeeded) {
            // draw() reports existing native proof, not whether this request was presented.
            if (p != null && p.length == 4) baselinePresent = p[3];
            draw(host);
            submitNeeded = false;
            retryAtMs = now + RETRY_DELAY_MS;
        } else if (p != null && p.length == 4 && p[0] == 1 && p[3] != baselinePresent) {
            proofPending = false;
            view.setContentDescription("DEMIURGE world surface. EIDOLITH Vulkan present accepted.");
            if (p[1] != reportedEpoch || p[2] != reportedGeneration) {
                reportedEpoch = p[1];
                reportedGeneration = p[2];
                Log.i(TAG, "EIDOLITH Vulkan present accepted: epoch=" + p[1]
                        + " generation=" + p[2] + " count=" + p[3]
                        + " (not panel timing or pixel proof)");
            }
            return;
        } else if (now >= deadlineMs) {
            view.setContentDescription("DEMIURGE: Vulkan present not confirmed");
            Log.w(TAG, "No fresh EIDOLITH present proof before retry deadline; backend="
                    + backendStatus(host));
            proofPending = false;
            return;
        } else if (now >= retryAtMs) {
            draw(host);
            retryAtMs = now + RETRY_DELAY_MS;
        }
        postFrame();
    }
}
