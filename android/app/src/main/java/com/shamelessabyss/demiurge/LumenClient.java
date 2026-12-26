package com.shamelessabyss.demiurge;

import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.ServiceConnection;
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
import android.view.SurfaceView;

/**
 * One foreground worker ticket, confined to the Activity main looper.
 * This client never rebinds. The caller must gate interaction on fresh proof
 * and wait for DEATH of the exact Binder before deciding to replace a worker.
 */
final class LumenClient {
    enum Event { ATTACHED, REARMED, PRESENT, FAILED, DEATH, CLOSED_BEFORE_OPEN }

    interface Listener {
        // ATTACHED/REARMED: proof count baseline and epoch. PRESENT: epoch,
        // generation and count. DEATH is authoritative even without FAILED.
        void onEvent(LumenClient source, IBinder exactBinder, long session, long ticket,
                Event event, long epoch, long generation, long count, String reason);
    }

    private static final long DEADLINE_MS = 3000;
    private final Context context;
    private final RendererFrameMailbox mailbox;
    private final Listener listener;
    private final Handler main = new Handler(Looper.getMainLooper()) {
        @Override public void handleMessage(Message message) { receive(message); }
    };
    private final Messenger replies = new Messenger(main);
    private final ServiceConnection connection = new ServiceConnection() {
        @Override public void onServiceConnected(ComponentName name, IBinder exactBinder) {
            connected(exactBinder);
        }
        @Override public void onServiceDisconnected(ComponentName name) {
            broken("service_disconnected");
        }
        @Override public void onBindingDied(ComponentName name) {
            broken("binding_died");
        }
        @Override public void onNullBinding(ComponentName name) {
            broken("null_binding");
        }
    };
    private final Runnable deadline = new Runnable() {
        @Override public void run() { broken("renderer_start_or_proof_timeout"); }
    };
    private final Runnable consumeDeadline = new Runnable() {
        @Override public void run() { broken("renderer_frame_consumption_timeout"); }
    };
    private SurfaceView surfaceOwner;
    private IBinder hostToken;
    private IBinder binder;
    private Messenger endpoint;
    private long session, ticket;
    private long epoch, generation, presentCount;
    private long sentFrames, sentBytes;
    private int width, height, displayId;
    private boolean used, bound, opened, attached, packageAdopted, dead, retiring;
    private boolean suspended, rearming, readyToFeed, freshFrame, proofFresh;

    LumenClient(Context context, RendererFrameMailbox mailbox, Listener listener) {
        onMain();
        this.context = context.getApplicationContext();
        this.mailbox = mailbox;
        this.listener = listener;
    }

    boolean start(SurfaceView owner, int newWidth, int newHeight,
            long newSession, long newTicket) {
        onMain();
        if (used || Build.VERSION.SDK_INT < 30 || owner == null || !owner.isAttachedToWindow()
                || !owner.getHolder().getSurface().isValid() || newSession <= 0 || newTicket <= 0
                || newWidth <= 0 || newHeight <= 0 || newWidth > 8192 || newHeight > 8192
                || (long) newWidth * newHeight > 33_554_432L) return false;
        final Display display = owner.getDisplay();
        final IBinder token = owner.getHostToken();
        if (display == null || token == null || !mailbox.begin(newSession, newTicket)) return false;
        used = true;
        session = newSession;
        ticket = newTicket;
        surfaceOwner = owner;
        hostToken = token;
        width = newWidth;
        height = newHeight;
        displayId = display.getDisplayId();
        try {
            bound = context.bindService(new Intent(context, LumenService.class),
                    connection, Context.BIND_AUTO_CREATE);
        } catch (RuntimeException ignored) {
            bound = false;
        }
        if (!bound) {
            // No OPEN was attempted and no renderer for this ticket can exist.
            retire();
            return false;
        }
        main.postDelayed(deadline, DEADLINE_MS);
        return true;
    }

