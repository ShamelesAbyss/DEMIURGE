package com.shamelessabyss.demiurge;

import java.io.IOException;
import java.io.InputStream;
import java.util.Arrays;

/** Only the user-chosen stream can be read. No live world or writer is accepted. */
final class WorldBackupInspector {
    interface Source {
        InputStream open() throws IOException;
    }

    interface Describe {
        String describe(byte[] payload);
    }

    static final String INVALID = "Not a valid DEMIURGE world backup.";
    static final String UNREADABLE = "Could not read this backup.";
    static final String TOO_LARGE = "This file exceeds the DEMIURGE backup size limit.";

    static final class Inspection {
        final String summary;
        // Non-null only after full native validation. Only the explicit
        // restore flow receives these exact bytes; it never reopens a URI.
        final byte[] checkedPayload;

        Inspection(String summary, byte[] checkedPayload) {
            this.summary = summary;
            this.checkedPayload = checkedPayload;
        }
    }

    static final class ReplacementPreview {
        final String message;
        final boolean canReplace;

        ReplacementPreview(String message, boolean canReplace) {
            this.message = message;
            this.canReplace = canReplace;
        }
    }

    static ReplacementPreview compareNamedCopy(String label, Inspection live, Inspection copy) {
        if (live == null || live.checkedPayload == null || copy == null || copy.checkedPayload == null) {
            return new ReplacementPreview("Both worlds must pass validation before switching. Nothing was replaced.", false);
        }
        if (java.util.Arrays.equals(live.checkedPayload, copy.checkedPayload)) {
            return new ReplacementPreview("This copy matches your current world exactly. Nothing was replaced.", false);
        }
        return new ReplacementPreview(
                "This will replace your current world and open the named copy paused. "
                + "Your current world will be kept and verified as Previous world first. "
                + "The named copy will not change.\n\n"
                + "CURRENT WORLD · AT PREVIEW\n" + live.summary.trim() + "\n\n"
                + "NAMED COPY · " + label + "\n" + copy.summary.trim(), true);
    }

    private WorldBackupInspector() {}

    /** Measured safe-area dimensions, not display or swapchain dimensions. */
    static int fileRowHeightPx(int width, int height, float density) {
        if (!(density > 0f && density <= 10f) || width < 0 || height < 0) return 0;
        int row = Math.round(56 * density);
        int minWorld = Math.max(220, Math.round(240 * density));
        return width >= Math.round(184 * density) && height >= minWorld + row ? row : 0;
    }

    static final int ACTIVE_WORLD_ROW = 0;

    private static int namedCopyOffset(int count) {
        return count < WorldCatalog.MAX_WORLDS ? 2 : 1;
    }

    static boolean isSeedWorldRow(int row, int count) {
        return row == 1 && namedCopyOffset(count) == 2;
    }

    static String[] worldListLabels(String[] namedWorlds) {
        int offset = namedCopyOffset(namedWorlds.length);
        String[] labels = new String[namedWorlds.length + offset];
        labels[ACTIVE_WORLD_ROW] = "Active world info";
        if (offset == 2) labels[1] = "Create seeded copy…";
        for (int i = 0; i < namedWorlds.length; i++) labels[i + offset] = "Copy: " + namedWorlds[i];
        return labels;
    }

    static int namedCopyIndex(int row, int count) {
        int offset = namedCopyOffset(count);
        return row >= offset && row < count + offset ? row - offset : -1;
    }

    /** Parses all unsigned decimal seed bits into the Java long carried over JNI. */
    static Long parseWorldSeed(String text) {
        if (text == null || text.isEmpty() || text.length() > 20) return null;
        for (int i = 0; i < text.length(); i++) {
            char c = text.charAt(i);
            if (c < '0' || c > '9') return null;
        }
        try {
            return Long.valueOf(Long.parseUnsignedLong(text, 10));
        } catch (NumberFormatException overflow) {
            return null;
        }
    }

    static String activeWorldMessage(Inspection info) {
        return info != null && info.checkedPayload != null
                ? info.summary.trim() : "The active world could not be read.";
    }

