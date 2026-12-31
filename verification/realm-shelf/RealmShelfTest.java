package com.shamelessabyss.demiurge;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.List;

public final class RealmShelfTest {
    private interface Job { void run() throws IOException; }
    private static void reject(Job job) throws Exception {
        try { job.run(); throw new AssertionError("Expected IOException"); }
        catch (IOException okay) {}
    }
    private static final byte[] ORIGINAL = {68,77,69,53,1,2,3};
    private static final byte[] SECOND = {68,77,69,53,4,5,6};

    public static void main(String[] args) throws Exception {
        Path files = Files.createTempDirectory("demiurge-shelf-test-");
        RealmShelf shelf = new RealmShelf(files.toFile());
        Path legacy = files.resolve(RealmShelf.LEGACY_LEAF);
        Path demo = files.resolve("living-kingdoms-watercourse.dme5");
        Path root = files.resolve(RealmShelf.DIRECTORY);
        assert shelf.list().isEmpty() && !Files.exists(root);
        Files.write(legacy, ORIGINAL);
        Files.write(demo, ORIGINAL);
        assert shelf.list().size() == 1 && shelf.list().get(0).checkpoint.toPath().equals(legacy);
        assert RealmShelf.cleanName("  Night Orchard  ").equals("Night Orchard");
        assert RealmShelf.cleanName("\nNight Orchard") == null;
        assert RealmShelf.cleanName("Bog\u202eRealm") == null;
        assert RealmShelf.cleanName(" ") == null;

        assert RealmShelf.cleanName("界".repeat(26)) != null;
        assert RealmShelf.cleanName("界".repeat(27)) == null;
        assert RealmShelf.cleanName("\ud800") == null;
        for (String id : new String[] {"../x", "/tmp/x", "..", "a\\x", "%2f", "deadbeef",
                    "00000000-0000-0000-0000-000000000000", "FFFFFFFF-FFFF-4FFF-AFFF-FFFFFFFFFFFF",
                    "ffffffff-ffff-4fff-afff-ffffffffffff.new"}) {
            assert !RealmShelf.validUuid(id);
            reject(() -> shelf.find(id));
        }
        // Equal names are independent worlds; diagnostics include opaque ID suffixes.
        RealmShelf.Entry first = shelf.reserve("Willow");
        assert RealmShelf.validUuid(first.id) && !first.checkpoint.exists();
        assert shelf.find(first.id).needsRecovery;
        reject(() -> shelf.readableCheckpoint(shelf.find(first.id)));
        Files.write(first.checkpoint.toPath(), ORIGINAL);
        RealmShelf.Entry second = shelf.reserve("Willow");
        Files.write(second.checkpoint.toPath(), SECOND);
        assert !first.id.equals(second.id) && !first.display().equals(second.display());
        assert Arrays.equals(Files.readAllBytes(legacy), ORIGINAL);
        assert Arrays.equals(Files.readAllBytes(demo), ORIGINAL);
        assert Arrays.equals(Files.readAllBytes(shelf.readableCheckpoint(shelf.find(first.id)).toPath()), ORIGINAL);
        assert Arrays.equals(Files.readAllBytes(shelf.readableCheckpoint(shelf.find(second.id)).toPath()), SECOND);
        List<RealmShelf.Entry> entries = shelf.list();
        assert entries.size() == 3 && RealmShelf.LEGACY.equals(entries.get(0).id);
        assert entries.get(1).id.compareTo(entries.get(2).id) < 0;
        Files.write(second.checkpoint.toPath(), new byte[]{9});
        assert shelf.list().size() == 3; // Native decoder flags this on opening, not listing.
        Files.write(second.checkpoint.toPath().resolveSibling("realm.dme5.new"), ORIGINAL);
        reject(() -> shelf.readableCheckpoint(shelf.find(second.id)));
        assert Files.readAllBytes(second.checkpoint.toPath())[0] == 9;
        assert Arrays.equals(Files.readAllBytes(second.checkpoint.toPath().resolveSibling("realm.dme5.new")), ORIGINAL);
        assert shelf.find(second.id).needsRecovery && !shelf.find(first.id).needsRecovery;
        Files.write(first.checkpoint.toPath().resolveSibling("name.txt"), new byte[]{(byte)0xff});
        assert shelf.find(first.id).title.equals("Realm " + first.id.substring(0,8));
        Path outside = Files.createTempDirectory("demiurge-shelf-outside-");
        Files.write(outside.resolve(RealmShelf.CHECKPOINT), SECOND);
        String fake = "ffffffff-ffff-4fff-afff-ffffffffffff";
        Files.createSymbolicLink(root.resolve(fake), outside);
        reject(() -> shelf.find(fake));
        assert shelf.list().size() == 3;
        Path named = root.resolve("eeeeeeee-eeee-4eee-aeee-eeeeeeeeeeee");
        Files.createDirectory(named);
        Files.createSymbolicLink(named.resolve(RealmShelf.CHECKPOINT), outside.resolve(RealmShelf.CHECKPOINT));
        reject(() -> shelf.find(named.getFileName().toString()));
        assert Arrays.equals(Files.readAllBytes(outside.resolve(RealmShelf.CHECKPOINT)), SECOND);
        Path symlinkRootFiles = Files.createTempDirectory("demiurge-shelf-unsafe-root-");
        Files.createSymbolicLink(symlinkRootFiles.resolve(RealmShelf.DIRECTORY), outside);
        reject(() -> new RealmShelf(symlinkRootFiles.toFile()));
        Path full = Files.createTempDirectory("demiurge-shelf-full-");
        Path slots = Files.createDirectory(full.resolve(RealmShelf.DIRECTORY));
        for (int i = 0; i < RealmShelf.MAX_WORLDS; i++) {
            Files.createDirectory(slots.resolve(String.format(java.util.Locale.ROOT,
                    "00000000-aaaa-4aaa-8aaa-%012x", i)));
        }
        RealmShelf fullShelf = new RealmShelf(full.toFile());
        reject(() -> fullShelf.reserve("Cap test"));
        assert fullShelf.list().size() == RealmShelf.MAX_WORLDS;
        System.out.println("RealmShelfTest PASS");
    }
}
