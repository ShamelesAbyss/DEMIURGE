package com.shamelessabyss.demiurge;

import android.app.Activity;
import android.app.AlertDialog;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.text.Editable;
import android.text.TextWatcher;
import android.view.Gravity;
import android.widget.AdapterView;
import android.widget.ArrayAdapter;
import android.widget.Button;
import android.widget.EditText;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ListView;
import android.widget.ScrollView;
import android.widget.SeekBar;
import android.widget.Spinner;
import android.widget.TextView;
import java.nio.ByteBuffer;

/**
 * SOVEREIGN — Premium dark-celestial Android menu screens for Operation Apotheosis:
 * Main Menu, Cosmogenesis World Creation (with live Rust cartographic preview),
 * Searchable God-Power Library (48 powers), Graphics/AEGIS & Audio Settings,
 * and opt-in ORACLE Diagnostics.
 */
public final class SovereignMenus {
    private static final String[] SIZES = {
            "Tiny (256x256)", "Small (512x512)", "Medium (1024x1024)",
            "Large (2048x2048)", "Huge (4096x4096)", "Titanic (8192x8192)"
    };
    private static final String[] ARCHETYPES = {
            "Continents", "Archipelago", "Supercontinent", "Island Chain",
            "Inland Sea", "Volcanic Rift", "Fjordlands", "Pangea Ring"
    };
    private static final String[] PROFILES = {
            "Efficiency", "Balanced", "Performance", "Overdrive", "Auto Adaptive (AEGIS)"
    };
    private static final int BG_DARK = Color.rgb(14, 19, 30);
    private static final int GOLD = Color.rgb(228, 190, 108);
    private static final int TEXT_LIGHT = Color.rgb(232, 236, 244);

    private SovereignMenus() {}

    // Match WorldGenSettings::sanitized and the native defaults.
    private static final int MIN_LAND = 10, MAX_LAND = 92, DEFAULT_LAND = 52;
    private static final int DEFAULT_WILDLIFE = 60;
    private static final int DEFAULT_SETTLEMENTS = 35;
    private static final int PREVIEW_EDGE = 128;

    public interface OnCreateWorld {
        void create(long seed, int sizePreset, int archetype, int landPercent, int wildlifeDensity, int civDensity);
    }

