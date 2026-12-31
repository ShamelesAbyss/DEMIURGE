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
import android.view.Choreographer;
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
    private static final String RIVER_AUDIO_PREF = "river_audio_enabled";
    private static final String TAG = "DEMIURGE-REALM";
    private static final int MAX_SAVE_BYTES = 8 * 1024 * 1024;
    private static final long STEP_INTERVAL_MS = 250L;
    private static final long RETRY_INTERVAL_MS = 100L;
    private static final long RENDER_TIMEOUT_MS = 3000L;
    private static final int CHRONICLE_MAX_CHARS = 8 * 1024;
    private static final int CHRONICLE_MAX_ROWS = 24;
    private static final int ATLAS_MAX_CHARS = 6144;
    // Native lifeRealm action numbers; -1 keeps the existing terrain power active.
    private static final int TAP_POWER = -1;
    private static final int TAP_INSPECT = 0;
    private static final int TAP_WILDLIFE = 8;
    private static final int TAP_OUTPOST = 9;
    private static final int TAP_SPAWN_BASE = 32;
    // Indices mirror the stable Rust SpeciesId wire IDs.
    private static final String[] SPECIES_NAMES = {
            "Veldt Grazer", "Canopy Stag", "Tundra Elk", "Dusk Prowler",
            "Crag Viper", "Glacier Fang", "Briar Boar", "Mire Bear",
            "Shoal Glimmer", "Abyss Leviathan", "Gale Swift", "Sun Hawk",
            "Amber Pollinator", "Ash Vulture", "Aether Wisp", "Ember Drake"
    };
    private static final String[] LIFE_ACTIONS = {
            "Inspect a settlement or survey land", "Found a human settlement",
            "Found a dwarf settlement", "Place a Wisp Lair",
            "Found an elf settlement", "Found an orc settlement",
            "Found a goblin settlement", "Found a demon settlement",
            "Inspect a wild creature", "Send outpost expedition"
    };
    private static final String[] INTENSITY_NAMES = {"Gentle", "Standard", "Cataclysmic"};
    private static final int[] BRUSHES = {1, 3, 5, 9, 15};
    private static final int POWER_TURN_SEASON = 31;
    private static final int[] POWER_IDS = {2, 3, 4, 5, 6, 7, 8, 9, 12, 13, 14, 15, 16, 18,
            22, 23, 24, 26, 27, 28, 29, POWER_TURN_SEASON, 32, 33, 38, 40, 41, 42, 43, 44, 46, 47};
    private static final String[] POWER_NAMES = {"Create island", "Form mountain", "Sculpt river",
            "Generate lake", "Paint grassland", "Paint forest", "Paint desert", "Paint snow",
            "Spawn herbivores", "Spawn predators", "Spawn aquatic life", "Spawn birds",
            "Spawn pollinators", "Heal inhabitants", "Rain", "Snowfall", "Freeze", "Drought", "Flood", "Wildfire",
            "Quench", "Turn Season", "Meteor shower", "Volcanic eruption", "Arcane blast", "Celestial anomaly",
            "Aegis blessing", "Blight curse", "Summon colossus", "Transmute aether", "Astral eclipse",
            "Herald of dawn"};

    static { System.loadLibrary("demiurge"); }
    static final String EXTRA_LIVING_TRIAL = "com.shamelessabyss.demiurge.LIVING_TRIAL";
    static final String EXTRA_SHELF_ID = "com.shamelessabyss.demiurge.SHELF_ID";
    static final String EXTRA_NEW_REALM = "com.shamelessabyss.demiurge.NEW_REALM";
    private static final String STATE_SHELF_ID = "realm-shelf-id";
    private static native long createRealm(long seed, int size, int archetype, int scenario, int land, int wildlife, int civDensity);
    private static native boolean trialPower(long host, boolean flood, int trial);
    private static native void destroyRealm(long host);
    private static native long realmSession(long host);
    private static native boolean attachRealm(long host, Surface surface, int width, int height);
    private static native void detachRealm(long host);
    private static native void pauseRealm(long host, boolean paused);
    private static native boolean drawRealm(long host);
    private static native long[] realmProof(long host);
    private static native boolean panRealm(long host, float dx, float dy);
    private static native boolean toggleWorldAtlas(long host);
    private static native boolean worldAtlasOpen(long host);
    private static native boolean atlasClaims(long host);
    private static native boolean setAtlasClaims(long host,boolean enabled);
    private static native String atlasClaimSummary(long host);
    private static native String worldAtlasPlaces(long host);
    private static native boolean focusWorldAtlas(long host, long settlementId);
    private static native boolean touchWorldAtlas(long host, float x, float y);
    private static native boolean zoomRealm(long host, float factor, float x, float y);
    private static native boolean castRealm(long host, float x, float y);
    private static native String lifeRealm(long host, int action, float x, float y);
    private static native String realmChronicle(long host);
    private static native boolean focusChronicle(long host, long id);
    private static native boolean autonomousOutposts(long host);
    private static native boolean setAutonomousOutposts(long host, boolean enabled);
    private static native short[] riverRushPcm();
    private static native long audibleCascadeTick(long host);
    private static native String realmSeasonLabel(long host);
    static native boolean uploadRealmAtlas(long host, int slot, int w, int h, byte[] rgba);

    private final Handler ui = new Handler(Looper.getMainLooper());
    private final RealmPresentationCadence cadence = new RealmPresentationCadence();
    private Choreographer choreographer;
    private AtomicFile worldFile;
    private RealmShelf shelf;
    private RealmShelf.Entry shelfEntry;
    private String pendingRealmName;
    private boolean firstNamedCheckpoint;
    private RealmCascadeAudio riverAudio;
    private SurfaceView surface;
    private SurfaceHolder holder;
    private TextView status, seasonChip;
    private Button worldButton, chronicleButton, lifeButton, powerButton, runButton, stepButton, saveButton, toolsButton;
    private long host, session;
    private boolean atlasOpen, surfaceGesture, atlasAtDown;
    private long gestureEpoch, gestureGeneration;
    private long initialPresent, proofDeadline;
    private int width, height, brush = 5, powerIndex = 5, powerIntensity = 1;
    private int tapAction = TAP_POWER;
    private boolean resumed, started, attached, proven, dirty, running, multiTouch, castReady;
    private boolean framePosted, idleFramePosted;
    private int trial;
    private boolean scenarioIntroPending;
    private Button floodCrossing, drainCrossing;
    private final Runnable retryFrame = new Runnable() {
        @Override public void run() { requestDraw(); }
    };
    private final Choreographer.FrameCallback presentationFrame = new Choreographer.FrameCallback() {
        @Override public void doFrame(long frameTimeNanos) {
            final boolean idle = idleFramePosted;
            framePosted = idleFramePosted = false;
            if (!resumed || !attached) return;
            if (idle && !ready()) return;
            if (idle && !cadence.idleDue(frameTimeNanos)) {
                // Ask for the next vsync, rather than repeatedly reposting to the same one.
                scheduleIdleFrame(1);
                return;
            }
            if (!idle && ready() && !cadence.urgentDue(frameTimeNanos)) {
                scheduleUrgentFrame(1);
                return;
            }
            dispatchFrame(frameTimeNanos);
        }
    };

    private final Runnable tick = new Runnable() {
        @Override public void run() {
            if (!running || !ready()) return;
            if (stepWorld()) {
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
        choreographer = Choreographer.getInstance();
        riverAudio = new RealmCascadeAudio(this, getPreferences(MODE_PRIVATE)
                .getBoolean(RIVER_AUDIO_PREF, false));
        // Existing Apotheosis saves stay untouched; populated Living Kingdoms
        // checkpoints belong to this separate slot.
        trial = Math.max(0, Math.min(8, getIntent().getIntExtra(EXTRA_LIVING_TRIAL, 0)));
        String slot = trial == 8 ? "living-kingdoms-turning-year.dme5"
                : trial == 7 ? "living-kingdoms-firebreak.dme5"
                : trial == 6 ? "living-kingdoms-founders-road.dme5"
                : trial == 5 ? "living-kingdoms-wetland-nursery.dme5"
                : trial == 4 ? "living-kingdoms-border-accord.dme5"
                : trial == 3 ? "living-kingdoms-watercourse.dme5"
                : trial == 2 ? "living-kingdoms-flood-refuge.dme5"
                : trial == 1 ? "living-kingdoms-river-crossing.dme5" : "living-kingdoms-active.dme5";
        if (trial != 0) worldFile = new AtomicFile(new File(getFilesDir(), slot));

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
        heading.addView(back, new LinearLayout.LayoutParams(0, -2, 1f));
        status = new TextView(this);
        status.setTextSize(15f);
        status.setTextColor(0xffeed6a1);
        status.setText(trial == 8 ? "Turning Year · Test sandbox"
                : trial == 7 ? "Firebreak · Test sandbox"
                : trial == 6 ? "Founders’ Road · Test sandbox"
                : trial == 5 ? "Wetland Nursery · Test sandbox"
                : trial == 4 ? "Border Accord · Test sandbox"
                : trial == 3 ? "Watercourse · Test sandbox" : trial == 2
                ? "Flood Refuge · Test sandbox" : trial == 1 ? "River Crossing · Test sandbox" : "Living Kingdoms");
        status.setMaxLines(2);
        status.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        worldButton = button(heading, "World", new Runnable() {
            @Override public void run() {
                if (!ready()) return;
                cancelSurfaceInput();
                setAtlasOpen(toggleWorldAtlas(host));
                requestDraw();
            }
        });
        chronicleButton = button(heading, "Chronicle", new Runnable() {
            @Override public void run() {
                if (atlasOpen) showAtlasPlaces();
                else showChronicle();
            }
        });
        lifeButton = new Button(this);
        lifeButton.setText("Life");
        lifeButton.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { showLife(); }
        });
        heading.addView(lifeButton, new LinearLayout.LayoutParams(0, -2, 1f));
        root.addView(heading);
        root.addView(status, new LinearLayout.LayoutParams(-1, -2));
        seasonChip = new TextView(this);
        seasonChip.setTextSize(12f);
        seasonChip.setTextColor(0xffcacfe0);
        seasonChip.setSingleLine(true);
        seasonChip.setEllipsize(android.text.TextUtils.TruncateAt.END);
        seasonChip.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_YES);
        seasonChip.setText("Season: waiting for world");
        // This independent, fixed-line strip cannot replace or reflow tool feedback.
        // Do not use a live region for fast ticks; screen readers can read it on focus.
        root.addView(seasonChip, new LinearLayout.LayoutParams(-1, -2));

        surface = new SurfaceView(this);
        surface.setContentDescription("Living Kingdoms Vulkan world. Drag to pan, pinch to zoom, tap to use the selected tool.");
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
                if (ready() && !running && stepWorld()) {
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
                if (saveWorld()) message("Living Kingdoms realm saved.");
            }
        });
        root.addView(actions);
        if (trial != 0) {
            LinearLayout river = new LinearLayout(this);
            floodCrossing = button(river, trial == 8 ? "Advance Season" : trial == 7 ? "Ignite west grove" : trial == 5 ? "Rain on basin" : trial == 4 ? "Flood ford"
                    : trial == 3 ? "Release spring" : trial == 2 ? "Flood homes" : "Flood crossing", new Runnable() {
                @Override public void run() { changeCrossing(true); }
            });
            if (trial != 8) {
                drainCrossing = button(river, trial == 7 ? "Wet the break" : trial == 6 ? "Drain crossing"
                        : trial == 5 ? "Drain basin" : trial == 4 ? "Drain ford"
                        : trial == 3 ? "Drain source" : trial == 2 ? "Dry homes" : "Dry crossing", new Runnable() {
                    @Override public void run() { changeCrossing(false); }
                });
            }
            root.addView(river);
        }
        updateControls();
        setContentView(root);
        root.requestApplyInsets();

        try {
            if (trial == 0) {
                // This Activity is not exported. Only the in-app shelf passes
                // an opaque ID; paths and display names never cross this boundary.
                shelf = new RealmShelf(getFilesDir());
                String restoredId = state == null ? null : state.getString(STATE_SHELF_ID);
                String id = restoredId == null ? getIntent().getStringExtra(EXTRA_SHELF_ID) : restoredId;
                if (id != null) {
                    shelfEntry = shelf.find(id);
                    if (shelfEntry == null) throw new IOException("Realm Shelf checkpoint is missing");
                    worldFile = new AtomicFile(shelf.readableCheckpoint(shelfEntry));
                } else {
                    pendingRealmName = RealmShelf.cleanName(getIntent().getStringExtra(EXTRA_NEW_REALM));
                    if (pendingRealmName == null) throw new IOException("World identity was not selected on the shelf");
                }
            }
            byte[] payload = worldFile == null ? null : readWorld();
            if (payload == null && trial != 0) {
                scenarioIntroPending = trial >= 4;
                openRealm(4507L, 0, 0, 52, 60, 0, null);
            } else if (payload == null) {
                SovereignMenus.showCosmogenesisDialog(this,
                        new SovereignMenus.OnCreateWorld() {
                            @Override public void create(long seed, int size, int archetype, int land, int wildlife, int civDensity) {
                                openRealm(seed, size, archetype, land, wildlife, civDensity, null);
                            }
                        });
            } else {
                // The validated DME5 header replaces the placeholder seed and settings.
                openRealm(0L, 0, 0, 52, 0, 0, payload);
            }
        } catch (IOException e) {
            Log.w(TAG, "Separate realm checkpoint could not be read", e);
            status.setText("Living Kingdoms checkpoint unavailable. Files left unchanged.");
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

    private void openRealm(long seed, int size, int archetype, int land, int wildlife, int civDensity, byte[] saved) {
        if (started || isFinishing() || isDestroyed()) return;
        host = createRealm(seed, size, archetype, saved == null ? trial : 0, land, wildlife, civDensity);
        session = host == 0L ? 0L : realmSession(host);
        if (session == 0L || (saved != null && !ApotheosisBridge.loadDme5(session, saved))) {
            failStart("Living Kingdoms world unavailable · Files unchanged");
            return;
        }
        if (AestheraAssetLoader.uploadPackagedForRealm(this, host) != 3) {
            failStart("Painterly atlases unavailable · Return to Pantheon");
            return;
        }
        if (!ApotheosisBridge.selectPower(session, POWER_IDS[powerIndex], brush, powerIntensity)) {
            failStart("Living Kingdoms power catalog unavailable");
            return;
        }
        dirty = saved == null;
        started = true;
        if (pendingRealmName != null) {
            firstNamedCheckpoint = true;
            if (!saveWorld()) status.setText("New realm not saved. Save to retry.");
        }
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
        final boolean editable = enabled && !atlasOpen;
        updateRiverAudibility();
        powerButton.setEnabled(editable);
        lifeButton.setEnabled(editable);
        worldButton.setEnabled(enabled);
        worldButton.setText(atlasOpen ? "Return" : "World");
        worldButton.setContentDescription(atlasOpen ? "Return from World Atlas to the local map" : "Open World Atlas");
        chronicleButton.setEnabled(enabled);
        chronicleButton.setText(atlasOpen ? "Places" : "Chronicle");
        chronicleButton.setContentDescription(atlasOpen ? "World Atlas places. Choose a settlement to visit."
                : "World Chronicle. Read events and visit their locations.");
        lifeButton.setSelected(tapAction != TAP_POWER);
        lifeButton.setContentDescription(tapAction == TAP_POWER
                ? "Life. Found settlements, place a lair or inspect."
                : "Life. Selected: " + lifeActionName());
        toolsButton.setEnabled(editable && tapAction == TAP_POWER);
        runButton.setEnabled(enabled);
        runButton.setText(running ? "Pause" : "Play");
        stepButton.setEnabled(enabled && !running);
        saveButton.setEnabled(started);
        if (floodCrossing != null) floodCrossing.setEnabled(editable);
        if (drainCrossing != null) drainCrossing.setEnabled(editable);
        powerButton.setContentDescription("Powers. Selected: " + POWER_NAMES[powerIndex]);
        toolsButton.setContentDescription("Brush. Current: " + brush + " by " + brush);
    }

    private void changeCrossing(boolean flood) {
        if (trial == 0 || !ready() || atlasOpen) return;
        if (!trialPower(host, flood, trial)) {
            status.setText("Power could not be applied.");
            return;
        }
        dirty = true;
        if (trial == 8) {
            refreshSeasonChip();
            status.setText("Season advanced. Step or Play to see how the ponds respond.");
        } else if (trial == 7) {
            status.setText(flood
                    ? (running ? "West grove lit. Watch the nearby foliage."
                            : "West grove lit. Step or Play to watch it spread.")
                    : "Water added to the break. Wet it before lighting the grove.");
        } else if (trial == 6) {
            status.setText(flood
                    ? "Crossing flooded. Expedition needs a dry route."
                    : "Drain applied. Step or Play to let the expedition travel.");
        } else if (trial == 5) {
            status.setText(flood
                    ? "Rain added. Play to watch wetland growth."
                    : "Drought applied. Two casts dry the starting basin.");
        } else if (trial == 4) {
            status.setText(flood
                    ? "Flood added. A dry ford is needed for talks."
                    : "Ford drained. Dry the route, step, then inspect towns.");
        } else if (trial == 3) {
            status.setText(flood
                    ? (running ? "Water added at source. Watch it flow downhill."
                            : "Water added at source. Step to watch it flow downhill.")
                    : "Source drained. Step to watch remaining water flow.");
        } else {
            status.setText(flood
                    ? (trial == 2 ? "Flood applied to the homes. Step to observe relocation."
                            : "Flood applied to the crossing. Step to observe caravans.")
                    : "Drought applied. Repeat if water still blocks passage.");
        }
        requestDraw();
    }

    private boolean stepWorld() {
        if (!ApotheosisBridge.stepSession(session)) return false;
        refreshSeasonChip();
        if (!atlasOpen && ready() && hasWindowFocus() && riverAudio.enabled()) {
            if (riverAudio.beginAcceptedStep(audibleCascadeTick(host))) {
                riverAudio.play(riverAudio.needsSample() ? riverRushPcm() : null);
            }
        }
        return true;
    }

    private void refreshSeasonChip() {
        if (host == 0L || !started) return;
        String label = realmSeasonLabel(host);
        if (label == null || label.length() > 64 || label.indexOf('\n') >= 0 || label.indexOf('\r') >= 0) {
            label = "Season: unavailable";
        } else {
            label = label.trim();
            if (label.isEmpty()) label = "Season: unavailable";
        }
        if (!label.contentEquals(seasonChip.getText())) seasonChip.setText(label);
    }

    private void updateRiverAudibility() {
        if (riverAudio != null) riverAudio.setAudible(ready() && hasWindowFocus() && !atlasOpen);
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

    private void selectedToolStatus() {
        if (atlasOpen) {
            status.setText("World Atlas: tap or pinch to zoom in; use Places for settlements.");
        } else if (tapAction == TAP_POWER) {
            status.setText(POWER_NAMES[powerIndex] + " / " + brush + "x" + brush + " / " + INTENSITY_NAMES[powerIntensity]);
        } else if (tapAction == TAP_OUTPOST) {
            status.setText("Tap dry land near a supplied town. Two existing adults travel there.");
        } else {
            status.setText(lifeActionName() + ". Tap the world.");
        }
        updateControls();
    }

    private void showPowers() {
        if (!ready()) return;
        final String[] groups = {"Shape the land", "Life and healing", "Weather and fire", "Arcane and disasters", "All powers"};
        new AlertDialog.Builder(this).setTitle("God powers").setItems(groups, new DialogInterface.OnClickListener() {
            @Override public void onClick(DialogInterface dialog, int which) {
                if (which == 0) showPowerGroup(groups[which], 0, 8);
                else if (which == 1) showPowerGroup(groups[which], 8, 14);
                else if (which == 2) showPowerGroup(groups[which], 14, 22);
                else if (which == 3) showPowerGroup(groups[which], 22, POWER_IDS.length);
                else if (which == 4) showPowerGroup(groups[which], 0, POWER_IDS.length);
            }
        }).setNegativeButton(android.R.string.cancel, null).show();
    }

    private void showPowerGroup(String title, int start, int end) {
        if (!ready()) return;
        String[] labels = java.util.Arrays.copyOfRange(POWER_NAMES, start, end);
        int selected = powerIndex >= start && powerIndex < end ? powerIndex - start : -1;
        new AlertDialog.Builder(this).setTitle(title).setSingleChoiceItems(labels, selected,
                new DialogInterface.OnClickListener() {
                    @Override public void onClick(DialogInterface dialog, int which) {
                        int index = start + which;
                        if (ready() && index >= start && index < end
                                && ApotheosisBridge.selectPower(session, POWER_IDS[index], brush, powerIntensity)) {
                            powerIndex = index;
                            tapAction = TAP_POWER;
                            castReady = false;
                            selectedToolStatus();
                            requestDraw();
                        }
                        dialog.dismiss();
                    }
                }).setNegativeButton(android.R.string.cancel, null).show();
    }

    private String lifeActionName() {
        int index = tapAction - TAP_SPAWN_BASE;
        if (index >= 0 && index < SPECIES_NAMES.length) return "Place " + SPECIES_NAMES[index];
        return tapAction >= 0 && tapAction < LIFE_ACTIONS.length ? LIFE_ACTIONS[tapAction] : "Life";
    }

    private void setAtlasOpen(boolean open) {
        if (atlasOpen == open) return;
        atlasOpen = open;
        castReady = false;
        surface.setContentDescription(open
                ? "World Atlas. Tap a place or pinch to zoom toward it."
                : "Living Kingdoms Vulkan world. Drag to pan, pinch to zoom, tap to use the selected tool.");
        selectedToolStatus();
    }

    private void showAtlasPlaces() {
        if (!ready() || !atlasOpen || host == 0L) return;
        cancelSurfaceInput();
        final long atlasHost = host;
        final ChronicleRow[] rows = parseSiteRows(worldAtlasPlaces(atlasHost), ATLAS_MAX_CHARS);
        AlertDialog.Builder dialog = new AlertDialog.Builder(this).setTitle("World Atlas places");
        final boolean layerOn = atlasClaims(atlasHost);
        dialog.setNeutralButton(layerOn ? "Hide claims" : "Show claims", new DialogInterface.OnClickListener() {
            @Override public void onClick(DialogInterface ignored, int which) {
                if (!ready() || host != atlasHost || !atlasOpen || !worldAtlasOpen(atlasHost)) return;
                cancelSurfaceInput();
                if (!setAtlasClaims(atlasHost, !layerOn)) return;
                if (layerOn) {
                    selectedToolStatus();
                } else {
                    String summary = atlasClaimSummary(atlasHost);
                    status.setText(summary == null ? "Atlas: political claims visible" : summary);
                }
                requestDraw();
            }
        });
        if (rows == null || rows.length == 0) {
            dialog.setMessage(rows == null ? "Places are unavailable right now." : "No settlements to visit yet.")
                    .setPositiveButton(android.R.string.ok, null).show();
            return;
        }
        String[] labels = new String[rows.length];
        for (int i = 0; i < rows.length; i++) {
            labels[i] = rows[i].label + (rows[i].jumpable ? "\nInhabited settlement" : "\nAbandoned site") + " · Tap to visit";
        }
        dialog.setItems(labels, new DialogInterface.OnClickListener() {
            @Override public void onClick(DialogInterface ignored, int which) {
                if (!ready() || host != atlasHost || !atlasOpen || !worldAtlasOpen(atlasHost)
                        || which < 0 || which >= rows.length) return;
                cancelSurfaceInput();
                ChronicleRow row = rows[which];
                if (focusWorldAtlas(atlasHost, row.id)) {
                    setAtlasOpen(worldAtlasOpen(atlasHost));
                    requestDraw();
                } else {
                    message("That settlement location is not available.");
                }
            }
        }).setNegativeButton(android.R.string.cancel, null).show();
    }

    private void showChronicle() {
        if (!ready() || host == 0L) return;
        castReady = false;
        final long chronicleHost = host;
        String raw = realmChronicle(chronicleHost);
        final ChronicleRow[] rows = parseSiteRows(raw, CHRONICLE_MAX_CHARS);
        AlertDialog.Builder dialog = new AlertDialog.Builder(this).setTitle("World Chronicle");
        if (rows == null) {
            dialog.setMessage("The chronicle is unavailable right now.")
                    .setPositiveButton(android.R.string.ok, null).show();
            return;
        }
        if (rows.length == 0) {
            dialog.setMessage("No events have been recorded in this world yet.")
                    .setPositiveButton(android.R.string.ok, null).show();
            return;
        }
        String[] labels = new String[rows.length];
        for (int i = 0; i < rows.length; i++) {
            labels[i] = rows[i].label + (rows[i].jumpable ? "\nTap to visit" : "\nNo map location");
        }
        dialog.setItems(labels, new DialogInterface.OnClickListener() {
            @Override public void onClick(DialogInterface ignored, int which) {
                if (!ready() || host != chronicleHost || which < 0 || which >= rows.length) return;
                castReady = false;
                ChronicleRow row = rows[which];
                if (!row.jumpable) {
                    new AlertDialog.Builder(ApotheosisActivity.this).setTitle("Chronicle entry")
                            .setMessage(row.label + "\n\nThis event has no map location.")
                            .setPositiveButton(android.R.string.ok, null).show();
                } else if (focusChronicle(chronicleHost, row.id)) {
                    requestDraw();
                } else {
                    message("That event location is no longer available.");
                }
            }
        }).setNegativeButton(android.R.string.cancel, null).show();
    }

    private static ChronicleRow[] parseSiteRows(String raw, int maxChars) {
        // JNI promises bounded ASCII with one ID, flag and label per line.
        if (raw == null || raw.length() > maxChars) return null;
        if (raw.isEmpty()) return new ChronicleRow[0];
        String[] lines = raw.split("\n", -1);
        int count = lines.length;
        if (lines[count - 1].isEmpty()) count--;
        if (count > CHRONICLE_MAX_ROWS) return null;
        ChronicleRow[] rows = new ChronicleRow[count];
        for (int i = 0; i < count; i++) {
            String line = lines[i];
            int tab = line.indexOf('\t');
            if (tab < 1 || tab > 20 || tab + 3 >= line.length() || line.charAt(tab + 2) != '\t') return null;
            char flag = line.charAt(tab + 1);
            if (flag != '0' && flag != '1') return null;
            for (int j = 0; j < tab; j++) {
                char c = line.charAt(j);
                if (c < '0' || c > '9') return null;
            }
            String label = line.substring(tab + 3);
            for (int j = 0; j < label.length(); j++) {
                char c = label.charAt(j);
                if (c < ' ' || c > '~') return null;
            }
            if (label.trim().isEmpty()) return null;
            long id;
            try { id = Long.parseUnsignedLong(line.substring(0, tab)); }
            catch (NumberFormatException e) { return null; }
            if (id == 0L) return null;
            for (int j = 0; j < i; j++) {
                if (rows[j].id == id) return null;
            }
            rows[i] = new ChronicleRow(id, flag == '1', label);
        }
        return rows;
    }

    private static final class ChronicleRow {
        final long id;
        final boolean jumpable;
        final String label;

        ChronicleRow(long id, boolean jumpable, String label) {
            this.id = id;
            this.jumpable = jumpable;
            this.label = label;
        }
    }

    private void showLife() {
        if (!ready()) return;
        int checked = tapAction >= 0 && tapAction < LIFE_ACTIONS.length ? tapAction : -1;
        new AlertDialog.Builder(this).setTitle("Life")
                .setSingleChoiceItems(LIFE_ACTIONS, checked, new DialogInterface.OnClickListener() {
                    @Override public void onClick(DialogInterface dialog, int which) {
                        if (ready() && which >= 0 && which < LIFE_ACTIONS.length) {
                            tapAction = which;
                            castReady = false;
                            selectedToolStatus();
                        }
                        dialog.dismiss();
                    }
                }).setNeutralButton("Species", new DialogInterface.OnClickListener() {
                    @Override public void onClick(DialogInterface dialog, int which) {
                        chooseWildlifeFamily();
                    }
                }).setNegativeButton(android.R.string.cancel, null).show();
    }

    private void chooseWildlifeFamily() {
        if (!ready()) return;
        String[] titles = {"Land animals", "Water creatures", "Birds and pollinators", "Mystical creatures"};
        final int[] bounds = {0, 8, 10, 14, 16};
        new AlertDialog.Builder(this).setTitle("Place wildlife").setItems(titles, new DialogInterface.OnClickListener() {
            @Override public void onClick(DialogInterface family, int which) {
                if (!ready() || which < 0 || which + 1 >= bounds.length) return;
                final int first = bounds[which];
                final int last = bounds[which+1];
                String[] animals = java.util.Arrays.copyOfRange(SPECIES_NAMES, first, last);
                new AlertDialog.Builder(ApotheosisActivity.this).setTitle(titles[which]).setItems(animals,
                        new DialogInterface.OnClickListener() {
                            @Override public void onClick(DialogInterface species, int choice) {
                                if (ready() && choice >= 0 && first + choice < last) {
                                    tapAction = TAP_SPAWN_BASE + first + choice;
                                    castReady = false;
                                    selectedToolStatus();
                                }
                            }
                        }).setNegativeButton(android.R.string.cancel, null).show();
            }
        }).setNegativeButton(android.R.string.cancel, null).show();
    }

    private void useLifeTool(float x, float y) {
        final int action = tapAction;
        final String result = lifeRealm(host, action, x, y);
        if (result == null || result.trim().isEmpty()) {
            status.setText("Life unavailable here. Try another tile.");
            return;
        }
        if (action == TAP_INSPECT || action == TAP_WILDLIFE) {
            new AlertDialog.Builder(this).setTitle("Life inspection")
                    .setMessage(result)
                    .setPositiveButton(android.R.string.ok, null).show();
        } else {
            // Only the native world knows whether the result was an edit or
            // an explanation. Conservatively save/redraw; never claim success here.
            status.setText(result);
            dirty = true;
            requestDraw();
        }
    }

    private void showBrushes() {
        if (!ready() || atlasOpen) return;
        new AlertDialog.Builder(this).setTitle("Tools and kingdom settings")
                .setItems(new String[] {"Brush size", "Intensity: " + INTENSITY_NAMES[powerIntensity],
                        "Motion: " + (cadence.smoothRequested() ? "Smooth" : "Balanced"),
                        "Autonomous outposts: " + (autonomousOutposts(host) ? "On" : "Off"),
                        "River audio: " + (riverAudio.enabled() ? "On" : "Off")},
                        new DialogInterface.OnClickListener() {
                    @Override public void onClick(DialogInterface dialog, int which) {
                        if (which == 0) chooseBrushSize();
                        else if (which == 1) choosePowerIntensity();
                        else if (which == 2) chooseMotionMode();
                        else if (which == 3) chooseAutonomousOutposts();
                        else if (which == 4) chooseRiverAudio();
                    }
                }).setNegativeButton(android.R.string.cancel, null).show();
    }

    private void chooseRiverAudio() {
        if (!ready() || atlasOpen) return;
        final boolean enable = !riverAudio.enabled();
        new AlertDialog.Builder(this).setTitle("River audio")
                .setMessage("Play a short river rush when a nearby cascade flows on a simulation step. "
                        + "Off by default. No music or playback while the game is out of focus.")
                .setPositiveButton(enable ? "Turn on" : "Turn off", new DialogInterface.OnClickListener() {
                    @Override public void onClick(DialogInterface dialog, int which) {
                        if (!ready() || atlasOpen) return;
                        getPreferences(MODE_PRIVATE).edit().putBoolean(RIVER_AUDIO_PREF, enable).apply();
                        riverAudio.setEnabled(enable);
                        updateRiverAudibility();
                    }
                }).setNegativeButton(android.R.string.cancel, null).show();
    }

    private void chooseAutonomousOutposts() {
        if (!ready() || atlasOpen || host == 0L) return;
        final long settingsHost = host;
        final boolean shownAutonomousOutposts = autonomousOutposts(settingsHost);
        new AlertDialog.Builder(this).setTitle("Autonomous outposts")
                .setMessage("When on, mature towns can occasionally supply and send their own expeditions. "
                        + "No input is required. Turning it off stops new automatic departures; "
                        + "expeditions already traveling continue. You can still send expeditions yourself.")
                .setPositiveButton(shownAutonomousOutposts ? "Turn off" : "Turn on",
                        new DialogInterface.OnClickListener() {
                            @Override public void onClick(DialogInterface dialog, int which) {
                                if (!ready() || atlasOpen || host != settingsHost
                                        || worldAtlasOpen(settingsHost)) return;
                                final boolean previous = autonomousOutposts(settingsHost);
                                final boolean desired = !shownAutonomousOutposts;
                                if (previous == desired) return;
                                if (setAutonomousOutposts(settingsHost, desired)
                                        && autonomousOutposts(settingsHost) == desired) {
                                    dirty = true;
                                    message(desired ? "Autonomous outposts on for this world."
                                            : "Autonomous outposts off. Active expeditions continue.");
                                    requestDraw();
                                } else {
                                    message("Autonomous outposts could not be changed.");
                                }
                            }
                        })
                .setNegativeButton(android.R.string.cancel, null).show();
    }

    private void chooseMotionMode() {
        if (!ready() || atlasOpen) return;
        new AlertDialog.Builder(this).setTitle("Motion scheduling")
                .setSingleChoiceItems(new String[] {"Balanced · 30 Hz target",
                        "Smooth · up to 60 Hz target"}, cadence.smoothRequested() ? 1 : 0,
                        new DialogInterface.OnClickListener() {
                            @Override public void onClick(DialogInterface dialog, int which) {
                                if (ready() && !atlasOpen && (which == 0 || which == 1)) {
                                    cadence.setSmooth(which == 1);
                                    requestDraw();
                                    message("Motion target changed. Render load can lower the rate; this is not measured FPS.");
                                }
                                dialog.dismiss();
                            }
                        }).setNegativeButton(android.R.string.cancel, null).show();
    }

    private void choosePowerIntensity() {
        if (!ready()) return;
        new AlertDialog.Builder(this).setTitle("Power intensity").setSingleChoiceItems(INTENSITY_NAMES, powerIntensity,
                new DialogInterface.OnClickListener() {
                    @Override public void onClick(DialogInterface dialog, int which) {
                        if (ready() && which >= 0 && which < INTENSITY_NAMES.length
                                && ApotheosisBridge.selectPower(session, POWER_IDS[powerIndex], brush, which)) {
                            powerIntensity = which;
                            castReady = false;
                            selectedToolStatus();
                            requestDraw();
                        }
                        dialog.dismiss();
                    }
                }).setNegativeButton(android.R.string.cancel, null).show();
    }

    private void chooseBrushSize() {
        if (!ready()) return;
        String[] labels = {"1×1", "3×3", "5×5", "9×9", "15×15"};
        new AlertDialog.Builder(this).setTitle("Brush size").setItems(labels, new DialogInterface.OnClickListener() {
            @Override public void onClick(DialogInterface dialog, int which) {
                if (ready() && which >= 0 && which < BRUSHES.length
                        && ApotheosisBridge.selectPower(session, POWER_IDS[powerIndex], BRUSHES[which], powerIntensity)) {
                    brush = BRUSHES[which];
                    selectedToolStatus();
                    requestDraw();
                }
            }
        }).setNegativeButton(android.R.string.cancel, null).show();
    }

    private void installGestures() {
        ScaleGestureDetector scaling = new ScaleGestureDetector(this,
                new ScaleGestureDetector.SimpleOnScaleGestureListener() {
                    @Override public boolean onScale(ScaleGestureDetector detector) {
                        if (!sameSurfaceGesture()) return false;
                        if (zoomRealm(host, detector.getScaleFactor(),
                                detector.getFocusX() * sx(), detector.getFocusY() * sy())) {
                            setAtlasOpen(worldAtlasOpen(host));
                            requestDraw();
                        }
                        return true;
                    }
                });
        scaling.setQuickScaleEnabled(false);
        GestureDetector gestures = new GestureDetector(this, new GestureDetector.SimpleOnGestureListener() {
            @Override public boolean onDown(MotionEvent e) { return true; }
            @Override public boolean onScroll(MotionEvent start, MotionEvent end, float dx, float dy) {
                castReady = false;
                if (sameSurfaceGesture() && !atlasOpen && !multiTouch
                        && panRealm(host, -dx * sx(), -dy * sy())) requestDraw();
                return true;
            }
            @Override public boolean onSingleTapUp(MotionEvent e) {
                if (!castReady || multiTouch || !sameSurfaceGesture()) return true;
                final boolean nativeAtlas = worldAtlasOpen(host);
                setAtlasOpen(nativeAtlas);
                if (nativeAtlas != atlasAtDown) return true;
                final float x = e.getX() * sx(), y = e.getY() * sy();
                if (nativeAtlas) {
                    if (touchWorldAtlas(host, x, y)) requestDraw();
                    setAtlasOpen(worldAtlasOpen(host));
                    return true; // Never cast when the gesture began in Atlas.
                } else if (tapAction != TAP_POWER) {
                    useLifeTool(x, y);
                } else if (castRealm(host, x, y)) {
                    dirty = true;
                    if (POWER_IDS[powerIndex] == POWER_TURN_SEASON) refreshSeasonChip();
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
                    long[] proof = ready() ? realmProof(host) : null;
                    surfaceGesture = proof != null && proof.length >= 4 && proof[0] != 0L;
                    castReady = surfaceGesture;
                    atlasAtDown = atlasOpen;
                    if (surfaceGesture) {
                        gestureEpoch = proof[1];
                        gestureGeneration = proof[2];
                    }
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
                if (action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_CANCEL) cancelSurfaceInput();
                return true;
            }
        });
        surface.addOnLayoutChangeListener(new View.OnLayoutChangeListener() {
            @Override public void onLayoutChange(View v, int l, int t, int r, int b,
                    int oldL, int oldT, int oldR, int oldB) {
                if (l != oldL || t != oldT || r != oldR || b != oldB) cancelSurfaceInput();
            }
        });
    }

    private void cancelSurfaceInput() {
        castReady = false;
        surfaceGesture = false;
    }

    private boolean sameSurfaceGesture() {
        if (!ready() || !surfaceGesture) return false;
        long[] proof = realmProof(host);
        if (proof == null || proof.length < 4 || proof[0] == 0L
                || proof[1] != gestureEpoch || proof[2] != gestureGeneration) {
            cancelSurfaceInput();
            return false;
        }
        return true;
    }

    private float sx() { return (float) width / Math.max(1, surface.getWidth()); }
    private float sy() { return (float) height / Math.max(1, surface.getHeight()); }

    private void connectIfReady() {
        cancelSurfaceInput();
        if (!resumed || !started || holder == null || width <= 0 || height <= 0
                || !holder.getSurface().isValid()) return;
        cancelPresentation();
        proven = false;
        riverAudio.setAudible(false);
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
        if (!resumed || !attached) return;
        ui.removeCallbacks(retryFrame);
        if (framePosted && !idleFramePosted) return;
        if (framePosted) choreographer.removeFrameCallback(presentationFrame);
        scheduleUrgentFrame(0);
    }

    private void scheduleUrgentFrame(long minDelayMs) {
        idleFramePosted = false;
        framePosted = true;
        // A press can replace a delayed idle redraw, but a 120 Hz Fold must not
        // accidentally double packet work during pan or pinch.
        long delayMs = ready() ? Math.max(minDelayMs, cadence.urgentDelayMs(System.nanoTime())) : 0;
        choreographer.postFrameCallbackDelayed(presentationFrame, delayMs);
    }

    private void scheduleIdleFrame(long minDelayMs) {
        if (!ready() || framePosted) return;
        framePosted = idleFramePosted = true;
        long delayMs = Math.max(minDelayMs, cadence.idleDelayMs(System.nanoTime()));
        choreographer.postFrameCallbackDelayed(presentationFrame, delayMs);
    }

    private void cancelPresentation() {
        if (choreographer != null) choreographer.removeFrameCallback(presentationFrame);
        ui.removeCallbacks(retryFrame);
        framePosted = idleFramePosted = false;
        cadence.clearDeadline();
    }

    private void dispatchFrame(long frameTimeNanos) {
        if (!resumed || !attached) return;
        final long[] result = realmProof(host);
        if (result != null && result[0] != 0 && result[3] > initialPresent) {
            if (!proven) {
                proven = true;
                refreshSeasonChip();
                setAtlasOpen(worldAtlasOpen(host));
                selectedToolStatus();
                if (firstNamedCheckpoint) {
                    status.setText("New realm not saved. Save to retry.");
                } else if (atlasOpen) {
                    // The restored presentation may already be in Atlas.
                } else if (trial == 3) {
                    status.setText("Watercourse: add water once at the source, then Step to watch it flow downhill.");
                } else if (trial == 4) {
                    status.setText("Border Accord: keep the ford dry. Step, then inspect towns.");
                    if (scenarioIntroPending) {
                        scenarioIntroPending = false;
                        new AlertDialog.Builder(this).setTitle("Border Accord")
                                .setMessage("This test starts with a border conflict and provisions supplied "
                                        + "to both towns. Keep the ford dry, step several times, then use "
                                        + "Life > Inspect a settlement to check trust and treaty status.")
                                .setPositiveButton(android.R.string.ok, null).show();
                    }
                } else if (trial == 5) {
                    status.setText("Wetland Nursery: Play, then use Life > Inspect.");
                    if (scenarioIntroPending) {
                        scenarioIntroPending = false;
                        new AlertDialog.Builder(this).setTitle("Wetland Nursery")
                                .setMessage("This test starts with a prepared basin and one Shoal Glimmer. "
                                        + "Play to let the wetland grow and produce food. "
                                        + "Use Life > Inspect to check the wetland and its fish. "
                                        + "Rain wets the basin; two Drain basin casts dry it at the start.")
                                .setPositiveButton(android.R.string.ok, null).show();
                    }
                } else if (trial == 6) {
                    status.setText("Founders’ Road: choose Life > Send outpost expedition.");
                    if (scenarioIntroPending) {
                        scenarioIntroPending = false;
                        new AlertDialog.Builder(this).setTitle("Founders’ Road")
                                .setMessage("This test starts with one supplied town. Choose Life > Send outpost "
                                        + "expedition and tap the prepared site (120, 112), eight tiles east "
                                        + "of the starter town. Two existing adults walk there; a new town "
                                        + "does not appear instantly. Use Step or Play to advance their journey, "
                                        + "then Life > Inspect a settlement to check the expedition.")
                                .setPositiveButton(android.R.string.ok, null).show();
                    }
                } else if (trial == 7) {
                    status.setText("Firebreak: wet the break, ignite the west grove, then Step or Play.");
                    if (scenarioIntroPending) {
                        scenarioIntroPending = false;
                        new AlertDialog.Builder(this).setTitle("Firebreak")
                                .setMessage("In this sandbox, fire spreads through nearby dry foliage. "
                                        + "Use Wet the break before Ignite west grove to interrupt its route. "
                                        + "Then use Step or Play to watch what happens.")
                                .setPositiveButton(android.R.string.ok, null).show();
                    }
                } else if (trial == 8) {
                    status.setText("Turning Year: Advance Season, then Step or Play.");
                    if (scenarioIntroPending) {
                        scenarioIntroPending = false;
                        new AlertDialog.Builder(this).setTitle("Turning Year")
                                .setMessage("This sandbox has two ponds for comparison. Use Advance Season "
                                        + "to turn the year by one season, then Step or Play to see how "
                                        + "each pond responds. The calendar shows the world's season and time left.")
                                .setPositiveButton(android.R.string.ok, null).show();
                    }
                }
                Log.i(TAG, "DMR3 Vulkan present accepted from Apotheosis Activity: epoch=" + result[1]
                        + " generation=" + result[2] + " count=" + result[3]);
            }
        } else if (proven) {
            proven = false;
            cancelSurfaceInput();
            stopPlaying();
            proofDeadline = SystemClock.uptimeMillis() + RENDER_TIMEOUT_MS;
            status.setText("Waiting for Vulkan after surface change…");
        }
        final long packetStartedNs = System.nanoTime();
        if (!drawRealm(host)) {
            proven = false;
            stopPlaying();
            status.setText("Living Kingdoms frame rejected · Return to Pantheon");
            return;
        }
        if (!proven) {
            if (SystemClock.uptimeMillis() < proofDeadline) {
                ui.postDelayed(retryFrame, RETRY_INTERVAL_MS);
            } else {
                status.setText("No fresh Vulkan frame · Return to Pantheon");
            }
        } else {
            // Water stays animated while the simulation is paused. This neither
            // advances the world nor marks the authoritative save as dirty.
            cadence.packetPosted(frameTimeNanos, System.nanoTime() - packetStartedNs);
            scheduleIdleFrame(1);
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
        proven = false;
        riverAudio.setAudible(false);
        stopPlaying();
        cancelPresentation();
        cancelSurfaceInput();
        attached = proven = false;
        holder = null;
        width = height = 0;
        if (host != 0L) detachRealm(host);
        updateControls();
    }
    @Override public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        updateRiverAudibility();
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
        cancelPresentation();
        cancelSurfaceInput();
        proven = false;
        if (host != 0L) pauseRealm(host, true);
        if (started && dirty) saveWorld();
        super.onPause();
    }
    @Override protected void onDestroy() {
        cancelPresentation();
        riverAudio.release();
        ui.removeCallbacksAndMessages(null);
        surface.getHolder().removeCallback(this);
        if (host != 0L) {
            detachRealm(host);
            destroyRealm(host);
        }
        host = session = 0L;
        super.onDestroy();
    }

    @Override protected void onSaveInstanceState(Bundle state) {
        super.onSaveInstanceState(state);
        if (shelfEntry != null) state.putString(STATE_SHELF_ID, shelfEntry.id);
    }

    private byte[] readWorld() throws IOException {
        try (FileInputStream input = openCheckpointForRead()) {
            final byte[] block = new byte[8192];
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            for (int size; (size = input.read(block)) != -1; ) {
                if (size > MAX_SAVE_BYTES - bytes.size()) throw new IOException("Oversize DME5");
                bytes.write(block, 0, size);
            }
            if (bytes.size() == 0) throw new IOException("Empty DME5");
            return bytes.toByteArray();
        } catch (FileNotFoundException missing) {
            if (shelfEntry != null || worldFile.getBaseFile().exists()
                    || new File(worldFile.getBaseFile().getPath() + ".bak").exists()
                    || new File(worldFile.getBaseFile().getPath() + ".new").exists()) throw missing;
            return null;
        }
    }

    private FileInputStream openCheckpointForRead() throws IOException {
        // The shelf does not invoke AtomicFile.openRead: that can consume
        // recovery files before Rust has validated a checkpoint.
        return shelfEntry == null ? worldFile.openRead()
                : new FileInputStream(shelf.readableCheckpoint(shelfEntry));
    }

    private boolean saveWorld() {
        if (!started || session == 0L) return false;
        byte[] snapshot = ApotheosisBridge.saveDme5(session);
        if (snapshot == null || snapshot.length < 4 || snapshot.length > MAX_SAVE_BYTES
                || snapshot[0] != 'D' || snapshot[1] != 'M' || snapshot[2] != 'E' || snapshot[3] != '5') {
            message("Living Kingdoms save rejected. The previous file was not changed.");
            return false;
        }
        FileOutputStream output = null;
        try {
            if (shelf != null) {
                if (shelfEntry == null) {
                    // Reserve a UUID only after the native snapshot passes the
                    // same envelope checks as every authoritative save.
                    shelfEntry = shelf.reserve(pendingRealmName);
                    getIntent().removeExtra(EXTRA_NEW_REALM);
                    getIntent().putExtra(EXTRA_SHELF_ID, shelfEntry.id);
                    pendingRealmName = null;
                }
                worldFile = new AtomicFile(shelf.checkedCheckpoint(shelfEntry));
            }
            output = worldFile.startWrite();
            output.write(snapshot);
            worldFile.finishWrite(output);
            output = null;
            // AtomicFile may log a failed rename without throwing. Do not
            // acknowledge success unless the exact checkpoint can be reopened.
            if (!verifySavedBytes(snapshot)) throw new IOException("Could not verify written DME5");
            dirty = false;
            if (firstNamedCheckpoint) {
                firstNamedCheckpoint = false;
                message(shelfEntry.title + " created and saved.");
            }
            return true;
        } catch (IOException failure) {
            if (output != null) worldFile.failWrite(output);
            Log.w(TAG, "Could not save separate Apotheosis file", failure);
            message("The Living Kingdoms realm could not be saved.");
            return false;
        }
    }

    private boolean verifySavedBytes(byte[] expected) throws IOException {
        try (FileInputStream input = openCheckpointForRead()) {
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
