package com.shamelessabyss.demiurge;

import android.content.Context;
import android.os.Handler;
import android.os.Looper;
import android.util.AtomicFile;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileNotFoundException;
import java.io.FileOutputStream;
import java.io.IOException;
import java.lang.ref.WeakReference;
import java.util.Arrays;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.ThreadFactory;

/** App-private, ordered world persistence. This class never owns or calls a JNI handle. */
final class TerrainStore {
    static final int MAX_PAYLOAD_BYTES = 98_116; // DME3 Rust envelope maximum; DME1 and DME2 still readable
    static final String RECOVERY_NAME = "demiurge-before-restore-v1.dme";
    private static final int MAX_CATALOG_JOBS = 4;
    private static final String SAVE_NAME = "demiurge-terrain-v1.dme";
    private static TerrainStore instance;

    enum State { MISSING, LOADED, CORRUPT, UNREADABLE }

    static final class ReadResult {
        final State state;
        final byte[] bytes;
        final boolean writeBlocked;

        ReadResult(State state, byte[] bytes) {
            this(state, bytes, false);
        }

        private ReadResult(State state, byte[] bytes, boolean writeBlocked) {
            this.state = state;
            this.bytes = bytes;
            this.writeBlocked = writeBlocked;
        }
    }

    enum RestoreResult { REPLACED, RECOVERY_FAILED, ROLLED_BACK, UNCERTAIN, BLOCKED }

    interface RestoreListener {
        void onRestored(long session, RestoreResult result);
    }

    interface LoadListener {
        void onLoaded(long session, ReadResult result);
    }

    interface WriteErrorListener {
        void onWriteError(long session);
    }

    interface CatalogListener<T> {
        void onResult(long session, WorldCatalog.Result<T> result);
    }

    private interface CatalogJob<T> {
        WorldCatalog.Result<T> run();
    }

    private static final class Write {
        final long session;
        final byte[] bytes;
        final WeakReference<WriteErrorListener> error;

        Write(long session, byte[] bytes, WriteErrorListener error) {
            this.session = session;
            this.bytes = bytes;
            this.error = new WeakReference<>(error);
        }
    }

    // Created once and used only on the main looper. One serial I/O worker per app.
    static TerrainStore get(Context context) {
        if (instance == null) {
            File directory;
            try {
                directory = context.getApplicationContext().getFilesDir();
            } catch (SecurityException e) {
                directory = null;
            }
            instance = new TerrainStore(directory);
        }
        return instance;
    }

    private final File directory;
    private final AtomicFile file;
    private final AtomicFile recovery;
    private final WorldCatalog catalog;
    private final WorldBackup.Policy policy;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final ExecutorService io = Executors.newSingleThreadExecutor(new ThreadFactory() {
        @Override
        public Thread newThread(Runnable job) {
            return new Thread(job, "DemiurgeTerrainIO");
        }
    });
    private final Object writeLock = new Object();
    private Write pendingWrite;
    // A failed write can leave an older readable save. A newer Activity must
    // neither silently treat it as the latest checkpoint nor overwrite it.
    // Kept for this process; a true cold start revalidates the on-disk bytes.
    private boolean writesBlocked;
    private boolean drainScheduled;
    private boolean restoreQueued;
    // Main-looper only; includes results waiting to be delivered.
    private int catalogJobs;
    // Read and written only on the main looper.
    private long currentSession;

    private TerrainStore(File directory) {
        this(directory, WorldBackup.Policy.ORDINARY_ONLY);
    }

    // Transaction harness and future typed host only: the singleton above
    // stays ordinary until Android can open both types on all restore paths.
    TerrainStore(File directory, WorldBackup.Policy policy) {
        this.directory = directory;
        this.policy = java.util.Objects.requireNonNull(policy);
        file = directory == null ? null : new AtomicFile(new File(directory, SAVE_NAME));
        recovery = directory == null ? null : new AtomicFile(new File(directory, RECOVERY_NAME));
        catalog = new WorldCatalog(directory, policy);
    }

    long load(LoadListener listener) {
        final long session = ++currentSession;
        final WeakReference<LoadListener> callback = new WeakReference<>(listener);
        io.execute(new Runnable() {
            @Override
            public void run() {
                ReadResult raw = read();
                final ReadResult result;
                synchronized (writeLock) {
                    result = new ReadResult(raw.state, raw.bytes, writesBlocked);
                }
                main.post(new Runnable() {
                    @Override
                    public void run() {
                        LoadListener listener = callback.get();
                        if (listener != null && isCurrent(session)) listener.onLoaded(session, result);
                    }
                });
            }
        });
        return session;
    }

    boolean isCurrent(long session) {
        return session != 0 && session == currentSession;
    }

