package com.shamelessabyss.demiurge;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.charset.CodingErrorAction;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.UUID;
import java.util.regex.Pattern;

/** App-private live DME5 slots. Listing never opens or repairs a checkpoint. */
final class RealmShelf {
    static final String LEGACY = "legacy-personal";
    static final String LEGACY_LEAF = "living-kingdoms-active.dme5";
    static final String DIRECTORY = "living-kingdoms-shelf";
    static final String CHECKPOINT = "realm.dme5", NAME = "name.txt";
    static final int MAX_NAME_BYTES = 80, MAX_WORLDS = 32;
    private static final Pattern UUID_LEAF = Pattern.compile(
            "[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}");

    static final class Entry {
        final String id, title;
        final File checkpoint;
        final boolean needsRecovery;

        Entry(String id, String title, File checkpoint, boolean needsRecovery) {
            this.id = id;
            this.title = title;
            this.checkpoint = checkpoint;
            this.needsRecovery = needsRecovery;
        }

        String display() {
            return title + (LEGACY.equals(id) ? "" : "  ·  " + id.substring(0, 8))
                    + (needsRecovery ? "  ·  Recovery needed" : "");
        }
    }

    private final File filesDir;
    private final File root;

    RealmShelf(File appFilesDir) throws IOException {
        filesDir = appFilesDir.getCanonicalFile();
        if (!filesDir.isDirectory()) throw new IOException("World files directory unavailable");
        root = directChild(filesDir, DIRECTORY);
        if (root.exists() && !root.isDirectory()) throw new IOException("Realm Shelf unavailable");
    }

    static boolean validUuid(String id) {
        return id != null && UUID_LEAF.matcher(id).matches();
    }

    static String cleanName(String input) {
        if (input == null || input.length() > MAX_NAME_BYTES) return null;
        // Reject controls even at the edges, before stripping ordinary spaces.
        for (int i = 0; i < input.length(); ) {
            int c = input.codePointAt(i);
            int type = Character.getType(c);
            if (type == Character.CONTROL || type == Character.FORMAT || type == Character.SURROGATE
                    || type == Character.LINE_SEPARATOR || type == Character.PARAGRAPH_SEPARATOR) return null;
            i += Character.charCount(c);
        }
        String name = input.trim();
        return name.isEmpty() || name.getBytes(StandardCharsets.UTF_8).length > MAX_NAME_BYTES ? null : name;
    }

    List<Entry> list() throws IOException {
        ArrayList<Entry> entries = new ArrayList<>();
        try {
            Entry legacy = find(LEGACY);
            if (legacy != null) entries.add(legacy);
        } catch (IOException unsafeLegacy) {
            // Do not let a damaged legacy path hide unrelated personal worlds.
        }
        File shelfDir = checkedRoot();
        if (!shelfDir.exists()) return entries;
        String[] names = shelfDir.list();
        if (names == null) throw new IOException("Could not read Realm Shelf");
        ArrayList<Entry> named = new ArrayList<>();
        for (String id : names) {
            if (!validUuid(id)) continue;
            try {
                Entry entry = find(id);
                if (entry != null) named.add(entry);
            } catch (IOException unsafeOrUnreadable) {
                // One path problem cannot hide valid worlds or read outside the shelf.
            }
        }
        Collections.sort(named, new java.util.Comparator<Entry>() {
            @Override public int compare(Entry a, Entry b) {
                int result = a.title.compareToIgnoreCase(b.title);
                return result == 0 ? a.id.compareTo(b.id) : result;
            }
        });
        entries.addAll(named);
        return entries;
    }

    Entry find(String id) throws IOException {
        if (LEGACY.equals(id)) {
            File base = directChild(filesDir, LEGACY_LEAF);
            boolean recovery = hasRecoverySibling(base);
            if (!base.exists() && !recovery) return null;
            return new Entry(LEGACY, "My realm (legacy)", base, recovery || !base.isFile());
        }
        if (!validUuid(id)) throw new IOException("Invalid Realm Shelf ID");
        File dir = directChild(checkedRoot(), id);
        if (!dir.isDirectory()) return null;
        File base = directChild(dir, CHECKPOINT);
        boolean recovery = hasRecoverySibling(base);
        return new Entry(id, readLabel(dir, id), base, recovery || !base.isFile());
    }

