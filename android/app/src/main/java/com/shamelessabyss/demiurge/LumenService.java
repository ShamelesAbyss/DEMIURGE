package com.shamelessabyss.demiurge;

import android.app.Application;
import android.app.Service;
import android.content.Intent;
import android.hardware.display.DisplayManager;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.Message;
import android.os.Messenger;
import android.os.Process;
import android.os.RemoteException;
import android.view.Display;
import android.view.SurfaceControlViewHost;
import android.view.SurfaceHolder;
import android.view.SurfaceView;

/** Private renderer worker process. Never creates or restores a Rust world. */
public final class LumenService extends Service {
    static final int OPEN = 1, FRAME = 2, SUSPEND = 3, RESUME = 4, RETIRE = 5;
    static final int PACKAGE = 11, ATTACHED = 12, FRAME_CONSUMED = 13, PRESENT = 14,
            FAILED = 15, REARMED = 16;
    // All fields and the hosted SurfaceView are owned by the service's main looper.
    private final Handler main = new Handler(Looper.getMainLooper()) {
        @Override public void handleMessage(Message message) {
            if (message.sendingUid == Process.myUid() && !ending && Build.VERSION.SDK_INT >= 30) {
                handleCommand(message);
            }
        }
    };
    private final Messenger endpoint = new Messenger(main);
    private Messenger client;
    private SurfaceControlViewHost hosted;
    private long host, session, ticket, lastSequence, lastPresent, attachEpoch, generation;
    private int width, height;
    private boolean attached, suspended, ending;
    private final Runnable poll = new Runnable() {
        @Override public void run() { pollPresent(); }
    };

    @Override public IBinder onBind(Intent intent) {
        // Main must not bind/use the isolation path on an unsupported SDK.
        return isWorkerProcess() ? endpoint.getBinder() : null;
    }

    private void handleCommand(Message message) {
        Bundle data = message.getData();
        if (message.what == OPEN) {
            if (session != 0 || message.replyTo == null) return;
            open(message.replyTo, data);
            return;
        }
        if (client == null || message.replyTo == null
                || !client.getBinder().equals(message.replyTo.getBinder())
                || data.getLong("session") != session || data.getLong("surface") != ticket) return;
        switch (message.what) {
            case FRAME: submit(data); break;
            case SUSPEND:
                suspended = true;
                main.removeCallbacks(poll);
                break;
            case RESUME:
                if (suspended && attached) {
                    suspended = false;
                    arm(REARMED);
                }
                break;
            case RETIRE:
                exitWorker();
                break;
            default: break;
        }
    }

    private void open(Messenger reply, Bundle data) {
        long requestedSession = data.getLong("session");
        long requestedSurface = data.getLong("surface");
        int newWidth = data.getInt("width"), newHeight = data.getInt("height");
        IBinder token = data.getBinder("hostToken");
        if (requestedSession <= 0 || requestedSurface <= 0 || token == null
                || newWidth <= 0 || newHeight <= 0 || newWidth > 8192 || newHeight > 8192
                || (long) newWidth * newHeight > 33_554_432L) {
            return;
        }
        client = reply;
        session = requestedSession;
        ticket = requestedSurface;
        width = newWidth;
        height = newHeight;
        try {
            // If the main client dies, no orphan renderer keeps its hosted Surface.
            client.getBinder().linkToDeath(new IBinder.DeathRecipient() {
                @Override public void binderDied() {
                    main.post(new Runnable() {
                        @Override public void run() { exitWorker(); }
                    });
                }
            }, 0);
            DisplayManager displays = getSystemService(DisplayManager.class);
            Display display = displays == null ? null : displays.getDisplay(data.getInt("displayId", -1));
            if (display == null) { fail("display_unavailable"); return; }
            host = IsolatedNative.createRenderer();
            if (host == 0) { fail("renderer_create_failed"); return; }
            SurfaceView child = new SurfaceView(this);
            child.setFocusable(false);
            child.setClickable(false);
            child.getHolder().addCallback(new SurfaceHolder.Callback() {
                @Override public void surfaceCreated(SurfaceHolder holder) {}
                @Override public void surfaceChanged(SurfaceHolder holder, int format, int w, int h) {
                    if (ending || host == 0) return;
                    // This endpoint uses one holder and size per worker lifetime.
                    if (w != width || h != height) { fail("child_surface_size_changed"); return; }
                    if (attached) return;
                    if (!IsolatedNative.attachRenderer(host, holder.getSurface(), w, h)) {
                        fail("child_surface_attach_failed");
                        return;
                    }
                    attached = true;
                    arm(ATTACHED);
                }
                @Override public void surfaceDestroyed(SurfaceHolder holder) {
                    // The pinned void detach cannot guarantee stop-use. End
                    // this worker, not the world-owning process, without an
                    // unverified manual destroy or same-process replacement.
                    if (host != 0) exitWorker();
                }
            });
            hosted = new SurfaceControlViewHost(this, display, token);
            hosted.setView(child, width, height);
            SurfaceControlViewHost.SurfacePackage surface = hosted.getSurfacePackage();
            if (surface == null) { fail("surface_package_unavailable"); return; }
            Bundle out = new Bundle();
            out.putParcelable("package", surface);
            send(PACKAGE, out);
        } catch (RuntimeException | RemoteException e) {
            fail("hosted_surface_create_failed");
        }
    }

