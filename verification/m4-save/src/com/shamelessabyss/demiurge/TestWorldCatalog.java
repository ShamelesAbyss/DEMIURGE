package com.shamelessabyss.demiurge;

import android.content.Context;
import android.os.Handler;
import android.util.AtomicFile;
import java.io.File;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.zip.CRC32;

final class TestWorldCatalog {
    private static final WorldCatalog.Validate ACCEPT_FIXTURE = data -> data[4] == 42;
    private static final String PRIMARY = "demiurge-terrain-v1.dme";
    private static final String RECOVERY = TerrainStore.RECOVERY_NAME;

    private static void check(boolean condition) { if (!condition) throw new AssertionError(); }

    /** This fixture represents a prevalidated wire document, not an implementation of Rust DME. */
    private static byte[] world(int size, int id) {
        byte[] bytes = new byte[size];
        bytes[0] = 'D'; bytes[1] = 'M'; bytes[2] = 'E'; bytes[3] = '1';
        bytes[4] = 42;
        bytes[5] = (byte) id;
        return bytes;
    }

    private static void fixCrc(byte[] raw) {
        CRC32 crc = new CRC32();
        crc.update(raw, 0, raw.length - 4);
        ByteBuffer.wrap(raw).putInt(raw.length - 4, (int) crc.getValue());
    }

    public static void main(String[] args) {
        try {
            Path root = Files.createTempDirectory("demiurge-catalog-test-");
            run(root);
            try (java.util.stream.Stream<Path> walk = Files.walk(root)) {
                for (Path path : (Iterable<Path>) walk.sorted(java.util.Comparator.reverseOrder())::iterator) {
                    Files.delete(path);
                }
            }
            System.out.println("PASS: isolated AtomicFile catalog, stable IDs, capacity, collision/corruption and stale-session safety");
            System.exit(0);
        } catch (Throwable err) {
            err.printStackTrace();
            System.exit(1);
        }
    }

