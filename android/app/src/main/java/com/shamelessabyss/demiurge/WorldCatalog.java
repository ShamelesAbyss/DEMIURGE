package com.shamelessabyss.demiurge;

import android.util.AtomicFile;

import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileNotFoundException;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.Locale;
import java.util.zip.CRC32;

/** Append-only private copies. There is no live world, source URI or restore handle in this store. */
final class WorldCatalog {
    static final String FILE_NAME = "demiurge-world-catalog-v1.dat";
    static final int MAX_WORLDS = 8;
    static final int MAX_LABEL_BYTES = 32;
    private static final int MAGIC = 0x44574331; // DWC1
    private static final int VERSION = 1;
    private static final int HEADER = 8; // magic (4), version (2), count (2)
    private static final int RECORD = 9; // stable ID (4), name bytes (1), world bytes (4)
    private static final int CHECKSUM = 4;
    static final int MAX_BYTES = HEADER + CHECKSUM
            + MAX_WORLDS * (RECORD + MAX_LABEL_BYTES + TerrainStore.MAX_PAYLOAD_BYTES);

    enum Status { OK, INVALID_LABEL, INVALID_WORLD, COLLISION, FULL, NOT_FOUND, CORRUPT, IO_FAILED, WRITE_BLOCKED }

    /** Future Android UI calls the strict native DME decoder, not just the header check. */
    interface Validate { boolean valid(byte[] bytes); }

    static final class Result<T> {
        final Status status;
        final T value;
        Result(Status status, T value) { this.status = status; this.value = value; }
    }

    static final class Entry {
        final int id;
        final String label;
        final int byteCount;
        private Entry(int id, String label, int byteCount) {
            this.id = id;
            this.label = label;
            this.byteCount = byteCount;
        }
    }

    static final class Snapshot {
        final Entry entry;
        final byte[] bytes;
        private Snapshot(Entry entry, byte[] bytes) {
            this.entry = entry;
            this.bytes = bytes;
        }
    }

    private final File directory;
    private final AtomicFile storage;
    private final WorldBackup.Policy policy;
    private final int maxBytes;
    private boolean writeBlocked;

    /** TerrainStore owns the single process instance and calls it on its serial worker. */
    WorldCatalog(File directory) {
        this(directory, WorldBackup.Policy.ORDINARY_ONLY);
    }

    WorldCatalog(File directory, WorldBackup.Policy policy) {
        this.directory = directory;
        this.policy = java.util.Objects.requireNonNull(policy);
        maxBytes = HEADER + CHECKSUM + MAX_WORLDS * (RECORD + MAX_LABEL_BYTES + policy.maxBytes());
        storage = directory == null ? null : new AtomicFile(new File(directory, FILE_NAME));
    }

    Result<List<Entry>> list(Validate validate) {
        Result<List<Snapshot>> loaded = load(validate);
        if (loaded.status != Status.OK) return fail(loaded.status);
        List<Entry> out = new ArrayList<>(loaded.value.size());
        for (Snapshot slot : loaded.value) out.add(slot.entry);
        return ok(Collections.unmodifiableList(out));
    }

    Result<Snapshot> read(int id, Validate validate) {
        if (id < 1 || id > MAX_WORLDS) return fail(Status.NOT_FOUND);
        Result<List<Snapshot>> loaded = load(validate);
        if (loaded.status != Status.OK) return fail(loaded.status);
        if (id > loaded.value.size()) return fail(Status.NOT_FOUND);
        // load() created a fresh independent payload for this read; it cannot
        // change a saved slot or another previously returned result.
        return ok(loaded.value.get(id - 1));
    }

    Result<Entry> append(String label, byte[] world, Validate validate) {
        if (writeBlocked) return fail(Status.WRITE_BLOCKED);
        if (!validLabel(label)) return fail(Status.INVALID_LABEL);
        if (!policy.accepts(world)) return fail(Status.INVALID_WORLD);
        byte[] immutableWorld = world.clone();
        if (!validSnapshot(immutableWorld, validate)) return fail(Status.INVALID_WORLD);
        Result<List<Snapshot>> loaded = load(validate);
        if (loaded.status != Status.OK) return fail(loaded.status);
        List<Snapshot> worlds = loaded.value;
        String key = label.toLowerCase(Locale.ROOT);
        for (Snapshot slot : worlds) {
            if (slot.entry.label.toLowerCase(Locale.ROOT).equals(key)) return fail(Status.COLLISION);
        }
        if (worlds.size() >= MAX_WORLDS) return fail(Status.FULL);

        Entry entry = new Entry(worlds.size() + 1, label, immutableWorld.length);
        worlds.add(new Snapshot(entry, immutableWorld));
        try {
            byte[] state = encode(worlds);
            if (writeAndReadBack(state)) return ok(entry);
        } catch (IOException | RuntimeException ignored) {
            // A platform error can be reported after the rename reached disk.
            // Do not retry or claim the slot exists without exact readback.
        }
        writeBlocked = true;
        return fail(Status.IO_FAILED);
    }

    private Result<List<Snapshot>> load(Validate validate) {
        Result<byte[]> raw = readRaw();
        if (raw.status != Status.OK) return fail(raw.status);
        if (raw.value == null) return ok(new ArrayList<Snapshot>()); // proven absent
        return decode(raw.value, validate);
    }

    // Non-null only when a validated slot is available. Input bytes are not
    // owned by the validator, so even a faulty callback cannot mutate storage.
    private boolean validSnapshot(byte[] world, Validate validate) {
        try {
            return policy.accepts(world) && validate != null && validate.valid(world.clone());
        } catch (RuntimeException ignored) {
            return false;
        }
    }

