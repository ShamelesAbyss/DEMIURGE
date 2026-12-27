package com.shamelessabyss.demiurge;

import android.content.Context;
import android.os.Handler;
import android.util.AtomicFile;
import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;

final class TestRestore {
    private static final String PRIMARY = "demiurge-terrain-v1.dme";
    private static final String RECOVERY = TerrainStore.RECOVERY_NAME;
    private static TerrainStore.ReadResult loaded;
    private static TerrainStore.RestoreResult restored;
    // Rust tests own actual decoding. The worker receives already-validated
    // source bytes; distinct fixture bytes make write order observable here.
    private static byte[] checkpoint(int token) {
        byte[] bytes = new byte[40];
        bytes[0]='D'; bytes[1]='M'; bytes[2]='E'; bytes[3]='1'; bytes[4]=(byte)token;
        return bytes;
    }
    private static void check(boolean ok) { if (!ok) throw new AssertionError(); }

    private static void callback() throws InterruptedException {
        Runnable work = Handler.queue.poll(5,TimeUnit.SECONDS);
        if (work == null) throw new AssertionError("missing callback");
        work.run();
    }

    public static void main(String[] args) {
        Path folder = null;
        try {
            folder = Files.createTempDirectory("dm-restore-test");
            test(folder);
            System.out.println("PASS: verified recovery-first restore, pending save order, exact rollback and stale Activity safety");
            Files.walk(folder).sorted(java.util.Comparator.reverseOrder()).forEach(p -> {
                try { Files.delete(p); } catch (IOException ignored) {}
            });
            System.exit(0);
        } catch (Throwable t) {
            t.printStackTrace();
            System.exit(1);
        }
    }