    private void connected(final IBinder exactBinder) {
        if (retiring || dead || !bound) return;
        // The framework might try a new connection before it delivers the old
        // disconnect callback. Never send OPEN to another Binder for a ticket.
        if (binder != null) {
            if (!binder.equals(exactBinder)) broken("unsolicited_reconnection");
            return;
        }
        if (exactBinder == null || !ownerSurfaceValid()) {
            broken("owner_surface_unavailable");
            return;
        }
        binder = exactBinder;
        endpoint = new Messenger(exactBinder);
        try {
            exactBinder.linkToDeath(new IBinder.DeathRecipient() {
                @Override public void binderDied() {
                    main.post(new Runnable() {
                        @Override public void run() { exactDeath(exactBinder); }
                    });
                }
            }, 0);
        } catch (RemoteException deadAtRegistration) {
            // There was no OPEN; the initial worker couldn't own this ticket.
            broken("renderer_not_alive_at_connect");
            return;
        }
        Bundle data = new Bundle();
        data.putBinder("hostToken", hostToken);
        data.putInt("width", width);
        data.putInt("height", height);
        data.putInt("displayId", displayId);
        opened = true; // Binder send failure may still have delivered OPEN.
        if (!send(LumenService.OPEN, data)) broken("open_send_failed");
    }

    boolean offer(byte[] frame) {
        onMain();
        if (!used || retiring || dead || suspended || !mailbox.offer(frame)) return false;
        freshFrame = true;
        dispatch();
        return true;
    }

    private void dispatch() {
        if (!readyToFeed || !freshFrame || suspended || retiring || dead) return;
        if (!ownerSurfaceValid()) { broken("owner_surface_changed"); return; }
        RendererFrameMailbox.Frame frame = mailbox.take();
        if (frame == null) return;
        freshFrame = false;
        Bundle data = new Bundle();
        data.putLong("sequence", frame.sequence);
        data.putByteArray("frame", frame.payload);
        if (send(LumenService.FRAME, data)) {
            sentFrames = saturated(sentFrames, 1);
            sentBytes = saturated(sentBytes, frame.payload.length);
            main.removeCallbacks(consumeDeadline);
            main.postDelayed(consumeDeadline, DEADLINE_MS);
        } else {
            // Do not ack locally: a failed send is ambiguous, and only an
            // exact completion or exact Binder death may release occupancy.
            broken("frame_send_failed");
        }
    }

    void suspend() {
        onMain();
        if (!used || retiring || dead || suspended) return;
        if (!attached || !packageAdopted) { retire(); return; }
        suspended = true;
        rearming = false;
        proofFresh = false;
        readyToFeed = false;
        freshFrame = false;
        main.removeCallbacks(deadline);
        if (!send(LumenService.SUSPEND, new Bundle())) broken("suspend_send_failed");
    }

    void resume() {
        onMain();
        if (!suspended || retiring || dead) return;
        if (!ownerSurfaceValid()) { broken("owner_surface_changed"); return; }
        suspended = false;
        rearming = true;
        if (!send(LumenService.RESUME, new Bundle())) broken("resume_send_failed");
        else main.postDelayed(deadline, DEADLINE_MS);
    }

    void retire() {
        onMain();
        if (!used || retiring || dead) return;
        retiring = true;
        main.removeCallbacks(deadline);
        main.removeCallbacks(consumeDeadline);
        mailbox.invalidate(session, ticket);
        if (opened) send(LumenService.RETIRE, new Bundle());
        unbind();
        surfaceOwner = null;
        hostToken = null;
        if (!opened) {
            emit(Event.CLOSED_BEFORE_OPEN, 0, 0, 0, null);
        }
        // No substitute for proof of old Binder death, even on timeout.
    }

    long sentFrames() { onMain(); return sentFrames; }
    long sentBytes() { onMain(); return sentBytes; }

    private boolean send(int type, Bundle data) {
        if (endpoint == null) return false;
        data.putLong("session", session);
        data.putLong("surface", ticket);
        Message command = Message.obtain(null, type);
        command.replyTo = replies;
        command.setData(data);
        try {
            endpoint.send(command);
            return true;
        } catch (RemoteException | RuntimeException ignored) {
            return false;
        }
    }

