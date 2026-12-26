// Android platform glue for DEMIURGE's native LUMEN world view.
#include <android/native_window_jni.h>
#include <jni.h>

#include "eidolith_lumen_vk.hpp"

#include <array>
#include <cstdint>
#include <memory>
#include <new>

extern "C" {
struct DmWorld;
struct DmWorldPacket {
    const std::int16_t* terrain;
    const std::uint8_t* lights;
    std::uint64_t revision;
    std::int32_t cols, rows;
    float origin_x, origin_y, pitch;
};

DmWorld* dm_world_create();
void dm_world_destroy(DmWorld*);
std::int32_t dm_world_pan(DmWorld*, float, float, std::int32_t, std::int32_t);
std::int32_t dm_world_zoom(DmWorld*, float, float, float, std::int32_t, std::int32_t);
std::int32_t dm_world_frame(DmWorld*, std::int32_t, std::int32_t, DmWorldPacket*);
std::int32_t dm_world_tap(DmWorld*, std::int32_t, std::int32_t, float, float);
std::int32_t dm_world_pump(DmWorld*, std::uint64_t);
void dm_world_pause_clock(DmWorld*);
std::int32_t dm_world_clock_rate(const DmWorld*);
std::int32_t dm_world_toolbar(const DmWorld*, std::int32_t, std::int32_t, float*, std::int32_t*, std::int32_t);
std::int32_t dm_world_snapshot(const DmWorld*, std::uint8_t*, std::int32_t);
std::int32_t dm_world_restore(DmWorld*, const std::uint8_t*, std::int32_t);
std::int32_t dm_make_world_atlas(std::uint8_t*, std::int32_t);
}

namespace {
constexpr std::int32_t kAtlasWidth = 448;
constexpr std::int32_t kAtlasHeight = 420;
constexpr std::int32_t kAtlasBytes = 4 * kAtlasWidth * kAtlasHeight;
constexpr std::int32_t kHudBudget = 1024;
// Equal to Rust MAX_LAB_SNAPSHOT_BYTES and TerrainStore.MAX_PAYLOAD_BYTES.
constexpr std::int32_t kMaxSnapshot = 97100;
constexpr jint kSkyTop = -15592166; // opaque #12151a
constexpr jint kSkyHorizon = -14934225; // opaque #1c1f2f

// Borrows Rust frame arrays and WorldHost's HUD storage until its next call.
// A process boundary must copy these arrays, never transmit these pointers.
struct FrameView {
    DmWorldPacket packet{};
    const float* hud = nullptr;
    const std::int32_t* hud_flags = nullptr;
    std::int32_t hud_count = 0;
};

class WorldHost {
public:
    WorldHost() = default;
    WorldHost(const WorldHost&) = delete;
    WorldHost& operator=(const WorldHost&) = delete;
    ~WorldHost() { dm_world_destroy(world_); }

    bool initialize() {
        if (!world_) world_ = dm_world_create();
        return world_ != nullptr;
    }

    bool frame(jint width, jint height, FrameView& out) {
        out.hud_count = dm_world_toolbar(world_, width, height, hud_.data(), hud_flags_.data(), kHudBudget);
        out.hud = hud_.data();
        out.hud_flags = hud_flags_.data();
        // No further calls on the Rust view until the borrowed ranges are consumed.
        return dm_world_frame(world_, width, height, &out.packet) != 0;
    }

    void pan(jfloat dx, jfloat dy, jint width, jint height) {
        dm_world_pan(world_, dx, dy, width, height);
    }

    void zoom(jfloat factor, jfloat x, jfloat y, jint width, jint height) {
        dm_world_zoom(world_, factor, x, y, width, height);
    }

    jint tap(jint width, jint height, jfloat x, jfloat y) {
        return dm_world_tap(world_, width, height, x, y);
    }

    jint pump(jlong now_ns) { return dm_world_pump(world_, static_cast<std::uint64_t>(now_ns)); }
    void resetElapsed() { dm_world_pause_clock(world_); }
    jint clockRate() const { return dm_world_clock_rate(world_); }

    jbyteArray snapshot(JNIEnv* env) {
        const auto len = dm_world_snapshot(world_, snapshot_.data(), kMaxSnapshot);
        if (len <= 0 || len > kMaxSnapshot) return nullptr;
        jbyteArray result = env->NewByteArray(len);
        if (result) {
            env->SetByteArrayRegion(result, 0, len, reinterpret_cast<const jbyte*>(snapshot_.data()));
        }
        return result;
    }