    /** Called on main with a fresh JNI byte array; its ownership transfers to this queue. */
    boolean save(long session, byte[] bytes, WriteErrorListener error) {
        if (!isCurrent(session) || bytes == null || bytes.length == 0
                || bytes.length > policy.maxBytes()
                || (policy == WorldBackup.Policy.RESIDENT_AND_ORDINARY && !policy.accepts(bytes))
                || (policy == WorldBackup.Policy.ORDINARY_ONLY && WorldBackup.kind(bytes).resident())) {
            return false;
        }
        synchronized (writeLock) {
            if (writesBlocked || restoreQueued) return false;
            pendingWrite = new Write(session, bytes, error);
            if (!drainScheduled) {
                drainScheduled = true;
                io.execute(new Runnable() {
                    @Override
                    public void run() {
                        drainWrites();
                    }
                });
            }
        }
        return true;
    }

    /**
     * Queue a confirmed replacement. Both arrays must have already been
     * validated by Rust; ownership transfers and the caller must not mutate them.
     * Earlier saves and later loaders are serialized on the same worker. A
     * later Activity sees the committed disk state, never applies the old callback.
     */
    boolean replaceConfirmed(long session, byte[] current, byte[] incoming, RestoreListener callback) {
        if (!isCurrent(session) || callback == null
                || !policy.accepts(current) || !policy.accepts(incoming)
                || Arrays.equals(current, incoming)) return false;
        synchronized (writeLock) {
            if (writesBlocked || restoreQueued) return false;
            restoreQueued = true;
            io.execute(new Runnable() {
                @Override public void run() {
                    final RestoreResult result = replaceOnWorker(current, incoming);
                    main.post(new Runnable() {
                        @Override public void run() {
                            synchronized (writeLock) { restoreQueued = false; }
                            if (isCurrent(session)) callback.onRestored(session, result);
                        }
                    });
                }
            });
        }
        return true;
    }

    private RestoreResult replaceOnWorker(byte[] current, byte[] incoming) {
        synchronized (writeLock) {
            if (writesBlocked) return RestoreResult.BLOCKED;
        }
        if (!write(recovery, RECOVERY_NAME, current)) return RestoreResult.RECOVERY_FAILED;
        if (write(file, SAVE_NAME, incoming)) return RestoreResult.REPLACED;
        // A rename or readback can fail after bytes have reached the primary
        // path. Put back the exact verified old live world, not an older save.
        if (write(file, SAVE_NAME, current)) return RestoreResult.ROLLED_BACK;
        synchronized (writeLock) {
            writesBlocked = true;
            pendingWrite = null;
        }
        return RestoreResult.UNCERTAIN;
    }

    /** Read only the last prior live world, never an external path. */
    void inspectRecovery(long session, LoadListener callback) {
        if (!isCurrent(session) || callback == null) return;
        io.execute(new Runnable() {
            @Override public void run() {
                final ReadResult result = read(recovery, RECOVERY_NAME);
                main.post(new Runnable() {
                    @Override public void run() {
                        if (isCurrent(session)) callback.onLoaded(session, result);
                    }
                });
            }
        });
    }

    // These entry points are not active-world selection and cannot write or
    // replace either existing AtomicFile. Capture a fresh native snapshot on
    // the owning looper; the checked copy below is then independent of it.
    boolean appendNamedWorld(long session, String label, byte[] snapshot, WorldCatalog.Validate validate,
                             CatalogListener<WorldCatalog.Entry> callback) {
        if (!isCurrent(session) || catalogJobs >= MAX_CATALOG_JOBS
                || label == null || label.length() > WorldCatalog.MAX_LABEL_BYTES
                || !policy.accepts(snapshot) || validate == null || callback == null) return false;
        synchronized (writeLock) {
            if (restoreQueued) return false;
            byte[] captured = snapshot.clone();
            return catalogJob(session, new CatalogJob<WorldCatalog.Entry>() {
                @Override public WorldCatalog.Result<WorldCatalog.Entry> run() {
                    return catalog.append(label, captured, validate);
                }
            }, callback);
        }
    }

    boolean listNamedWorlds(long session, WorldCatalog.Validate validate,
                            CatalogListener<List<WorldCatalog.Entry>> callback) {
        if (validate == null) return false;
        return catalogJob(session, new CatalogJob<List<WorldCatalog.Entry>>() {
            @Override public WorldCatalog.Result<List<WorldCatalog.Entry>> run() {
                return catalog.list(validate);
            }
        }, callback);
    }

    boolean readNamedWorld(long session, int id, WorldCatalog.Validate validate,
                           CatalogListener<WorldCatalog.Snapshot> callback) {
        if (validate == null) return false;
        return catalogJob(session, new CatalogJob<WorldCatalog.Snapshot>() {
            @Override public WorldCatalog.Result<WorldCatalog.Snapshot> run() {
                return catalog.read(id, validate);
            }
        }, callback);
    }

