// Android platform glue for DEMIURGE's first LUMEN milestone.
#include <android/native_window_jni.h>
#include <jni.h>

#include "eidolith_lumen_vk.hpp"

#include <cstdint>
#include <memory>
#include <new>

extern "C" {
struct DmCamera {
    float pan_x;
    float pan_y;
    float zoom;
};

std::int32_t dm_camera_pan(
    DmCamera* camera, float dx, float dy, std::int32_t width, std::int32_t height);
std::int32_t dm_camera_zoom(
    DmCamera* camera, float factor, float anchor_x, float anchor_y,
    std::int32_t width, std::int32_t height);
std::int32_t dm_camera_board(
    const DmCamera* camera, std::int32_t width, std::int32_t height, float* origin_pitch);
std::int32_t dm_make_marker_atlas(std::uint8_t* rgba, std::int32_t len);
}

namespace {
constexpr std::int32_t kAtlasWidth = 448;
constexpr std::int32_t kAtlasHeight = 420;
constexpr std::int32_t kAtlasBytes = 4 * kAtlasWidth * kAtlasHeight;
constexpr std::int16_t kMarkerTile = 0;
constexpr std::uint8_t kFullLight = 15;
constexpr jint kSkyTop = -15592166; // opaque #12151a
constexpr jint kSkyHorizon = -14934225; // opaque #1c1f2f

// Only the Activity's main looper may use or delete a handle. The engine's
// worker owns its shared renderer state and its independent ANativeWindow ref.
struct Host {
    eidolith::lumen::DirectVulkanRenderer renderer;
    DmCamera camera{0.0f, 0.0f, 1.0f};
    jint width = 0;
    jint height = 0;
    bool attached = false;
    bool paused = false;

    bool drawable() const noexcept { return attached && !paused; }
};

static_assert(sizeof(DmCamera) == 3 * sizeof(float));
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
    if (!rgba || !dm_make_marker_atlas(rgba.get(), kAtlasBytes) ||
        !host->renderer.uploadTerrainAtlas(kAtlasWidth, kAtlasHeight, rgba.get(), kAtlasBytes)) {
        return 0;
    }
    // The engine copies the atlas into its own staging mailbox before returning.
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
    float board[3]{};
    if (!dm_camera_board(&host->camera, host->width, host->height, board)) return JNI_FALSE;
    // LUMEN copies the tile and light into its cache only when invalid. It owns
    // the worker, swapchain and presentation evidence; this is not proof that
    // the specific frame just enqueued has been presented.
    return jbool(host->renderer.renderFrame(
        1, 1, &kMarkerTile, 1, &kFullLight, 1,
        board[0], board[1], board[2], host->width, host->height,
        kSkyTop, kSkyHorizon, 1.0f,
        nullptr, nullptr, 0, nullptr, nullptr, 0, false, false));
}

extern "C" JNIEXPORT void JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_pan(
    JNIEnv*, jclass, jlong handle, jfloat dx, jfloat dy) {
    auto* host = from_handle(handle);
    if (host && host->drawable()) {
        dm_camera_pan(&host->camera, dx, dy, host->width, host->height);
    }
}

extern "C" JNIEXPORT void JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_zoom(
    JNIEnv*, jclass, jlong handle, jfloat factor, jfloat anchor_x, jfloat anchor_y) {
    auto* host = from_handle(handle);
    if (host && host->drawable()) {
        dm_camera_zoom(&host->camera, factor, anchor_x, anchor_y, host->width, host->height);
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