    static String editorControlsGuide() {
        return "PAN & INSPECT\nDrag to move the view. Pinch to zoom. "
                + "With Pan selected, tap wildlife or a camp to inspect it."
                + "\n\nPAINT\nSelect Water, Forest or Lava, then tap Paint to cycle sizes. "
                + "R0 paints one tile; R1 paints up to 5; R2 paints up to 13. "
                + "Water and Lava still affect one tile inside the Lab."
                + "\n\nSURFACE LAB\nChoose Step and tap the map to start the Lab. Tap inside its amber boundary to advance one tick. "
                + "Use the clock to run or pause time. Rain can start a paused Lab. With a Lab active, Rain, Ignite and Drain stay inside its amber boundary."
                + "\n\nMETEOR\nSelect Meteor and tap the map. It adds hot lava and can ignite dry fuel nearby. Step advances the aftermath.";
    }

    // Stable menu IDs 0–8 are the Rust editor palette contract, not atlas indices.
    static String[] biomeBrushLabels() {
        return new String[] { "Deep Ocean", "Shallows", "Sand", "Grass", "Forest",
                "Hills", "Mountain", "Snow", "Lava" };
    }

    static final String RECOVERY_TITLE = "Previous world · Recovery";
    static final String RECOVERY_EXPLANATION =
            "The game keeps one automatic recovery copy when you replace a world. "
            + "It is separate from your named copies.";

    enum WorldAction {
        EXPORT("Export a backup"),
        INSPECT("Inspect a backup"),
        COPIES("World copies"),
        RECOVERY("Previous world (recovery)"),
        NONE("");

        final String label;
        WorldAction(String label) { this.label = label; }
    }

    private static final WorldAction[] COMPACT_ACTIONS = {
            WorldAction.EXPORT, WorldAction.INSPECT, WorldAction.COPIES, WorldAction.RECOVERY
    };

    /** Use the actual laid-out row height so resize routing matches visible controls. */
    static boolean needsCompactWorldActions(int measuredRowHeight) {
        return measuredRowHeight <= 0;
    }

    static CharSequence[] compactWorldActionLabels() {
        CharSequence[] visible = new CharSequence[COMPACT_ACTIONS.length];
        for (int i = 0; i < visible.length; i++) visible[i] = COMPACT_ACTIONS[i].label;
        return visible;
    }

    static WorldAction compactWorldActionAt(int index) {
        return index >= 0 && index < COMPACT_ACTIONS.length
                ? COMPACT_ACTIONS[index] : WorldAction.NONE;
    }

    /** Cancelled or invalid chooser result has no source to open. */
    static String inspect(Source source, Describe decoder) {
        Inspection result = inspectForRestore(source, decoder);
        return result == null ? null : result.summary;
    }

    static Inspection inspectForRestore(Source source, Describe decoder) {
        if (source == null) return null;
        byte[] buffer = new byte[TerrainStore.MAX_PAYLOAD_BYTES + 1];
        int length = 0;
        try (InputStream input = source.open()) {
            if (input == null) return new Inspection(UNREADABLE, null);
            while (length < buffer.length) {
                int n = input.read(buffer, length, buffer.length - length);
                if (n == -1) break;
                // Do not spin forever on a provider that claims no progress.
                if (n <= 0 || n > buffer.length - length) return new Inspection(UNREADABLE, null);
                length += n;
            }
        } catch (IOException | RuntimeException ignored) {
            return new Inspection(UNREADABLE, null);
        }
        if (length == buffer.length) return new Inspection(TOO_LARGE, null);
        byte[] payload = Arrays.copyOf(buffer, length);
        return checkPayload(payload, decoder);
    }

    static Inspection checkPayload(byte[] payload, Describe decoder) {
        if (!WorldBackup.isSnapshot(payload)) return new Inspection(INVALID, null);

        // The header test above rejects obvious mistakes cheaply. Only the
        // strict native codec is allowed to confirm a valid save.
        try {
            String summary = decoder.describe(payload);
            return summary == null ? new Inspection(INVALID, null) : new Inspection(summary, payload);
        } catch (RuntimeException ignored) {
            return new Inspection(UNREADABLE, null);
        }
    }
}
