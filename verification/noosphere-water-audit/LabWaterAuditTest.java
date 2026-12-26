package com.shamelessabyss.demiurge;

final class LabWaterAuditTest {
    public static void main(String[] args) {
        check(LabWaterAudit.text(null).contains("No completed"));
        check(LabWaterAudit.text(new long[7]).contains("No completed"));
        check(LabWaterAudit.text(new long[8]).contains("No completed"));
        long[] row = {2, 96, 0, 0, 0, 0, 96, 96};
        String matched = LabWaterAudit.text(row);
        check(matched.contains("Last Surface Lab tick 2") && matched.contains("Balance matched"));
        row[7] = 97;
        String mismatch = LabWaterAudit.text(row);
        check(mismatch.contains("expected 96") && mismatch.contains("observed 97")
                && mismatch.contains("Balance mismatch"));
        System.out.println("PASS optional Lab Water Audit UI receipt and absent formatting");
    }
    private static void check(boolean valid) { if (!valid) throw new AssertionError(); }
}