    Entry reserve(String title) throws IOException {
        String name = cleanName(title);
        if (name == null) throw new IOException("Invalid world name");
        File shelfDir = checkedRoot();
        if (!shelfDir.exists() && !shelfDir.mkdir()) throw new IOException("Could not create Realm Shelf");
        String[] names = shelfDir.list();
        if (names == null) throw new IOException("Could not read Realm Shelf");
        int reserved = 0;
        for (String id : names) if (validUuid(id)) reserved++;
        if (reserved >= MAX_WORLDS) throw new IOException("Realm Shelf is full");
        for (int attempt = 0; attempt < 4; attempt++) {
            String id = UUID.randomUUID().toString();
            File dir = directChild(shelfDir, id);
            if (!dir.mkdir()) {
                if (dir.exists()) continue;
                throw new IOException("Could not reserve a new world");
            }
            File label = directChild(dir, NAME);
            // Exclusive UUID-directory creation ensures this cannot replace an existing label.
            try (FileOutputStream stream = new FileOutputStream(label)) {
                stream.write(name.getBytes(StandardCharsets.UTF_8));
            } catch (IOException missingLabel) {
                // The save is more important than its title. A created checkpoint remains
                // visible with an ID-derived label if metadata isn't recoverable.
            }
            File checkpoint = directChild(dir, CHECKPOINT);
            if (checkpoint.exists() || hasRecoverySibling(checkpoint)) {
                throw new IOException("New checkpoint slot is already occupied");
            }
            return new Entry(id, readLabel(dir, id), checkpoint, false);
        }
        throw new IOException("Could not reserve a unique world");
    }

    /** Check before any file open; never adopt a sibling as a fresh game. */
    File readableCheckpoint(Entry entry) throws IOException {
        File checkpoint = checkedCheckpoint(entry);
        if (!checkpoint.isFile() || hasRecoverySibling(checkpoint)) {
            throw new IOException("Checkpoint needs recovery; files were left unchanged");
        }
        return checkpoint;
    }

    /** Recheck the opaque slot before the Activity's bounded, verified AtomicFile save. */
    File checkedCheckpoint(Entry entry) throws IOException {
        if (entry == null) throw new IOException("Missing Realm Shelf slot");
        File expected = LEGACY.equals(entry.id) ? directChild(filesDir, LEGACY_LEAF)
                : namedCheckpoint(entry.id);
        if (!expected.equals(entry.checkpoint) || hasRecoverySibling(expected)
                || (expected.exists() && !expected.isFile())) {
            throw new IOException("Checkpoint needs recovery; files were left unchanged");
        }
        return expected;
    }

    private File namedCheckpoint(String id) throws IOException {
        if (!validUuid(id)) throw new IOException("Invalid Realm Shelf ID");
        File dir = directChild(checkedRoot(), id);
        if (!dir.isDirectory()) throw new IOException("Realm Shelf slot unavailable");
        return directChild(dir, CHECKPOINT);
    }

    private File checkedRoot() throws IOException { return directChild(filesDir, DIRECTORY); }

    private static boolean hasRecoverySibling(File base) throws IOException {
        File parent = base.getParentFile();
        return directChild(parent, base.getName() + ".bak").exists()
                || directChild(parent, base.getName() + ".new").exists();
    }

    private static String readLabel(File dir, String id) {
        String fallback = "Realm " + id.substring(0, 8);
        try {
            File label = directChild(dir, NAME);
            if (!label.isFile() || label.length() > MAX_NAME_BYTES) return fallback;
            byte[] bytes = new byte[MAX_NAME_BYTES + 1];
            int used = 0;
            try (FileInputStream stream = new FileInputStream(label)) {
                while (used < bytes.length) {
                    int n = stream.read(bytes, used, bytes.length - used);
                    if (n < 0) break;
                    used += n;
                }
            }
            if (used > MAX_NAME_BYTES) return fallback;
            String value = StandardCharsets.UTF_8.newDecoder()
                    .onMalformedInput(CodingErrorAction.REPORT)
                    .onUnmappableCharacter(CodingErrorAction.REPORT)
                    .decode(ByteBuffer.wrap(bytes, 0, used)).toString();
            String clean = cleanName(value);
            return clean == null ? fallback : clean;
        } catch (IOException invalidLabel) {
            return fallback;
        }
    }

    private static File directChild(File parent, String leaf) throws IOException {
        File child = new File(parent, leaf);
        if (!leaf.equals(child.getName()) || !parent.equals(child.getParentFile())
                || Files.isSymbolicLink(child.toPath()) || !child.equals(child.getCanonicalFile())) {
            throw new IOException("Unsafe world file path");
        }
        return child;
    }
}