    private void receive(Message message) {
        if (Build.VERSION.SDK_INT < 30 || message.sendingUid != Process.myUid() || !opened) return;
        Bundle data = message.getData();
        final boolean current = data.getLong("session") == session && data.getLong("surface") == ticket;
        if (message.what == LumenService.PACKAGE) {
            SurfaceControlViewHost.SurfacePackage parcel = data.getParcelable("package");
            if (parcel == null) {
                if (current && !retiring && !dead) broken("surface_package_missing");
                return;
            }
            if (!current || retiring || dead || packageAdopted || !ownerSurfaceValid()) {
                parcel.release();
                if (current && !retiring && !dead && !packageAdopted) broken("owner_surface_changed");
                return;
            }
            try {
                surfaceOwner.setChildSurfacePackage(parcel);
            } catch (RuntimeException e) {
                parcel.release();
                broken("surface_package_attach_failed");
                return;
            }
            packageAdopted = true; // setChildSurfacePackage consumes ownership.
            readyToFeed = attached && !suspended && !rearming;
            dispatch();
            return;
        }
        if (!current) return;
        if (message.what == LumenService.FRAME_CONSUMED) {
            if (mailbox.ack(session, ticket, data.getLong("sequence"))) {
                main.removeCallbacks(consumeDeadline);
                if (!data.getBoolean("fed") && !suspended && !rearming) {
                    broken("renderer_rejected_frame");
                    return;
                }
                dispatch();
            }
            return;
        }
        if (retiring || dead) return;
        switch (message.what) {
            case LumenService.ATTACHED:
            case LumenService.REARMED:
                if (suspended || (message.what == LumenService.ATTACHED
                        ? attached || rearming : !attached || !rearming)) return;
                final long nextEpoch = data.getLong("epoch");
                final long baseline = data.getLong("baseline", -1);
                if (nextEpoch <= 0 || baseline < 0 || (attached && nextEpoch != epoch)) {
                    broken("renderer_proof_baseline_invalid");
                    return;
                }
                attached = true;
                rearming = false;
                proofFresh = false;
                epoch = nextEpoch;
                generation = 0;
                presentCount = baseline;
                readyToFeed = packageAdopted;
                emit(message.what == LumenService.ATTACHED ? Event.ATTACHED : Event.REARMED,
                        epoch, 0, baseline, null);
                dispatch();
                break;
            case LumenService.PRESENT:
                final long newGeneration = data.getLong("generation");
                final long count = data.getLong("count");
                if (!readyToFeed || suspended || rearming || data.getLong("epoch") != epoch
                        || newGeneration <= 0 || (generation != 0 && newGeneration != generation)
                        || count <= presentCount) return;
                if (!ownerSurfaceValid()) { broken("owner_surface_changed"); return; }
                generation = newGeneration;
                presentCount = count;
                if (!proofFresh) {
                    proofFresh = true;
                    main.removeCallbacks(deadline);
                }
                emit(Event.PRESENT, epoch, generation, presentCount, null);
                break;
            case LumenService.FAILED:
                broken(data.getString("reason", "renderer_failed"));
                break;
            default: break;
        }
    }

    private boolean ownerSurfaceValid() {
        final SurfaceView v = surfaceOwner;
        return v != null && v.isAttachedToWindow() && v.getHolder().getSurface().isValid()
                && hostToken != null && hostToken.equals(v.getHostToken())
                && v.getDisplay() != null && v.getDisplay().getDisplayId() == displayId
                && v.getHolder().getSurfaceFrame().width() == width
                && v.getHolder().getSurfaceFrame().height() == height;
    }

    private void exactDeath(IBinder exactBinder) {
        if (!opened || dead || binder == null || !binder.equals(exactBinder)) return;
        dead = true;
        retiring = true;
        main.removeCallbacks(deadline);
        main.removeCallbacks(consumeDeadline);
        mailbox.onBinderDeath(session);
        unbind();
        endpoint = null;
        surfaceOwner = null;
        hostToken = null;
        emit(Event.DEATH, 0, 0, 0, null);
    }

    private void broken(String reason) {
        if (retiring || dead) return;
        // Freeze and unbind before reporting: the failure may precede or follow
        // verified Binder death. Never authorize replacement from FAILED.
        retire();
        emit(Event.FAILED, 0, 0, 0, reason);
    }

    private void unbind() {
        if (!bound) return;
        bound = false;
        try { context.unbindService(connection); }
        catch (IllegalArgumentException ignored) { }
    }

    private void emit(Event event, long e, long g, long c, String reason) {
        listener.onEvent(this, binder, session, ticket, event, e, g, c, reason);
    }

    private static long saturated(long value, int add) {
        return value > Long.MAX_VALUE - add ? Long.MAX_VALUE : value + add;
    }

    private static void onMain() {
        if (Looper.myLooper() != Looper.getMainLooper()) {
            throw new IllegalStateException("LumenClient must run on the main looper");
        }
    }
}
