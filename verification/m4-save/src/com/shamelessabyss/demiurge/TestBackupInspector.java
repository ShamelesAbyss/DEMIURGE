package com.shamelessabyss.demiurge;

import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;

final class TestBackupInspector {
    private static void require(boolean pass) {
        if (!pass) throw new AssertionError();
    }

    private static byte[] payload(int len) {
        byte[] out = new byte[len];
        if (len >= 4) {
            out[0] = 'D'; out[1] = 'M'; out[2] = 'E'; out[3] = '3';
        }
        return out;
    }

    public static void main(String[] args) throws IOException {
        // Compact phone, cover display, expanded foldable, and landscape.
        require(WorldBackupInspector.fileRowHeightPx(320, 568, 1f) == 56);
        require(WorldBackupInspector.fileRowHeightPx(1080, 2100, 3f) == 168);
        require(WorldBackupInspector.fileRowHeightPx(2076, 1900, 3f) == 168);
        require(WorldBackupInspector.fileRowHeightPx(2100, 928, 3f) == 168);
        // Unusually short/narrow split-screen falls back to full world surface.
        require(WorldBackupInspector.fileRowHeightPx(2100, 887, 3f) == 0);
        require(WorldBackupInspector.fileRowHeightPx(551, 1200, 3f) == 0);
        require(WorldBackupInspector.fileRowHeightPx(320, 269, .875f) == 49);
        require(WorldBackupInspector.fileRowHeightPx(320, 268, .875f) == 0);
        int coverLandscape = WorldBackupInspector.fileRowHeightPx(2100, 887, 3f);
        int unfolded = WorldBackupInspector.fileRowHeightPx(2076, 1900, 3f);
        require(WorldBackupInspector.needsCompactWorldActions(coverLandscape));
        require(!WorldBackupInspector.needsCompactWorldActions(unfolded));
        require(WorldBackupInspector.needsCompactWorldActions(coverLandscape));
        CharSequence[] actions = WorldBackupInspector.compactWorldActionLabels();
        require(actions.length == 4);
        require("Export a backup".contentEquals(actions[0]));
        require("Inspect a backup".contentEquals(actions[1]));
        require("World copies".contentEquals(actions[2]));
        require("Previous world (recovery)".contentEquals(actions[3]));
        require(WorldBackupInspector.RECOVERY_TITLE.contains("Recovery"));
        require(WorldBackupInspector.RECOVERY_EXPLANATION.contains("separate from your named copies"));
        require(WorldBackupInspector.compactWorldActionAt(0) == WorldBackupInspector.WorldAction.EXPORT);
        require(WorldBackupInspector.compactWorldActionAt(1) == WorldBackupInspector.WorldAction.INSPECT);
        require(WorldBackupInspector.compactWorldActionAt(2) == WorldBackupInspector.WorldAction.COPIES);
        require(WorldBackupInspector.compactWorldActionAt(-1) == WorldBackupInspector.WorldAction.NONE);
        require(WorldBackupInspector.compactWorldActionAt(3) == WorldBackupInspector.WorldAction.RECOVERY);
        require(WorldBackupInspector.compactWorldActionAt(4) == WorldBackupInspector.WorldAction.NONE);
        actions[1] = "tampered";
        require("Inspect a backup".contentEquals(WorldBackupInspector.compactWorldActionLabels()[1]));

        String[] emptyList = WorldBackupInspector.worldListLabels(new String[0]);
        require(emptyList.length == 2 && "Active world info".equals(emptyList[0]));
        require("Create seeded copy…".equals(emptyList[1]));
        require(WorldBackupInspector.isSeedWorldRow(1, 0));
        require(WorldBackupInspector.isSeedWorldRow(1, 7));
        require(!WorldBackupInspector.isSeedWorldRow(1, 8));
        require(WorldBackupInspector.namedCopyIndex(0, 0) == -1);
        require(WorldBackupInspector.namedCopyIndex(1, 7) == -1);
        require(WorldBackupInspector.namedCopyIndex(2, 7) == 0);
        require(WorldBackupInspector.namedCopyIndex(8, 7) == 6);
        require(WorldBackupInspector.namedCopyIndex(9, 7) == -1);
        require(WorldBackupInspector.parseWorldSeed("0") == 0L);
        require(WorldBackupInspector.parseWorldSeed("9223372036854775808") == Long.MIN_VALUE);
        require(WorldBackupInspector.parseWorldSeed("18446744073709551615") == -1L);
        require(WorldBackupInspector.parseWorldSeed("18446744073709551616") == null);
        require(WorldBackupInspector.parseWorldSeed("184467440737095516150") == null);
        require(WorldBackupInspector.parseWorldSeed("-1") == null);
        require(WorldBackupInspector.parseWorldSeed("+1") == null);
        require(WorldBackupInspector.parseWorldSeed(" 1") == null);
        require(WorldBackupInspector.parseWorldSeed("１") == null);
        require(WorldBackupInspector.parseWorldSeed("") == null);
        String[] names = { "Active world info", "Previous world", "A", "B", "C", "D", "E", "F" };
        String[] full = WorldBackupInspector.worldListLabels(names);
        require(full.length == 9 && "Copy: Active world info".equals(full[1]));
        require("Copy: Previous world".equals(full[2]));
        for (int row = 1; row < full.length; row++) {
            require(WorldBackupInspector.namedCopyIndex(row, names.length) == row - 1);
        }
        require(WorldBackupInspector.namedCopyIndex(-1, 8) == -1);
        require(WorldBackupInspector.namedCopyIndex(Integer.MAX_VALUE, 8) == -1);
        String activeInfo = WorldBackupInspector.activeWorldMessage(new WorldBackupInspector.Inspection(
                "Seed: 18446744073709551615\nWorld: 512 x 512 tiles\nLab: absent\nCamp: absent",
                new byte[] { 1 }));
        require(activeInfo.contains("18446744073709551615"));
        require(!activeInfo.contains("PAINT") && !activeInfo.contains("Pinch"));
        String controls = WorldBackupInspector.editorControlsGuide();
        require(!controls.contains("Seed:") && !controls.contains("Previous world"));
        require(controls.contains("R0 paints one tile; R1 paints up to 5; R2 paints up to 13"));
        require(controls.contains("still affect one tile inside the Lab"));
        require(controls.contains("one tick") && controls.contains("clock to run or pause time"));
        require(controls.contains("Pinch to zoom") && controls.contains("amber boundary"));
        String[] palette = WorldBackupInspector.biomeBrushLabels();
        require(java.util.Arrays.equals(palette, new String[] {
                "Deep Ocean", "Shallows", "Sand", "Grass", "Forest", "Hills", "Mountain", "Snow", "Lava"
        }));
        palette[2] = "tampered";
        require("Sand".equals(WorldBackupInspector.biomeBrushLabels()[2]));
        require(WorldBackupInspector.activeWorldMessage(null).startsWith("The active world could not be read."));
        byte[] terrain = new byte[32];
        terrain[0] = 'D'; terrain[1] = 'M'; terrain[2] = 'E'; terrain[3] = '1';
        byte[] lab = terrain.clone();
        lab[3] = '2';
        byte[] camp = terrain.clone();
        camp[3] = '3';
        FirstLabHelp compact = new FirstLabHelp();
        require(compact.needsWorldKind(-4));
        require(compact.onRefusedTap(-4, lab) == null);
        require(!compact.needsWorldKind(-4));
        require(compact.onRefusedTap(-4, terrain) == null);
        compact.onWorldReplaced();
        require(compact.needsWorldKind(-4));
        String afterReplace = compact.onRefusedTap(-4, terrain);
        require(afterReplace.contains("Choose Step") && afterReplace.contains("amber boundary"));
        require(afterReplace.contains("does not advance time"));
        require(compact.onRefusedTap(-3, null) == null);
        FirstLabHelp wide = new FirstLabHelp();
        require(wide.onRefusedTap(-4, camp) == null);
        require(!wide.needsWorldKind(-3));
        require(wide.onRefusedTap(-3, null).equals(afterReplace));
        FirstLabHelp unknown = new FirstLabHelp();
        require(unknown.onRefusedTap(-4, null) == null);
        require(unknown.onRefusedTap(2, terrain) == null);
        WorldBackupInspector.Describe unexpected = bytes -> { throw new AssertionError("decoded unexpectedly"); };
        require(WorldBackupInspector.inspect(null, unexpected) == null);
        require(WorldBackupInspector.inspect(() -> null, unexpected).equals(WorldBackupInspector.UNREADABLE));
        require(WorldBackupInspector.inspect(() -> { throw new IOException(); }, unexpected)
                .equals(WorldBackupInspector.UNREADABLE));
        require(WorldBackupInspector.inspect(() -> { throw new SecurityException(); }, unexpected)
                .equals(WorldBackupInspector.UNREADABLE));
        require(WorldBackupInspector.inspect(() -> new ByteArrayInputStream(payload(31)), unexpected)
                .equals(WorldBackupInspector.INVALID));
        require(WorldBackupInspector.inspect(() -> new ByteArrayInputStream(payload(32)), bytes -> null)
                .equals(WorldBackupInspector.INVALID));
        require(WorldBackupInspector.inspect(
                () -> new ByteArrayInputStream(payload(TerrainStore.MAX_PAYLOAD_BYTES + 500)), unexpected)
                .equals(WorldBackupInspector.TOO_LARGE));
        require(WorldBackupInspector.inspect(() -> new InputStream() {
            @Override public int read() { return 0; }
            @Override public int read(byte[] b, int start, int len) { return 0; }
        }, unexpected).equals(WorldBackupInspector.UNREADABLE));
        require(WorldBackupInspector.inspect(() -> new ByteArrayInputStream(payload(32)) {
            @Override public void close() throws IOException { throw new IOException(); }
        }, unexpected).equals(WorldBackupInspector.UNREADABLE));
        final int[] requested = {0};
        require(WorldBackupInspector.inspect(() -> new InputStream() {
            @Override public int read() { throw new AssertionError("unbounded read"); }
            @Override public int read(byte[] b, int start, int len) {
                requested[0] += len;
                Arrays.fill(b, start, start + len, (byte) 0);
                return len;
            }
        }, unexpected).equals(WorldBackupInspector.TOO_LARGE));
        require(requested[0] == TerrainStore.MAX_PAYLOAD_BYTES + 1);

        // Verify full-limit stream handling and no writes to the chosen file.
        Path file = Files.createTempFile("demiurge-inspection-", ".dme");
        try {
            byte[] sample = payload(TerrainStore.MAX_PAYLOAD_BYTES);
            Files.write(file, sample);
            String result = WorldBackupInspector.inspect(() -> Files.newInputStream(file), bytes -> {
                require(Arrays.equals(bytes, sample));
                return "valid native summary";
            });
            require(result.equals("valid native summary"));
            require(Arrays.equals(Files.readAllBytes(file), sample));
        } finally {
            Files.delete(file);
        }
        byte[] liveBytes = payload(32);
        byte[] copyBytes = liveBytes.clone();
        copyBytes[8] = 1;
        WorldBackupInspector.Inspection live = WorldBackupInspector.checkPayload(liveBytes,
                bytes -> "Seed: 42\nLab tick: 18\nCamp: 5 people");
        WorldBackupInspector.Inspection copy = WorldBackupInspector.checkPayload(copyBytes,
                bytes -> "Seed: 42\nLab tick: 7\nCamp: absent");
        WorldBackupInspector.ReplacementPreview preview = WorldBackupInspector.compareNamedCopy("Wetlands", live, copy);
        require(preview.canReplace);
        require(preview.message.contains("CURRENT WORLD · AT PREVIEW\nSeed: 42\nLab tick: 18"));
        require(preview.message.contains("NAMED COPY · Wetlands\nSeed: 42\nLab tick: 7"));
        require(preview.message.contains("Previous world") && preview.message.contains("paused"));
        require(liveBytes[8] == 0 && copyBytes[8] == 1);
        require(!WorldBackupInspector.compareNamedCopy("Wetlands", live,
                new WorldBackupInspector.Inspection("Renamed summary", liveBytes.clone())).canReplace);
        require(WorldBackupInspector.compareNamedCopy("Wetlands", live,
                new WorldBackupInspector.Inspection(live.summary, copyBytes)).canReplace);
        require(!WorldBackupInspector.compareNamedCopy("Wetlands", null, copy).canReplace);
        require(!WorldBackupInspector.compareNamedCopy("Wetlands", live,
                new WorldBackupInspector.Inspection(WorldBackupInspector.INVALID, null)).canReplace);
        System.out.println("Bounded read-only backup inspection Java tests passed.");
    }
}