    boolean inspectNamedWorld(long session, int id, WorldCatalog.Validate validate,
                              WorldBackupInspector.Describe describe,
                              CatalogListener<WorldBackupInspector.Inspection> callback) {
        if (validate == null || describe == null) return false;
        return catalogJob(session, new CatalogJob<WorldBackupInspector.Inspection>() {
            @Override public WorldCatalog.Result<WorldBackupInspector.Inspection> run() {
                WorldCatalog.Result<WorldCatalog.Snapshot> saved = catalog.read(id, validate);
                if (saved.status != WorldCatalog.Status.OK) return new WorldCatalog.Result<>(saved.status, null);
                WorldBackupInspector.Inspection inspection = WorldBackupInspector.checkPayload(saved.value.bytes,
                        new WorldBackupInspector.Describe() {
                    @Override public String describe(byte[] payload) {
                        return describe.describe(payload.clone());
                    }
                });
                return inspection.checkedPayload == null
                        ? new WorldCatalog.Result<WorldBackupInspector.Inspection>(WorldCatalog.Status.INVALID_WORLD, null)
                        : new WorldCatalog.Result<>(WorldCatalog.Status.OK, inspection);
            }
        }, callback);
    }

    private <T> boolean catalogJob(long session, CatalogJob<T> job, CatalogListener<T> callback) {
        if (!isCurrent(session) || callback == null || catalogJobs >= MAX_CATALOG_JOBS) return false;
        catalogJobs++;
        io.execute(new Runnable() {
            @Override public void run() {
                final WorldCatalog.Result<T> result = job.run();
                main.post(new Runnable() {
                    @Override public void run() {
                        catalogJobs--;
                        if (isCurrent(session)) callback.onResult(session, result);
                    }
                });
            }
        });
        return true;
    }

    private void drainWrites() {
        // Drain all coalesced writes before a newer Activity's queued load can run.
        for (;;) {
            final Write work;
            synchronized (writeLock) {
                work = pendingWrite;
                pendingWrite = null;
                if (work == null) {
                    drainScheduled = false;
                    return;
                }
            }
            if (!write(file, SAVE_NAME, work.bytes)) {
                synchronized (writeLock) {
                    writesBlocked = true;
                    pendingWrite = null;
                }
                main.post(new Runnable() {
                    @Override
                    public void run() {
                        WriteErrorListener listener = work.error.get();
                        if (listener != null && isCurrent(work.session)) {
                            listener.onWriteError(work.session);
                        }
                    }
                });
                // Loop once more under the lock to clear drainScheduled. No
                // subsequent request can enqueue while writesBlocked is true.
            }
        }
    }

    private ReadResult read() { return read(file, SAVE_NAME); }

    private ReadResult read(AtomicFile target, String name) {
        if (target == null) return new ReadResult(State.UNREADABLE, null);
        try (FileInputStream input = target.openRead()) {
            byte[] chunk = new byte[8192];
            ByteArrayOutputStream payload = new ByteArrayOutputStream();
            int read;
            while ((read = input.read(chunk)) != -1) {
                if (read > policy.maxBytes() - payload.size()) {
                    return new ReadResult(State.CORRUPT, null);
                }
                payload.write(chunk, 0, read);
            }
            byte[] bytes = payload.toByteArray();
            return bytes.length == 0
                    || (policy == WorldBackup.Policy.RESIDENT_AND_ORDINARY && !policy.accepts(bytes))
                    ? new ReadResult(State.CORRUPT, null)
                    : new ReadResult(State.LOADED, bytes);
        } catch (FileNotFoundException e) {
            return classifyMissing(name);
        } catch (IOException | SecurityException e) {
            return new ReadResult(State.UNREADABLE, null);
        }
    }

    private ReadResult classifyMissing(String filename) {
        // openRead() also reports inaccessible files as FileNotFoundException.
        // Only a readable directory with no AtomicFile entries proves absence.
        try {
            String[] names = directory.list();
            if (names != null) {
                for (String name : names) {
                    if (name.equals(filename) || name.equals(filename + ".new")
                            || name.equals(filename + ".bak")) {
                        return new ReadResult(State.UNREADABLE, null);
                    }
                }
                return new ReadResult(State.MISSING, null);
            }
        } catch (SecurityException ignored) {
            // Never treat an inaccessible directory as permission to overwrite.
        }
        return new ReadResult(State.UNREADABLE, null);
    }

    private boolean write(AtomicFile target, String filename, byte[] bytes) {
        if (target == null) return false;
        FileOutputStream stream = null;
        try {
            stream = target.startWrite();
            stream.write(bytes);
            stream.getFD().sync();
            target.finishWrite(stream);
            stream = null;
            // AtomicFile reports some rename/fsync failures only in its own log.
            ReadResult verify = read(target, filename);
            return verify.state == State.LOADED && Arrays.equals(bytes, verify.bytes);
        } catch (IOException | SecurityException e) {
            if (stream != null) target.failWrite(stream);
            return false;
        }
    }
}
