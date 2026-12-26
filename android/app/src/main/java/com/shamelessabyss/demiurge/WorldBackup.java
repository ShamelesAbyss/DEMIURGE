package com.shamelessabyss.demiurge;

import java.io.IOException;
import java.io.OutputStream;

/** Raw, bounded Rust checkpoint; it is not the private AtomicFile wrapper. */
final class WorldBackup {
    private WorldBackup() {}

    // Framing checks only. Rust retains authority over all payloads, including
    // integrity, canonical forms, compatibility, and detached resident parsing.
    enum Kind {
        ORDINARY, RESIDENT_SEED, RESIDENT_UNSETTLED, RESIDENT_SETTLED, INVALID;
        boolean resident() {
            return this == RESIDENT_SEED || this == RESIDENT_UNSETTLED || this == RESIDENT_SETTLED;
        }
    }

    enum Policy {
        ORDINARY_ONLY, RESIDENT_AND_ORDINARY;

        int maxBytes() { return this == ORDINARY_ONLY ? TerrainStore.MAX_PAYLOAD_BYTES : 99_228; }
        int minBytes() { return this == ORDINARY_ONLY ? 32 : 16; }

        boolean accepts(byte[] bytes) {
            Kind kind = kind(bytes);
            return kind == Kind.ORDINARY || this == RESIDENT_AND_ORDINARY && kind.resident();
        }
    }

    static Kind kind(byte[] state) {
        if (state == null || state.length < 4 || state[0] != 'D') return Kind.INVALID;
        final int size = state.length;
        if (state[1] == 'M' && state[2] == 'E'
                && (state[3] == '1' || state[3] == '2' || state[3] == '3')
                && size >= 32 && size <= TerrainStore.MAX_PAYLOAD_BYTES) return Kind.ORDINARY;
        if (state[1] != 'R' || state[3] != '1') return Kind.INVALID;
        switch (state[2]) {
            case 'S': return size == 16 ? Kind.RESIDENT_SEED : Kind.INVALID;
            case 'U': return size >= 44 && size <= 97_112 ? Kind.RESIDENT_UNSETTLED : Kind.INVALID;
            // At least 12 header bytes, 32 DME bytes, DWF payload, and CRC.
            case 'W': return size > 48 && size <= 99_228 ? Kind.RESIDENT_SETTLED : Kind.INVALID;
            default:  return Kind.INVALID;
        }
    }

    static boolean isSnapshot(byte[] state) {
        return Policy.ORDINARY_ONLY.accepts(state);
    }

    /** Copies the exact native bytes; the caller owns and closes the destination. */
    static void write(OutputStream out, byte[] state) throws IOException {
        if (out == null || !isSnapshot(state)) throw new IOException("Missing backup stream or snapshot");
        out.write(state);
        out.flush();
    }
}
