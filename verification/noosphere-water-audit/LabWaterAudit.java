package com.shamelessabyss.demiurge;

/** Presentation only; all accounting was computed by the native inspector. */
final class LabWaterAudit {
    private LabWaterAudit() {}
    static String text(long[] row) {
        String title = "\n\nWATER AUDIT · NOOSPHERE";
        if (row == null || row.length != 8 || row[0] <= 0) {
            return title + "\nNo completed Surface Lab tick in this session.";
        }
        return title + "\nLast Surface Lab tick " + row[0] + " (water units)"
                + "\nBefore " + row[1] + " · expected " + row[6] + " · observed " + row[7]
                + "\nRain +" + row[2] + " · rejected " + row[3]
                + " · evaporation −" + row[4] + " · quenching −" + row[5]
                + (row[6] == row[7] ? "\nBalance matched" : "\nBalance mismatch");
    }
}