    bool restore(JNIEnv* env, jbyteArray bytes) {
        if (!bytes) return false;
        const jsize len = env->GetArrayLength(bytes);
        if (len <= 0 || len > kMaxSnapshot) return false;
        env->GetByteArrayRegion(bytes, 0, len, reinterpret_cast<jbyte*>(snapshot_.data()));
        return !env->ExceptionCheck() && dm_world_restore(world_, snapshot_.data(), len) != 0;
    }

private:
    DmWorld* world_ = nullptr;
    std::array<float, 16 * kHudBudget> hud_{};
    std::array<std::int32_t, kHudBudget> hud_flags_{};
    std::array<std::uint8_t, kMaxSnapshot> snapshot_{};
};

// Only its owning looper may access RendererHost. The engine worker owns
// shared Vulkan state and its own ANativeWindow reference.
struct RendererHost {
    eidolith::lumen::DirectVulkanRenderer renderer;
    std::uint64_t submitted_revision = 0;
    jint width = 0;
    jint height = 0;
    bool attached = false;
    bool paused = false;

    bool drawable() const noexcept { return attached && !paused; }

    bool initialize() {
        // Rust's slice contract requires initialized bytes before synthesis.
        std::unique_ptr<std::uint8_t[]> rgba(new (std::nothrow) std::uint8_t[kAtlasBytes]{});
        // EIDOLITH copies the atlas to its own staging mailbox on success.
        return rgba && dm_make_world_atlas(rgba.get(), kAtlasBytes)
            && renderer.uploadTerrainAtlas(kAtlasWidth, kAtlasHeight, rgba.get(), kAtlasBytes);
    }

    bool attach(JNIEnv* env, jobject surface, jint new_width, jint new_height) {
        if (!surface || new_width <= 0 || new_height <= 0) return false;
        ANativeWindow* window = ANativeWindow_fromSurface(env, surface);
        if (!window) return false;
        const bool accepted = renderer.attachSurface(window, new_width, new_height);
        ANativeWindow_release(window);
        if (accepted) {
            width = new_width;
            height = new_height;
            attached = true;
            invalidateTerrain();
        }
        return accepted;
    }

    bool resize(jint new_width, jint new_height) {
        if (!attached || new_width <= 0 || new_height <= 0) return false;
        if (width == new_width && height == new_height) return true;
        if (!renderer.resize(new_width, new_height)) return false;
        width = new_width;
        height = new_height;
        return true;
    }

    void detach() {
        if (!attached) return;
        attached = false;
        width = height = 0;
        renderer.detachSurface();
    }

    void pause(bool next) {
        if (paused == next) return;
        paused = next;
        renderer.setPaused(next);
    }

    void invalidateTerrain() { submitted_revision = 0; }

    bool submit(const FrameView& frame) {
        if (!drawable()) return false;
        const auto& packet = frame.packet;
        const std::int32_t count = packet.cols * packet.rows;
        const bool dirty = packet.revision != submitted_revision;
        submitted_revision = packet.revision;
        // The engine owns both caching and present proof. This return value
        // does not prove that the just-enqueued frame was presented.
        return renderer.renderFrame(
            packet.cols, packet.rows, packet.terrain, count, packet.lights, count,
            packet.origin_x, packet.origin_y, packet.pitch, width, height,
            kSkyTop, kSkyHorizon, 1.0f, nullptr, nullptr, 0,
            frame.hud, frame.hud_flags, frame.hud_count, dirty, false);
    }
};

// Existing Activity combines both owners in one process without frame copies.
struct Host {
    RendererHost graphics;
    WorldHost world;
};

static_assert(sizeof(DmWorldPacket) == 48, "ARM64 world packet layout");
static_assert(sizeof(void*) <= sizeof(jlong));

Host* from_handle(jlong handle) noexcept {
    return reinterpret_cast<Host*>(static_cast<std::intptr_t>(handle));
}

jboolean jbool(bool value) noexcept { return value ? JNI_TRUE : JNI_FALSE; }
}

extern "C" JNIEXPORT jlong JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_create(JNIEnv*, jclass) {
    std::unique_ptr<Host> host(new (std::nothrow) Host());
    if (!host) return 0;
    if (!host->graphics.initialize() || !host->world.initialize()) return 0;
    return static_cast<jlong>(reinterpret_cast<std::intptr_t>(host.release()));
}

extern "C" JNIEXPORT void JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_destroy(JNIEnv*, jclass, jlong handle) {
    delete from_handle(handle);
}

