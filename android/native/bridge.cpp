// Android platform glue for DEMIURGE's native LUMEN world view.
#include <android/native_window_jni.h>
#include <jni.h>

#include "eidolith_lumen_vk.hpp"
#include "render_packet.hpp"

#include <array>
#include <cstdint>
#include <memory>
#include <new>

extern "C" {
struct DmWorld;
struct DmPreparedRestore;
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
std::int32_t dm_world_settlement_list(const DmWorld*, std::uint8_t*, std::int32_t);
std::int32_t dm_world_focus_settlement(DmWorld*, std::uint32_t);
std::int32_t dm_world_center_lab(DmWorld*, std::int32_t);
std::int32_t dm_world_tap(DmWorld*, std::int32_t, std::int32_t, float, float);
std::int32_t dm_world_biome_brush(DmWorld*, std::int32_t);
std::int32_t dm_world_biome_brush_shape(DmWorld*, std::int32_t);
std::int32_t dm_world_pump(DmWorld*, std::uint64_t);
void dm_world_pause_clock(DmWorld*);
std::int32_t dm_world_clock_rate(const DmWorld*);
std::int32_t dm_world_select_clock_rate(DmWorld*, std::int32_t);
std::int32_t dm_world_toolbar(const DmWorld*, std::int32_t, std::int32_t, float*, std::int32_t*, std::int32_t);
std::int32_t dm_world_scene_v2(const DmWorld*, std::int32_t, std::int32_t, float*, std::int32_t*, std::int32_t, float*);
std::int32_t dm_world_visual_settings(const DmWorld*);
std::int32_t dm_world_set_render_profile(DmWorld*, std::int32_t);
std::int32_t dm_world_set_daynight(DmWorld*, std::int32_t);
std::int32_t dm_world_upgrade_pantheon(DmWorld*);
std::int32_t dm_world_snapshot(const DmWorld*, std::uint8_t*, std::int32_t);
std::int32_t dm_world_restore(DmWorld*, const std::uint8_t*, std::int32_t);
std::int32_t dm_seed_world_checkpoint(std::uint64_t, std::uint8_t*, std::int32_t);
DmPreparedRestore* dm_prepare_world_restore(const std::uint8_t*, std::int32_t);
std::int32_t dm_finish_world_restore(DmWorld*, DmPreparedRestore**);
std::int32_t dm_inspect_backup(const std::uint8_t*, std::int32_t, std::uint8_t*, std::int32_t);
std::int32_t dm_make_world_atlas(std::uint8_t*, std::int32_t);
std::int32_t dm_make_civilization_atlas(std::uint8_t*, std::int32_t);
}

namespace {
constexpr std::int32_t kAtlasWidth = 448;
constexpr std::int32_t kAtlasHeight = 420;
constexpr std::int32_t kAtlasBytes = 4 * kAtlasWidth * kAtlasHeight;
constexpr std::int32_t kCivAtlasWidth = 512;
constexpr std::int32_t kCivAtlasHeight = 512;
constexpr std::int32_t kCivAtlasBytes = 4 * kCivAtlasWidth * kCivAtlasHeight;
constexpr std::int32_t kHudBudget = 4096;
// Equal to Rust MAX_WORLD_V4_BYTES and TerrainStore.MAX_PAYLOAD_BYTES.
constexpr std::int32_t kMaxSnapshot = 558136;
constexpr jint kSkyTop = -15592166; // opaque #12151a
constexpr jint kSkyHorizon = -14934225; // opaque #1c1f2f

// Borrows Rust frame arrays and WorldHost's HUD storage until its next call.
// A process boundary must copy these arrays, never transmit these pointers.
struct FrameView {
    DmWorldPacket packet{};
    const float* hud = nullptr;
    const std::int32_t* hud_flags = nullptr;
    std::int32_t hud_count = 0;
    float daylight = 1.0f;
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
        out.daylight = 1.0f;
        out.hud_count = dm_world_scene_v2(world_, width, height, hud_.data(), hud_flags_.data(), kHudBudget, &out.daylight);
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