    private static void test(Path folder) throws Exception {
        final byte[] durable = checkpoint(1);
        final byte[] queued = checkpoint(2);
        final byte[] live = checkpoint(3);
        final byte[] incoming = checkpoint(4);
        final byte[] target = checkpoint(5);
        Path primary = folder.resolve(PRIMARY), recovery = folder.resolve(RECOVERY);
        Files.write(primary,durable);
        TerrainStore store = TerrainStore.get(new Context(folder.toFile()));
        long session = store.load((who,result) -> loaded=result);
        callback();
        check(Arrays.equals(loaded.bytes,durable));
        TerrainStore.WriteErrorListener fail = who -> { throw new AssertionError("save failed"); };
        TerrainStore.RestoreListener result = (who,status) -> restored=status;

        check(!store.replaceConfirmed(session,live,live,result));
        check(!store.replaceConfirmed(session,live,new byte[TerrainStore.MAX_PAYLOAD_BYTES + 1],result));
        check(!store.replaceConfirmed(session,live,new byte[31],result));
        check(!store.replaceConfirmed(session,live,new byte[40],result));
        check(!Files.exists(recovery));

        // Opening the previous-world inspector cannot write either file,
        // even when the reserved file is missing, corrupt, or unreadable.
        AtomicFile.writePolicy = new AtomicFile.WritePolicy() {
            @Override public void start(File file) {
                throw new AssertionError("inspection must not write " + file);
            }
        };
        store.inspectRecovery(session, (who, prior) -> loaded = prior);
        callback();
        check(loaded.state == TerrainStore.State.MISSING);
        check(!Files.exists(recovery) && Arrays.equals(Files.readAllBytes(primary), durable));
        byte[] invalid = new byte[0];
        Files.write(recovery, invalid);
        store.inspectRecovery(session, (who, prior) -> loaded = prior);
        callback();
        check(loaded.state == TerrainStore.State.CORRUPT);
        check(Arrays.equals(Files.readAllBytes(recovery), invalid));
        AtomicFile.writePolicy = new AtomicFile.WritePolicy() {
            @Override public void start(File file) {
                throw new AssertionError("inspection must not write " + file);
            }
            @Override public void read(File file) throws IOException {
                if (file.getName().equals(RECOVERY)) throw new IOException("inaccessible fixture");
            }
        };
        store.inspectRecovery(session, (who, prior) -> loaded = prior);
        callback();
        check(loaded.state == TerrainStore.State.UNREADABLE);
        check(Arrays.equals(Files.readAllBytes(recovery), invalid));
        check(Arrays.equals(Files.readAllBytes(primary), durable));
        Files.delete(recovery);
        AtomicFile.writePolicy = null;

        CountDownLatch saving = new CountDownLatch(1), proceed = new CountDownLatch(1);
        AtomicInteger primaryWrites = new AtomicInteger();
        List<String> events = new ArrayList<>();
        AtomicFile.writePolicy = file -> {
            events.add(file.getName());
            if (file.getName().equals(PRIMARY) && primaryWrites.getAndIncrement()==0) {
                saving.countDown();
                try { check(proceed.await(5,TimeUnit.SECONDS)); }
                catch (InterruptedException e) { throw new IOException(e); }
            } else if (file.getName().equals(PRIMARY)) {
                check(Arrays.equals(Files.readAllBytes(recovery),live));
            }
        };
        check(store.save(session,queued,fail));
        check(saving.await(5,TimeUnit.SECONDS));
        check(store.replaceConfirmed(session,live,incoming,(who,status) -> {
            throw new AssertionError("obsolete Activity callback invoked");
        }));
        check(!store.replaceConfirmed(session,live,incoming,result));
        check(!store.save(session,live,fail));
        loaded = null;
        session = store.load((who,next) -> loaded=next);
        proceed.countDown();
        callback(); // suppress the previous Activity's completion
        callback(); // new Activity reads the durable replacement
        check(loaded.state==TerrainStore.State.LOADED && !loaded.writeBlocked);
        check(Arrays.equals(loaded.bytes,incoming));
        check(Arrays.equals(Files.readAllBytes(primary),incoming));
        check(Arrays.equals(Files.readAllBytes(recovery),live));
        check(events.equals(Arrays.asList(PRIMARY,RECOVERY,PRIMARY)));

        // Valid recovery preview is read-only too. Only a separately confirmed
        // replacement may swap A and B, and it must first preserve current B.
        AtomicFile.writePolicy = file -> {
            throw new AssertionError("valid inspection must not write " + file);
        };
        loaded = null;
        store.inspectRecovery(session,(who, prior) -> loaded=prior);
        callback();
        check(loaded.state==TerrainStore.State.LOADED && Arrays.equals(loaded.bytes,live));
        check(Arrays.equals(Files.readAllBytes(primary),incoming));
        check(Arrays.equals(Files.readAllBytes(recovery),live));
        final byte[] inspectedA = loaded.bytes;

        // Recreating the Activity invalidates a previously inspected result
        // and even an old previous-copy reply already in flight. Resuming the
        // same active checkpoint does not implicitly confirm either preview.
        final long obsoleteSession = session;
        final CountDownLatch previewEntered = new CountDownLatch(1);
        final CountDownLatch finishPreview = new CountDownLatch(1);
        AtomicFile.writePolicy = new AtomicFile.WritePolicy() {
            @Override public void start(File file) {
                throw new AssertionError("stale inspection/confirmation wrote " + file);
            }
            @Override public void read(File file) throws IOException {
                if (!file.getName().equals(RECOVERY)) return;
                previewEntered.countDown();
                try {
                    if (!finishPreview.await(5,TimeUnit.SECONDS)) throw new IOException("preview deadline");
                } catch (InterruptedException e) {
                    throw new IOException(e);
                }
            }
        };
        store.inspectRecovery(obsoleteSession,(who, prior) -> {
            throw new AssertionError("obsolete Activity received previous-copy bytes");
        });
        check(previewEntered.await(5,TimeUnit.SECONDS));
        session = store.load((who,current) -> loaded=current);
        check(session != obsoleteSession);
        check(!store.replaceConfirmed(obsoleteSession,incoming,inspectedA,result));
        finishPreview.countDown();
        callback(); // validates but suppresses the stale inspection reply
        callback(); // replacement Activity reads B, not inspected A
        check(loaded.state==TerrainStore.State.LOADED && Arrays.equals(loaded.bytes,incoming));
        check(Arrays.equals(Files.readAllBytes(primary),incoming));
        check(Arrays.equals(Files.readAllBytes(recovery),live));

        AtomicFile.writePolicy = file -> {};
        restored = null;
        check(store.replaceConfirmed(session,incoming,inspectedA,result));
        callback();
        check(restored==TerrainStore.RestoreResult.REPLACED);
        check(Arrays.equals(Files.readAllBytes(primary),live));
        check(Arrays.equals(Files.readAllBytes(recovery),incoming));
        long coldSession = store.load((who,current) -> loaded=current);
        callback();
        check(loaded.state==TerrainStore.State.LOADED && Arrays.equals(loaded.bytes,live));
        session = coldSession;

        // Restore the original fixture ordering before injected failures.
        restored = null;
        check(store.replaceConfirmed(session,live,incoming,result));
        callback();
        check(restored==TerrainStore.RestoreResult.REPLACED);
        check(Arrays.equals(Files.readAllBytes(primary),incoming));
        check(Arrays.equals(Files.readAllBytes(recovery),live));

        AtomicFile.writePolicy = new AtomicFile.WritePolicy() {
            @Override public void start(File file) { check(file.getName().equals(RECOVERY)); }
            @Override public boolean commit(File file) { return false; } // silent AtomicFile finish failure
        };
        check(store.replaceConfirmed(session,incoming,target,result));
        callback();
        check(restored==TerrainStore.RestoreResult.RECOVERY_FAILED);
        check(Arrays.equals(Files.readAllBytes(primary),incoming));
        check(Arrays.equals(Files.readAllBytes(recovery),live));

        AtomicInteger replacementReads = new AtomicInteger();
        AtomicFile.writePolicy = new AtomicFile.WritePolicy() {
            @Override public void start(File file) {}
            @Override public void read(File file) throws IOException {
                if (file.getName().equals(PRIMARY) && replacementReads.getAndIncrement()==0) {
                    check(Arrays.equals(Files.readAllBytes(primary),target));
                    throw new IOException("replacement had reached disk but readback failed");
                }
            }
        };
        check(store.replaceConfirmed(session,queued,target,result));
        callback();
        check(restored==TerrainStore.RestoreResult.ROLLED_BACK);
        check(Arrays.equals(Files.readAllBytes(primary),queued));
        check(Arrays.equals(Files.readAllBytes(recovery),queued));

        AtomicFile.writePolicy = file -> {
            if (file.getName().equals(PRIMARY)) throw new IOException("primary file inaccessible");
        };
        check(store.replaceConfirmed(session,queued,target,result));
        callback();
        check(restored==TerrainStore.RestoreResult.UNCERTAIN);
        check(Arrays.equals(Files.readAllBytes(recovery),queued));
        check(!store.save(session,target,fail));
        check(!store.replaceConfirmed(session,queued,target,result));
    }
}
