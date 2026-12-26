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

// Only the Activity's main looper may use or delete a handle. The engine's
// worker owns its shared renderer state and its independent ANativeWindow ref.
struct Host {
    eidolith::lumen::DirectVulkanRenderer renderer;
    DmWorld* world = nullptr;
    std::uint64_t submitted_revision = 0;
    std::array<float, 16 * kHudBudget> hud{};
    std::array<std::int32_t, kHudBudget> hud_flags{};
    std::array<std::uint8_t, kMaxSnapshot> snapshot{};
    ~Host() { dm_world_destroy(world); }
    jint width = 0;
    jint height = 0;
    bool attached = false;
    bool paused = false;

    bool drawable() const noexcept { return attached && !paused; }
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
    // Rust's slice contract requires initialized bytes, even though it replaces them.
    std::unique_ptr<std::uint8_t[]> rgba(new (std::nothrow) std::uint8_t[kAtlasBytes]{});
    if (!rgba || !dm_make_world_atlas(rgba.get(), kAtlasBytes) ||
        !host->renderer.uploadTerrainAtlas(kAtlasWidth, kAtlasHeight, rgba.get(), kAtlasBytes)) {
        return 0;
    }
    // The engine copies the atlas into its own staging mailbox before returning.
    host->world = dm_world_create();
    if (!host->world) return 0;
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
    if (!host || !surface || width <= 0 || height <= 0) return JNI_FALSE;
    ANativeWindow* window = ANativeWindow_fromSurface(env, surface);
    if (!window) return JNI_FALSE;

    const bool attached = host->renderer.attachSurface(window, width, height);
    ANativeWindow_release(window);
    if (attached) {
        host->width = width;
        host->height = height;
        host->attached = true;
        host->submitted_revision = 0;
    }
    return jbool(attached);
}

extern "C" JNIEXPORT jboolean JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_resize(
    JNIEnv*, jclass, jlong handle, jint width, jint height) {
    auto* host = from_handle(handle);
    if (!host || !host->attached || width <= 0 || height <= 0) return JNI_FALSE;
    if (host->width == width && host->height == height) return JNI_TRUE;
    const bool resized = host->renderer.resize(width, height);
    if (resized) {
        host->width = width;
        host->height = height;
    }
    return jbool(resized);
}

extern "C" JNIEXPORT void JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_detach(JNIEnv*, jclass, jlong handle) {
    auto* host = from_handle(handle);
    if (!host || !host->attached) return;
    host->attached = false;
    host->width = host->height = 0;
    host->renderer.detachSurface();
}

extern "C" JNIEXPORT void JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_pause(
    JNIEnv*, jclass, jlong handle, jboolean paused) {
    auto* host = from_handle(handle);
    if (!host) return;
    const bool next = paused != JNI_FALSE;
    if (host->paused == next) return;
    host->paused = next;
    host->renderer.setPaused(next);
}

extern "C" JNIEXPORT jboolean JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_draw(JNIEnv*, jclass, jlong handle) {
    auto* host = from_handle(handle);
    if (!host || !host->drawable()) return JNI_FALSE;
    DmWorldPacket packet{};
    if (!dm_world_frame(host->world, host->width, host->height, &packet)) return JNI_FALSE;
    const std::int32_t count = packet.cols * packet.rows;
    const bool dirty = packet.revision != host->submitted_revision;
    host->submitted_revision = packet.revision;
    const auto count_hud = dm_world_toolbar(host->world, host->width, host->height,
                                            host->hud.data(), host->hud_flags.data(), kHudBudget);
    // LUMEN copies the tile and light into its cache only when invalid. It owns
    // the worker, swapchain and presentation evidence; this is not proof that
    // the specific frame just enqueued has been presented.
    return jbool(host->renderer.renderFrame(
        packet.cols, packet.rows, packet.terrain, count, packet.lights, count,
        packet.origin_x, packet.origin_y, packet.pitch, host->width, host->height,
        kSkyTop, kSkyHorizon, 1.0f,
        nullptr, nullptr, 0, host->hud.data(), host->hud_flags.data(), count_hud, dirty, false));
}

extern "C" JNIEXPORT void JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_pan(
    JNIEnv*, jclass, jlong handle, jfloat dx, jfloat dy) {
    auto* host = from_handle(handle);
    if (host && host->drawable()) {
        dm_world_pan(host->world, dx, dy, host->width, host->height);
    }
}

extern "C" JNIEXPORT void JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_zoom(
    JNIEnv*, jclass, jlong handle, jfloat factor, jfloat anchor_x, jfloat anchor_y) {
    auto* host = from_handle(handle);
    if (host && host->drawable()) {
        dm_world_zoom(host->world, factor, anchor_x, anchor_y, host->width, host->height);
    }
}

extern "C" JNIEXPORT jlongArray JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_proof(JNIEnv* env, jclass, jlong handle) {
    auto* host = from_handle(handle);
    if (!host) return nullptr;
    std::uint64_t proof[4]{};
    host->renderer.proofSnapshot(proof);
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
    const auto status = host->renderer.backendInfoJson();
    return env->NewStringUTF(status.c_str());
}

extern "C" JNIEXPORT jint JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_tapWorld(
    JNIEnv*, jclass, jlong handle, jfloat x, jfloat y) {
    auto* host = from_handle(handle);
    if (!host || !host->drawable()) return 0;
    std::uint64_t proof[4]{};
    host->renderer.proofSnapshot(proof);
    if (proof[0] != 1) return 0;
    return dm_world_tap(host->world, host->width, host->height, x, y);
}

extern "C" JNIEXPORT jint JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_pumpSimulation(
    JNIEnv*, jclass, jlong handle, jlong now_ns) {
    auto* host = from_handle(handle);
    return host && host->drawable()
        ? dm_world_pump(host->world, static_cast<std::uint64_t>(now_ns)) : 0;
}

extern "C" JNIEXPORT void JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_resetSimulationElapsed(
    JNIEnv*, jclass, jlong handle) {
    if (auto* host = from_handle(handle)) dm_world_pause_clock(host->world);
}

extern "C" JNIEXPORT jint JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_simulationRate(
    JNIEnv*, jclass, jlong handle) {
    auto* host = from_handle(handle);
    return host ? dm_world_clock_rate(host->world) : 0;
}

extern "C" JNIEXPORT jbyteArray JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_snapshotEdits(JNIEnv* env, jclass, jlong handle) {
    auto* host = from_handle(handle);
    if (!host) return nullptr;
    const auto len = dm_world_snapshot(host->world, host->snapshot.data(), kMaxSnapshot);
    if (len <= 0 || len > kMaxSnapshot) return nullptr;
    jbyteArray result = env->NewByteArray(len);
    if (result) {
        env->SetByteArrayRegion(result, 0, len, reinterpret_cast<const jbyte*>(host->snapshot.data()));
    }
    return result;
}

extern "C" JNIEXPORT jboolean JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_restoreEdits(
    JNIEnv* env, jclass, jlong handle, jbyteArray bytes) {
    auto* host = from_handle(handle);
    if (!host || !bytes) return JNI_FALSE;
    const jsize len = env->GetArrayLength(bytes);
    if (len <= 0 || len > kMaxSnapshot) return JNI_FALSE;
    env->GetByteArrayRegion(bytes, 0, len, reinterpret_cast<jbyte*>(host->snapshot.data()));
    if (env->ExceptionCheck()) return JNI_FALSE;
    const bool restored = dm_world_restore(host->world, host->snapshot.data(), len) != 0;
    if (restored) host->submitted_revision = 0;
    return jbool(restored);
}
