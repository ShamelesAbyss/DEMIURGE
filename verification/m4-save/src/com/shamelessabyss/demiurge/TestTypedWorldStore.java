package com.shamelessabyss.demiurge;

import android.os.Handler;
import android.util.AtomicFile;
import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;

/** Storage policy/transaction only; fixture payloads are not a native codec test. */
final class TestTypedWorldStore {
    private static final String PRIMARY = "demiurge-terrain-v1.dme";
    private static final String RECOVERY = TerrainStore.RECOVERY_NAME;
    private static TerrainStore.ReadResult loaded;
    private static TerrainStore.RestoreResult restored;
    private static WorldCatalog.Status status;

    private static byte[] frame(String magic, int length, int stamp) {
        byte[] bytes = new byte[length];
        for (int i=0; i<magic.length(); i++) bytes[i] = (byte)magic.charAt(i);
        bytes[length-1] = (byte) stamp;
        return bytes;
    }
    private static void check(boolean ok) { if (!ok) throw new AssertionError(); }
    private static void callback() throws InterruptedException {
        Runnable task = Handler.queue.poll(5, TimeUnit.SECONDS);
        if (task == null) throw new AssertionError("missing callback");
        task.run();
    }
    private static void exact(Path file, byte[] expected) throws IOException {
        check(Arrays.equals(Files.readAllBytes(file), expected));
    }

    public static void main(String[] args) {
        try {
            Path dir = Files.createTempDirectory("dm-typed-custody");
            test(dir);
            try (java.util.stream.Stream<Path> entries = Files.walk(dir)) {
                for (Path entry : (Iterable<Path>) entries.sorted(java.util.Comparator.reverseOrder())::iterator) {
                    Files.delete(entry);
                }
            }
            System.out.println("PASS: typed format/caps, explicit catalog validation, and mixed A/B recovery/rollback");
            System.exit(0);
        } catch (Throwable t) {
            t.printStackTrace();
            System.exit(1);
        }
    }

