package com.shamelessabyss.demiurge;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.DialogInterface;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.util.AtomicFile;
import android.util.Log;
import android.view.GestureDetector;
import android.view.MotionEvent;
import android.view.ScaleGestureDetector;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileNotFoundException;
import java.io.FileOutputStream;
import java.io.IOException;

/** Optional fresh realm. Android manages the surface and input; Rust owns the world. */
public final class ApotheosisActivity extends Activity implements SurfaceHolder.Callback {
    private static final String TAG = "DEMIURGE-REALM";
    private static final int MAX_SAVE_BYTES = 8 * 1024 * 1024;
    private static final long STEP_INTERVAL_MS = 250L;
    private static final long RETRY_INTERVAL_MS = 100L;
    private static final long RENDER_TIMEOUT_MS = 3000L;
    private static final int[] BRUSHES = {1, 3, 5, 9, 15};
    private static final int[] POWER_IDS = {2, 3, 4, 5, 6, 7, 8, 9, 12, 13, 14, 15, 16, 18,
            22, 23, 27, 28, 29, 32, 33, 38, 40, 41, 42, 43, 44, 46, 47};
    private static final String[] POWER_NAMES = {"Create island", "Form mountain", "Sculpt river",
            "Generate lake", "Paint grassland", "Paint forest", "Paint desert", "Paint snow",
            "Spawn herbivores", "Spawn predators", "Spawn aquatic life", "Spawn birds",
            "Spawn pollinators", "Heal inhabitants", "Rain", "Snowfall", "Freeze", "Wildfire",
            "Quench", "Meteor shower", "Volcanic eruption", "Arcane blast", "Celestial anomaly",
            "Aegis blessing", "Blight curse", "Summon colossus", "Transmute aether", "Astral eclipse",
            "Herald of dawn"};

    static { System.loadLibrary("demiurge"); }
    private static native long createRealm(long seed, int size, int archetype);
    private static native void destroyRealm(long host);
    private static native long realmSession(long host);
    private static native boolean attachRealm(long host, Surface surface, int width, int height);
    private static native void detachRealm(long host);
    private static native void pauseRealm(long host, boolean paused);
    private static native boolean drawRealm(long host);
    private static native long[] realmProof(long host);
    private static native boolean panRealm(long host, float dx, float dy);
    private static native boolean fitWorld(long host);
    private static native boolean zoomRealm(long host, float factor, float x, float y);
    private static native boolean castRealm(long host, float x, float y);
    static native boolean uploadRealmAtlas(long host, int slot, int w, int h, byte[] rgba);

    private final Handler ui = new Handler(Looper.getMainLooper());
    private AtomicFile worldFile;
    private SurfaceView surface;
    private SurfaceHolder holder;
    private TextView status;
    private Button powerButton, runButton, stepButton, saveButton, toolsButton;
    private long host, session;
    private long initialPresent, proofDeadline;
    private int width, height, brush = 5, powerIndex = 5;
    private boolean resumed, started, attached, proven, dirty, running, multiTouch, castReady;
    private boolean drawPosted;
    private final Runnable drawFrame = new Runnable() {
        @Override public void run() {
            drawPosted = false;
            dispatchFrame();
        }
    };

    private final Runnable tick = new Runnable() {
        @Override public void run() {
            if (!running || !ready()) return;
            if (ApotheosisBridge.stepSession(session)) {
                dirty = true;
                requestDraw();
                ui.postDelayed(this, STEP_INTERVAL_MS);
            } else {
                stopPlaying();
                message("The simulation stopped.");
            }
        }
    };

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        worldFile = new AtomicFile(new File(getFilesDir(), "apotheosis-active.dme5"));

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        WorldSafeArea.manage(getWindow(), root);

