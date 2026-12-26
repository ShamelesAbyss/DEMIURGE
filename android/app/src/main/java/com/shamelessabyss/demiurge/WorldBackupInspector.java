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

    private WorldBackupInspector() {}

    /** Measured safe-area dimensions, not display or swapchain dimensions. */
    static int fileRowHeightPx(int width, int height, float density) {
        if (!(density > 0f && density <= 10f) || width < 0 || height < 0) return 0;
        int row = Math.round(56 * density);
        int minWorld = Math.max(220, Math.round(240 * density));
        return width >= Math.round(184 * density) && height >= minWorld + row ? row : 0;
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
