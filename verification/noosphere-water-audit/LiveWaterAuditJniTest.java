package com.shamelessabyss.demiurge;

import java.util.Arrays;

final class LiveWaterAuditJniTest {
    private static native long create();
    private static native void destroy(long world);
    private static native int tap(long world, float x, float y);
    private static native int runTick(long world);
    private static native long[] read(long world, int capacity);
    private static native byte[] save(long world);
    private static native boolean restore(long world, byte[] bytes);
    private static void check(boolean valid) { if (!valid) throw new AssertionError(); }

    public static void main(String[] args) {
        System.load(args[0]);
        long world = create();
        check(world != 0);
        try {
            byte[] original = save(world);
            check(LabWaterAudit.text(read(world, 8)).contains("No completed"));
            check(tap(world, 429, 1053) == 2 && tap(world, 294, 587) == 3); // Step
            byte[] stepped = save(world);
            check(read(world, 7) == null);
            check(LabWaterAudit.text(read(world, 8)).contains("Last Surface Lab tick 1"));
            check(Arrays.equals(stepped, save(world)));
            check(tap(world, 249, 1117) == 2 && tap(world, 294, 587) == 3); // Rain
            check(runTick(world) == 1);
            byte[] wet = save(world);
            long[] row = read(world, 8);
            check(Arrays.equals(row, new long[] {2, 96, 0, 0, 0, 0, 96, 96}));
            check(LabWaterAudit.text(row).contains("expected 96 · observed 96"));
            check(Arrays.equals(wet, save(world)));
            check(restore(world, wet) && Arrays.equals(wet, save(world)));
            check(read(world, 8) == null);
            check(restore(world, original) && Arrays.equals(original, save(world)));
            check(read(world, 8) == null);
        } finally {
            destroy(world);
        }
        System.out.println("PASS real Rust -> shared JNI marshaler -> Java inspector and exact restore");
    }
}