    private static void run(Path root) throws Exception {
        Path primary = root.resolve(PRIMARY), recovery = root.resolve(RECOVERY);
        byte[] live = world(32, 1), old = world(32, 2);
        Files.write(primary, live);
        Files.write(recovery, old);
        AtomicFile.writePolicy = file -> check(file.getName().equals(WorldCatalog.FILE_NAME));
        WorldCatalog store = new WorldCatalog(root.toFile());
        Path catalog = root.resolve(WorldCatalog.FILE_NAME);
        WorldCatalog.Result<List<WorldCatalog.Entry>> initial = store.list(ACCEPT_FIXTURE);
        check(initial.status == WorldCatalog.Status.OK && initial.value.isEmpty());
        for (String invalid : new String[] {"", "../test", ".hidden", "open/file", "a\\b", " A", "A ", "A  B", "Café", "R\nD", "A\0B"}) {
            check(store.append(invalid, world(32, 3), ACCEPT_FIXTURE).status == WorldCatalog.Status.INVALID_LABEL);
        }
        check(store.append("Forest", world(32, 3), b -> false).status == WorldCatalog.Status.INVALID_WORLD);
        check(store.append("Forest", world(TerrainStore.MAX_PAYLOAD_BYTES + 1, 3), ACCEPT_FIXTURE).status == WorldCatalog.Status.INVALID_WORLD);
        check(!Files.exists(catalog));

        byte[] first = world(32, 3);
        WorldCatalog.Result<WorldCatalog.Entry> saved = store.append("Forest", first, b -> {
            if (!ACCEPT_FIXTURE.valid(b)) return false;
            b[5] = 99; // a faulty validator cannot change captured bytes
            return true;
        });
        check(saved.status == WorldCatalog.Status.OK && saved.value.id == 1);
        first[5] = 99;
        byte[] one = Files.readAllBytes(catalog);
        check(store.append("fOREST", world(32,4), ACCEPT_FIXTURE).status == WorldCatalog.Status.COLLISION);
        check(Arrays.equals(Files.readAllBytes(catalog), one));
        store = new WorldCatalog(root.toFile()); // restart reads persisted IDs and slots
        check(store.list(ACCEPT_FIXTURE).value.get(0).label.equals("Forest"));
        check(store.read(1, ACCEPT_FIXTURE).value.bytes[5] == 3);
        check(store.read(2, ACCEPT_FIXTURE).status == WorldCatalog.Status.NOT_FOUND);
        store.read(1, ACCEPT_FIXTURE).value.bytes[5] = 99;
        check(store.read(1, ACCEPT_FIXTURE).value.bytes[5] == 3);

        WorldCatalog.Result<WorldCatalog.Entry> second = store.append("Tundra", world(32, 4), ACCEPT_FIXTURE);
        check(second.status == WorldCatalog.Status.OK && second.value.id == 2);
        byte[] good = Files.readAllBytes(catalog);
        byte[] bad = good.clone();
        bad[good.length - 5] ^= 1; // checksum damage
        Files.write(catalog, bad);
        check(store.list(ACCEPT_FIXTURE).status == WorldCatalog.Status.CORRUPT);
        check(store.append("Other", world(32, 5), ACCEPT_FIXTURE).status == WorldCatalog.Status.CORRUPT);
        check(Arrays.equals(Files.readAllBytes(catalog), bad));

        bad = good.clone();
        int secondRecord = 8 + 9 + "Forest".length() + 32;
        ByteBuffer.wrap(bad).putInt(secondRecord, 1); // impossible duplicate stable ID, valid CRC
        fixCrc(bad);
        Files.write(catalog, bad);
        check(store.read(1, ACCEPT_FIXTURE).status == WorldCatalog.Status.CORRUPT);

        bad = good.clone();
        System.arraycopy("fOREST".getBytes(java.nio.charset.StandardCharsets.US_ASCII),
                0, bad, secondRecord + 9, 6);
        fixCrc(bad);
        Files.write(catalog, bad);
        check(store.list(ACCEPT_FIXTURE).status == WorldCatalog.Status.CORRUPT);

        bad = good.clone();
        bad[8 + 9 + 6 + 4] = 0; // CRC valid but strict domain validator rejects the snapshot
        fixCrc(bad);
        Files.write(catalog, bad);
        check(store.list(ACCEPT_FIXTURE).status == WorldCatalog.Status.CORRUPT);
        Files.write(catalog, new byte[WorldCatalog.MAX_BYTES + 1]);
        check(store.list(ACCEPT_FIXTURE).status == WorldCatalog.Status.CORRUPT);
        Files.write(catalog, good);

        AtomicFile.writePolicy = new AtomicFile.WritePolicy() {
            @Override public void start(File file) { check(file.getName().equals(WorldCatalog.FILE_NAME)); }
            @Override public boolean commit(File file) { return false; } // injected silent platform failure
        };
        check(store.append("Marsh", world(32, 5), ACCEPT_FIXTURE).status == WorldCatalog.Status.IO_FAILED);
        check(store.append("Marsh", world(32, 5), ACCEPT_FIXTURE).status == WorldCatalog.Status.WRITE_BLOCKED);
        check(Arrays.equals(Files.readAllBytes(catalog), good));

        AtomicFile.writePolicy = file -> check(file.getName().equals(WorldCatalog.FILE_NAME));
        Path ghostDir = Files.createDirectory(root.resolve("archive-ghost"));
        Files.write(ghostDir.resolve(WorldCatalog.FILE_NAME + ".new"), new byte[]{1,2,3});
        WorldCatalog ghost = new WorldCatalog(ghostDir.toFile());
        check(ghost.append("Refuse", world(32,8), ACCEPT_FIXTURE).status == WorldCatalog.Status.IO_FAILED);
        check(!Files.exists(ghostDir.resolve(WorldCatalog.FILE_NAME)));

        Path largest = Files.createDirectory(root.resolve("largest"));
        WorldCatalog full = new WorldCatalog(largest.toFile());
        for (int i = 1; i <= WorldCatalog.MAX_WORLDS; i++) {
            String name = "World-" + i + "abcdefghijklmnopqrstuvwxy";
            check(name.length() == 32);
            WorldCatalog.Result<WorldCatalog.Entry> r =
                    full.append(name, world(TerrainStore.MAX_PAYLOAD_BYTES, i), ACCEPT_FIXTURE);
            check(r.status == WorldCatalog.Status.OK && r.value.id == i);
        }
        check(Files.size(largest.resolve(WorldCatalog.FILE_NAME)) == WorldCatalog.MAX_BYTES);
        check(full.list(ACCEPT_FIXTURE).value.size() == WorldCatalog.MAX_WORLDS);
        check(full.append("Spare", world(32, 8), ACCEPT_FIXTURE).status == WorldCatalog.Status.FULL);

        checkWorker(root, good, catalog);
        check(Arrays.equals(Files.readAllBytes(primary), live));
        check(Arrays.equals(Files.readAllBytes(recovery), old));

        TerrainStore disk = TerrainStore.get(new Context(root.toFile()));
        long session = disk.load((who, result) -> check(result.state == TerrainStore.State.LOADED));
        dispatch();
        AtomicFile.writePolicy = file -> {};
        byte[] archiveBefore = Files.readAllBytes(catalog);
        final byte[][] checked = new byte[1][];
        check(disk.inspectNamedWorld(session, 3, ACCEPT_FIXTURE, bytes -> "Valid synthetic world",
                (who, result) -> {
                    check(result.status == WorldCatalog.Status.OK);
                    checked[0] = result.value.checkedPayload;
                }));
        dispatch();
        check(Arrays.equals(Files.readAllBytes(primary), live)); // inspecting cannot activate
        check(Arrays.equals(Files.readAllBytes(recovery), old));
        AtomicFile.writePolicy = new AtomicFile.WritePolicy() {
            boolean failedOnce;

            @Override public void start(File file) {}
            @Override public void read(File file) throws IOException {
                if (file.toPath().equals(primary) && !failedOnce) {
                    check(Arrays.equals(Files.readAllBytes(primary), checked[0]));
                    failedOnce = true;
                    throw new IOException("named copy reached primary but verification failed");
                }
            }
        };
        check(disk.replaceConfirmed(session, live, checked[0],
                (who, result) -> check(result == TerrainStore.RestoreResult.ROLLED_BACK)));
        dispatch();
        check(Arrays.equals(Files.readAllBytes(primary), live));
        check(Arrays.equals(Files.readAllBytes(recovery), live));
        check(Arrays.equals(Files.readAllBytes(catalog), archiveBefore));

        AtomicFile.writePolicy = file -> {};
        check(disk.replaceConfirmed(session, live, checked[0],
                (who, result) -> check(result == TerrainStore.RestoreResult.REPLACED)));
        dispatch();
        check(Arrays.equals(Files.readAllBytes(primary), checked[0]));
        check(Arrays.equals(Files.readAllBytes(recovery), live));
        check(Arrays.equals(Files.readAllBytes(catalog), archiveBefore));
    }