    jint visualSettings(jint action) {
        if (action == -1) return dm_world_visual_settings(world_);
        if (action >= 0 && action <= 3) {
            if (!dm_world_set_render_profile(world_, action)) return -1;
        } else if (action == 4 || action == 5) {
            if (!dm_world_set_daynight(world_, action - 4)) return -1;
        } else return -1;
        return dm_world_visual_settings(world_);
    }

    jstring settlementList(JNIEnv* env) const {
        // 64 settlements, bounded ASCII names and numeric fields.
        std::array<std::uint8_t, 8192> rows{};
        const auto len = dm_world_settlement_list(world_, rows.data(), static_cast<std::int32_t>(rows.size()));
        return len > 0 ? env->NewStringUTF(reinterpret_cast<const char*>(rows.data())) : nullptr;
    }
    bool focusSettlement(jlong id) {
        return id >= 0 && id <= 0xffffffffLL
            && dm_world_focus_settlement(world_, static_cast<std::uint32_t>(id)) != 0;
    }

    bool centerLab(bool apply) { return dm_world_center_lab(world_, apply ? 1 : 0) != 0; }

    jint tap(jint width, jint height, jfloat x, jfloat y) {
        return dm_world_tap(world_, width, height, x, y);
    }

    jint biomeBrush(jint request) { return dm_world_biome_brush(world_, request); }
    jint biomeBrushShape(jint request) { return dm_world_biome_brush_shape(world_, request); }

    jint pump(jlong now_ns) { return dm_world_pump(world_, static_cast<std::uint64_t>(now_ns)); }
    void resetElapsed() { dm_world_pause_clock(world_); }
    jint clockRate() const { return dm_world_clock_rate(world_); }
    jint selectClockRate(jint request) { return dm_world_select_clock_rate(world_, request); }

    jbyteArray snapshot(JNIEnv* env) {
        const auto len = dm_world_snapshot(world_, snapshot_.data(), kMaxSnapshot);
        if (len <= 0 || len > kMaxSnapshot) return nullptr;
        jbyteArray result = env->NewByteArray(len);
        if (result) {
            env->SetByteArrayRegion(result, 0, len, reinterpret_cast<const jbyte*>(snapshot_.data()));
        }
        return result;
    }