    public static void showCosmogenesisDialog(Activity activity, OnCreateWorld callback) {
        ScrollView scroll = new ScrollView(activity);
        scroll.setFillViewport(true);
        scroll.setBackgroundColor(BG_DARK);
        LinearLayout root = new LinearLayout(activity);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setPadding(dp(activity, 18), dp(activity, 12), dp(activity, 18), dp(activity, 14));
        root.setFocusableInTouchMode(true);
        scroll.addView(root, new ScrollView.LayoutParams(-1, -2));

        TextView title = worldLabel(activity, "COSMOGENESIS", GOLD, 18f);
        title.setGravity(Gravity.CENTER_HORIZONTAL);
        root.addView(title);

        ImageView preview = new ImageView(activity);
        preview.setScaleType(ImageView.ScaleType.FIT_CENTER);
        preview.setContentDescription("Terrain preview of the proposed world");
        root.addView(preview, new LinearLayout.LayoutParams(-1, dp(activity, 140)));
        TextView previewStatus = worldLabel(activity, "Terrain preview only. Wildlife and settlement camps are not shown.",
                TEXT_LIGHT, 13f);
        previewStatus.setAccessibilityLiveRegion(android.view.View.ACCESSIBILITY_LIVE_REGION_POLITE);
        root.addView(previewStatus);

        EditText seedInput = new EditText(activity);
        seedInput.setText("4507");
        seedInput.setHint("World seed");
        seedInput.setContentDescription("World seed");
        seedInput.setSingleLine();
        seedInput.setInputType(android.text.InputType.TYPE_CLASS_NUMBER
                | android.text.InputType.TYPE_NUMBER_FLAG_SIGNED);
        seedInput.setTextColor(TEXT_LIGHT);
        root.addView(seedInput);

        TextView sizeLabel = worldLabel(activity, "World size", TEXT_LIGHT, 14f);
        root.addView(sizeLabel);
        Spinner sizeSpinner = new Spinner(activity);
        sizeSpinner.setId(android.view.View.generateViewId());
        sizeLabel.setLabelFor(sizeSpinner.getId());
        sizeSpinner.setAdapter(new ArrayAdapter<>(activity, android.R.layout.simple_spinner_dropdown_item, SIZES));
        sizeSpinner.setSelection(1);
        root.addView(sizeSpinner);

        TextView archLabel = worldLabel(activity, "World shape", TEXT_LIGHT, 14f);
        root.addView(archLabel);
        Spinner archSpinner = new Spinner(activity);
        archSpinner.setId(android.view.View.generateViewId());
        archLabel.setLabelFor(archSpinner.getId());
        archSpinner.setAdapter(new ArrayAdapter<>(activity, android.R.layout.simple_spinner_dropdown_item, ARCHETYPES));
        root.addView(archSpinner);

        TextView landValue = worldLabel(activity, "Land balance: " + DEFAULT_LAND, GOLD, 15f);
        root.addView(landValue);
        SeekBar land = new SeekBar(activity);
        land.setMin(MIN_LAND);
        land.setMax(MAX_LAND);
        land.setProgress(DEFAULT_LAND);
        land.setContentDescription("Land balance. Higher values favor land, lower values favor water.");
        root.addView(land);

        TextView wildlifeValue = worldLabel(activity, "Starting wildlife: " + DEFAULT_WILDLIFE,
                GOLD, 15f);
        root.addView(wildlifeValue);
        SeekBar wildlife = new SeekBar(activity);
        wildlife.setMax(100);
        wildlife.setProgress(DEFAULT_WILDLIFE);
        wildlife.setContentDescription("Starting wildlife. Zero starts with no wild creatures.");
        root.addView(wildlife);
        root.addView(worldLabel(activity, "0 starts with no wild creatures.", TEXT_LIGHT, 13f));

        TextView settlementValue = worldLabel(activity, "Starting settlements: " + DEFAULT_SETTLEMENTS + " / 100",
                GOLD, 15f);
        root.addView(settlementValue);
        SeekBar settlements = new SeekBar(activity);
        settlements.setMax(100);
        settlements.setProgress(DEFAULT_SETTLEMENTS);
        settlements.setContentDescription("Starting settlements. Zero starts with no settlement camps.");
        root.addView(settlements);
        root.addView(worldLabel(activity, "Places real camps when the world starts. 0 starts without camps.",
                TEXT_LIGHT, 13f));
        settlements.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
            @Override public void onProgressChanged(SeekBar bar, int value, boolean fromUser) {
                settlementValue.setText(value == 0 ? "Starting settlements: 0 (no camps)"
                        : "Starting settlements: " + value + " / 100");
            }
            @Override public void onStartTrackingTouch(SeekBar bar) {}
            @Override public void onStopTrackingTouch(SeekBar bar) {}
        });

        final Runnable markStale = new Runnable() {
            @Override public void run() {
                previewStatus.setText("Terrain settings changed. Refresh the preview.");
            }
        };
        land.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
            @Override public void onProgressChanged(SeekBar bar, int value, boolean fromUser) {
                landValue.setText("Land balance: " + value);
                markStale.run();
            }
            @Override public void onStartTrackingTouch(SeekBar bar) {}
            @Override public void onStopTrackingTouch(SeekBar bar) {}
        });
        wildlife.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
            @Override public void onProgressChanged(SeekBar bar, int value, boolean fromUser) {
                wildlifeValue.setText(value == 0 ? "Starting wildlife: 0 (empty)"
                        : "Starting wildlife: " + value);
            }
            @Override public void onStartTrackingTouch(SeekBar bar) {}
            @Override public void onStopTrackingTouch(SeekBar bar) {}
        });
        seedInput.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int start, int count, int after) {}
            @Override public void onTextChanged(CharSequence s, int start, int before, int count) { markStale.run(); }
            @Override public void afterTextChanged(Editable text) {}
        });

        Button previewBtn = new Button(activity);
        previewBtn.setText("Refresh terrain preview");
        previewBtn.setOnClickListener(new android.view.View.OnClickListener() {
            @Override public void onClick(android.view.View v) {
                refreshWorldPreview(preview, previewStatus, seedInput, sizeSpinner, archSpinner, land);
            }
        });
        root.addView(previewBtn);

        AlertDialog dialog = new AlertDialog.Builder(activity)
                .setView(scroll)
                .setPositiveButton("Forge world", null)
                .setNegativeButton("Cancel", null)
                .create();
        root.requestFocus();
        dialog.show();
        dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(new android.view.View.OnClickListener() {
            @Override public void onClick(android.view.View v) {
                Long seed = readWorldSeed(seedInput);
                if (seed == null) return;
                dialog.dismiss();
                callback.create(seed, sizeSpinner.getSelectedItemPosition(), archSpinner.getSelectedItemPosition(),
                        land.getProgress(), wildlife.getProgress(), settlements.getProgress());
            }
        });
        AdapterView.OnItemSelectedListener terrainChanged = new AdapterView.OnItemSelectedListener() {
            @Override public void onItemSelected(AdapterView<?> view, android.view.View item, int position, long id) {
                markStale.run();
            }
            @Override public void onNothingSelected(AdapterView<?> view) { markStale.run(); }
        };
        sizeSpinner.setOnItemSelectedListener(terrainChanged);
        archSpinner.setOnItemSelectedListener(terrainChanged);
        // Wait for the first layout and default Spinner callbacks. The sliders
        // only update labels; they do not call into native terrain generation.
        scroll.post(new Runnable() {
            @Override public void run() {
                if (dialog.isShowing()) {
                    refreshWorldPreview(preview, previewStatus, seedInput, sizeSpinner, archSpinner, land);
                }
            }
        });
    }

    private static TextView worldLabel(Activity activity, String text, int color, float sp) {
        TextView label = new TextView(activity);
        label.setText(text);
        label.setTextColor(color);
        label.setTextSize(sp);
        return label;
    }

    private static int dp(Activity activity, int value) {
        return Math.round(value * activity.getResources().getDisplayMetrics().density);
    }

    private static Long readWorldSeed(EditText input) {
        try {
            return Long.parseLong(input.getText().toString().trim());
        } catch (NumberFormatException e) {
            input.setError("Enter a whole-number seed in the supported range.");
            return null;
        }
    }

    private static void refreshWorldPreview(ImageView preview, TextView status, EditText seedInput,
            Spinner sizeSpinner, Spinner archSpinner, SeekBar land) {
        Long seed = readWorldSeed(seedInput);
        if (seed == null) return;
        byte[] rgba = ApotheosisBridge.cosmogenesisPreview(
                seed, sizeSpinner.getSelectedItemPosition(), archSpinner.getSelectedItemPosition(),
                land.getProgress(), 55, 0, 5, PREVIEW_EDGE, PREVIEW_EDGE);
        if (rgba == null || rgba.length != PREVIEW_EDGE * PREVIEW_EDGE * 4) {
            preview.setImageDrawable(null);
            status.setText("Terrain preview unavailable. Try refreshing.");
            return;
        }
        Bitmap bitmap = Bitmap.createBitmap(PREVIEW_EDGE, PREVIEW_EDGE, Bitmap.Config.ARGB_8888);
        bitmap.copyPixelsFromBuffer(ByteBuffer.wrap(rgba));
        preview.setImageBitmap(bitmap);
        status.setText("Terrain preview only. Wildlife and settlement camps are not shown.");
    }

    public static void showPowerLibrary(Activity activity, long sessionHandle) {
        LinearLayout root = new LinearLayout(activity);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setPadding(24, 18, 24, 18);
        root.setBackgroundColor(BG_DARK);

        EditText search = new EditText(activity);
        search.setHint("Search 48 god powers (meteor, rain, aether, heal...)");
        search.setTextColor(TEXT_LIGHT);
        root.addView(search);

        ListView list = new ListView(activity);
        root.addView(list);

        final Runnable populate = new Runnable() {
            @Override public void run() {
                final byte[] ids = ApotheosisBridge.searchPowers(search.getText().toString());
                String[] labels = new String[ids != null ? ids.length : 0];
                for (int i = 0; i < labels.length; i++) {
                    labels[i] = "Power #" + (ids[i] & 0xFF);
                }
                list.setAdapter(new ArrayAdapter<>(activity, android.R.layout.simple_list_item_1, labels));
                list.setOnItemClickListener(new android.widget.AdapterView.OnItemClickListener() {
                    @Override public void onItemClick(android.widget.AdapterView<?> p, android.view.View v, int pos, long id) {
                        if (ids != null && pos < ids.length) {
                            ApotheosisBridge.selectPower(sessionHandle, ids[pos] & 0xFF, 3, 1);
                        }
                    }
                });
            }
        };
        search.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int start, int count, int after) {}
            @Override public void onTextChanged(CharSequence s, int start, int before, int count) { populate.run(); }
            @Override public void afterTextChanged(Editable s) {}
        });
        populate.run();

        new AlertDialog.Builder(activity)
                .setTitle("DIVINITY POWER LIBRARY")
                .setView(root)
                .setNegativeButton("CLOSE", null)
                .show();
    }

    public static void showSettingsDialog(Activity activity, long sessionHandle, EuphoniaAudioEngine audio) {
        LinearLayout root = new LinearLayout(activity);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setPadding(28, 20, 28, 20);
        root.setBackgroundColor(BG_DARK);

        TextView label = new TextView(activity);
        label.setText("AEGIS PERFORMANCE PROFILE");
        label.setTextColor(GOLD);
        root.addView(label);

        Spinner prof = new Spinner(activity);
        prof.setAdapter(new ArrayAdapter<>(activity, android.R.layout.simple_spinner_dropdown_item, PROFILES));
        prof.setSelection(4);
        root.addView(prof);

        TextView mLabel = new TextView(activity);
        mLabel.setText("EUPHONIA MASTER VOLUME");
        mLabel.setTextColor(GOLD);
        mLabel.setPadding(0, 18, 0, 0);
        root.addView(mLabel);

        SeekBar vol = new SeekBar(activity);
        vol.setMax(100);
        vol.setProgress(80);
        root.addView(vol);

        new AlertDialog.Builder(activity)
                .setTitle("SOVEREIGN SETTINGS")
                .setView(root)
                .setPositiveButton("APPLY", new android.content.DialogInterface.OnClickListener() {
                    @Override public void onClick(android.content.DialogInterface d, int w) {
                        if (sessionHandle != 0) {
                            ApotheosisBridge.setGovernorMode(sessionHandle, prof.getSelectedItemPosition());
                        }
                        if (audio != null) {
                            float m = vol.getProgress() / 100.0f;
                            audio.setVolumes(m, 0.55f, 0.70f, 0.85f, 0.65f, m <= 0.01f);
                        }
                    }
                })
                .setNegativeButton("CANCEL", null)
                .show();
    }
}
