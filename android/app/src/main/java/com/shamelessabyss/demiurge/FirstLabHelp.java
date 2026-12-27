package com.shamelessabyss.demiurge;

/** One-time, in-session help for a verified missing Lab, not a tutorial save. */
final class FirstLabHelp {
    private static final String START =
            "1. Choose Step or Rain in the toolbar.\n"
            + "2. Tap the map to start a local simulation.\n"
            + "3. Rain can start a paused Lab. Ignite and Drain need an active Lab. To advance time, choose Step and tap inside the amber boundary.\n\n"
            + "Painting changes terrain; it does not advance time.";

    private boolean shown;
    private boolean checkedWeatherWorld;

    void onWorldReplaced() {
        checkedWeatherWorld = false;
    }

    /** Weather refusal is ambiguous; query live world kind once for this world. */
    boolean needsWorldKind(int receipt) {
        return receipt == -4 && !shown && !checkedWeatherWorld;
    }

    String onRefusedTap(int receipt, byte[] snapshot) {
        if (shown) return null;
        if (receipt == -4) {
            if (checkedWeatherWorld) return null;
            checkedWeatherWorld = true;
            // A live native DME1 has only editable terrain. DME2 and DME3
            // contain a Lab; this refusal could just be outside its boundary.
            if (!WorldBackup.isSnapshot(snapshot) || snapshot[3] != '1') return null;
        } else if (receipt != -3) {
            return null;
        }
        shown = true;
        return START;
    }
}