    bool finishRestore(DmPreparedRestore* candidate) {
        return dm_finish_world_restore(world_, &candidate) != 0;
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
        std::unique_ptr<std::uint8_t[]> civ_rgba(new (std::nothrow) std::uint8_t[kCivAtlasBytes]{});
        // EIDOLITH copies both atlases to its own staging mailboxes on success.
        return rgba && civ_rgba
            && dm_make_world_atlas(rgba.get(), kAtlasBytes)
            && renderer.uploadTerrainAtlas(kAtlasWidth, kAtlasHeight, rgba.get(), kAtlasBytes)
            && dm_make_civilization_atlas(civ_rgba.get(), kCivAtlasBytes)
            && renderer.uploadSurveyorAtlas(kCivAtlasWidth, kCivAtlasHeight, civ_rgba.get(), kCivAtlasBytes);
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

    bool submit(const FrameView& frame, bool force_copy = false) {
        if (!drawable()) return false;
        const auto& packet = frame.packet;
        const std::int32_t count = packet.cols * packet.rows;
        const bool dirty = force_copy || packet.revision != submitted_revision;
        submitted_revision = packet.revision;
        // The engine owns both caching and present proof. This return value
        // does not prove that the just-enqueued frame was presented.
        const float daylight = (frame.daylight >= 0.05f && frame.daylight <= 1.0f) ? frame.daylight : 1.0f;
        return renderer.renderFrame(
            packet.cols, packet.rows, packet.terrain, count, packet.lights, count,
            packet.origin_x, packet.origin_y, packet.pitch, width, height,
            kSkyTop, kSkyHorizon, daylight, nullptr, nullptr, 0,
            frame.hud, frame.hud_flags, frame.hud_count, dirty, force_copy);
    }
};

// Existing Activity combines both owners in one process without frame copies.
struct Host {
    RendererHost graphics;
    WorldHost world;
};

// Private isolated endpoints own their packet scratch. The legacy Host pays
// neither this storage nor a serialization cost.
struct IsolatedWorld {
    WorldHost world;
    std::array<std::uint8_t, demiurge::wire::kMaxBytesV2> bytes{};
};
struct IsolatedRenderer {
    RendererHost graphics;
    std::array<std::uint8_t, demiurge::wire::kMaxBytesV2> bytes{};
    demiurge::wire::FrameV2 decoded{};
};

bool valid_extent(jint width, jint height) noexcept {
    return width > 0 && height > 0 && width <= 65536 && height <= 65536;
}

static_assert(sizeof(DmWorldPacket) == 48, "ARM64 world packet layout");
static_assert(sizeof(void*) <= sizeof(jlong));

template <typename T = Host>
T* from_handle(jlong handle) noexcept {
    return reinterpret_cast<T*>(static_cast<std::intptr_t>(handle));
}

template <typename T>
jlong to_handle(T* host) noexcept {
    return static_cast<jlong>(reinterpret_cast<std::intptr_t>(host));
}

jlongArray create_proof(JNIEnv* env, RendererHost& host) {
    std::uint64_t proof[4]{};
    host.renderer.proofSnapshot(proof);
    const jlong values[] = {
        static_cast<jlong>(proof[0]), static_cast<jlong>(proof[1]),
        static_cast<jlong>(proof[2]), static_cast<jlong>(proof[3])
    };
    jlongArray result = env->NewLongArray(4);
    if (result) env->SetLongArrayRegion(result, 0, 4, values);
    return result;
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
    return create_proof(env, host->graphics);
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

extern "C" JNIEXPORT jstring JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_inspectBackup(JNIEnv* env, jclass, jbyteArray bytes) {
    if (!bytes || env->ExceptionCheck()) return nullptr;
    const auto len = env->GetArrayLength(bytes);
    if (len <= 0 || len > kMaxSnapshot) return nullptr;
    // Worker's bounded, immutable copy. No world or renderer state is passed.
    std::unique_ptr<std::uint8_t[]> input(new (std::nothrow) std::uint8_t[static_cast<std::size_t>(len)]);
    if (!input) return nullptr;
    env->GetByteArrayRegion(bytes, 0, len, reinterpret_cast<jbyte*>(input.get()));
    if (env->ExceptionCheck()) return nullptr;
    std::array<std::uint8_t, 1024> result{};
    const auto written = dm_inspect_backup(input.get(), len, result.data(),
                                          static_cast<std::int32_t>(result.size()));
    return written > 0 ? env->NewStringUTF(reinterpret_cast<const char*>(result.data())) : nullptr;
}

extern "C" JNIEXPORT jbyteArray JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_detachedSeedWorld(JNIEnv* env, jclass, jlong seed_bits) {
    if (env->ExceptionCheck()) return nullptr;
    std::array<std::uint8_t, 32> snapshot{};
    const jsize size = static_cast<jsize>(snapshot.size());
    if (dm_seed_world_checkpoint(static_cast<std::uint64_t>(seed_bits), snapshot.data(), size) != size)
        return nullptr;
    auto result = env->NewByteArray(size);
    if (!result || env->ExceptionCheck()) return nullptr;
    env->SetByteArrayRegion(result, 0, size, reinterpret_cast<const jbyte*>(snapshot.data()));
    return env->ExceptionCheck() ? nullptr : result;
}

extern "C" JNIEXPORT jint JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_biomeBrush(
    JNIEnv*, jclass, jlong handle, jboolean isolated, jint request) {
    if (isolated != JNI_FALSE) {
        auto* host = from_handle<IsolatedWorld>(handle);
        return host ? host->world.biomeBrush(request) : -2;
    }
    auto* host = from_handle(handle);
    return host ? host->world.biomeBrush(request) : -2;
}

extern "C" JNIEXPORT jint JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_biomeBrushShape(
    JNIEnv*, jclass, jlong handle, jboolean isolated, jint request) {
    if (isolated != JNI_FALSE) {
        auto* host = from_handle<IsolatedWorld>(handle);
        return host ? host->world.biomeBrushShape(request) : -2;
    }
    auto* host = from_handle(handle);
    return host ? host->world.biomeBrushShape(request) : -2;
}

extern "C" JNIEXPORT jint JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_visualSettings(
    JNIEnv*, jclass, jlong handle, jboolean isolated, jint action) {
    if (isolated != JNI_FALSE) {
        auto* host = from_handle<IsolatedWorld>(handle);
        return host ? host->world.visualSettings(action) : -1;
    }
    auto* host = from_handle(handle);
    return host ? host->world.visualSettings(action) : -1;
}

extern "C" JNIEXPORT jstring JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_settlementList(
    JNIEnv* env, jclass, jlong handle, jboolean isolated) {
    if (isolated != JNI_FALSE) {
        auto* host = from_handle<IsolatedWorld>(handle);
        return host ? host->world.settlementList(env) : nullptr;
    }
    auto* host = from_handle(handle);
    return host ? host->world.settlementList(env) : nullptr;
}

extern "C" JNIEXPORT jboolean JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_focusSettlement(
    JNIEnv*, jclass, jlong handle, jboolean isolated, jlong id) {
    if (isolated != JNI_FALSE) {
        auto* host = from_handle<IsolatedWorld>(handle);
        return host && host->world.focusSettlement(id) ? JNI_TRUE : JNI_FALSE;
    }
    auto* host = from_handle(handle);
    return host && host->world.focusSettlement(id) ? JNI_TRUE : JNI_FALSE;
}

extern "C" JNIEXPORT jboolean JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_centerLab(
    JNIEnv*, jclass, jlong handle, jboolean isolated, jboolean apply) {
    if (isolated != JNI_FALSE) {
        auto* host = from_handle<IsolatedWorld>(handle);
        return host && host->world.centerLab(apply == JNI_TRUE) ? JNI_TRUE : JNI_FALSE;
    }
    auto* host = from_handle(handle);
    return host && host->world.centerLab(apply == JNI_TRUE) ? JNI_TRUE : JNI_FALSE;
}

extern "C" JNIEXPORT jint JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_selectClockRate(
    JNIEnv*, jclass, jlong handle, jboolean isolated, jint request) {
    if (isolated != JNI_FALSE) {
        auto* host = from_handle<IsolatedWorld>(handle);
        return host ? host->world.selectClockRate(request) : -2;
    }
    auto* host = from_handle(handle);
    return host ? host->world.selectClockRate(request) : -2;
}

extern "C" JNIEXPORT jlong JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_prepareWorldRestore(JNIEnv* env, jclass, jbyteArray bytes) {
    if (!bytes || env->ExceptionCheck()) return 0;
    const auto len = env->GetArrayLength(bytes);
    if (len <= 0 || len > kMaxSnapshot) return 0;
    std::unique_ptr<std::uint8_t[]> input(new (std::nothrow) std::uint8_t[static_cast<std::size_t>(len)]);
    if (!input) return 0;
    env->GetByteArrayRegion(bytes, 0, len, reinterpret_cast<jbyte*>(input.get()));
    if (env->ExceptionCheck()) return 0;
    return to_handle(dm_prepare_world_restore(input.get(), len));
}

extern "C" JNIEXPORT jboolean JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_finishWorldRestore(
    JNIEnv*, jclass, jlong handle, jboolean isolated, jlong prepared) {
    auto* candidate = from_handle<DmPreparedRestore>(prepared);
    if (!candidate) return JNI_FALSE;
    if (isolated != JNI_FALSE) {
        auto* host = from_handle<IsolatedWorld>(handle);
        if (host) return jbool(host->world.finishRestore(candidate));
    } else {
        auto* host = from_handle(handle);
        if (host) {
            const bool ok = host->world.finishRestore(candidate);
            if (ok) host->graphics.invalidateTerrain();
            return jbool(ok);
        }
    }
    (void)dm_finish_world_restore(nullptr, &candidate); // cancellation/disposal
    return JNI_FALSE;
}

// The package-private Java wrapper must manage typed handles on the owning
// looper, and authenticate binder session/surface tickets before these calls.
#define ISOLATED_JNI(result, name) \
    extern "C" JNIEXPORT result JNICALL Java_com_shamelessabyss_demiurge_IsolatedNative_##name

ISOLATED_JNI(jlong, createWorld)(JNIEnv*, jclass) {
    std::unique_ptr<IsolatedWorld> host(new (std::nothrow) IsolatedWorld());
    return host && host->world.initialize() ? to_handle(host.release()) : 0;
}

ISOLATED_JNI(void, destroyWorld)(JNIEnv*, jclass, jlong handle) {
    delete from_handle<IsolatedWorld>(handle);
}

ISOLATED_JNI(void, worldPan)(JNIEnv*, jclass, jlong handle, jfloat dx, jfloat dy, jint w, jint h) {
    auto* host = from_handle<IsolatedWorld>(handle);
    if (host && valid_extent(w, h)) host->world.pan(dx, dy, w, h);
}

ISOLATED_JNI(void, worldZoom)(
    JNIEnv*, jclass, jlong handle, jfloat factor, jfloat x, jfloat y, jint w, jint h) {
    auto* host = from_handle<IsolatedWorld>(handle);
    if (host && valid_extent(w, h)) host->world.zoom(factor, x, y, w, h);
}

ISOLATED_JNI(jint, worldTap)(JNIEnv*, jclass, jlong handle, jint w, jint h, jfloat x, jfloat y) {
    auto* host = from_handle<IsolatedWorld>(handle);
    return host && valid_extent(w, h) ? host->world.tap(w, h, x, y) : 0;
}

ISOLATED_JNI(jint, worldPump)(JNIEnv*, jclass, jlong handle, jlong now_ns) {
    auto* host = from_handle<IsolatedWorld>(handle);
    return host && now_ns >= 0 ? host->world.pump(now_ns) : 0;
}

ISOLATED_JNI(void, worldResetElapsed)(JNIEnv*, jclass, jlong handle) {
    if (auto* host = from_handle<IsolatedWorld>(handle)) host->world.resetElapsed();
}

ISOLATED_JNI(jint, worldRate)(JNIEnv*, jclass, jlong handle) {
    auto* host = from_handle<IsolatedWorld>(handle);
    return host ? host->world.clockRate() : 0;
}

ISOLATED_JNI(jbyteArray, worldSnapshot)(JNIEnv* env, jclass, jlong handle) {
    auto* host = from_handle<IsolatedWorld>(handle);
    return host && !env->ExceptionCheck() ? host->world.snapshot(env) : nullptr;
}

ISOLATED_JNI(jboolean, worldRestore)(JNIEnv* env, jclass, jlong handle, jbyteArray bytes) {
    auto* host = from_handle<IsolatedWorld>(handle);
    return jbool(host && !env->ExceptionCheck() && host->world.restore(env, bytes));
}

ISOLATED_JNI(jbyteArray, worldFrame)(JNIEnv* env, jclass, jlong handle, jint w, jint h) {
    auto* host = from_handle<IsolatedWorld>(handle);
    if (!host || !valid_extent(w, h) || env->ExceptionCheck()) return nullptr;
    FrameView view{};
    if (!host->world.frame(w, h, view)) return nullptr;
    const auto& p = view.packet;
    const demiurge::wire::MetaV2 meta{
        static_cast<std::uint32_t>(w), static_cast<std::uint32_t>(h),
        static_cast<std::uint32_t>(p.cols), static_cast<std::uint32_t>(p.rows),
        static_cast<std::uint32_t>(view.hud_count), p.origin_x, p.origin_y, p.pitch, p.revision,
        view.daylight
    };
    const auto count = demiurge::wire::encode_v2(meta, p.terrain, p.lights, view.hud, view.hud_flags,
        host->bytes.data(), host->bytes.size());
    if (!count) return nullptr;
    const auto len = static_cast<jsize>(count);
    jbyteArray result = env->NewByteArray(len);
    if (!result || env->ExceptionCheck()) return nullptr;
    env->SetByteArrayRegion(result, 0, len, reinterpret_cast<const jbyte*>(host->bytes.data()));
    return env->ExceptionCheck() ? nullptr : result;
}

ISOLATED_JNI(jlong, createRenderer)(JNIEnv*, jclass) {
    std::unique_ptr<IsolatedRenderer> host(new (std::nothrow) IsolatedRenderer());
    return host && host->graphics.initialize() ? to_handle(host.release()) : 0;
}

ISOLATED_JNI(void, destroyRenderer)(JNIEnv*, jclass, jlong handle) {
    delete from_handle<IsolatedRenderer>(handle);
}

ISOLATED_JNI(jboolean, attachRenderer)(
    JNIEnv* env, jclass, jlong handle, jobject surface, jint w, jint h) {
    auto* host = from_handle<IsolatedRenderer>(handle);
    return jbool(host && valid_extent(w, h) && !env->ExceptionCheck()
        && host->graphics.attach(env, surface, w, h) && !env->ExceptionCheck());
}

ISOLATED_JNI(jboolean, resizeRenderer)(JNIEnv*, jclass, jlong handle, jint w, jint h) {
    auto* host = from_handle<IsolatedRenderer>(handle);
    return jbool(host && valid_extent(w, h) && host->graphics.resize(w, h));
}

ISOLATED_JNI(void, detachRenderer)(JNIEnv*, jclass, jlong handle) {
    if (auto* host = from_handle<IsolatedRenderer>(handle)) host->graphics.detach();
}

ISOLATED_JNI(void, pauseRenderer)(JNIEnv*, jclass, jlong handle, jboolean paused) {
    if (auto* host = from_handle<IsolatedRenderer>(handle)) host->graphics.pause(paused != JNI_FALSE);
}

ISOLATED_JNI(jboolean, submitRenderer)(JNIEnv* env, jclass, jlong handle, jbyteArray bytes) {
    auto* host = from_handle<IsolatedRenderer>(handle);
    if (!host || !bytes || !host->graphics.drawable() || env->ExceptionCheck()) return JNI_FALSE;
    const auto len = env->GetArrayLength(bytes);
    if (len < static_cast<jsize>(demiurge::wire::kHeaderBytes)
            || len > static_cast<jsize>(host->bytes.size())) return JNI_FALSE;
    env->GetByteArrayRegion(bytes, 0, len, reinterpret_cast<jbyte*>(host->bytes.data()));
    if (env->ExceptionCheck() || !demiurge::wire::decode_any(host->bytes.data(), len, host->decoded)) {
        return JNI_FALSE;
    }
    const auto& frame = host->decoded;
    const auto& m = frame.meta;
    if (m.width != static_cast<std::uint32_t>(host->graphics.width)
            || m.height != static_cast<std::uint32_t>(host->graphics.height)) return JNI_FALSE;
    const FrameView view{
        {frame.terrain.data(), frame.lights.data(), m.revision,
         static_cast<std::int32_t>(m.cols), static_cast<std::int32_t>(m.rows),
         m.origin_x, m.origin_y, m.pitch},
        frame.foreground.data(), frame.flags.data(), static_cast<std::int32_t>(m.quads),
        m.daylight
    };
    // Each isolated packet is a complete scene. A restore or coalesced frame
    // cannot rely on a matching revision in the renderer's older cache.
    // EIDOLITH's bool is present-proof state, not feedback on this dispatch.
    (void)host->graphics.submit(view, true);
    return JNI_TRUE; // Validated and passed to worker API, not proof of presentation.
}

ISOLATED_JNI(jlongArray, rendererProof)(JNIEnv* env, jclass, jlong handle) {
    auto* host = from_handle<IsolatedRenderer>(handle);
    return host && !env->ExceptionCheck() ? create_proof(env, host->graphics) : nullptr;
}

ISOLATED_JNI(jstring, rendererStatus)(JNIEnv* env, jclass, jlong handle) {
    if (env->ExceptionCheck()) return nullptr;
    auto* host = from_handle<IsolatedRenderer>(handle);
    if (!host) return env->NewStringUTF("host_unavailable");
    const auto status = host->graphics.renderer.backendInfoJson();
    return env->NewStringUTF(status.c_str());
}

#undef ISOLATED_JNI