    static boolean validLabel(String label) {
        if (label == null || label.isEmpty() || label.length() > MAX_LABEL_BYTES
                || !asciiLetterOrNumber(label.charAt(0)) || label.charAt(label.length() - 1) == ' ') {
            return false;
        }
        char last = 0;
        for (int i = 0; i < label.length(); i++) {
            char c = label.charAt(i);
            if (!asciiLetterOrNumber(c) && c != '-' && c != '_' && c != '.') {
                if (c != ' ' || last == ' ') return false;
            }
            last = c;
        }
        return true;
    }

    private static boolean asciiLetterOrNumber(char c) {
        return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9');
    }

    private byte[] encode(List<Snapshot> slots) throws IOException {
        int size = HEADER + CHECKSUM;
        for (Snapshot slot : slots) size += RECORD + slot.entry.label.length() + slot.bytes.length;
        if (size > maxBytes) throw new IOException("catalog exceeds bounds");
        ByteArrayOutputStream bytes = new ByteArrayOutputStream(size);
        DataOutputStream out = new DataOutputStream(bytes);
        // DWC1 uses big-endian fixed-width fields, ASCII names and raw DME bytes.
        out.writeInt(MAGIC);
        out.writeShort(VERSION);
        out.writeShort(slots.size());
        for (Snapshot slot : slots) {
            out.writeInt(slot.entry.id);
            out.writeByte(slot.entry.label.length());
            out.writeInt(slot.bytes.length);
            out.write(slot.entry.label.getBytes(StandardCharsets.US_ASCII));
            out.write(slot.bytes);
        }
        byte[] body = bytes.toByteArray();
        out.writeInt(checksum(body, body.length));
        return bytes.toByteArray();
    }

    private Result<List<Snapshot>> decode(byte[] raw, Validate validate) {
        if (raw.length < HEADER + CHECKSUM || raw.length > maxBytes) return fail(Status.CORRUPT);
        ByteBuffer src = ByteBuffer.wrap(raw);
        int end = raw.length - CHECKSUM;
        if (checksum(raw, end) != src.getInt(end)) return fail(Status.CORRUPT);
        src.limit(end);
        if (src.getInt() != MAGIC || src.getShort() != VERSION) return fail(Status.CORRUPT);
        int count = src.getShort();
        if (count < 1 || count > MAX_WORLDS) return fail(Status.CORRUPT);
        List<Snapshot> out = new ArrayList<>(count);
        for (int i = 1; i <= count; i++) {
            if (src.remaining() < RECORD || src.getInt() != i) return fail(Status.CORRUPT);
            int labelBytes = src.get() & 0xff;
            int n = src.getInt();
            if (labelBytes < 1 || labelBytes > MAX_LABEL_BYTES || n < policy.minBytes()
                    || n > policy.maxBytes() || labelBytes + n > src.remaining()) {
                return fail(Status.CORRUPT);
            }
            byte[] name = new byte[labelBytes];
            src.get(name);
            String label = new String(name, StandardCharsets.US_ASCII);
            if (!validLabel(label)) return fail(Status.CORRUPT);
            for (Snapshot slot : out) {
                if (slot.entry.label.equalsIgnoreCase(label)) return fail(Status.CORRUPT);
            }
            byte[] payload = new byte[n];
            src.get(payload);
            if (!validSnapshot(payload, validate)) return fail(Status.CORRUPT);
            out.add(new Snapshot(new Entry(i, label, n), payload));
        }
        return src.hasRemaining() ? fail(Status.CORRUPT) : ok(out);
    }

    /** Only a readable private directory with no AtomicFile entries proves absence. */
    private Result<byte[]> absentOrUnreadable() {
        try {
            String[] files = directory == null ? null : directory.list();
            if (files != null) {
                for (String name : files) {
                    if (name.equals(FILE_NAME) || name.equals(FILE_NAME + ".new")
                            || name.equals(FILE_NAME + ".bak")) return fail(Status.IO_FAILED);
                }
                return ok(null);
            }
        } catch (SecurityException ignored) {}
        return fail(Status.IO_FAILED);
    }

    private Result<byte[]> readRaw() {
        if (storage == null) return fail(Status.IO_FAILED);
        try (FileInputStream input = storage.openRead()) {
            byte[] data = new byte[maxBytes + 1];
            int used = 0;
            while (used < data.length) {
                int n = input.read(data, used, data.length - used);
                if (n == -1) break;
                if (n <= 0) return fail(Status.IO_FAILED);
                used += n;
            }
            return used == data.length ? fail(Status.CORRUPT) : ok(Arrays.copyOf(data, used));
        } catch (FileNotFoundException e) {
            return absentOrUnreadable();
        } catch (IOException | SecurityException e) {
            return fail(Status.IO_FAILED);
        }
    }

    private boolean writeAndReadBack(byte[] bytes) throws IOException {
        FileOutputStream out = storage.startWrite();
        try {
            out.write(bytes);
            out.getFD().sync();
            storage.finishWrite(out);
            out = null;
        } finally {
            if (out != null) storage.failWrite(out);
        }
        Result<byte[]> verify = readRaw();
        return verify.status == Status.OK && Arrays.equals(bytes, verify.value);
    }

    private static int checksum(byte[] bytes, int length) {
        CRC32 crc = new CRC32();
        crc.update(bytes, 0, length);
        return (int) crc.getValue();
    }

    private static <T> Result<T> ok(T value) { return new Result<>(Status.OK, value); }
    private static <T> Result<T> fail(Status status) { return new Result<>(status, null); }
}