    private static void dispatch() throws Exception {
        Runnable callback = Handler.queue.poll(5, TimeUnit.SECONDS);
        if (callback == null) throw new AssertionError("callback never arrived");
        callback.run();
    }

    private static void checkWorker(Path root, byte[] oldCatalog, Path catalog) throws Exception {
        TerrainStore disk = TerrainStore.get(new Context(root.toFile()));
        long prior = disk.load((session, result) -> check(result.state == TerrainStore.State.LOADED));
        dispatch();
        CountDownLatch writing = new CountDownLatch(1), proceed = new CountDownLatch(1);
        AtomicFile.writePolicy = file -> {
            check(file.getName().equals(WorldCatalog.FILE_NAME));
            writing.countDown();
            try {
                if (!proceed.await(5, TimeUnit.SECONDS)) throw new IOException("test deadline");
            } catch (InterruptedException e) {
                throw new IOException(e);
            }
        };
        byte[] captured = world(32, 6);
        check(disk.appendNamedWorld(prior, "Wetlands", captured, ACCEPT_FIXTURE,
                (session, result) -> { throw new AssertionError("stale save callback"); }));
        check(writing.await(5, TimeUnit.SECONDS));
        captured[5] = 99; // initiating caller can no longer change queued copy
        check(Arrays.equals(Files.readAllBytes(catalog), oldCatalog));
        long current = disk.load((session, result) -> check(result.state == TerrainStore.State.LOADED));
        check(!disk.readNamedWorld(prior, 3, ACCEPT_FIXTURE, (session, result) -> {}));
        check(disk.listNamedWorlds(current, ACCEPT_FIXTURE, (session, result) -> {
            check(result.status == WorldCatalog.Status.OK && result.value.size() == 3);
            check(result.value.get(2).id == 3 && result.value.get(2).label.equals("Wetlands"));
        }));
        check(disk.readNamedWorld(current, 3, ACCEPT_FIXTURE, (session, result) -> {
            check(result.status == WorldCatalog.Status.OK && result.value.bytes[5] == 6);
        }));
        check(disk.listNamedWorlds(current, ACCEPT_FIXTURE, (session, result) ->
                check(result.status == WorldCatalog.Status.OK)));
        check(!disk.listNamedWorlds(current, ACCEPT_FIXTURE,
                (session, result) -> { throw new AssertionError("unbounded catalog queue"); }));
        proceed.countDown();
        dispatch(); // stale completion suppressed
        dispatch(); // later Activity loaded unchanged primary
        dispatch(); // catalog listing sees new stable ID
        dispatch(); // separate named read gives captured bytes, never applied
        dispatch(); // final slot of the bounded queue
        check(disk.inspectNamedWorld(current, 3, ACCEPT_FIXTURE, bytes -> {
            check(bytes[5] == 6);
            bytes[5] = 99; // inspection receives detached bytes, not serialized storage
            return "Seed: 42";
        }, (session, result) -> {
            check(result.status == WorldCatalog.Status.OK && result.value.summary.equals("Seed: 42")
                    && result.value.checkedPayload[5] == 6);
        }));
        dispatch();
        check(disk.inspectNamedWorld(current, 3, ACCEPT_FIXTURE, bytes -> {
            check(bytes[5] == 6);
            return null;
        }, (session, result) -> check(result.status == WorldCatalog.Status.INVALID_WORLD && result.value == null)));
        dispatch();
        check(disk.inspectNamedWorld(current, 8, ACCEPT_FIXTURE,
                bytes -> { throw new AssertionError("missing slot inspected"); },
                (session, result) -> check(result.status == WorldCatalog.Status.NOT_FOUND)));
        dispatch();
    }
}
