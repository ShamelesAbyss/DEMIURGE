package com.shamelessabyss.demiurge;

import android.app.Activity;
import android.app.AlertDialog;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.text.Editable;
import android.text.TextWatcher;
import android.view.Gravity;
import android.widget.ArrayAdapter;
import android.widget.Button;
import android.widget.EditText;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ListView;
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

    public interface OnCreateWorld {
        void create(long seed, int sizePreset, int archetype);
    }

    public static void showCosmogenesisDialog(Activity activity, OnCreateWorld callback) {
        LinearLayout root = new LinearLayout(activity);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setPadding(32, 24, 32, 24);
        root.setBackgroundColor(BG_DARK);

        TextView title = new TextView(activity);
        title.setText("COSMOGENESIS — CREATE REALM");
        title.setTextColor(GOLD);
        title.setTextSize(17f);
        title.setGravity(Gravity.CENTER_HORIZONTAL);
        root.addView(title);

        ImageView preview = new ImageView(activity);
        preview.setPadding(0, 16, 0, 16);
        preview.setMinimumHeight(260);
        root.addView(preview);

        EditText seedInput = new EditText(activity);
        seedInput.setText("4507");
        seedInput.setTextColor(TEXT_LIGHT);
        seedInput.setHint("World Seed");
        root.addView(seedInput);

        Spinner sizeSpinner = new Spinner(activity);
        sizeSpinner.setAdapter(new ArrayAdapter<>(activity, android.R.layout.simple_spinner_dropdown_item, SIZES));
        sizeSpinner.setSelection(1);
        root.addView(sizeSpinner);

        Spinner archSpinner = new Spinner(activity);
        archSpinner.setAdapter(new ArrayAdapter<>(activity, android.R.layout.simple_spinner_dropdown_item, ARCHETYPES));
        root.addView(archSpinner);

        final Runnable refresh = new Runnable() {
            @Override public void run() {
                long seed;
                try { seed = Long.parseLong(seedInput.getText().toString().trim()); }
                catch (NumberFormatException e) { seed = 4507L; }
                byte[] rgba = ApotheosisBridge.cosmogenesisPreview(
                        seed, sizeSpinner.getSelectedItemPosition(), archSpinner.getSelectedItemPosition(),
                        52, 55, 0, 5, 128, 128);
                if (rgba != null && rgba.length == 128 * 128 * 4) {
                    Bitmap bmp = Bitmap.createBitmap(128, 128, Bitmap.Config.ARGB_8888);
                    bmp.copyPixelsFromBuffer(ByteBuffer.wrap(rgba));
                    preview.setImageBitmap(Bitmap.createScaledBitmap(bmp, 384, 384, false));
                }
            }
        };

        Button previewBtn = new Button(activity);
        previewBtn.setText("REFRESH PREVIEW");
        previewBtn.setOnClickListener(new android.view.View.OnClickListener() {
            @Override public void onClick(android.view.View v) { refresh.run(); }
        });
        root.addView(previewBtn);

        refresh.run();

        new AlertDialog.Builder(activity)
                .setView(root)
                .setPositiveButton("FORGE WORLD", new android.content.DialogInterface.OnClickListener() {
                    @Override public void onClick(android.content.DialogInterface d, int w) {
                        long seed;
                        try { seed = Long.parseLong(seedInput.getText().toString().trim()); }
                        catch (NumberFormatException e) { seed = 4507L; }
                        callback.create(seed, sizeSpinner.getSelectedItemPosition(), archSpinner.getSelectedItemPosition());
                    }
                })
                .setNegativeButton("CANCEL", null)
                .show();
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