        LinearLayout heading = new LinearLayout(this);
        heading.setGravity(android.view.Gravity.CENTER_VERTICAL);
        Button back = new Button(this);
        back.setText("Pantheon");
        back.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { finish(); }
        });
        heading.addView(back);
        status = new TextView(this);
        status.setTextSize(15f);
        status.setTextColor(0xffeed6a1);
        status.setText("Apotheosis · Separate realm");
        heading.addView(status, new LinearLayout.LayoutParams(0, -2, 1f));
        Button worldView = new Button(this);
        worldView.setText("World");
        worldView.setContentDescription("Fit the entire world");
        worldView.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                if (ready() && fitWorld(host)) requestDraw();
            }
        });
        heading.addView(worldView);
        root.addView(heading);

        surface = new SurfaceView(this);
        surface.setContentDescription("Apotheosis Vulkan world. Drag to pan, pinch to zoom, tap to cast.");
        if (Build.VERSION.SDK_INT >= 34) {
            surface.setSurfaceLifecycle(SurfaceView.SURFACE_LIFECYCLE_FOLLOWS_ATTACHMENT);
        }
        surface.getHolder().addCallback(this);
        installGestures();
        root.addView(surface, new LinearLayout.LayoutParams(-1, 0, 1f));

        LinearLayout actions = new LinearLayout(this);
        powerButton = button(actions, "Powers", new Runnable() {
            @Override public void run() { showPowers(); }
        });
        runButton = button(actions, "Play", new Runnable() {
            @Override public void run() { togglePlaying(); }
        });
        stepButton = button(actions, "Step", new Runnable() {
            @Override public void run() {
                if (ready() && !running && ApotheosisBridge.stepSession(session)) {
                    dirty = true;
                    requestDraw();
                }
            }
        });
        toolsButton = button(actions, "Brush", new Runnable() {
            @Override public void run() { showBrushes(); }
        });
        saveButton = button(actions, "Save", new Runnable() {
            @Override public void run() {
                if (saveWorld()) message("Apotheosis realm saved.");
            }
        });
        root.addView(actions);
        updateControls();
        setContentView(root);
        root.requestApplyInsets();

        try {
            byte[] payload = readWorld();
            if (payload == null) {
                SovereignMenus.showCosmogenesisDialog(this,
                        new SovereignMenus.OnCreateWorld() {
                            @Override public void create(long seed, int size, int archetype) {
                                openRealm(seed, size, archetype, null);
                            }
                        });
            } else {
                // The validated DME5 header replaces the placeholder seed and settings.
                openRealm(0L, 0, 0, payload);
            }
        } catch (IOException e) {
            Log.w(TAG, "Separate realm checkpoint could not be read", e);
            status.setText("Apotheosis save unavailable · Pantheon unchanged");
        }
    }

    private Button button(LinearLayout row, String label, Runnable action) {
        Button result = new Button(this);
        result.setText(label);
        result.setTextSize(12f);
        result.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View view) { action.run(); }
        });
        row.addView(result, new LinearLayout.LayoutParams(0, -2, 1f));
        return result;
    }

    private void openRealm(long seed, int size, int archetype, byte[] saved) {
        if (started || isFinishing() || isDestroyed()) return;
        host = createRealm(seed, size, archetype);
        session = host == 0L ? 0L : realmSession(host);
        if (session == 0L || (saved != null && !ApotheosisBridge.loadDme5(session, saved))) {
            failStart("Apotheosis world unavailable · Files unchanged");
            return;
        }
        if (AestheraAssetLoader.uploadPackagedForRealm(this, host) != 3) {
            failStart("Painterly atlases unavailable · Return to Pantheon");
            return;
        }
        if (!ApotheosisBridge.selectPower(session, POWER_IDS[powerIndex], brush, 1)) {
            failStart("Apotheosis power catalog unavailable");
            return;
        }
        dirty = saved == null;
        started = true;
        updateControls();
        connectIfReady();
    }

    private void failStart(String text) {
        status.setText(text);
        if (host != 0L) destroyRealm(host);
        host = 0L;
        session = 0L;
        updateControls();
    }

    private boolean ready() { return resumed && started && attached && proven; }

    private void updateControls() {
        final boolean enabled = ready();
        powerButton.setEnabled(enabled);
        toolsButton.setEnabled(enabled);
        runButton.setEnabled(enabled);
        runButton.setText(running ? "Pause" : "Play");
        stepButton.setEnabled(enabled && !running);
        saveButton.setEnabled(started);
        powerButton.setContentDescription("Powers. Selected: " + POWER_NAMES[powerIndex]);
        toolsButton.setContentDescription("Brush. Current: " + brush + " by " + brush);
    }

    private void stopPlaying() {
        running = false;
        ui.removeCallbacks(tick);
        updateControls();
    }

    private void togglePlaying() {
        if (running) { stopPlaying(); return; }
        if (!ready()) return;
        running = true;
        updateControls();
        ui.post(tick);
    }

    private void selectedPowerStatus() {
        status.setText(POWER_NAMES[powerIndex] + " · " + brush + "×" + brush);
        updateControls();
    }

    private void showPowers() {
        new AlertDialog.Builder(this).setTitle("God powers")
                .setSingleChoiceItems(POWER_NAMES, powerIndex, new DialogInterface.OnClickListener() {
                    @Override public void onClick(DialogInterface dialog, int which) {
                        if (ApotheosisBridge.selectPower(session, POWER_IDS[which], brush, 1)) {
                            powerIndex = which;
                            selectedPowerStatus();
                            requestDraw();
                        }
                        dialog.dismiss();
                    }
                }).setNegativeButton(android.R.string.cancel, null).show();
    }

    private void showBrushes() {
        String[] labels = {"1×1", "3×3", "5×5", "9×9", "15×15"};
        new AlertDialog.Builder(this).setTitle("Brush size").setItems(labels, new DialogInterface.OnClickListener() {
            @Override public void onClick(DialogInterface dialog, int which) {
                if (ApotheosisBridge.selectPower(session, POWER_IDS[powerIndex], BRUSHES[which], 1)) {
                    brush = BRUSHES[which];
                    selectedPowerStatus();
                    requestDraw();
                }
            }
        }).setNegativeButton(android.R.string.cancel, null).show();
    }

    private void installGestures() {
        ScaleGestureDetector scaling = new ScaleGestureDetector(this,
                new ScaleGestureDetector.SimpleOnScaleGestureListener() {
                    @Override public boolean onScale(ScaleGestureDetector detector) {
                        if (!ready()) return false;
                        if (zoomRealm(host, detector.getScaleFactor(),
                                detector.getFocusX() * sx(), detector.getFocusY() * sy())) requestDraw();
                        return true;
                    }
                });
        scaling.setQuickScaleEnabled(false);
        GestureDetector gestures = new GestureDetector(this, new GestureDetector.SimpleOnGestureListener() {
            @Override public boolean onDown(MotionEvent e) { return true; }
            @Override public boolean onScroll(MotionEvent start, MotionEvent end, float dx, float dy) {
                castReady = false;
                if (ready() && !multiTouch && panRealm(host, -dx * sx(), -dy * sy())) requestDraw();
                return true;
            }
            @Override public boolean onSingleTapUp(MotionEvent e) {
                if (ready() && castReady && !multiTouch && castRealm(host, e.getX() * sx(), e.getY() * sy())) {
                    dirty = true;
                    requestDraw();
                }
                return true;
            }
        });
        surface.setOnTouchListener(new View.OnTouchListener() {
            @Override public boolean onTouch(View v, MotionEvent e) {
                int action = e.getActionMasked();
                if (action == MotionEvent.ACTION_DOWN) {
                    multiTouch = false;
                    castReady = ready();
                }
                if (e.getPointerCount() > 1 && !multiTouch) {
                    multiTouch = true;
                    castReady = false;
                    MotionEvent cancel = MotionEvent.obtain(e);
                    cancel.setAction(MotionEvent.ACTION_CANCEL);
                    gestures.onTouchEvent(cancel);
                    cancel.recycle();
                }
                scaling.onTouchEvent(e);
                if (!multiTouch) gestures.onTouchEvent(e);
                if (action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_CANCEL) castReady = false;
                return true;
            }
        });
    }

    private float sx() { return (float) width / Math.max(1, surface.getWidth()); }
    private float sy() { return (float) height / Math.max(1, surface.getHeight()); }

    private void connectIfReady() {
        if (!resumed || !started || holder == null || width <= 0 || height <= 0
                || !holder.getSurface().isValid()) return;
        stopPlaying(); // a new surface needs fresh proof before time can run again
        if (!attachRealm(host, holder.getSurface(), width, height)) {
            attached = false;
            proven = false;
            status.setText("Vulkan could not attach to this surface");
            updateControls();
            return;
        }
        attached = true;
        proven = false;
        castReady = false;
        long[] prior = realmProof(host);
        initialPresent = prior == null ? 0L : prior[3];
        proofDeadline = SystemClock.uptimeMillis() + RENDER_TIMEOUT_MS;
        status.setText("Waiting for a fresh Vulkan frame…");
        updateControls();
        requestDraw();
    }

    private void requestDraw() {
        if (!resumed || !attached || drawPosted) return;
        drawPosted = true;
        // Do not rebuild the complete Rust packet faster than the display callback during pan.
        ui.postDelayed(drawFrame, 16L);
    }

    private void dispatchFrame() {
        if (!resumed || !attached) return;
        final long[] result = realmProof(host);
        if (result != null && result[0] != 0 && result[3] > initialPresent) {
            if (!proven) {
                proven = true;
                selectedPowerStatus();
                Log.i(TAG, "DMR3 Vulkan present accepted from Apotheosis Activity: epoch=" + result[1]
                        + " generation=" + result[2] + " count=" + result[3]);
            }
        } else if (proven) {
            proven = false;
            castReady = false;
            stopPlaying();
            proofDeadline = SystemClock.uptimeMillis() + RENDER_TIMEOUT_MS;
            status.setText("Waiting for Vulkan after surface change…");
        }
        if (!drawRealm(host)) {
            proven = false;
            stopPlaying();
            status.setText("Apotheosis frame rejected · Return to Pantheon");
            return;
        }
        if (!proven) {
            if (SystemClock.uptimeMillis() < proofDeadline) {
                drawPosted = true;
                ui.postDelayed(drawFrame, RETRY_INTERVAL_MS);
            } else {
                status.setText("No fresh Vulkan frame · Return to Pantheon");
            }
        }
    }

    @Override public void surfaceCreated(SurfaceHolder h) { holder = h; }
    @Override public void surfaceChanged(SurfaceHolder h, int format, int w, int heightPx) {
        holder = h;
        width = w;
        height = heightPx;
        connectIfReady();
    }
    @Override public void surfaceDestroyed(SurfaceHolder h) {
        stopPlaying();
        ui.removeCallbacks(drawFrame);
        drawPosted = false;
        castReady = false;
        attached = proven = false;
        holder = null;
        width = height = 0;
        if (host != 0L) detachRealm(host);
        updateControls();
    }
    @Override protected void onResume() {
        super.onResume();
        resumed = true;
        if (host != 0L) pauseRealm(host, false);
        connectIfReady();
    }
    @Override protected void onPause() {
        resumed = false;
        stopPlaying();
        ui.removeCallbacks(drawFrame);
        drawPosted = false;
        castReady = false;
        proven = false;
        if (host != 0L) pauseRealm(host, true);
        if (started && dirty) saveWorld();
        super.onPause();
    }
    @Override protected void onDestroy() {
        ui.removeCallbacksAndMessages(null);
        surface.getHolder().removeCallback(this);
        if (host != 0L) {
            detachRealm(host);
            destroyRealm(host);
        }
        host = session = 0L;
        super.onDestroy();
    }

    private byte[] readWorld() throws IOException {
        try (FileInputStream input = worldFile.openRead()) {
            final byte[] block = new byte[8192];
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            for (int size; (size = input.read(block)) != -1; ) {
                if (size > MAX_SAVE_BYTES - bytes.size()) throw new IOException("Oversize DME5");
                bytes.write(block, 0, size);
            }
            if (bytes.size() == 0) throw new IOException("Empty DME5");
            return bytes.toByteArray();
        } catch (FileNotFoundException missing) {
            if (worldFile.getBaseFile().exists()
                    || new File(worldFile.getBaseFile().getPath() + ".bak").exists()) throw missing;
            return null;
        }
    }

    private boolean saveWorld() {
        if (!started || session == 0L) return false;
        byte[] snapshot = ApotheosisBridge.saveDme5(session);
        if (snapshot == null || snapshot.length < 4 || snapshot.length > MAX_SAVE_BYTES
                || snapshot[0] != 'D' || snapshot[1] != 'M' || snapshot[2] != 'E' || snapshot[3] != '5') {
            message("Apotheosis save rejected. The previous file was not changed.");
            return false;
        }
        FileOutputStream output = null;
        try {
            output = worldFile.startWrite();
            output.write(snapshot);
            worldFile.finishWrite(output);
            output = null;
            // AtomicFile may log a failed rename without throwing. Do not
            // acknowledge success unless the exact checkpoint can be reopened.
            if (!verifySavedBytes(snapshot)) throw new IOException("Could not verify written DME5");
            dirty = false;
            return true;
        } catch (IOException failure) {
            if (output != null) worldFile.failWrite(output);
            Log.w(TAG, "Could not save separate Apotheosis file", failure);
            message("The Apotheosis realm could not be saved.");
            return false;
        }
    }

    private boolean verifySavedBytes(byte[] expected) throws IOException {
        try (FileInputStream input = worldFile.openRead()) {
            byte[] block = new byte[8192];
            for (int cursor = 0; cursor < expected.length; ) {
                int n = input.read(block, 0, Math.min(block.length, expected.length - cursor));
                if (n <= 0) return false;
                for (int i = 0; i < n; i++) {
                    if (block[i] != expected[cursor + i]) return false;
                }
                cursor += n;
            }
            return input.read() == -1;
        }
    }

    private void message(String text) { Toast.makeText(this, text, Toast.LENGTH_SHORT).show(); }
}