extern "C" JNIEXPORT jboolean JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_attach(
    JNIEnv* env, jclass, jlong handle, jobject surface, jint width, jint height) {
    auto* host = from_handle(handle);
    return jbool(host && host->graphics.attach(env, surface, width, height));
}

extern "C" JNIEXPORT jboolean JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_resize(
    JNIEnv*, jclass, jlong handle, jint width, jint height) {
    auto* host = from_handle(handle);
    return jbool(host && host->graphics.resize(width, height));
}

extern "C" JNIEXPORT void JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_detach(JNIEnv*, jclass, jlong handle) {
    auto* host = from_handle(handle);
    if (host) host->graphics.detach();
}

extern "C" JNIEXPORT void JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_pause(
    JNIEnv*, jclass, jlong handle, jboolean paused) {
    auto* host = from_handle(handle);
    if (host) host->graphics.pause(paused != JNI_FALSE);
}

extern "C" JNIEXPORT jboolean JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_draw(JNIEnv*, jclass, jlong handle) {
    auto* host = from_handle(handle);
    if (!host || !host->graphics.drawable()) return JNI_FALSE;
    FrameView frame{};
    return jbool(host->world.frame(host->graphics.width, host->graphics.height, frame)
        && host->graphics.submit(frame));
}

extern "C" JNIEXPORT void JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_pan(
    JNIEnv*, jclass, jlong handle, jfloat dx, jfloat dy) {
    auto* host = from_handle(handle);
    if (host && host->graphics.drawable()) {
        host->world.pan(dx, dy, host->graphics.width, host->graphics.height);
    }
}

extern "C" JNIEXPORT void JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_zoom(
    JNIEnv*, jclass, jlong handle, jfloat factor, jfloat anchor_x, jfloat anchor_y) {
    auto* host = from_handle(handle);
    if (host && host->graphics.drawable()) {
        host->world.zoom(factor, anchor_x, anchor_y, host->graphics.width, host->graphics.height);
    }
}

extern "C" JNIEXPORT jlongArray JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_proof(JNIEnv* env, jclass, jlong handle) {
    auto* host = from_handle(handle);
    if (!host) return nullptr;
    std::uint64_t proof[4]{};
    host->graphics.renderer.proofSnapshot(proof);
    const jlong values[] = {
        static_cast<jlong>(proof[0]), static_cast<jlong>(proof[1]),
        static_cast<jlong>(proof[2]), static_cast<jlong>(proof[3])
    };
    jlongArray result = env->NewLongArray(4);
    if (result) env->SetLongArrayRegion(result, 0, 4, values);
    return result;
}

extern "C" JNIEXPORT jstring JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_backendStatus(JNIEnv* env, jclass, jlong handle) {
    auto* host = from_handle(handle);
    if (!host) return env->NewStringUTF("host_unavailable");
    const auto status = host->graphics.renderer.backendInfoJson();
    return env->NewStringUTF(status.c_str());
}

extern "C" JNIEXPORT jint JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_tapWorld(
    JNIEnv*, jclass, jlong handle, jfloat x, jfloat y) {
    auto* host = from_handle(handle);
    if (!host || !host->graphics.drawable()) return 0;
    std::uint64_t proof[4]{};
    host->graphics.renderer.proofSnapshot(proof);
    if (proof[0] != 1) return 0;
    return host->world.tap(host->graphics.width, host->graphics.height, x, y);
}

extern "C" JNIEXPORT jint JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_pumpSimulation(
    JNIEnv*, jclass, jlong handle, jlong now_ns) {
    auto* host = from_handle(handle);
    return host && host->graphics.drawable()
        ? host->world.pump(now_ns) : 0;
}

extern "C" JNIEXPORT void JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_resetSimulationElapsed(
    JNIEnv*, jclass, jlong handle) {
    if (auto* host = from_handle(handle)) host->world.resetElapsed();
}

extern "C" JNIEXPORT jint JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_simulationRate(
    JNIEnv*, jclass, jlong handle) {
    auto* host = from_handle(handle);
    return host ? host->world.clockRate() : 0;
}

extern "C" JNIEXPORT jbyteArray JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_snapshotEdits(JNIEnv* env, jclass, jlong handle) {
    auto* host = from_handle(handle);
    return host ? host->world.snapshot(env) : nullptr;
}

extern "C" JNIEXPORT jboolean JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_restoreEdits(
    JNIEnv* env, jclass, jlong handle, jbyteArray bytes) {
    auto* host = from_handle(handle);
    if (!host || !host->world.restore(env, bytes)) return JNI_FALSE;
    host->graphics.invalidateTerrain();
    return JNI_TRUE;
}