    private static void test(Path dir) throws Exception {
        byte[] ordinary = frame("DME1", 32, 7), seed = frame("DRS1", 16, 10);
        byte[] lab = frame("DRU1", 97_112, 21), camp = frame("DRW1", 99_228, 33);
        WorldBackup.Policy typed = WorldBackup.Policy.RESIDENT_AND_ORDINARY;
        for (byte[] raw: new byte[][] {seed, lab, camp}) {
            check(typed.accepts(raw) && WorldBackup.kind(raw).resident() && !WorldBackup.isSnapshot(raw));
        }
        check(WorldBackup.kind(ordinary) == WorldBackup.Kind.ORDINARY);
        check(WorldBackup.kind(seed) == WorldBackup.Kind.RESIDENT_SEED);
        check(WorldBackup.kind(lab) == WorldBackup.Kind.RESIDENT_UNSETTLED);
        check(WorldBackup.kind(camp) == WorldBackup.Kind.RESIDENT_SETTLED);
        for (byte[] raw: new byte[][] {
                new byte[3], frame("DRW2", 99_228, 3), frame("DRW1", 99_229, 3),
                frame("DRU1", 43, 0), frame("DRU1", 97_113, 3), frame("DRS1", 17, 3)}) {
            check(!typed.accepts(raw) && !WorldBackup.isSnapshot(raw));
        }
        Path primary = dir.resolve(PRIMARY), recovery = dir.resolve(RECOVERY);
        Files.write(primary, ordinary);
        TerrainStore standard = new TerrainStore(dir.toFile(), WorldBackup.Policy.ORDINARY_ONLY);
        long standardSession = standard.load((who, result) -> loaded = result);
        callback();
        check(!standard.replaceConfirmed(standardSession, ordinary, seed, (who, result) -> restored = result));
        check(!Files.exists(recovery));
        check(!standard.save(standardSession, seed, who -> { throw new AssertionError("resident on ordinary store"); }));

        TerrainStore store = new TerrainStore(dir.toFile(), typed);
        long session = store.load((who, result) -> loaded = result);
        callback();
        check(loaded.state == TerrainStore.State.LOADED && Arrays.equals(loaded.bytes, ordinary));
        AtomicFile.writePolicy = file -> {};
        // Use a detached decoder double here only; prove validation is required
        // even for a recognized typed record, and never writes active files.
        WorldCatalog.Validate validate = bytes -> Arrays.equals(bytes, seed) || Arrays.equals(bytes, camp);
        check(store.appendNamedWorld(session, "Unrecognized payload", lab, validate, (who, r) -> status = r.status));
        callback();
        check(status == WorldCatalog.Status.INVALID_WORLD);
        check(store.appendNamedWorld(session, "Resident seed", seed, validate, (who, r) -> status = r.status));
        callback();
        check(status == WorldCatalog.Status.OK);
        check(store.appendNamedWorld(session, "Resident camp", camp, validate, (who, r) -> status = r.status));
        callback();
        check(status == WorldCatalog.Status.OK);
        exact(primary, ordinary);
        check(!Files.exists(recovery));
        WorldCatalog reopened = new WorldCatalog(dir.toFile(), typed);
        check(Arrays.equals(reopened.read(1, validate).value.bytes, seed));
        check(Arrays.equals(reopened.read(2, validate).value.bytes, camp));
        check(new WorldCatalog(dir.toFile()).list(validate).status == WorldCatalog.Status.CORRUPT);

        TerrainStore.RestoreListener done = (who, result) -> restored = result;
        AtomicFile.writePolicy = file -> {
            if (file.getName().equals(PRIMARY)) exact(recovery, ordinary);
        };
        check(store.replaceConfirmed(session, ordinary, seed, done));
        callback();
        check(restored == TerrainStore.RestoreResult.REPLACED);
        exact(primary, seed);
        exact(recovery, ordinary);

        AtomicFile.writePolicy = file -> { throw new AssertionError("inspection writes"); };
        store.inspectRecovery(session, (who, result) -> loaded = result);
        callback();
        check(loaded.state == TerrainStore.State.LOADED && Arrays.equals(loaded.bytes, ordinary));
        AtomicFile.writePolicy = file -> {};
        long recreated = store.load((who, result) -> loaded = result);
        callback();
        check(loaded.state == TerrainStore.State.LOADED && Arrays.equals(loaded.bytes, seed));
        check(!store.replaceConfirmed(session, seed, ordinary, done));
        check(store.replaceConfirmed(recreated, seed, ordinary, done));
        callback();
        check(restored == TerrainStore.RestoreResult.REPLACED);
        exact(primary, ordinary);
        exact(recovery, seed);

        // New regular save accepts a maximum-size resident camp from its
        // native caller. Startup stage then reads that exact typed byte array.
        check(store.save(recreated, camp, who -> { throw new AssertionError("save rejected"); }));
        long next = store.load((who, result) -> loaded = result);
        callback();
        check(loaded.state == TerrainStore.State.LOADED && Arrays.equals(loaded.bytes, camp));
        exact(primary, camp);
        AtomicInteger reads = new AtomicInteger();
        AtomicFile.writePolicy = new AtomicFile.WritePolicy() {
            @Override public void start(File file) {}
            @Override public void read(File file) throws IOException {
                if (file.getName().equals(PRIMARY) && reads.getAndIncrement() == 0) {
                    exact(primary, ordinary);
                    throw new IOException("simulated failed confirmation after rename");
                }
            }
        };
        check(store.replaceConfirmed(next, camp, ordinary, done));
        callback();
        check(restored == TerrainStore.RestoreResult.ROLLED_BACK);
        exact(primary, camp);
        exact(recovery, camp);
        AtomicFile.writePolicy = file -> {};
    }
}