    private void arm(int event) {
        long[] proof = IsolatedNative.rendererProof(host);
        if (proof == null || proof.length != 4 || proof[1] <= 0 || proof[3] < 0) {
            fail("native_attach_epoch_unavailable");
            return;
        }
        attachEpoch = proof[1];
        generation = 0;
        lastPresent = proof[3];
        Bundle out = new Bundle();
        out.putLong("baseline", lastPresent);
        out.putLong("epoch", attachEpoch);
        send(event, out);
    }

    private void submit(Bundle data) {
        long sequence = data.getLong("sequence");
        if (sequence == 0 || Long.compareUnsigned(sequence, lastSequence) <= 0) return;
        lastSequence = sequence;
        byte[] bytes = data.getByteArray("frame");
        boolean fed = attached && !suspended && bytes != null && bytes.length > 0
                && bytes.length <= RendererFrameMailbox.MAX_FRAME_BYTES
                && IsolatedNative.submitRenderer(host, bytes);
        Bundle out = new Bundle();
        out.putLong("sequence", sequence);
        out.putBoolean("fed", fed);
        send(FRAME_CONSUMED, out);
        if (fed) {
            main.removeCallbacks(poll);
            polls = 0;
            main.post(poll);
        }
    }

    private void pollPresent() {
        if (ending || !attached || suspended) return;
        long[] proof = IsolatedNative.rendererProof(host);
        if (proof != null && proof.length == 4 && (proof[1] != attachEpoch
                || (proof[0] == 1 && generation != 0 && proof[2] != generation))) {
            fail("unexpected_native_surface_generation");
            return;
        }
        if (proof != null && proof.length == 4 && proof[0] == 1 && proof[1] == attachEpoch
                && proof[2] > 0 && (generation == 0 || generation == proof[2])
                && proof[3] > lastPresent) {
            generation = proof[2];
            lastPresent = proof[3];
            Bundle out = new Bundle();
            out.putLong("epoch", attachEpoch);
            out.putLong("generation", generation);
            out.putLong("count", lastPresent);
            send(PRESENT, out);
            return;
        }
        final String status = IsolatedNative.rendererStatus(host);
        if (isTerminal(status)) {
            fail("native_retirement_terminal");
            return;
        }
        // Polling is bounded by the client deadline as well as this local cap.
        if (++polls < 20) main.postDelayed(poll, 25);
    }

    private int polls;

    private static boolean isTerminal(String status) {
        if (status == null) return false;
        try {
            String reason = new org.json.JSONObject(status).optString("fallback_reason");
            return "retirement_uncertain_fail_closed".equals(reason)
                    || "retirement_uncertain_no_present_fence".equals(reason)
                    || "quarantine_cap_exceeded_fail_closed".equals(reason);
        } catch (org.json.JSONException e) {
            return false;
        }
    }

    private void send(int type, Bundle out) {
        if (ending || client == null) return;
        out.putLong("session", session);
        out.putLong("surface", ticket);
        Message reply = Message.obtain(null, type);
        reply.setData(out);
        try {
            client.send(reply);
        } catch (RemoteException | RuntimeException e) {
            // A failed Binder write does not say whether the old message ran.
            // Do not replay it; exit this exact worker session.
            exitWorker();
        }
    }

    private void fail(String why) {
        Bundle out = new Bundle();
        out.putString("reason", why);
        send(FAILED, out);
        exitWorker();
    }

    private void exitWorker() {
        if (ending) return;
        ending = true;
        main.removeCallbacksAndMessages(null);
        // This class is declared exclusively in :lumen. Process death (not
        // the notification above) is the client's definitive retirement signal.
        if (isWorkerProcess()) Process.killProcess(Process.myPid());
    }

    private boolean isWorkerProcess() {
        return Build.VERSION.SDK_INT >= 30
                && (getPackageName() + ":lumen").equals(Application.getProcessName());
    }

    @Override public void onDestroy() {
        if (host != 0 || hosted != null) exitWorker();
        super.onDestroy();
    }
}
