package com.shamelessabyss.demiurge;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.ActivityNotFoundException;
import android.content.Context;
import android.content.DialogInterface;
import android.content.Intent;
import android.net.Uri;
import android.graphics.Rect;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.util.Log;
import android.view.Choreographer;
import android.view.GestureDetector;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.ScaleGestureDetector;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;
import android.widget.Button;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;

import java.io.IOException;
import java.io.OutputStream;
import java.util.Arrays;
import java.util.List;
import java.util.concurrent.atomic.AtomicBoolean;

import org.json.JSONException;
import org.json.JSONObject;

/** UI-thread host only. EIDOLITH owns the Vulkan worker; Rust owns the camera. */
public final class DemiurgeActivity extends Activity implements SurfaceHolder.Callback {
    private static final String TAG = "DEMIURGE";
    private static final String WORLD_DESCRIPTION =
            "DEMIURGE world surface. Bottom toolbar: Pan, Water, Forest, Lava, Step, Grazer, Prowler, Time, Rain, Ignite, Camp, Backup, Drain, Meteor, Quench. Paint radius appears with Water, Forest or Lava. Rain and Drain have a separate shared radius.";
    private static final int REQUEST_BACKUP = 1009;
    private static final int REQUEST_INSPECT_BACKUP = 1010;
    private static final String INSPECT_PICKER_OPEN = "demiurge.inspect_picker_open";
    private static final AtomicBoolean BACKUP_READING = new AtomicBoolean(false);
    private static final String BACKUP_SNAPSHOT = "demiurge.pending_backup";
    private static final AtomicBoolean BACKUP_WRITING = new AtomicBoolean(false);
    private static final int RETRY_DELAY_MS = 125;
    private static final int REQUEST_TIMEOUT_MS = 2500;
    private static final int SIMULATION_POLL_MS = 25;
    private static final long LAB_SAVE_INTERVAL_MS = 2000;
    private static final int LIFECYCLE_TRACE_LIMIT = 32;
    private static final String RECOVERY_MESSAGE =
            "DEMIURGE could not safely resume graphics.\n\n"
            + "Open Android Settings → Apps → DEMIURGE → Force stop, then reopen the game. "
            + "Do not clear app storage. Saved terrain is not reset by a force stop.";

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
    // 1 saved terrain edit, 2 tool or inspector selection, 3 persistent lab change; not render evidence.
    private static native int tapWorld(long host, float physicalX, float physicalY);
    private static native int pumpSimulation(long host, long nowNanos);
    private static native void resetSimulationElapsed(long host);
    private static native int simulationRate(long host);
    private static native byte[] snapshotEdits(long host);
    private static native boolean restoreEdits(long host, byte[] payload);
    private static native String inspectBackup(byte[] payload);
    private static native byte[] detachedSeedWorld(long seedBits);
    private static native int biomeBrush(long host, boolean isolated, int request);
    private static native int biomeBrushShape(long host, boolean isolated, int request);
    private static native int visualSettings(long host, boolean isolated, int action);
    private static native String settlementList(long host, boolean isolated);
    private static native boolean focusSettlement(long host, boolean isolated, long id);
    private static native boolean centerLab(long host, boolean isolated, boolean apply);
    private static native int selectClockRate(long host, boolean isolated, int request);
    private static native long prepareWorldRestore(byte[] payload);
    // Consumes a prepared native object exactly once; a null host discards it.
    private static native boolean finishWorldRestore(long host, boolean isolated, long prepared);
    private static native long[] proof(long host);
    private static native String backendStatus(long host);

    private SurfaceView view;
    private boolean isolated;
    private IsolatedScene isolatedScene;
    private TextView recoveryStatus;
    private boolean retirementBlocked;
    // UI-looper only; retain a compact history even when the timeout log is the
    // only Android evidence. Never record coordinates, filenames, or user data.
    private final String[] surfaceTrace = new String[LIFECYCLE_TRACE_LIMIT];
    private final long traceOriginMs = SystemClock.uptimeMillis();
    private int surfaceTraceNext;
    private int surfaceTraceCount;
    private long surfaceTraceSequence;
    private String lastSurfaceEvent;
    private Choreographer choreographer;
    private long host;
    private final Handler simulationHandler = new Handler(Looper.getMainLooper());
    private boolean simulationPosted;
    private boolean simulationDirty;
    private boolean simulationDrawPending;
    private boolean worldTouchActive;
    private AlertDialog catalogDialog;
    private AlertDialog compactWorldActionsDialog;
    private int measuredFileRowHeight;
    private boolean catalogBusy;
    private static final WorldCatalog.Validate CATALOG_VALIDATE = new WorldCatalog.Validate() {
        @Override public boolean valid(byte[] payload) { return inspectBackup(payload) != null; }
    };

    private int simulationSpeed;
    private final Runnable simulationPump = new Runnable() {
        @Override
        public void run() { onSimulationPump(); }
    };
    private TerrainStore terrainStore;
    private long saveSession;
    private boolean terrainReady;
    private boolean autosaveEnabled;
    private boolean saveDirty;
    private byte[] pendingBackup;
    private boolean inspectPickerOpen;
    private long preparedRestore;
    private long lastSaveQueuedMs;
    private String saveWarning;
    private String rendererDescription = WORLD_DESCRIPTION;
    private final WorldInteractionEvidence worldEvidence = new WorldInteractionEvidence();
    private final FirstLabHelp firstLabHelp = new FirstLabHelp();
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
    private boolean viewChangeDrawQueued;
    private boolean tapSceneReady;
    private boolean blockedTouchStream;
    private final WorldGestureGate worldGesture = new WorldGestureGate();
    private boolean touchBeganReady;
    private boolean touchPanned;
    private long baselinePresent;
    private long retryAtMs;
    private long deadlineMs;
    private long reportedEpoch = -1;
    private long reportedGeneration = -1;
    private final TerrainStore.LoadListener terrainLoadListener = new TerrainStore.LoadListener() {
        @Override
        public void onLoaded(long session, TerrainStore.ReadResult result) {
            finishTerrainLoad(session, result);
        }
    };
    private final TerrainStore.WriteErrorListener terrainWriteError =
            new TerrainStore.WriteErrorListener() {
                @Override
                public void onWriteError(long session) {
                    if (host != 0 && session == saveSession) {
                        disableAutosave("World could not be saved. Autosave is off for this session.");
                    }
                }
            };
    private final Choreographer.FrameCallback frameCallback = new Choreographer.FrameCallback() {
        @Override
        public void doFrame(long frameTimeNanos) {
            onFrame();
        }
    };

