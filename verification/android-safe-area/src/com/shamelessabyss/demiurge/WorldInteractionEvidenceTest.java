package com.shamelessabyss.demiurge;

public final class WorldInteractionEvidenceTest {
    private static void require(boolean ok) {
        if (!ok) throw new AssertionError("world interaction evidence");
    }

    public static void main(String[] args) {
        WorldInteractionEvidence info = new WorldInteractionEvidence();
        require(info.summary(0, 0).contains("Last world action: None recorded."));
        info.onTapReceipt(1);
        info.onPresent(1076, 1635);
        info.onTapReceipt(2);
        info.onTapReceipt(4);
        info.onTapReceipt(5);
        info.onTapReceipt(0);
        String resized = info.summary(2076, 2152);
        require(resized.contains("Last world action: Terrain paint accepted."));
        require(resized.contains("Current Android surface: 2076 × 2152 px"));
        require(resized.contains("Android surface when last Vulkan acceptance was observed: 1076 × 1635 px"));
        require(resized.contains("not swapchain dimensions, pixel proof, or frame-rate data"));
        info.onTapReceipt(-8);
        require(info.summary(2076, 2152).contains("Rain: the target tiles are full."));
        info.onTapReceipt(8);
        require(info.summary(2076, 2152).contains("Sow Forage accepted: wildlife rations added."));
        info.onTapReceipt(2);
        require(info.summary(2076, 2152).contains("Sow Forage accepted"));
        info.onTapReceipt(-15);
        require(info.summary(2076, 2152).contains("Sow Forage rejected"));
        info.onTapReceipt(-16);
        require(info.summary(2076, 2152).contains("wildlife forage is already full here."));
        require(info.summary(2076, 2152).contains("1076 × 1635 px"));
        info.onPresent(2076, 2152);
        info.onPresent(0, 2152);
        require(info.summary(0, 0).contains("Android surface when last Vulkan acceptance was observed: 2076 × 2152 px"));
        info.clear();
        require(info.summary(2076, 2152).contains("Android surface when last Vulkan acceptance was observed: Unavailable"));
        require(info.summary(2076, 2152).contains("Last world action: None recorded."));
        System.out.println("PASS intervention receipts, resize evidence, and reopen reset stay separate");
    }
}
