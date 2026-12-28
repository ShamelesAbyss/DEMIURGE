package com.shamelessabyss.demiurge;

/**
 * Typed JNI gateway for Operation Apotheosis native subsystems:
 * COSMOGENESIS world generation & previews, 48 DIVINITY god powers,
 * EUPHONIA stereo PCM audio, AEGIS adaptive telemetry, ORACLE JSON export,
 * and DME5 chunked modular save/restore.
 */
public final class ApotheosisBridge {
    private ApotheosisBridge() {}

    public static native long createSession(long seed, int sizePreset, int archetype);
    public static native void destroySession(long handle);
    public static native boolean stepSession(long handle);
    public static native boolean selectPower(long handle, int powerId, int brushSize, int intensity);
    public static native boolean castAt(long handle, int worldX, int worldY);
    public static native boolean setDrawer(long handle, int drawer);
    public static native int renderAudioPcm(long handle, short[] outInterleavedStereo);
    public static native boolean setAudioVolumes(
            long handle, float master, float music, float ambient, float effects, float ui, boolean muted);
    public static native int reportAegisTelemetry(
            long handle, long nowUs, int memPermille, long cpuUs, long gpuUs, int thermalLevel, int displayHz);
    public static native boolean setGovernorMode(long handle, int mode);
    public static native byte[] cosmogenesisPreview(
            long seed, int sizePreset, int archetype, int landRatio, int mountains,
            int tempOffset, int rainOffset, int width, int height);
    public static native String exportOracleJson(long handle);
    public static native byte[] searchPowers(String query);
    public static native byte[] saveDme5(long handle);
    public static native boolean loadDme5(long handle, byte[] payload);
    /**
     * Uploads a decoded straight-alpha RGBA8888 runtime atlas straight into EIDOLITH Vulkan.
     * slot: 0=terrain(448x420), 1=painterly_surveyor(2048x2048, preserves legacy 512x512 quadrant),
     *       2=linear_ui(VK_FILTER_LINEAR, up to 4096x4096), 3=celestial_scene(512x512).
     */
    public static native boolean uploadRuntimeAtlas(
            long hostHandle, boolean isolated, int slot, int width, int height, byte[] rgba);
}
