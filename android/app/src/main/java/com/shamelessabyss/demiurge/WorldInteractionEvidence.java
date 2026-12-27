package com.shamelessabyss.demiurge;

/** In-memory evidence from existing receipts, not a second simulation or a log. */
final class WorldInteractionEvidence {
    private String lastAction;
    private int presentWidth;
    private int presentHeight;

    void onTapReceipt(int code) {
        switch (code) {
            case 1: lastAction = "Terrain paint accepted."; break;
            case 3: lastAction = "Surface Lab action accepted."; break;
            case 8: lastAction = "Sow Forage accepted: wildlife rations added."; break;
            case -15: lastAction = "Sow Forage rejected: choose safe grass or forest in the active Lab."; break;
            case -16: lastAction = "Sow Forage: wildlife forage is already full here."; break;
            case 6: lastAction = "Meteor impact accepted."; break;
            case -1: lastAction = "Step rejected outside the active Lab."; break;
            case -2: lastAction = "Wildlife placement rejected."; break;
            case -3: lastAction = "Time change rejected: no active Lab."; break;
            case -4: lastAction = "Weather or Drain tap rejected outside the Lab."; break;
            case -5: lastAction = "Camp placement rejected."; break;
            case -6: lastAction = "Drain: no water removed."; break;
            case -7: lastAction = "Drain: original water is protected until the first Step."; break;
            case -8: lastAction = "Rain: the target tiles are full."; break;
            case -9: lastAction = "Ignite: no new fire."; break;
            case -10: lastAction = "Meteor rejected outside the Surface Lab."; break;
            case -11: lastAction = "Meteor: no material or ignition changed."; break;
            case -13: lastAction = "Biome brush rejected: its footprint overlaps the Lab."; break;
            default: break; // Pan, tool selection, dialogs and undocumented inputs are not world receipts.
        }
    }

    // UI-thread SurfaceHolder dimensions at observation, not a queried swapchain extent.
    void onPresent(int width, int height) {
        if (width <= 0 || height <= 0) return;
        presentWidth = width;
        presentHeight = height;
    }

    void clear() {
        lastAction = null;
        presentWidth = presentHeight = 0;
    }

    String summary(int width, int height) {
        return "This session"
                + "\nLast world action: " + (lastAction == null ? "None recorded." : lastAction)
                + "\nCurrent Android surface: " + size(width, height)
                + "\nAndroid surface when last Vulkan acceptance was observed: " + size(presentWidth, presentHeight)
                + "\nAction and present are separate. These are not swapchain dimensions, pixel proof, or frame-rate data.";
    }

    private static String size(int width, int height) {
        return width > 0 && height > 0 ? width + " × " + height + " px" : "Unavailable";
    }
}
