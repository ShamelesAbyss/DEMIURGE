package com.shamelessabyss.demiurge;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.util.Arrays;

public class TestBackup {
    private static void require(boolean value) {
        if (!value) throw new AssertionError();
    }

    public static void main(String[] args) throws Exception {
        // Actual Rust round trips are checked by verify_world_export. The JVM
        // side must stay a byte-for-byte copy, not rewrite the native format.
        byte[] fixture = new byte[64];
        fixture[0] = 'D'; fixture[1] = 'M'; fixture[2] = 'E'; fixture[3] = '3';
        fixture[9] = (byte) 177;
        byte[] before = fixture.clone();
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        WorldBackup.write(out, fixture);
        require(Arrays.equals(before, out.toByteArray()) && Arrays.equals(fixture, before));
        for (byte id : new byte[] {'1','2','3','4'}) {
            fixture[3] = id;
            require(WorldBackup.isSnapshot(fixture));
        }
        for (byte[] bad : new byte[][] {null, new byte[0], new byte[64],
                Arrays.copyOf(fixture, TerrainStore.MAX_PAYLOAD_BYTES + 1)}) {
            out.reset();
            try {
                WorldBackup.write(out, bad);
                throw new AssertionError("invalid payload accepted");
            } catch (IOException expected) {
                require(out.size() == 0);
            }
        }
        try {
            WorldBackup.write(new OutputStream() {
                private int left = 17;
                @Override public void write(int value) throws IOException {
                    if (left-- == 0) throw new IOException("provider failure");
                }
            }, before);
            throw new AssertionError("provider failure reported as success");
        } catch (IOException expected) {
            require("provider failure".equals(expected.getMessage()));
        }
        System.out.println("PASS: exact backup bytes, bounded size, unchanged snapshot and provider failure propagation");
    }
}