    @Override
    public void onCreate(Bundle savedState) {
        super.onCreate(savedState);
        if (savedState != null) {
            byte[] pending = savedState.getByteArray(BACKUP_SNAPSHOT);
            if (WorldBackup.isSnapshot(pending)) pendingBackup = pending;
            inspectPickerOpen = savedState.getBoolean(INSPECT_PICKER_OPEN);
        }
        choreographer = Choreographer.getInstance();
        // SurfaceControlViewHost is supported from API 30. Older Android
        // keeps the existing in-process Vulkan renderer, never a substitute.
        isolated = Build.VERSION.SDK_INT >= 30;
        view = new SurfaceView(this);
        if (Build.VERSION.SDK_INT >= 34) {
            // Keep the same Android surface through visibility-only Home/return.
            view.setSurfaceLifecycle(SurfaceView.SURFACE_LIFECYCLE_FOLLOWS_ATTACHMENT);
        }
        describeRenderer(WORLD_DESCRIPTION);
        if (isolated) {
            isolatedScene = new IsolatedScene(this, view, new IsolatedScene.Observer() {
                @Override public void armed(long epoch, long base) {
                    if (!foreground()) return;
                    attachedWidth = width;
                    attachedHeight = height;
                    attached = true;
                    traceSurface("isolated armed epoch=" + epoch + " baseline=" + base);
                    requestDraw();
                }
                @Override public void presented(long epoch, long generation, long count) {
                    if (!drawable() || !proofPending || submitNeeded) return;
                    proofPending = false;
                    simulationDrawPending = false;
                    tapSceneReady = true;
                    worldEvidence.onPresent(width, height);
                    describeRenderer(WORLD_DESCRIPTION + " Isolated EIDOLITH Vulkan present accepted.");
                    if (reportedEpoch != epoch || reportedGeneration != generation) {
                        traceSurface("isolated present epoch=" + epoch + " gen=" + generation);
                        reportedEpoch = epoch;
                        reportedGeneration = generation;
                        Log.i(TAG, "Isolated EIDOLITH Vulkan present accepted: epoch=" + epoch
                                + " generation=" + generation + " count=" + count
                                + " (not panel timing or pixel proof)");
                    }
                    if (viewChangeDrawQueued) {
                        viewChangeDrawQueued = false;
                        requestDraw();
                        return;
                    }
                    scheduleSimulationPump();
                }
                @Override public void blocked() {
                    cancelFrames();
                    attached = false;
                    attachedWidth = attachedHeight = 0;
                    reportedEpoch = reportedGeneration = -1;
                }
                @Override public void failed(String reason) {
                    flushWorldSave();
                    retirementBlocked = true;
                    describeRenderer("DEMIURGE: experimental graphics restart required");
                    recoveryStatus.setVisibility(View.VISIBLE);
                    traceSurface("isolated stopped");
                    Log.w(TAG, "Isolated renderer stopped: " + reason + "; " + surfaceTraceSummary());
                }
            });
        }
        host = isolated ? IsolatedNative.createWorld() : create();
        if (host == 0) {
            describeRenderer("DEMIURGE: native renderer unavailable");
            Log.e(TAG, "Native host creation failed; no renderer fallback");
        } else {
            describeRenderer("DEMIURGE: checking for saved world");
            terrainStore = TerrainStore.get(this);
            saveSession = terrainStore.load(terrainLoadListener);
        }

        ScaleGestureDetector scale = new ScaleGestureDetector(this,
                new ScaleGestureDetector.SimpleOnScaleGestureListener() {
                    @Override
                    public boolean onScale(ScaleGestureDetector detector) {
                        if (!worldGesture.acceptsGeometry() || preparedRestore != 0 || !drawable() || (isolated && !tapSceneReady)) return false;
                        float x = detector.getFocusX() * surfaceScaleX();
                        float y = detector.getFocusY() * surfaceScaleY();
                        if (isolated) IsolatedNative.worldZoom(host, detector.getScaleFactor(), x, y, width, height);
                        else zoom(host, detector.getScaleFactor(), x, y);
                        requestDraw();
                        return true;
                    }
                });
        scale.setQuickScaleEnabled(false);
        scale.setStylusScaleEnabled(false);
        GestureDetector scroll = new GestureDetector(this,
                new GestureDetector.SimpleOnGestureListener() {
                    @Override
                    public boolean onDown(MotionEvent event) {
                        return true;
                    }

                    @Override
                    public boolean onScroll(MotionEvent start, MotionEvent current,
                                            float distanceX, float distanceY) {
                        touchPanned = true;
                        if (!worldGesture.acceptsGeometry() || preparedRestore != 0 || !drawable() || (isolated && !tapSceneReady) || blockedTouchStream || scale.isInProgress()
                                || current.getPointerCount() != 1) {
                            return false;
                        }
                        float dx = -distanceX * surfaceScaleX(), dy = -distanceY * surfaceScaleY();
                        if (isolated) IsolatedNative.worldPan(host, dx, dy, width, height);
                        else pan(host, dx, dy);
                        requestDraw();
                        return true;
                    }

                    @Override
                    public boolean onSingleTapUp(MotionEvent event) {
                        if (preparedRestore != 0 || !drawable() || (proofPending && !simulationDrawPending) || !tapSceneReady || blockedTouchStream
                                || !worldGesture.acceptsGeometry() || !touchBeganReady || touchPanned || scale.isInProgress()
                                || terrainStore == null || !terrainStore.isCurrent(saveSession)
                                || event.getActionMasked() != MotionEvent.ACTION_UP
                                || event.getPointerCount() != 1) {
                            return false;
                        }
                        float x = event.getX() * surfaceScaleX(), y = event.getY() * surfaceScaleY();
                        int result = isolated ? IsolatedNative.worldTap(host, width, height, x, y)
                                : tapWorld(host, x, y);
                        worldEvidence.onTapReceipt(result);
                        if (result == -1) {
                            Toast.makeText(DemiurgeActivity.this,
                                    "Tap inside the amber experiment boundary to advance it.",
                                    Toast.LENGTH_SHORT).show();
                            return true;
                        }
                        if (result == -2) {
                            Toast.makeText(DemiurgeActivity.this,
                                    "Can't place wildlife here. Choose open, safe ground in the lab.",
                                    Toast.LENGTH_SHORT).show();
                            return true;
                        }
                        if (result == -3 || result == -4) {
                            if (result == -4) requestDraw(); // Clear any previous water receipt.
                            byte[] current = firstLabHelp.needsWorldKind(result)
                                    ? (isolated ? IsolatedNative.worldSnapshot(host) : snapshotEdits(host))
                                    : null;
                            String help = firstLabHelp.onRefusedTap(result, current);
                            if (help != null) {
                                new AlertDialog.Builder(DemiurgeActivity.this)
                                        .setTitle("Start a Surface Lab")
                                        .setMessage(help)
                                        .setPositiveButton(android.R.string.ok, null).show();
                            } else {
                                String warning = result == -3
                                        ? "Choose Step and tap the map to start a Surface Lab."
                                        : "Weather tools stay inside the active amber Lab boundary.";
                                Toast.makeText(DemiurgeActivity.this, warning, Toast.LENGTH_SHORT).show();
                            }
                            return true;
                        }
                        if (result == -5) {
                            Toast.makeText(DemiurgeActivity.this,
                                    "Choose safe ground in the Lab (5+ tiles from other settlements); an empty camp needs two reachable meals.",
                                    Toast.LENGTH_SHORT).show();
                            return true;
                        }
                        if (result == -6 || result == -7) {
                            requestDraw(); // No tiles changed; clear the previous water receipt.
                            Toast.makeText(DemiurgeActivity.this, result == -6
                                    ? "No water to drain here."
                                    : "Step once before draining the lab's original water.",
                                    Toast.LENGTH_SHORT).show();
                            return true;
                        }
                        if (result == -13) {
                            Toast.makeText(DemiurgeActivity.this,
                                    "The whole biome brush must stay outside the amber Lab.",
                                    Toast.LENGTH_SHORT).show();
                            return true;
                        }
                        if (result == -8 || result == -9) {
                            if (result == -8) requestDraw();
                            Toast.makeText(DemiurgeActivity.this, result == -8
                                    ? "These tiles can't hold more rainwater."
                                    : "No new fire. Ignite needs dry fuel that isn't already burning.",
                                    Toast.LENGTH_SHORT).show();
                            return true;
                        }
                        if (result == -14) {
                            requestDraw(); // Remove the prior Quench receipt, as with rejected Rain.
                            Toast.makeText(DemiurgeActivity.this, "No fire in this Quench area.", Toast.LENGTH_SHORT).show();
                            return true;
                        }
                        if (result == 7) {
                            Toast.makeText(DemiurgeActivity.this,
                                    "Quench selected. Tap inside the Lab to put out nearby flames. Fire can spread back.",
                                    Toast.LENGTH_LONG).show();
                        }
                        if (result == -10 || result == -11) {
                            Toast.makeText(DemiurgeActivity.this, result == -10
                                    ? "Aim Meteor inside the active Surface Lab."
                                    : "No new impact: lava is full and no nearby fuel ignited.",
                                    Toast.LENGTH_SHORT).show();
                            return true;
                        }
                        if (result == 6) {
                            Toast.makeText(DemiurgeActivity.this,
                                    "Meteor struck. Use Step to advance lava and fire.",
                                    Toast.LENGTH_SHORT).show();
                        }
                        if (result == 5) {
                            if (WorldBackupInspector.needsCompactWorldActions(measuredFileRowHeight)) {
                                openCompactWorldActions();
                            } else {
                                chooseBackupDestination();
                            }
                            return true;
                        }
                        if (result == 4) {
                            updateSimulationSpeed(isolated ? IsolatedNative.worldRate(host) : simulationRate(host));
                            if (simulationSpeed == 0) flushWorldSave();
                        }
                        if (result == 1 || result == 3 || result == 6) {
                            saveDirty = true;
                            flushWorldSave();
                        }
                        if (result > 0) requestDraw();
                        return result > 0;
                    }
                });
        view.setOnTouchListener(new View.OnTouchListener() {
            @Override
            public boolean onTouch(View v, MotionEvent event) {
                int action = event.getActionMasked();
                if (action == MotionEvent.ACTION_DOWN) {
                    worldTouchActive = true;
                    stopSimulationPump();
                    blockedTouchStream = false;
                    touchBeganReady = preparedRestore == 0 && drawable() && (!proofPending || simulationDrawPending) && tapSceneReady;
                    worldGesture.begin(touchBeganReady);
                    touchPanned = false;
                }
                if (!blockedTouchStream && (event.getPointerCount() != 1
                        || action == MotionEvent.ACTION_CANCEL)) {
                    // End the single-pointer detector's stream before scaling. A
                    // remaining finger cannot place a brush after lifting the other.
                    blockedTouchStream = true;
                    MotionEvent cancel = MotionEvent.obtain(event);
                    cancel.setAction(MotionEvent.ACTION_CANCEL);
                    scroll.onTouchEvent(cancel);
                    cancel.recycle();
                }
                scale.onTouchEvent(event);
                if (!blockedTouchStream) scroll.onTouchEvent(event);
                if (action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_CANCEL) {
                    invalidateWorldGesture();
                    scheduleSimulationPump();
                }
                return true;
            }
        });
        view.getHolder().addCallback(this);
        FrameLayout content = new FrameLayout(this);
        WorldSafeArea.manage(getWindow(), content);
        // Keep platform file controls in their own row, never over the
        // camp inspector, Vulkan surface or gesture coordinates.
        final FrameLayout fileControls = new FrameLayout(this);
        fileControls.setBackgroundColor(0xff171c23);
        LinearLayout column = new LinearLayout(this) {
            @Override protected void onMeasure(int widthSpec, int heightSpec) {
                int fileRow = WorldBackupInspector.fileRowHeightPx(
                        MeasureSpec.getSize(widthSpec), MeasureSpec.getSize(heightSpec),
                        getResources().getDisplayMetrics().density);
                measuredFileRowHeight = fileRow;
                fileControls.getLayoutParams().height = fileRow;
                fileControls.setVisibility(fileRow > 0 ? View.VISIBLE : View.GONE);
                super.onMeasure(widthSpec, heightSpec);
            }
        };
        column.setOrientation(LinearLayout.VERTICAL);
        content.addView(column, new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT));
        column.addView(fileControls, new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, 0));
        Button inspect = new Button(this);
        inspect.setText("Inspect backup");
        inspect.setContentDescription("Inspect a world backup without replacing the current world");
        inspect.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View ignored) { chooseBackupToInspect(); }
        });
        LinearLayout fileButtons = new LinearLayout(this);
        fileButtons.setGravity(Gravity.END);
        fileControls.addView(fileButtons, new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT));
        Button worlds = new Button(this);
        worlds.setText("World copies");
        worlds.setContentDescription("Save and inspect named world copies");
        worlds.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View ignored) { openWorldCatalog(); }
        });
        Button realm = new Button(this);
        realm.setText("Living Kingdoms");
        realm.setContentDescription("Open a new painterly Living Kingdoms realm");
        realm.setOnClickListener(new android.view.View.OnClickListener() {
            @Override public void onClick(android.view.View ignored) {
                chooseLivingKingdomsMode();
            }
        });
        fileButtons.addView(realm, new LinearLayout.LayoutParams(0, -1, 1f));
        fileButtons.addView(worlds, new LinearLayout.LayoutParams(0, -1, 1f));
        fileButtons.addView(inspect, new LinearLayout.LayoutParams(0, -1, 1f));
        column.addView(view, new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f));
        // Platform recovery notice only; no gameplay is rendered here.
        recoveryStatus = new TextView(this);
        recoveryStatus.setGravity(Gravity.CENTER);
        recoveryStatus.setTextSize(18);
        recoveryStatus.setTextColor(0xfff6f2e8);
        recoveryStatus.setBackgroundColor(0xff171c23);
        int inset = (int) (32 * getResources().getDisplayMetrics().density + .5f);
        recoveryStatus.setPadding(inset, inset, inset, inset);
        recoveryStatus.setText(RECOVERY_MESSAGE);
        recoveryStatus.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_ASSERTIVE);
        recoveryStatus.setVisibility(View.GONE);
        content.addView(recoveryStatus, new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT));
        traceSurface("create");
        setContentView(content);
        content.requestApplyInsets();
    }

    private void describeRenderer(String description) {
        rendererDescription = description;
        String speed = simulationSpeed == 0 ? "paused" : simulationSpeed + "x";
        view.setContentDescription(description + " Simulation " + speed + "."
                + (saveWarning == null ? "" : " " + saveWarning));
    }

    private void disableAutosave(String warning) {
        autosaveEnabled = false;
        if (saveWarning != null) return;
        saveWarning = warning;
        describeRenderer(rendererDescription);
        Log.w(TAG, warning);
        Toast.makeText(this, warning, Toast.LENGTH_LONG).show();
    }

    private void finishTerrainLoad(long session, TerrainStore.ReadResult result) {
        if (host == 0 || terrainReady || session != saveSession) return;
        switch (result.state) {
            case MISSING:
                autosaveEnabled = true;
                Log.i(TAG, "No terrain save found; starting a new world");
                break;
            case LOADED:
                if (isolated ? IsolatedNative.worldRestore(host, result.bytes) : restoreEdits(host, result.bytes)) {
                    autosaveEnabled = true;
                    Log.i(TAG, result.bytes.length >= 4 && result.bytes[3] == '2'
                            ? "Terrain and Surface Lab restored (paused)" : "Terrain edits restored");
                } else {
                    disableAutosave("Terrain save did not validate. Its file is preserved; autosave is off.");
                }
                break;
            case CORRUPT:
                disableAutosave("Terrain save is corrupt. Its file is preserved; autosave is off.");
                break;
            case UNREADABLE:
                disableAutosave("Terrain save is unreadable. Its file is preserved; autosave is off.");
                break;
        }
        if (result.writeBlocked) {
            disableAutosave("An earlier save failed. To protect any readable checkpoint, "
                    + "autosave is off until a full app restart.");
        }
        terrainReady = true;
        lastSaveQueuedMs = SystemClock.uptimeMillis();
        describeRenderer(WORLD_DESCRIPTION);
        updateActivityGate();
    }

    // Native capture runs on the host looper; TerrainStore owns disk serialization.
    // A queued write is not a durability acknowledgement.
    private boolean canShowWorldCatalog() {
        return terrainStore != null && host != 0 && terrainReady && preparedRestore == 0
                && terrainStore.isCurrent(saveSession) && !isFinishing() && !isDestroyed();
    }

    private boolean catalogOccupied() {
        return catalogBusy || (catalogDialog != null && catalogDialog.isShowing());
    }

    private void openWorldCatalog() {
        if (catalogOccupied()) return;
        if (!canShowWorldCatalog()) {
            Toast.makeText(this, "World copies are unavailable while the world is loading or restoring.",
                    Toast.LENGTH_SHORT).show();
            return;
        }
        AlertDialog loading = new AlertDialog.Builder(this).setTitle("World copies")
                .setMessage("Checking your saved copies…")
                .setNegativeButton(android.R.string.cancel, null).show();
        catalogDialog = loading;
        catalogBusy = true;
        if (!terrainStore.listNamedWorlds(saveSession, CATALOG_VALIDATE,
                new TerrainStore.CatalogListener<List<WorldCatalog.Entry>>() {
            @Override public void onResult(long session, WorldCatalog.Result<List<WorldCatalog.Entry>> result) {
                catalogBusy = false;
                if (!consumeCatalogDialog(loading)) return;
                if (result.status == WorldCatalog.Status.OK) showWorldCopies(result.value);
                else showCatalogNotice(catalogStatus(result.status));
            }
        })) finishRejectedCatalogRequest(loading);
    }

    private void showWorldCopies(final List<WorldCatalog.Entry> copies) {
        if (!canShowWorldCatalog()) return;
        AlertDialog.Builder builder = new AlertDialog.Builder(this).setTitle("World copies (" + copies.size()
                + "/" + WorldCatalog.MAX_WORLDS + ")").setNegativeButton("Close", null)
                .setNeutralButton("Recovery…", new DialogInterface.OnClickListener() {
                    @Override public void onClick(DialogInterface dialog, int which) {
                        if (catalogDialog != dialog || !canShowWorldCatalog()) return;
                        catalogDialog = null;
                        inspectPreviousWorld();
                    }
                });
        String[] names = new String[copies.size()];
        for (int i = 0; i < names.length; i++) names[i] = copies.get(i).label;
        builder.setItems(WorldBackupInspector.worldListLabels(names), new DialogInterface.OnClickListener() {
            @Override public void onClick(DialogInterface dialog, int which) {
                if (catalogDialog != dialog || !canShowWorldCatalog()) return;
                catalogDialog = null;
                if (which == WorldBackupInspector.ACTIVE_WORLD_ROW) {
                    showActiveWorldInfo();
                } else if (WorldBackupInspector.isSeedWorldRow(which, copies.size())) {
                    nameSeededWorldCopy();
                } else {
                    int copy = WorldBackupInspector.namedCopyIndex(which, copies.size());
                    if (copy >= 0) inspectWorldCopy(copies.get(copy));
                }
            }
        });
        if (copies.size() < WorldCatalog.MAX_WORLDS) {
            builder.setPositiveButton("Save a copy…", new DialogInterface.OnClickListener() {
                @Override public void onClick(DialogInterface dialog, int which) { nameWorldCopy(); }
            });
        }
        catalogDialog = builder.show();
    }

    private void showActiveWorldInfo() {
        if (!canShowWorldCatalog()) return;
        // Snapshot and describe synchronously on the owning UI looper. This
        // reads the current terrain and experiment, never any copy or file.
        byte[] live = isolated ? IsolatedNative.worldSnapshot(host) : snapshotEdits(host);
        WorldBackupInspector.Inspection info = WorldBackupInspector.checkPayload(
                live, new WorldBackupInspector.Describe() {
                    @Override public String describe(byte[] payload) { return inspectBackup(payload); }
                });
        catalogDialog = new AlertDialog.Builder(this).setTitle("Active world · Info")
                .setMessage(WorldBackupInspector.activeWorldMessage(info)
                        + "\n\n" + worldEvidence.summary(width, height))
                .setNeutralButton("Controls", new DialogInterface.OnClickListener() {
                    @Override public void onClick(DialogInterface dialog, int which) {
                        if (catalogDialog != dialog || !canShowWorldCatalog()) return;
                        showWorldControls();
                    }
                })
                .setPositiveButton("Biome brush", new DialogInterface.OnClickListener() {
                    @Override public void onClick(DialogInterface dialog, int which) {
                        if (catalogDialog == dialog && canShowWorldCatalog()) openBiomeBrush();
                    }
                }).setNegativeButton("Close", null).show();
    }

    private void showWorldControls() {
        final long owner = host;
        final long session = saveSession;
        final boolean hasLab = centerLab(owner, isolated, false);
        final String[] labels = hasLab
                ? new String[] {"Find a settlement", "Visual settings", "Lab speed", "Center Lab", "Controls guide"}
                : new String[] {"Find a settlement", "Visual settings", "Lab speed", "Controls guide"};
        catalogDialog = new AlertDialog.Builder(this).setTitle("World controls")
                .setItems(labels, new DialogInterface.OnClickListener() {
                    @Override public void onClick(DialogInterface dialog, int which) {
                        if (catalogDialog != dialog || !canShowWorldCatalog()
                                || host != owner || saveSession != session) return;
                        if (which == 0) openSettlementFinder();
                        else if (which == 1) openVisualSettings();
                        else if (which == 2) openLabSpeed();
                        else if (hasLab && which == 3) {
                            if (centerLab(owner, isolated, true)) finishViewChange(dialog);
                        } else {
                            catalogDialog = new AlertDialog.Builder(DemiurgeActivity.this)
                                    .setTitle("Controls guide")
                                    .setMessage(WorldBackupInspector.editorControlsGuide())
                                    .setPositiveButton("Close", null).show();
                        }
                    }
                }).setNegativeButton("Close", null).show();
    }

    private void openSettlementFinder() {
        final long owner = host;
        final long session = saveSession;
        final String current = settlementList(owner, isolated);
        if (current == null || current.isEmpty()) {
            catalogDialog = new AlertDialog.Builder(this).setTitle("Find a settlement")
                    .setMessage("No camps or settlements to inspect in this world.")
                    .setPositiveButton("Close", null).show();
            return;
        }
        final String[] labels = current.split("\n");
        final long[] ids = new long[labels.length];
        for (int i = 0; i < labels.length; i++) {
            int sep = labels[i].indexOf('\t');
            if (sep < 1) return;
            try { ids[i] = Long.parseLong(labels[i].substring(0, sep)); }
            catch (NumberFormatException invalid) { return; }
            labels[i] = labels[i].substring(sep + 1);
        }
        catalogDialog = new AlertDialog.Builder(this).setTitle("Find a settlement")
                .setItems(labels, new DialogInterface.OnClickListener() {
                    @Override public void onClick(DialogInterface dialog, int which) {
                        if (catalogDialog != dialog || !canShowWorldCatalog()
                                || host != owner || saveSession != session
                                || which < 0 || which >= ids.length) return;
                        if (focusSettlement(owner, isolated, ids[which])) finishViewChange(dialog);
                    }
                }).setNegativeButton("Close", null).show();
    }

    private void openVisualSettings() {
        final long owner = host;
        final long session = saveSession;
        final int current = visualSettings(owner, isolated, -1);
        if (current < 0 || current > 7) return;
        final int selected = current & 3;
        final boolean dayNight = (current & 4) != 0;
        final String[] labels = {
            dayNight ? "Day / night: On (turn off)" : "Day / night: Off (turn on)",
            "Efficiency", "Balanced", "Performance", "Overdrive"
        };
        catalogDialog = new AlertDialog.Builder(this).setTitle("Visual settings")
                .setSingleChoiceItems(labels, selected + 1, new DialogInterface.OnClickListener() {
                    @Override public void onClick(DialogInterface dialog, int which) {
                        if (catalogDialog != dialog || !canShowWorldCatalog()
                                || host != owner || saveSession != session
                                || which < 0 || which >= labels.length) return;
                        int action = which == 0 ? (dayNight ? 4 : 5) : which - 1;
                        if (visualSettings(owner, isolated, action) >= 0) finishViewChange(dialog);
                    }
                }).setNegativeButton("Close", null).show();
    }

    private void finishViewChange(DialogInterface dialog) {
        catalogDialog = null;
        dialog.dismiss();
        // Don't replace an in-flight isolated proof. The next armed surface
        // also requests a fresh frame after dialog focus returns.
        if (isolated && proofPending && drawable()) viewChangeDrawQueued = true;
        else requestDraw();
    }

    private void openLabSpeed() {
        final long owner = host;
        final long session = saveSession;
        final int[] rates = {0, 1, 2, 5, 10};
        final String[] labels = {"Paused", "1×", "2×", "5×", "10× (Fast)"};
        final int current = selectClockRate(owner, isolated, -1);
        if (current == -1) {
            catalogDialog = new AlertDialog.Builder(this).setTitle("Lab speed")
                    .setMessage("Select Step and tap the map to open a Surface Lab first.")
                    .setPositiveButton("Close", null).show();
            return;
        }
        int checked = -1;
        for (int i = 0; i < rates.length; i++) {
            if (rates[i] == current) { checked = i; break; }
        }
        if (checked < 0) return;
        catalogDialog = new AlertDialog.Builder(this).setTitle("Lab speed")
                .setSingleChoiceItems(labels, checked, new DialogInterface.OnClickListener() {
                    @Override public void onClick(DialogInterface dialog, int which) {
                        if (catalogDialog != dialog || owner != host || session != saveSession
                                || !canShowWorldCatalog() || which < 0 || which >= rates.length) return;
                        int applied = selectClockRate(owner, isolated, rates[which]);
                        if (applied != rates[which]) return;
                        updateSimulationSpeed(applied);
                        dialog.dismiss();
                        catalogDialog = null;
                        requestDraw();
                    }
                }).setNegativeButton(android.R.string.cancel, null).show();
    }

    private void nameSeededWorldCopy() {
        if (!canShowWorldCatalog() || catalogBusy) return;
        LinearLayout fields = new LinearLayout(this);
        fields.setOrientation(LinearLayout.VERTICAL);
        int pad = Math.round(20f * getResources().getDisplayMetrics().density);
        fields.setPadding(pad, 0, pad, 0);
        final EditText name = new EditText(this);
        name.setSingleLine();
        name.setHint("World copy name");
        name.setFilters(new android.text.InputFilter[] {
                new android.text.InputFilter.LengthFilter(WorldCatalog.MAX_LABEL_BYTES)
        });
        final EditText seed = new EditText(this);
        seed.setSingleLine();
        seed.setHint("World seed (0–18446744073709551615)");
        seed.setInputType(android.text.InputType.TYPE_CLASS_NUMBER);
        seed.setFilters(new android.text.InputFilter[] {
                new android.text.InputFilter.LengthFilter(20)
        });
        fields.addView(name);
        fields.addView(seed);
        android.widget.ScrollView scroll = new android.widget.ScrollView(this);
        scroll.addView(fields);
        final AlertDialog creating = new AlertDialog.Builder(this).setTitle("Create a seeded world copy")
                .setMessage("Generate a fresh terrain world without changing your active or Previous world. "
                        + "You can inspect and activate this copy later.")
                .setView(scroll).setNegativeButton(android.R.string.cancel, null)
                .setPositiveButton("Create copy", null).show();
        catalogDialog = creating;
        creating.getButton(DialogInterface.BUTTON_POSITIVE).setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View ignored) {
                if (catalogDialog != creating || !canShowWorldCatalog() || catalogBusy) return;
                String label = name.getText().toString();
                if (!WorldCatalog.validLabel(label)) {
                    name.setError("Use a name of 1–32 basic letters, digits, spaces, periods, hyphens or underscores.");
                    return;
                }
                Long parsed = WorldBackupInspector.parseWorldSeed(seed.getText().toString());
                if (parsed == null) {
                    seed.setError("Enter a whole number between 0 and 18446744073709551615.");
                    return;
                }
                byte[] detached = detachedSeedWorld(parsed.longValue());
                if (!WorldBackup.isSnapshot(detached)) {
                    seed.setError("The world could not be generated. No copy was saved.");
                    return;
                }
                catalogDialog = null;
                creating.dismiss();
                saveNamedSnapshot(label, detached, true);
            }
        });
    }

    private void openBiomeBrush() {
        int current = biomeBrush(host, isolated, -1);
        final int shape = biomeBrushShape(host, isolated, -1);
        if (shape != 0 && shape != 1) return;
        final String shapeLabel = shape == 1 ? "Square" : "Circle";
        final long owner = host;
        final long session = saveSession;
        catalogDialog = new AlertDialog.Builder(this).setTitle("Biome brush · " + shapeLabel)
                .setSingleChoiceItems(WorldBackupInspector.biomeBrushLabels(), Math.max(-1, current),
                        new DialogInterface.OnClickListener() {
                    @Override public void onClick(DialogInterface dialog, int which) {
                        if (catalogDialog != dialog || owner != host || session != saveSession
                                || !canShowWorldCatalog()) return;
                        if (biomeBrush(owner, isolated, which) != which) return;
                        catalogDialog = null;
                        dialog.dismiss();
                        requestDraw();
                        Toast.makeText(DemiurgeActivity.this,
                                WorldBackupInspector.biomeBrushLabels()[which]
                                        + " armed · " + shapeLabel + ". Paint outside the Lab. Pan disarms.",
                                Toast.LENGTH_SHORT).show();
                    }
                }).setNeutralButton("Shape", new DialogInterface.OnClickListener() {
                    @Override public void onClick(DialogInterface dialog, int which) {
                        if (catalogDialog != dialog || owner != host || session != saveSession
                                || !canShowWorldCatalog()) return;
                        openBiomeBrushShape(owner, session, shape);
                    }
                }).setNegativeButton(android.R.string.cancel, null).show();
    }

    private void openBiomeBrushShape(final long owner, final long session, int shape) {
        catalogDialog = new AlertDialog.Builder(this).setTitle("Biome brush shape")
                .setSingleChoiceItems(new String[] {"Circle (round edge)", "Square (includes corners)"},
                        shape, new DialogInterface.OnClickListener() {
                    @Override public void onClick(DialogInterface dialog, int which) {
                        if (catalogDialog != dialog || owner != host || session != saveSession
                                || !canShowWorldCatalog()) return;
                        if (biomeBrushShape(owner, isolated, which) != which) return;
                        dialog.dismiss();
                        openBiomeBrush();
                    }
                }).setNegativeButton(android.R.string.cancel, null).show();
    }

    private void nameWorldCopy() {
        if (!canShowWorldCatalog()) return;
        EditText name = new EditText(this);
        name.setSingleLine();
        name.setHint("World name");
        name.setFilters(new android.text.InputFilter[] {
                new android.text.InputFilter.LengthFilter(WorldCatalog.MAX_LABEL_BYTES)
        });
        catalogDialog = new AlertDialog.Builder(this).setTitle("Save a named copy")
                .setMessage("Start with a letter or number. A copy won't replace your active world.")
                .setView(name).setNegativeButton(android.R.string.cancel, null)
                .setPositiveButton("Save copy", new DialogInterface.OnClickListener() {
                    @Override public void onClick(DialogInterface dialog, int which) {
                        saveWorldCopy(name.getText().toString());
                    }
                }).show();
    }

    private void saveWorldCopy(String label) {
        if (!canShowWorldCatalog() || catalogBusy) return;
        byte[] snapshot = isolated ? IsolatedNative.worldSnapshot(host) : snapshotEdits(host);
        saveNamedSnapshot(label, snapshot, false);
    }

    private void saveNamedSnapshot(String label, byte[] snapshot, final boolean seeded) {
        if (!canShowWorldCatalog() || catalogBusy) return;
        if (!WorldBackup.isSnapshot(snapshot)) {
            showCatalogNotice("The current world could not be captured. No copy was saved.");
            return;
        }
        AlertDialog saving = new AlertDialog.Builder(this).setTitle("World copies")
                .setMessage("Saving the copy you requested…")
                .setPositiveButton("Hide", null).show();
        catalogDialog = saving;
        catalogBusy = true;
        if (!terrainStore.appendNamedWorld(saveSession, label, snapshot, CATALOG_VALIDATE,
                new TerrainStore.CatalogListener<WorldCatalog.Entry>() {
            @Override public void onResult(long session, WorldCatalog.Result<WorldCatalog.Entry> result) {
                catalogBusy = false;
                if (!consumeCatalogDialog(saving)) return;
                showCatalogNotice(result.status == WorldCatalog.Status.OK
                        ? (seeded ? "Created a fresh seeded copy named " : "Saved a copy named ")
                                + result.value.label + "." : catalogStatus(result.status));
            }
        })) finishRejectedCatalogRequest(saving);
    }

    private void inspectWorldCopy(WorldCatalog.Entry entry) {
        if (!canShowWorldCatalog() || catalogBusy) return;
        AlertDialog checking = new AlertDialog.Builder(this).setTitle("World copies")
                .setMessage("Inspecting " + entry.label + "…")
                .setNegativeButton(android.R.string.cancel, null).show();
        catalogDialog = checking;
        catalogBusy = true;
        if (!terrainStore.inspectNamedWorld(saveSession, entry.id, CATALOG_VALIDATE,
                new WorldBackupInspector.Describe() {
                    @Override public String describe(byte[] payload) { return inspectBackup(payload); }
                }, new TerrainStore.CatalogListener<WorldBackupInspector.Inspection>() {
            @Override public void onResult(long session, WorldCatalog.Result<WorldBackupInspector.Inspection> result) {
                catalogBusy = false;
                if (!consumeCatalogDialog(checking) || session != saveSession) return;
                if (result.status == WorldCatalog.Status.OK) showNamedWorldInspection(entry, result.value);
                else showCatalogNotice(catalogStatus(result.status));
            }
        })) finishRejectedCatalogRequest(checking);
    }

    private void showNamedWorldInspection(WorldCatalog.Entry entry, WorldBackupInspector.Inspection inspection) {
        if (!canShowWorldCatalog() || inspection == null || inspection.checkedPayload == null) return;
        final long inspectedSession = saveSession;
        final long inspectedHost = host;
        AlertDialog dialog = new AlertDialog.Builder(this)
                .setTitle(entry.label)
                .setMessage(inspection.summary + "\nYour current world was not changed.")
                .setNegativeButton("Close", null)
                .create();
        if (restoreAvailable()) {
            dialog.setButton(DialogInterface.BUTTON_POSITIVE, "Activate copy…", new DialogInterface.OnClickListener() {
                @Override public void onClick(DialogInterface clicked, int which) {
                    if (catalogDialog != clicked || inspectedSession != saveSession || inspectedHost != host) return;
                    confirmWorldRestore(inspection, entry.label);
                }
            });
        }
        catalogDialog = dialog;
        dialog.show();
    }

    private boolean consumeCatalogDialog(AlertDialog pending) {
        if (catalogDialog != pending || !pending.isShowing()) return false;
        catalogDialog = null;
        pending.dismiss();
        return canShowWorldCatalog();
    }

    private void finishRejectedCatalogRequest(AlertDialog pending) {
        catalogBusy = false;
        if (consumeCatalogDialog(pending)) showCatalogNotice("World copy storage is busy or unavailable.");
    }

    private void showCatalogNotice(String message) {
        if (!canShowWorldCatalog()) return;
        catalogDialog = new AlertDialog.Builder(this).setTitle("World copies")
                .setMessage(message + "\n\nYour current world was not changed.")
                .setPositiveButton(android.R.string.ok, null).show();
    }

    private static String catalogStatus(WorldCatalog.Status status) {
        switch (status) {
            case INVALID_LABEL: return "Use 1–32 basic Latin letters, numbers, single spaces, periods, hyphens or underscores. Start with a letter or number and do not end with a space.";
            case COLLISION: return "A copy already has that name. The existing copy was not overwritten.";
            case FULL: return "All eight copy slots are full.";
            case NOT_FOUND: return "That copy is no longer available.";
            case INVALID_WORLD: return "The captured world did not pass native validation.";
            case CORRUPT: return "Saved copies could not be validated. They were left untouched.";
            case WRITE_BLOCKED: return "Copy storage could not be verified. Restart before trying to save another copy.";
            default: return "Copy storage could not be verified. Reopen World copies to check the result.";
        }
    }

    private void openCompactWorldActions() {
        if (compactWorldActionsDialog != null && compactWorldActionsDialog.isShowing()) return;
        compactWorldActionsDialog = new AlertDialog.Builder(this).setTitle("World files")
                .setItems(WorldBackupInspector.compactWorldActionLabels(), new DialogInterface.OnClickListener() {
                    @Override public void onClick(DialogInterface dialog, int which) {
                        if (compactWorldActionsDialog != dialog || isFinishing() || isDestroyed()) return;
                        compactWorldActionsDialog = null;
                        switch (WorldBackupInspector.compactWorldActionAt(which)) {
                            case EXPORT: chooseBackupDestination(); break;
                            case INSPECT: chooseBackupToInspect(); break;
                            case COPIES: openWorldCatalog(); break;
                            case RECOVERY: inspectPreviousWorld(); break;
                            default: break;
                        }
                    }
                }).setNeutralButton("Living Kingdoms", new android.content.DialogInterface.OnClickListener() {
                    @Override public void onClick(android.content.DialogInterface dialog, int which) {
                        chooseLivingKingdomsMode();
                    }
                })
                .setNegativeButton(android.R.string.cancel, null).show();
    }

    private void chooseLivingKingdomsMode() {
        new AlertDialog.Builder(this).setTitle("Living Kingdoms")
                .setItems(new String[] {"Realm Shelf", "Experiments"}, new android.content.DialogInterface.OnClickListener() {
                    @Override public void onClick(android.content.DialogInterface dialog, int which) {
                        if (isFinishing() || isDestroyed()) return;
                        if (which == 0) showRealmShelf();
                        else if (which == 1) showRealmExperiments();
                    }
                }).setNegativeButton(android.R.string.cancel, null).show();
    }

    private void showRealmShelf() {
        final java.util.List<RealmShelf.Entry> worlds;
        try {
            worlds = new RealmShelf(getFilesDir()).list();
        } catch (java.io.IOException failure) {
            new AlertDialog.Builder(this).setTitle("Realm Shelf")
                    .setMessage("The shelf could not be read. No files changed.")
                    .setPositiveButton(android.R.string.ok, null).show();
            return;
        }
        String[] choices = new String[worlds.size() + 1];
        choices[0] = "New realm";
        for (int i = 0; i < worlds.size(); i++) choices[i + 1] = worlds.get(i).display();
        new AlertDialog.Builder(this).setTitle("Realm Shelf")
                .setItems(choices, new android.content.DialogInterface.OnClickListener() {
                    @Override public void onClick(android.content.DialogInterface dialog, int which) {
                        if (isFinishing() || isDestroyed()) return;
                        if (which == 0) {
                            nameNewRealm();
                            return;
                        }
                        int index = which - 1;
                        if (index < 0 || index >= worlds.size()) return;
                        RealmShelf.Entry entry = worlds.get(index);
                        if (entry.needsRecovery) {
                            new AlertDialog.Builder(DemiurgeActivity.this).setTitle("Checkpoint needs recovery")
                                    .setMessage("This realm has an incomplete checkpoint or recovery file. "
                                            + "The shelf has not written or replaced any files.")
                                    .setPositiveButton(android.R.string.ok, null).show();
                            return;
                        }
                        startActivity(new Intent(DemiurgeActivity.this, ApotheosisActivity.class)
                                .putExtra(ApotheosisActivity.EXTRA_SHELF_ID, entry.id));
                    }
                }).setNegativeButton(android.R.string.cancel, null).show();
    }

    private void nameNewRealm() {
        final android.widget.EditText name = new android.widget.EditText(this);
        name.setSingleLine(true);
        name.setHint("Realm name");
        name.setFilters(new android.text.InputFilter[] {new android.text.InputFilter.LengthFilter(RealmShelf.MAX_NAME_BYTES)});
        final AlertDialog dialog = new AlertDialog.Builder(this).setTitle("Name your new realm")
                .setView(name).setPositiveButton("Continue", null)
                .setNegativeButton(android.R.string.cancel, null).create();
        dialog.show();
        dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                if (isFinishing() || isDestroyed()) return;
                String title = RealmShelf.cleanName(name.getText().toString());
                if (title == null) {
                    name.setError("Enter a short name without control characters.");
                    return;
                }
                dialog.dismiss();
                startActivity(new Intent(DemiurgeActivity.this, ApotheosisActivity.class)
                        .putExtra(ApotheosisActivity.EXTRA_NEW_REALM, title));
            }
        });
    }

    private void showRealmExperiments() {
        new AlertDialog.Builder(this).setTitle("Living Kingdoms experiments")
                .setItems(new String[] {"River Crossing · Test sandbox", "Flood Refuge · Test sandbox",
                        "Watercourse · Test sandbox", "Border Accord · Test sandbox",
                        "Wetland Nursery · Test sandbox", "Founders’ Road · Test sandbox",
                        "Firebreak · Test sandbox", "Turning Year · Test sandbox"},
                        new android.content.DialogInterface.OnClickListener() {
                    @Override public void onClick(android.content.DialogInterface dialog, int index) {
                        if (isFinishing() || isDestroyed() || index < 0 || index >= 8) return;
                        startActivity(new Intent(DemiurgeActivity.this, ApotheosisActivity.class)
                                .putExtra(ApotheosisActivity.EXTRA_LIVING_TRIAL, index + 1));
                    }
                }).setNegativeButton(android.R.string.cancel, null).show();
    }

    private void chooseBackupDestination() {
        if (preparedRestore != 0 || pendingBackup != null || BACKUP_WRITING.get()) {
            Toast.makeText(this, "A world backup is already open.", Toast.LENGTH_SHORT).show();
            return;
        }
        if (host == 0 || !terrainReady) {
            Toast.makeText(this, "Wait for the world to finish loading.", Toast.LENGTH_SHORT).show();
            return;
        }
        byte[] snapshot = isolated ? IsolatedNative.worldSnapshot(host) : snapshotEdits(host);
        if (!WorldBackup.isSnapshot(snapshot)) {
            Toast.makeText(this, "Could not capture this world. Nothing was exported.", Toast.LENGTH_LONG).show();
            return;
        }
        // The bytes represent the moment the button was pressed, even after
        // Activity recreation or a later simulation tick during the picker.
        pendingBackup = snapshot;
        Intent picker = new Intent(Intent.ACTION_CREATE_DOCUMENT)
                .addCategory(Intent.CATEGORY_OPENABLE)
                .setType("application/octet-stream")
                .putExtra(Intent.EXTRA_TITLE, "DEMIURGE-world.dme");
        try {
            startActivityForResult(picker, REQUEST_BACKUP);
        } catch (ActivityNotFoundException | SecurityException e) {
            pendingBackup = null;
            Toast.makeText(this, "No Android file picker is available. Nothing was exported.",
                    Toast.LENGTH_LONG).show();
        }
    }

    private void chooseBackupToInspect() {
        if (preparedRestore != 0 || inspectPickerOpen || BACKUP_READING.get()) {
            Toast.makeText(this, "A backup inspection is already open.", Toast.LENGTH_SHORT).show();
            return;
        }
        // Some providers assign application-specific or unknown MIME types to .dme.
        // The native codec, not the MIME type or filename, determines validity.
        Intent picker = new Intent(Intent.ACTION_OPEN_DOCUMENT)
                .addCategory(Intent.CATEGORY_OPENABLE)
                .setType("*/*")
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        inspectPickerOpen = true;
        try {
            startActivityForResult(picker, REQUEST_INSPECT_BACKUP);
        } catch (ActivityNotFoundException | SecurityException e) {
            inspectPickerOpen = false;
            showInspectionResult("No Android file picker is available.");
        }
    }

    private void onInspectionDocument(int result, Intent data) {
        if (!inspectPickerOpen) return;
        inspectPickerOpen = false;
        if (result != RESULT_OK) return;
        Uri document = data == null ? null : data.getData();
        if (document == null || !"content".equals(document.getScheme())) {
            showInspectionResult(WorldBackupInspector.UNREADABLE);
            return;
        }
        if (!BACKUP_READING.compareAndSet(false, true)) return;

        Context app = getApplicationContext();
        Handler ui = new Handler(Looper.getMainLooper());
        new Thread(new Runnable() {
            @Override public void run() {
                final WorldBackupInspector.Inspection inspection;
                try {
                    inspection = WorldBackupInspector.inspectForRestore(new WorldBackupInspector.Source() {
                        @Override public java.io.InputStream open() throws IOException {
                            return app.getContentResolver().openInputStream(document);
                        }
                    }, new WorldBackupInspector.Describe() {
                        @Override public String describe(byte[] payload) { return inspectBackup(payload); }
                    });
                } finally {
                    BACKUP_READING.set(false);
                }
                ui.post(new Runnable() {
                    @Override public void run() { showInspectionResult(inspection, false); }
                });
            }
        }, "demiurge-backup-inspection").start();
    }

    private void showInspectionResult(String message) {
        showInspectionResult(new WorldBackupInspector.Inspection(message, null), false);
    }

    private void showInspectionResult(WorldBackupInspector.Inspection inspection, boolean prior) {
        if (inspection == null || inspection.summary == null || isFinishing() || isDestroyed()
                || preparedRestore != 0) return;
        AlertDialog.Builder dialog = new AlertDialog.Builder(this)
                .setTitle(prior ? WorldBackupInspector.RECOVERY_TITLE : "Backup inspection")
                .setMessage((prior ? WorldBackupInspector.RECOVERY_EXPLANATION + "\n\n" : "")
                        + inspection.summary + "\n\nYour current world was not changed.")
                .setNegativeButton(android.R.string.ok, null);
        if (!prior && terrainStore != null) {
            dialog.setNeutralButton("Previous world", new DialogInterface.OnClickListener() {
                @Override public void onClick(DialogInterface dialogInterface, int which) { inspectPreviousWorld(); }
            });
        }
        if (inspection.checkedPayload != null && restoreAvailable()) {
            dialog.setPositiveButton("Restore…", new DialogInterface.OnClickListener() {
                @Override public void onClick(DialogInterface dialogInterface, int which) {
                    confirmWorldRestore(inspection);
                }
            });
        }
        dialog.show();
    }

    private boolean restoreAvailable() {
        return preparedRestore == 0 && host != 0 && terrainReady && autosaveEnabled
                && terrainStore != null && terrainStore.isCurrent(saveSession) && !isFinishing() && !isDestroyed();
    }

    private void inspectPreviousWorld() {
        if (terrainStore == null || preparedRestore != 0 || isFinishing() || isDestroyed()) return;
        terrainStore.inspectRecovery(saveSession, new TerrainStore.LoadListener() {
            @Override public void onLoaded(long session, TerrainStore.ReadResult saved) {
                if (saved.state != TerrainStore.State.LOADED) {
                    showInspectionResult(new WorldBackupInspector.Inspection(
                            saved.state == TerrainStore.State.MISSING ? "No previous world has been kept yet."
                                    : "The previous world could not be read.", null), true);
                    return;
                }
                showInspectionResult(WorldBackupInspector.checkPayload(saved.bytes,
                        new WorldBackupInspector.Describe() {
                            @Override public String describe(byte[] payload) { return inspectBackup(payload); }
                        }), true);
            }
        });
    }

    private void confirmWorldRestore(WorldBackupInspector.Inspection inspection) {
        confirmWorldRestore(inspection, null);
    }

    private void confirmWorldRestore(WorldBackupInspector.Inspection inspection, String copyLabel) {
        if (!restoreAvailable() || inspection.checkedPayload == null) return;
        final long confirmedSession = saveSession;
        final long confirmedHost = host;
        final String message;
        if (copyLabel != null) {
            // Preview a fresh bounded snapshot; never call the save worker or stage a restore here.
            byte[] liveBytes = isolated ? IsolatedNative.worldSnapshot(confirmedHost) : snapshotEdits(confirmedHost);
            WorldBackupInspector.Inspection live = WorldBackupInspector.checkPayload(liveBytes,
                    new WorldBackupInspector.Describe() {
                        @Override public String describe(byte[] payload) { return inspectBackup(payload); }
                    });
            WorldBackupInspector.ReplacementPreview comparison =
                    WorldBackupInspector.compareNamedCopy(copyLabel, live, inspection);
            if (!comparison.canReplace) {
                showCatalogNotice(comparison.message);
                return;
            }
            message = comparison.message;
        } else {
            message = "The game will keep and verify a recovery copy of your current world first. "
                    + "The world shown below will then replace your active world and open paused.\n\n"
                    + inspection.summary;
        }
        AlertDialog confirmation = new AlertDialog.Builder(this)
                .setTitle("Replace your current world?")
                .setMessage(message)
                .setNegativeButton(android.R.string.cancel, null)
                .setPositiveButton("Replace world", new DialogInterface.OnClickListener() {
                    @Override public void onClick(DialogInterface clicked, int which) {
                        if (confirmedSession != saveSession || confirmedHost != host
                                || (copyLabel != null && catalogDialog != clicked)) return;
                        if (copyLabel != null) catalogDialog = null;
                        beginWorldRestore(inspection.checkedPayload);
                    }
                }).create();
        if (copyLabel != null) catalogDialog = confirmation;
        confirmation.show();
    }

    private void beginWorldRestore(byte[] incoming) {
        if (!restoreAvailable()) return;
        final long owner = host;
        final byte[] current = isolated ? IsolatedNative.worldSnapshot(owner) : snapshotEdits(owner);
        if (!WorldBackup.isSnapshot(current) || inspectBackup(current) == null) {
            showRestoreNotice("Current world could not be verified. Nothing was replaced.", false);
            return;
        }
        if (Arrays.equals(current, incoming)) {
            showRestoreNotice("That backup is already the current world. Nothing was replaced.", false);
            return;
        }
        preparedRestore = prepareWorldRestore(incoming);
        if (preparedRestore == 0) {
            showRestoreNotice("Backup could not be prepared. Nothing was replaced.", false);
            return;
        }
        stopSimulationPump();
        invalidateWorldGesture();
        if (!terrainStore.replaceConfirmed(saveSession, current, incoming, new TerrainStore.RestoreListener() {
            @Override public void onRestored(long session, TerrainStore.RestoreResult result) {
                if (host != owner || session != saveSession || preparedRestore == 0) return;
                finishConfirmedRestore(owner, result);
            }
        })) {
            discardPreparedRestore();
            scheduleSimulationPump();
            showRestoreNotice("Restore is unavailable while storage is blocked or busy.", false);
        } else {
            // Retain only the last proved scene or retire its outstanding frame.
            // Re-arm a fresh proof cohort after the transaction; an old packet
            // must not unlock touch in the newly restored world.
            updateActivityGate();
        }
    }

    private void discardPreparedRestore() {
        final long prepared = preparedRestore;
        preparedRestore = 0;
        if (prepared != 0) finishWorldRestore(0, isolated, prepared);
    }

    private void finishConfirmedRestore(long owner, TerrainStore.RestoreResult result) {
        if (result == TerrainStore.RestoreResult.REPLACED) {
            final long prepared = preparedRestore;
            preparedRestore = 0;
            if (!finishWorldRestore(owner, isolated, prepared)) {
                disableAutosave("Backup is on disk. Close and reopen DEMIURGE to load it safely.");
                updateActivityGate();
                showRestoreNotice("The verified backup was saved. Reopen the game to load it.", true);
                return;
            }
            worldEvidence.clear();
            firstLabHelp.onWorldReplaced();
            saveDirty = false;
            simulationSpeed = 0;
            simulationDirty = false;
            simulationDrawPending = false;
            worldTouchActive = false;
            tapSceneReady = false;
            touchBeganReady = false;
            proofPending = false;
            updateActivityGate();
            describeRenderer(WORLD_DESCRIPTION);
            showRestoreNotice("Backup restored, paused. Your previous world was kept.", true);
            return;
        }

        discardPreparedRestore();
        if (result == TerrainStore.RestoreResult.UNCERTAIN || result == TerrainStore.RestoreResult.BLOCKED) {
            disableAutosave("Storage could not be verified. Autosave is off until a full app restart.");
        }
        updateActivityGate();
        scheduleSimulationPump();
        String message;
        if (result == TerrainStore.RestoreResult.ROLLED_BACK) {
            message = "Replacement failed. Your current world was kept and verified on disk.";
        } else if (result == TerrainStore.RestoreResult.UNCERTAIN) {
            message = "Replacement could not be verified. The prior world recovery copy was kept.";
        } else {
            message = "A safe replacement could not start. Your live world was not changed.";
        }
        showRestoreNotice(message, result == TerrainStore.RestoreResult.ROLLED_BACK
                || result == TerrainStore.RestoreResult.UNCERTAIN);
    }

    private void showRestoreNotice(String message, boolean offerPrevious) {
        if (isFinishing() || isDestroyed()) return;
        AlertDialog.Builder dialog = new AlertDialog.Builder(this)
                .setTitle("World restore")
                .setMessage(message)
                .setPositiveButton(android.R.string.ok, null);
        if (offerPrevious) {
            dialog.setNeutralButton("Inspect previous", new DialogInterface.OnClickListener() {
                @Override public void onClick(DialogInterface dialogInterface, int which) { inspectPreviousWorld(); }
            });
        }
        dialog.show();
    }

    @Override
    protected void onSaveInstanceState(Bundle state) {
        if (pendingBackup != null) state.putByteArray(BACKUP_SNAPSHOT, pendingBackup);
        if (inspectPickerOpen) state.putBoolean(INSPECT_PICKER_OPEN, true);
        super.onSaveInstanceState(state);
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (request == REQUEST_INSPECT_BACKUP) {
            onInspectionDocument(result, data);
            return;
        }
        if (request != REQUEST_BACKUP) return;
        byte[] snapshot = pendingBackup;
        pendingBackup = null;
        if (result != RESULT_OK) return;
        Uri destination = data == null ? null : data.getData();
        if (!WorldBackup.isSnapshot(snapshot) || destination == null
                || !"content".equals(destination.getScheme())
                || !BACKUP_WRITING.compareAndSet(false, true)) {
            Toast.makeText(this, "Backup was not written. Your world is unchanged.",
                    Toast.LENGTH_LONG).show();
            return;
        }
        Context app = getApplicationContext();
        Handler ui = new Handler(Looper.getMainLooper());
        new Thread(new Runnable() {
            @Override public void run() {
                boolean success = false;
                try {
                    // No broad storage permission, persistent grant, implicit
                    // upload, or read of anything outside the chosen document.
                    try (OutputStream out = app.getContentResolver().openOutputStream(destination, "wt")) {
                        WorldBackup.write(out, snapshot);
                    }
                    success = true; // includes closing the provider's stream
                } catch (IOException | RuntimeException ignored) {
                    // Don't log private provider URI, file contents or location.
                } finally {
                    BACKUP_WRITING.set(false);
                }
                final String status = success ? "World backup saved."
                        : "Backup may be incomplete. Your world is unchanged.";
                ui.post(new Runnable() {
                    @Override public void run() { Toast.makeText(app, status, Toast.LENGTH_LONG).show(); }
                });
            }
        }, "demiurge-backup").start();
    }

    private void flushWorldSave() {
        if (preparedRestore != 0 || !saveDirty || host == 0 || !terrainReady || !autosaveEnabled
                || terrainStore == null || !terrainStore.isCurrent(saveSession)) return;
        byte[] state = isolated ? IsolatedNative.worldSnapshot(host) : snapshotEdits(host);
        if (!terrainStore.save(saveSession, state, terrainWriteError)) {
            disableAutosave("World snapshot could not be saved. Autosave is off for this session.");
            return;
        }
        lastSaveQueuedMs = SystemClock.uptimeMillis();
        saveDirty = false;
    }

    private float surfaceScaleX() {
        return view.getWidth() > 0 ? (float) width / view.getWidth() : 1f;
    }

    private float surfaceScaleY() {
        return view.getHeight() > 0 ? (float) height / view.getHeight() : 1f;
    }

    private void traceSurface(String event) {
        String state = event + " r=" + (resumed ? 1 : 0) + " f=" + (focused ? 1 : 0)
                + " a=" + (attached ? 1 : 0) + " " + width + "x" + height
                + "/" + attachedWidth + "x" + attachedHeight;
        if (state.equals(lastSurfaceEvent)) return;
        lastSurfaceEvent = state;
        surfaceTrace[surfaceTraceNext] = (++surfaceTraceSequence) + "@"
                + (SystemClock.uptimeMillis() - traceOriginMs) + "ms:" + state;
        surfaceTraceNext = (surfaceTraceNext + 1) % LIFECYCLE_TRACE_LIMIT;
        if (surfaceTraceCount < LIFECYCLE_TRACE_LIMIT) surfaceTraceCount++;
    }

    private String surfaceTraceSummary() {
        StringBuilder result = new StringBuilder();
        int first = (surfaceTraceNext + LIFECYCLE_TRACE_LIMIT - surfaceTraceCount)
                % LIFECYCLE_TRACE_LIMIT;
        for (int i = 0; i < surfaceTraceCount; i++) {
            if (i > 0) result.append(" | ");
            result.append(surfaceTrace[(first + i) % LIFECYCLE_TRACE_LIMIT]);
        }
        return result.toString();
    }

    private static boolean isTerminalRetirement(String backend) {
        if (backend == null) return false;
        try {
            String reason = new JSONObject(backend).optString("fallback_reason");
            return "retirement_uncertain_fail_closed".equals(reason)
                    || "retirement_uncertain_no_present_fence".equals(reason)
                    || "quarantine_cap_exceeded_fail_closed".equals(reason);
        } catch (JSONException ignored) {
            return false;
        }
    }

    private void reportPresentFailure(String stage, String description) {
        traceSurface(stage);
        flushWorldSave();
        String backend = backendStatus(host);
        Log.w(TAG, "Vulkan " + stage + "; backend=" + backend);
        Log.w(TAG, "Vulkan lifecycle: " + surfaceTraceSummary());
        if (isTerminalRetirement(backend)) {
            retirementBlocked = true;
            cancelFrames();
            describeRenderer("DEMIURGE: graphics restart required");
            recoveryStatus.setVisibility(View.VISIBLE);
        } else {
            describeRenderer(description);
        }
    }

    private boolean foreground() {
        return preparedRestore == 0 && !retirementBlocked && host != 0 && terrainReady && resumed && focused;
    }

    private boolean drawable() {
        return foreground() && attached && !surfaceSyncPending && width > 0 && height > 0
                && width == attachedWidth && height == attachedHeight;
    }

    private void updateActivityGate() {
        // On the pinned renderer, native unpause regenerates the swapchain even when
        // Android kept its existing surface. Just stop posting frames while inactive.
        if (isolated) {
            if (!foreground()) invalidateWorldGesture();
            isolatedScene.activityState(foreground(), resumed);
            return;
        }
        if (host == 0 || !terrainReady || retirementBlocked) return;
        if (!foreground()) {
            cancelFrames();
            describeRenderer("DEMIURGE world surface inactive");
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
            tapSceneReady = false;
            touchBeganReady = false;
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
            if (attachedWidth == currentWidth && attachedHeight == currentHeight) {
                configured = true;
            } else {
                configured = resize(host, currentWidth, currentHeight);
                traceSurface("resize " + currentWidth + "x" + currentHeight
                        + (configured ? " accepted" : " rejected"));
            }
        } else {
            configured = attach(host, surface, currentWidth, currentHeight);
            traceSurface("attach " + currentWidth + "x" + currentHeight
                    + (configured ? " accepted" : " rejected"));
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
        traceSurface("resume");
        updateActivityGate();
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        focused = hasFocus;
        traceSurface(hasFocus ? "focus gain" : "focus loss");
        updateActivityGate();
    }

    @Override
    protected void onPause() {
        if (compactWorldActionsDialog != null) compactWorldActionsDialog.dismiss();
        compactWorldActionsDialog = null;
        if (catalogDialog != null) catalogDialog.dismiss();
        catalogDialog = null;
        flushWorldSave();
        resumed = false;
        traceSurface("pause");
        if (isolated) isolatedScene.logMetrics();
        // A retained surface can prove a new present without changing generation.
        reportedEpoch = -1;
        reportedGeneration = -1;
        updateActivityGate();
        super.onPause();
    }

    @Override
    protected void onDestroy() {
        flushWorldSave();
        traceSurface("destroy");
        discardPreparedRestore();
        cancelFrames();
        if (view != null) view.getHolder().removeCallback(this);
        if (isolated) isolatedScene.close();
        if (host != 0) {
            long oldHost = host;
            attached = false;
            host = 0;
            if (isolated) IsolatedNative.destroyWorld(oldHost);
            else destroy(oldHost);
        }
        super.onDestroy();
    }

    @Override
    public void surfaceCreated(SurfaceHolder holder) {
        traceSurface("surface created");
        // surfaceChanged supplies actual buffer dimensions before first submission.
    }

    @Override
    public void surfaceChanged(SurfaceHolder holder, int format, int w, int h) {
        if (w != width || h != height) {
            // The current detector stream was measured against the old buffer.
            // A new present can unlock the next contact, never this one.
            invalidateWorldGesture();
            tapSceneReady = false;
        }
        width = w;
        height = h;
        traceSurface("surface changed");
        if (isolated) {
            isolatedScene.surfaceSize(w, h);
            return;
        }
        if (width <= 0 || height <= 0) {
            cancelFrames();
            return;
        }
        scheduleSurfaceSync();
    }

    @Override
    public void surfaceDestroyed(SurfaceHolder holder) {
        traceSurface("surface destroyed");
        cancelFrames();
        if (isolated) {
            width = height = 0;
            isolatedScene.surfaceSize(0, 0);
            return;
        }
        if (host != 0 && attached) {
            traceSurface("detach begin");
            detach(host);
            traceSurface("detach returned");
            // detach() has a bounded acknowledgement wait. Don't enqueue a new
            // attachment in this callback or the immediately following UI event.
            attachNotBeforeMs = SystemClock.uptimeMillis() + RETRY_DELAY_MS;
        }
        attached = false;
        attachedWidth = 0;
        attachedHeight = 0;
        width = 0;
        height = 0;
        if (host != 0 && !retirementBlocked) describeRenderer("DEMIURGE world surface unavailable");
    }

    private void requestDraw() { requestDraw(false); }

    private void requestDraw(boolean simulationOnly) {
        if (!drawable()) return;
        if (isolated) {
            if (proofPending) return;
            tapSceneReady = false;
            touchBeganReady = false;
            submitNeeded = true;
            proofPending = true;
            deadlineMs = SystemClock.uptimeMillis() + REQUEST_TIMEOUT_MS;
            postFrame();
            return;
        }
        simulationDrawPending = simulationOnly;
        // Time changes material/actors, never the projection. An in-flight
        // time-only frame may not lock out the controls used to stop time.
        if (!simulationOnly) {
            tapSceneReady = false;
            touchBeganReady = false;
        }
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

    private void updateSimulationSpeed(int rate) {
        simulationSpeed = rate;
        if (rate == 0) stopSimulationPump();
        describeRenderer(WORLD_DESCRIPTION);
    }

    private void scheduleSimulationPump() {
        if (preparedRestore == 0 && !simulationPosted && simulationSpeed > 0 && !worldTouchActive && drawable()
                && tapSceneReady) {
            simulationPosted = simulationHandler.postDelayed(simulationPump, SIMULATION_POLL_MS);
        }
    }

    private void stopSimulationPump() {
        if (simulationPosted) simulationHandler.removeCallbacks(simulationPump);
        simulationPosted = false;
        if (host != 0 && simulationSpeed > 0) {
            if (isolated) IsolatedNative.worldResetElapsed(host);
            else resetSimulationElapsed(host);
        }
    }

    private void onSimulationPump() {
        simulationPosted = false;
        if (preparedRestore != 0 || simulationSpeed == 0 || worldTouchActive || !drawable()) return;
        if (!tapSceneReady && (isolated || !proofPending)) return; // fail-closed presentation timeout
        long nowNanos = System.nanoTime();
        if ((isolated ? IsolatedNative.worldPump(host, nowNanos)
                : pumpSimulation(host, nowNanos)) > 0) {
            simulationDirty = true;
            saveDirty = true;
            if (SystemClock.uptimeMillis() - lastSaveQueuedMs >= LAB_SAVE_INTERVAL_MS) {
                flushWorldSave();
            }
        }
        // Keep at most one pending draw; never reset a stuck proof deadline with ticks.
        if (simulationDirty && tapSceneReady && !proofPending) {
            simulationDirty = false;
            requestDraw(true);
        }
        simulationPosted = simulationHandler.postDelayed(simulationPump, SIMULATION_POLL_MS);
    }

    private void invalidateWorldGesture() {
        worldGesture.invalidate();
        worldTouchActive = false;
        touchBeganReady = false;
    }

    private void cancelFrames() {
        viewChangeDrawQueued = false;
        stopSimulationPump();
        invalidateWorldGesture();
        simulationDirty = false;
        simulationDrawPending = false;
        if (posted) choreographer.removeFrameCallback(frameCallback);
        posted = false;
        tapSceneReady = false;
        touchBeganReady = false;
        submitNeeded = false;
        proofPending = false;
        surfaceSyncPending = false;
    }

    private void onFrame() {
        posted = false;
        if (!foreground()) return;
        long now = SystemClock.uptimeMillis();
        if (isolated) {
            if (!drawable() || !proofPending) return;
            if (now >= deadlineMs) {
                proofPending = false;
                tapSceneReady = false;
                stopSimulationPump();
                flushWorldSave();
                isolatedScene.drawTimedOut();
                return;
            }
            if (submitNeeded) {
                submitNeeded = false;
                if (!isolatedScene.offer(IsolatedNative.worldFrame(host, width, height))) {
                    isolatedScene.frameRejected();
                    return;
                }
            }
            postFrame();
            return;
        }
        if (surfaceSyncPending) {
            if (now >= surfaceSyncDeadlineMs) {
                surfaceSyncPending = false;
                proofPending = false;
                submitNeeded = false;
                reportPresentFailure("surface setup timeout", "DEMIURGE: Vulkan surface unavailable");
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
            simulationDrawPending = false;
            tapSceneReady = true;
            worldEvidence.onPresent(width, height);
            describeRenderer(WORLD_DESCRIPTION + " EIDOLITH Vulkan present accepted.");
            if (p[1] != reportedEpoch || p[2] != reportedGeneration) {
                traceSurface("present epoch=" + p[1] + " gen=" + p[2]);
                reportedEpoch = p[1];
                reportedGeneration = p[2];
                Log.i(TAG, "EIDOLITH Vulkan present accepted: epoch=" + p[1]
                        + " generation=" + p[2] + " count=" + p[3]
                        + " (not panel timing or pixel proof)");
            }
            scheduleSimulationPump();
            return;
        } else if (now >= deadlineMs) {
            proofPending = false;
            simulationDrawPending = false;
            tapSceneReady = false;
            stopSimulationPump();
            reportPresentFailure("present timeout", "DEMIURGE: Vulkan present not confirmed");
            return;
        } else if (now >= retryAtMs) {
            draw(host);
            retryAtMs = now + RETRY_DELAY_MS;
        }
        postFrame();
    }
}
