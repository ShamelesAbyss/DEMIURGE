package com.shamelessabyss.demiurge;

import java.io.IOException;
import java.io.OutputStream;

/** Raw, bounded Rust checkpoint; it is not the private AtomicFile wrapper. */
final class WorldBackup {
    private WorldBackup() {}

    static boolean isSnapshot(byte[] state) {
        return state != null && state.length >= 32 && state.length <= TerrainStore.MAX_PAYLOAD_BYTES
                && state[0] == 'D' && state[1] == 'M' && state[2] == 'E'
                && (state[3] == '1' || state[3] == '2' || state[3] == '3');
    }

    /** Copies the exact native bytes; the caller owns and closes the destination. */
    static void write(OutputStream out, byte[] state) throws IOException {
        if (out == null || !isSnapshot(state)) throw new IOException("Missing backup stream or snapshot");
        out.write(state);
        out.flush();
    }
}
