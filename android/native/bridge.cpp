// Android platform glue for DEMIURGE's native LUMEN world view.
#include <android/native_window_jni.h>
#include <jni.h>

#include "eidolith_lumen_vk.hpp"
#include "render_packet.hpp"

#include <algorithm>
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
std::int32_t dm_make_apotheosis_terrain_atlas(std::uint8_t*, std::int32_t);
std::int32_t dm_make_aesthera_atlas(std::uint8_t*, std::int32_t);
std::int32_t dm_make_sovereign_ui_atlas(std::uint8_t*, std::int32_t);
std::int32_t dm_make_celestial_scene_atlas(std::uint8_t*, std::int32_t);
struct DmApotheosisSession;
DmApotheosisSession* dm_apotheosis_create(std::uint64_t, std::uint8_t, std::uint8_t);
DmApotheosisSession* dm_apotheosis_create_configured(std::uint64_t, std::uint8_t, std::uint8_t, std::uint8_t, std::uint8_t);
DmApotheosisSession* dm_apotheosis_create_river_scenario();
DmApotheosisSession* dm_apotheosis_create_refuge_scenario();
DmApotheosisSession* dm_apotheosis_create_watercourse_scenario();
DmApotheosisSession* dm_apotheosis_create_accord_scenario();
DmApotheosisSession* dm_apotheosis_create_wetland_scenario();
DmApotheosisSession* dm_apotheosis_create_expedition_scenario();
DmApotheosisSession* dm_apotheosis_create_firebreak_scenario();
DmApotheosisSession* dm_apotheosis_create_season_scenario();
std::int32_t dm_apotheosis_season_label(const DmApotheosisSession*, char*, std::int32_t);
std::int32_t dm_apotheosis_trial_power_v2(DmApotheosisSession*, std::int32_t, std::int32_t);
void dm_apotheosis_destroy(DmApotheosisSession*);
std::int32_t dm_apotheosis_step(DmApotheosisSession*);
std::int32_t dm_apotheosis_select_power(DmApotheosisSession*, std::uint8_t, std::uint8_t, std::uint8_t);
std::int32_t dm_apotheosis_cast_at(DmApotheosisSession*, std::uint16_t, std::uint16_t);
std::int32_t dm_apotheosis_pan(DmApotheosisSession*, float, float, std::uint32_t, std::uint32_t);
std::int32_t dm_apotheosis_fit_world(DmApotheosisSession*);
std::int32_t dm_apotheosis_atlas_claims(const DmApotheosisSession*);
std::int32_t dm_apotheosis_set_atlas_claims(DmApotheosisSession*,std::int32_t);
std::int32_t dm_apotheosis_atlas_claim_summary(const DmApotheosisSession*,std::uint32_t,std::uint32_t,char*,std::int32_t);
std::int32_t dm_apotheosis_atlas_open(const DmApotheosisSession*);
std::int32_t dm_apotheosis_atlas_toggle(DmApotheosisSession*);
std::int32_t dm_apotheosis_atlas_places(const DmApotheosisSession*, char*, std::int32_t);
std::int32_t dm_apotheosis_atlas_focus(DmApotheosisSession*, std::uint32_t);
std::int32_t dm_apotheosis_atlas_touch(DmApotheosisSession*, float, float, std::uint32_t, std::uint32_t);
DmApotheosisSession* dm_apotheosis_create_populated(std::uint64_t, std::uint8_t, std::uint8_t, std::uint8_t, std::uint8_t, std::uint8_t);
std::int32_t dm_apotheosis_autonomous_outposts(const DmApotheosisSession*);
std::int32_t dm_apotheosis_set_autonomous_outposts(DmApotheosisSession*, std::int32_t);
std::int32_t dm_apotheosis_river_rush_pcm(std::int16_t*, std::int32_t);
std::uint64_t dm_apotheosis_audible_cascade_tick(const DmApotheosisSession*, std::uint32_t, std::uint32_t);
std::int32_t dm_apotheosis_chronicle(const DmApotheosisSession*, char*, std::int32_t);
std::int32_t dm_apotheosis_focus_chronicle(DmApotheosisSession*, std::uint64_t);
std::int32_t dm_apotheosis_zoom(DmApotheosisSession*, float, float, float, std::uint32_t, std::uint32_t);
std::int32_t dm_apotheosis_cast_screen(DmApotheosisSession*, float, float, std::uint32_t, std::uint32_t);
std::int32_t dm_apotheosis_life_screen(DmApotheosisSession*, std::int32_t, float, float, std::uint32_t, std::uint32_t, char*, std::int32_t);
std::int32_t dm_apotheosis_set_painterly(DmApotheosisSession*, std::int32_t);
std::int32_t dm_apotheosis_set_drawer(DmApotheosisSession*, std::uint8_t);
std::int32_t dm_apotheosis_scene_v3(const DmApotheosisSession*, std::uint32_t, std::uint32_t, std::uint8_t*, std::int32_t);
std::int32_t dm_apotheosis_audio_pcm(DmApotheosisSession*, std::int16_t*, std::int32_t);
std::int32_t dm_apotheosis_audio_volumes(DmApotheosisSession*, float, float, float, float, float, std::int32_t);
std::int32_t dm_apotheosis_aegis_telemetry(DmApotheosisSession*, std::uint64_t, std::int32_t, std::int64_t, std::int64_t, std::int32_t, std::int32_t);
std::int32_t dm_apotheosis_set_governor_mode(DmApotheosisSession*, std::uint8_t);
std::int32_t dm_apotheosis_save_dme5(const DmApotheosisSession*, std::uint8_t*, std::int32_t);
std::int32_t dm_apotheosis_load_dme5(DmApotheosisSession*, const std::uint8_t*, std::int32_t);
std::int32_t dm_apotheosis_oracle_json(DmApotheosisSession*, std::uint8_t*, std::int32_t);
std::int32_t dm_apotheosis_search_powers(const char*, std::uint8_t*, std::int32_t);
std::int32_t dm_cosmogenesis_preview(std::uint64_t, std::uint8_t, std::uint8_t, std::uint8_t, std::uint8_t, std::int8_t, std::int8_t, std::int32_t, std::int32_t, std::uint8_t*, std::int32_t);
}

namespace {
constexpr std::int32_t kAtlasWidth = 448;
constexpr std::int32_t kAtlasHeight = 420;
constexpr std::int32_t kAtlasBytes = 4 * kAtlasWidth * kAtlasHeight;
constexpr std::int32_t kCivAtlasWidth = 512;
constexpr std::int32_t kCivAtlasHeight = 512;
constexpr std::int32_t kCivAtlasBytes = 4 * kCivAtlasWidth * kCivAtlasHeight;
constexpr std::int32_t kAestheraWidth = 2048;
constexpr std::int32_t kAestheraHeight = 2048;
constexpr std::int32_t kAestheraBytes = 4 * kAestheraWidth * kAestheraHeight;
constexpr std::int32_t kSovereignUiWidth = 1024;
constexpr std::int32_t kSovereignUiHeight = 1024;
constexpr std::int32_t kSovereignUiBytes = 4 * kSovereignUiWidth * kSovereignUiHeight;
constexpr std::int32_t kCelestialWidth = 512;
constexpr std::int32_t kCelestialHeight = 512;
constexpr std::int32_t kCelestialBytes = 4 * kCelestialWidth * kCelestialHeight;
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

    bool initializeApotheosis() {
        // This Activity requires both packaged terrain and surveyor PNGs.
        // Only the UI and VFX textures need synthesis before surface attach.
        std::unique_ptr<std::uint8_t[]> ui(new (std::nothrow) std::uint8_t[kSovereignUiBytes]{});
        std::unique_ptr<std::uint8_t[]> scene(new (std::nothrow) std::uint8_t[kCelestialBytes]{});
        return ui && scene
            && dm_make_sovereign_ui_atlas(ui.get(), kSovereignUiBytes)
            && renderer.uploadUiAtlas(kSovereignUiWidth, kSovereignUiHeight, ui.get(), kSovereignUiBytes)
            && dm_make_celestial_scene_atlas(scene.get(), kCelestialBytes)
            && renderer.uploadSceneAtlas(scene.get(), kCelestialBytes);
    }

    bool uploadRuntimeAtlas(jint slot, jint w, jint h, const std::uint8_t* rgba, std::int32_t bytes) {
        if (!rgba || w <= 0 || h <= 0 || bytes != w * h * 4) return false;
        if (slot == 0) {
            if (w != kAtlasWidth || h != kAtlasHeight) return false;
            return renderer.uploadTerrainAtlas(w, h, rgba, bytes);
        }
        if (slot == 1) {
            if (w > 4096 || h > 4096) return false;
            if (w == kAestheraWidth && h == kAestheraHeight) {
                // Preserve the legacy Hearthwatch 512x512 quadrant at (0..512, 0..512)
                // while upgrading the remaining 15 blocks with real painterly HD sprites.
                std::unique_ptr<std::uint8_t[]> merged(new (std::nothrow) std::uint8_t[static_cast<std::size_t>(bytes)]);
                std::unique_ptr<std::uint8_t[]> legacy(new (std::nothrow) std::uint8_t[kAestheraBytes]);
                if (merged && legacy && dm_make_aesthera_atlas(legacy.get(), kAestheraBytes)) {
                    std::copy_n(rgba, bytes, merged.get());
                    constexpr std::size_t kQuadRowBytes = 512 * 4;
                    constexpr std::size_t kFullRowBytes = static_cast<std::size_t>(kAestheraWidth) * 4;
                    for (std::size_t row = 0; row < 512; ++row) {
                        std::copy_n(legacy.get() + row * kFullRowBytes, kQuadRowBytes, merged.get() + row * kFullRowBytes);
                    }
                    return renderer.uploadSurveyorAtlas(w, h, merged.get(), bytes);
                }
            }
            return renderer.uploadSurveyorAtlas(w, h, rgba, bytes);
        }
        if (slot == 2) {
            if (w > 4096 || h > 4096) return false;
            return renderer.uploadUiAtlas(w, h, rgba, bytes);
        }
        if (slot == 3) {
            if (w != kCelestialWidth || h != kCelestialHeight) return false;
            return renderer.uploadSceneAtlas(rgba, bytes);
        }
        return false;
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

    void submitV3(const demiurge::wire::FrameV3& frame) {
        const auto& m = frame.meta;
        const auto count = static_cast<std::int32_t>(m.cols * m.rows);
        // DMR3 carries complete terrain/light arrays. A cast can change tiles
        // without advancing the world tick, so that tick is not a cache revision.
        (void)renderer.renderFrame(m.cols, m.rows, frame.terrain.data(), count,
            frame.lights.data(), count, m.origin_x, m.origin_y, m.pitch, width, height,
            m.sky_top_argb, m.sky_horizon_argb, m.daylight,
            frame.background.data(), frame.bg_flags.data(), m.bg_quads,
            frame.foreground.data(), frame.fg_flags.data(), m.fg_quads, true, true);
    }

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

// The opt-in realm never touches the Pantheon world handle or its saves.
struct ApotheosisHost {
    RendererHost graphics;
    DmApotheosisSession* session = nullptr;
    static constexpr std::size_t kCap = demiurge::wire::kHeaderBytesV3
        + demiurge::wire::kMaxCells * 3
        + (demiurge::wire::kMaxBgQuadsV3 + demiurge::wire::kMaxFgQuadsV3) * 68;
    std::array<std::uint8_t, kCap> packet{};
    demiurge::wire::FrameV3 frame{};
    unsigned atlases = 0;

    ~ApotheosisHost() { dm_apotheosis_destroy(session); }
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

// ---------------------------------------------------------------------------
// Operation Apotheosis JNI Bridge (`ApotheosisBridge.java`)
// ---------------------------------------------------------------------------
#define APOTHEOSIS_JNI(ret, name) extern "C" JNIEXPORT ret JNICALL Java_com_shamelessabyss_demiurge_ApotheosisBridge_##name

APOTHEOSIS_JNI(jlong, createSession)(JNIEnv*, jclass, jlong seed, jint size_preset, jint archetype) {
    return to_handle(dm_apotheosis_create(static_cast<std::uint64_t>(seed),
        static_cast<std::uint8_t>(size_preset), static_cast<std::uint8_t>(archetype)));
}

APOTHEOSIS_JNI(void, destroySession)(JNIEnv*, jclass, jlong handle) {
    dm_apotheosis_destroy(from_handle<DmApotheosisSession>(handle));
}

APOTHEOSIS_JNI(jboolean, stepSession)(JNIEnv*, jclass, jlong handle) {
    return jbool(dm_apotheosis_step(from_handle<DmApotheosisSession>(handle)) != 0);
}

APOTHEOSIS_JNI(jboolean, selectPower)(JNIEnv*, jclass, jlong handle, jint power_id, jint brush, jint intensity) {
    return jbool(dm_apotheosis_select_power(from_handle<DmApotheosisSession>(handle),
        static_cast<std::uint8_t>(power_id), static_cast<std::uint8_t>(brush),
        static_cast<std::uint8_t>(intensity)) != 0);
}

APOTHEOSIS_JNI(jboolean, castAt)(JNIEnv*, jclass, jlong handle, jint wx, jint wy) {
    return jbool(dm_apotheosis_cast_at(from_handle<DmApotheosisSession>(handle),
        static_cast<std::uint16_t>(wx), static_cast<std::uint16_t>(wy)) != 0);
}

APOTHEOSIS_JNI(jboolean, setDrawer)(JNIEnv*, jclass, jlong handle, jint drawer) {
    return jbool(dm_apotheosis_set_drawer(from_handle<DmApotheosisSession>(handle),
        static_cast<std::uint8_t>(drawer)) != 0);
}

APOTHEOSIS_JNI(jint, renderAudioPcm)(JNIEnv* env, jclass, jlong handle, jshortArray out_pcm) {
    auto* sess = from_handle<DmApotheosisSession>(handle);
    if (!sess || !out_pcm) return 0;
    const jsize n = env->GetArrayLength(out_pcm);
    if (n < 2) return 0;
    std::unique_ptr<std::int16_t[]> buf(new (std::nothrow) std::int16_t[static_cast<std::size_t>(n)]);
    if (!buf) return 0;
    const auto frames = dm_apotheosis_audio_pcm(sess, buf.get(), n);
    if (frames > 0) {
        env->SetShortArrayRegion(out_pcm, 0, frames * 2, reinterpret_cast<const jshort*>(buf.get()));
    }
    return frames;
}

APOTHEOSIS_JNI(jboolean, setAudioVolumes)(JNIEnv*, jclass, jlong handle, jfloat master, jfloat music, jfloat ambient, jfloat effects, jfloat ui, jboolean muted) {
    return jbool(dm_apotheosis_audio_volumes(from_handle<DmApotheosisSession>(handle),
        master, music, ambient, effects, ui, muted ? 1 : 0) != 0);
}

APOTHEOSIS_JNI(jint, reportAegisTelemetry)(JNIEnv*, jclass, jlong handle, jlong now_us, jint mem_permille, jlong cpu_us, jlong gpu_us, jint thermal_level, jint display_hz) {
    return dm_apotheosis_aegis_telemetry(from_handle<DmApotheosisSession>(handle),
        static_cast<std::uint64_t>(now_us), mem_permille, cpu_us, gpu_us, thermal_level, display_hz);
}

APOTHEOSIS_JNI(jboolean, setGovernorMode)(JNIEnv*, jclass, jlong handle, jint mode) {
    return jbool(dm_apotheosis_set_governor_mode(from_handle<DmApotheosisSession>(handle),
        static_cast<std::uint8_t>(mode)) != 0);
}

APOTHEOSIS_JNI(jbyteArray, cosmogenesisPreview)(JNIEnv* env, jclass, jlong seed, jint size_preset, jint archetype, jint land_ratio, jint mountains, jint temp_off, jint rain_off, jint w, jint h) {
    if (w <= 0 || h <= 0 || w > 256 || h > 256) return nullptr;
    const std::int32_t bytes = w * h * 4;
    std::unique_ptr<std::uint8_t[]> rgba(new (std::nothrow) std::uint8_t[static_cast<std::size_t>(bytes)]);
    if (!rgba) return nullptr;
    const auto written = dm_cosmogenesis_preview(static_cast<std::uint64_t>(seed),
        static_cast<std::uint8_t>(size_preset), static_cast<std::uint8_t>(archetype),
        static_cast<std::uint8_t>(land_ratio), static_cast<std::uint8_t>(mountains),
        static_cast<std::int8_t>(temp_off), static_cast<std::int8_t>(rain_off),
        w, h, rgba.get(), bytes);
    if (written != bytes) return nullptr;
    jbyteArray out = env->NewByteArray(bytes);
    if (out) env->SetByteArrayRegion(out, 0, bytes, reinterpret_cast<const jbyte*>(rgba.get()));
    return out;
}

APOTHEOSIS_JNI(jstring, exportOracleJson)(JNIEnv* env, jclass, jlong handle) {
    auto* sess = from_handle<DmApotheosisSession>(handle);
    if (!sess) return nullptr;
    std::unique_ptr<std::uint8_t[]> buf(new (std::nothrow) std::uint8_t[65536]{});
    if (!buf) return nullptr;
    const auto n = dm_apotheosis_oracle_json(sess, buf.get(), 65535);
    return n > 0 ? env->NewStringUTF(reinterpret_cast<const char*>(buf.get())) : nullptr;
}

APOTHEOSIS_JNI(jbyteArray, searchPowers)(JNIEnv* env, jclass, jstring query) {
    const char* q = query ? env->GetStringUTFChars(query, nullptr) : "";
    std::array<std::uint8_t, 64> ids{};
    const auto n = dm_apotheosis_search_powers(q, ids.data(), static_cast<std::int32_t>(ids.size()));
    if (query) env->ReleaseStringUTFChars(query, q);
    if (n <= 0) return env->NewByteArray(0);
    jbyteArray out = env->NewByteArray(n);
    if (out) env->SetByteArrayRegion(out, 0, n, reinterpret_cast<const jbyte*>(ids.data()));
    return out;
}

APOTHEOSIS_JNI(jbyteArray, saveDme5)(JNIEnv* env, jclass, jlong handle) {
    auto* sess = from_handle<DmApotheosisSession>(handle);
    if (!sess) return nullptr;
    constexpr std::int32_t kCap = 8 * 1024 * 1024;
    std::unique_ptr<std::uint8_t[]> buf(new (std::nothrow) std::uint8_t[kCap]);
    if (!buf) return nullptr;
    const auto n = dm_apotheosis_save_dme5(sess, buf.get(), kCap);
    if (n <= 0) return nullptr;
    jbyteArray out = env->NewByteArray(n);
    if (out) env->SetByteArrayRegion(out, 0, n, reinterpret_cast<const jbyte*>(buf.get()));
    return out;
}

APOTHEOSIS_JNI(jboolean, loadDme5)(JNIEnv* env, jclass, jlong handle, jbyteArray data) {
    auto* sess = from_handle<DmApotheosisSession>(handle);
    if (!sess || !data) return JNI_FALSE;
    const auto len = env->GetArrayLength(data);
    if (len <= 0 || len > 16 * 1024 * 1024) return JNI_FALSE;
    std::unique_ptr<std::uint8_t[]> buf(new (std::nothrow) std::uint8_t[static_cast<std::size_t>(len)]);
    if (!buf) return JNI_FALSE;
    env->GetByteArrayRegion(data, 0, len, reinterpret_cast<jbyte*>(buf.get()));
    return jbool(dm_apotheosis_load_dme5(sess, buf.get(), len) != 0);
}

APOTHEOSIS_JNI(jboolean, uploadRuntimeAtlas)(
    JNIEnv* env, jclass, jlong host_handle, jboolean isolated, jint slot, jint width, jint height, jbyteArray rgba) {
    if (!host_handle || !rgba || width <= 0 || height <= 0 || width > 4096 || height > 4096) return JNI_FALSE;
    const std::int64_t expected64 = static_cast<std::int64_t>(width) * static_cast<std::int64_t>(height) * 4;
    if (expected64 <= 0 || expected64 > 67108864) return JNI_FALSE;
    const auto expected = static_cast<std::int32_t>(expected64);
    if (env->GetArrayLength(rgba) != expected) return JNI_FALSE;
    RendererHost* graphics = isolated != JNI_FALSE
        ? &from_handle<IsolatedRenderer>(host_handle)->graphics
        : &from_handle<Host>(host_handle)->graphics;
    std::unique_ptr<std::uint8_t[]> buf(new (std::nothrow) std::uint8_t[static_cast<std::size_t>(expected)]);
    if (!buf) return JNI_FALSE;
    env->GetByteArrayRegion(rgba, 0, expected, reinterpret_cast<jbyte*>(buf.get()));
    if (env->ExceptionCheck()) return JNI_FALSE;
    return jbool(graphics->uploadRuntimeAtlas(slot, width, height, buf.get(), expected));
}

#undef APOTHEOSIS_JNI

// ---------------------------------------------------------------------------
// Opt-in drawn world, separate from both Pantheon JNI endpoints.
// ---------------------------------------------------------------------------
#define REALM_JNI(ret, name) extern "C" JNIEXPORT ret JNICALL Java_com_shamelessabyss_demiurge_ApotheosisActivity_##name

REALM_JNI(jlong, createRealm)(JNIEnv*, jclass, jlong seed, jint size, jint archetype, jint scenario, jint land, jint wildlife, jint civDensity) {
    if (size < 0 || size > 5 || archetype < 0 || archetype > 7 ||
        land < 10 || land > 92 || wildlife < 0 || wildlife > 100 || civDensity < 0 || civDensity > 100) return 0;
    std::unique_ptr<ApotheosisHost> host(new (std::nothrow) ApotheosisHost());
    if (!host || !host->graphics.initializeApotheosis()) return 0;
    if (scenario == 1) host->session = dm_apotheosis_create_river_scenario();
    else if (scenario == 2) host->session = dm_apotheosis_create_refuge_scenario();
    else if (scenario == 3) host->session = dm_apotheosis_create_watercourse_scenario();
    else if (scenario == 4) host->session = dm_apotheosis_create_accord_scenario();
    else if (scenario == 5) host->session = dm_apotheosis_create_wetland_scenario();
    else if (scenario == 6) host->session = dm_apotheosis_create_expedition_scenario();
    else if (scenario == 7) host->session = dm_apotheosis_create_firebreak_scenario();
    else if (scenario == 8) host->session = dm_apotheosis_create_season_scenario();
    else if (scenario == 0) host->session = dm_apotheosis_create_populated(static_cast<std::uint64_t>(seed), size, archetype, land, wildlife, civDensity);
    else return 0;
    return host->session ? to_handle(host.release()) : 0;
}

REALM_JNI(jboolean, trialPower)(JNIEnv*, jclass, jlong handle, jboolean flood, jint trial) {
    auto* host = from_handle<ApotheosisHost>(handle);
    return jbool(host && host->graphics.drawable() &&
        dm_apotheosis_trial_power_v2(host->session, flood == JNI_TRUE, trial) != 0);
}

REALM_JNI(void, destroyRealm)(JNIEnv*, jclass, jlong handle) {
    delete from_handle<ApotheosisHost>(handle);
}

REALM_JNI(jlong, realmSession)(JNIEnv*, jclass, jlong handle) {
    const auto* host = from_handle<ApotheosisHost>(handle);
    return host ? to_handle(host->session) : 0;
}

REALM_JNI(jboolean, attachRealm)(JNIEnv* env, jclass, jlong handle, jobject surface, jint w, jint h) {
    auto* host = from_handle<ApotheosisHost>(handle);
    return jbool(host && host->atlases == 3u && valid_extent(w, h)
        && (host->graphics.attached ? host->graphics.resize(w, h) : host->graphics.attach(env, surface, w, h)));
}

REALM_JNI(void, detachRealm)(JNIEnv*, jclass, jlong handle) {
    if (auto* host = from_handle<ApotheosisHost>(handle)) host->graphics.detach();
}

REALM_JNI(void, pauseRealm)(JNIEnv*, jclass, jlong handle, jboolean paused) {
    if (auto* host = from_handle<ApotheosisHost>(handle)) host->graphics.pause(paused != JNI_FALSE);
}

REALM_JNI(jboolean, drawRealm)(JNIEnv*, jclass, jlong handle) {
    auto* host = from_handle<ApotheosisHost>(handle);
    if (!host || !host->graphics.drawable() || host->atlases != 3u) return JNI_FALSE;
    const auto w = static_cast<std::uint32_t>(host->graphics.width);
    const auto h = static_cast<std::uint32_t>(host->graphics.height);
    const auto n = dm_apotheosis_scene_v3(host->session, w, h, host->packet.data(), host->packet.size());
    if (n <= 0 || static_cast<std::size_t>(n) > host->packet.size()
        || !demiurge::wire::decode_v3(host->packet.data(), n, host->frame)
        || host->frame.meta.width != w || host->frame.meta.height != h) return JNI_FALSE;
    host->graphics.submitV3(host->frame);
    return JNI_TRUE; // packet dispatched; poll realmProof for a fresh accepted present
}

REALM_JNI(jlongArray, realmProof)(JNIEnv* env, jclass, jlong handle) {
    auto* host = from_handle<ApotheosisHost>(handle);
    return host ? create_proof(env, host->graphics) : nullptr;
}

REALM_JNI(jboolean, panRealm)(JNIEnv*, jclass, jlong handle, jfloat dx, jfloat dy) {
    auto* host = from_handle<ApotheosisHost>(handle);
    return jbool(host && host->graphics.drawable() && dm_apotheosis_pan(host->session, dx, dy, host->graphics.width, host->graphics.height) != 0);
}

REALM_JNI(jboolean, fitWorld)(JNIEnv*, jclass, jlong handle) {
    auto* host = from_handle<ApotheosisHost>(handle);
    return jbool(host && host->graphics.drawable() && dm_apotheosis_fit_world(host->session) != 0);
}

REALM_JNI(jboolean, zoomRealm)(JNIEnv*, jclass, jlong handle, jfloat f, jfloat x, jfloat y) {
    auto* host = from_handle<ApotheosisHost>(handle);
    return jbool(host && host->graphics.drawable()
        && dm_apotheosis_zoom(host->session, f, x, y, host->graphics.width, host->graphics.height) != 0);
}

REALM_JNI(jboolean, atlasClaims)(JNIEnv*, jclass, jlong handle) {
    const auto* host = from_handle<ApotheosisHost>(handle);
    return jbool(host && dm_apotheosis_atlas_claims(host->session) != 0);
}

REALM_JNI(jboolean, setAtlasClaims)(JNIEnv*, jclass, jlong handle, jboolean enabled) {
    auto* host = from_handle<ApotheosisHost>(handle);
    return jbool(host && host->graphics.drawable()
        && dm_apotheosis_set_atlas_claims(host->session, enabled == JNI_TRUE ? 1 : 0) != 0);
}

REALM_JNI(jstring, atlasClaimSummary)(JNIEnv* env, jclass, jlong handle) {
    const auto* host = from_handle<ApotheosisHost>(handle);
    if (!host || !host->graphics.drawable()) return nullptr;
    std::array<char, 512> result{};
    const auto n = dm_apotheosis_atlas_claim_summary(host->session,host->graphics.width,host->graphics.height,
        result.data(),static_cast<std::int32_t>(result.size()));
    return n > 0 && static_cast<std::size_t>(n) < result.size() ? env->NewStringUTF(result.data()) : nullptr;
}

REALM_JNI(jboolean, worldAtlasOpen)(JNIEnv*, jclass, jlong handle) {
    const auto* host = from_handle<ApotheosisHost>(handle);
    return jbool(host && dm_apotheosis_atlas_open(host->session) != 0);
}

REALM_JNI(jboolean, toggleWorldAtlas)(JNIEnv*, jclass, jlong handle) {
    auto* host = from_handle<ApotheosisHost>(handle);
    return jbool(host && host->graphics.drawable() && dm_apotheosis_atlas_toggle(host->session) != 0);
}

REALM_JNI(jstring, worldAtlasPlaces)(JNIEnv* env, jclass, jlong handle) {
    const auto* host = from_handle<ApotheosisHost>(handle);
    if (!host) return nullptr;
    std::array<char, 6145> rows{};
    const auto n = dm_apotheosis_atlas_places(host->session, rows.data(), static_cast<std::int32_t>(rows.size()));
    return n >= 0 && static_cast<std::size_t>(n) < rows.size() ? env->NewStringUTF(rows.data()) : nullptr;
}

REALM_JNI(jboolean, focusWorldAtlas)(JNIEnv*, jclass, jlong handle, jlong id) {
    auto* host = from_handle<ApotheosisHost>(handle);
    return jbool(host && host->graphics.drawable() && id > 0 && id <= UINT32_MAX
        && dm_apotheosis_atlas_focus(host->session, static_cast<std::uint32_t>(id)) != 0);
}

REALM_JNI(jboolean, touchWorldAtlas)(JNIEnv*, jclass, jlong handle, jfloat x, jfloat y) {
    auto* host = from_handle<ApotheosisHost>(handle);
    return jbool(host && host->graphics.drawable() && dm_apotheosis_atlas_touch(host->session, x, y,
        host->graphics.width, host->graphics.height) != 0);
}

REALM_JNI(jboolean, autonomousOutposts)(JNIEnv*, jclass, jlong handle) {
    const auto* host = from_handle<ApotheosisHost>(handle);
    return jbool(host && dm_apotheosis_autonomous_outposts(host->session) != 0);
}

REALM_JNI(jboolean, setAutonomousOutposts)(JNIEnv*, jclass, jlong handle, jboolean enabled) {
    auto* host = from_handle<ApotheosisHost>(handle);
    return jbool(host && host->graphics.drawable() &&
        dm_apotheosis_set_autonomous_outposts(host->session, enabled == JNI_TRUE ? 1 : 0) != 0);
}

REALM_JNI(jstring, realmSeasonLabel)(JNIEnv* env, jclass, jlong handle) {
    const auto* host = from_handle<ApotheosisHost>(handle);
    if (!host) return nullptr;
    std::array<char, 96> label{};
    const auto n = dm_apotheosis_season_label(host->session,label.data(),static_cast<std::int32_t>(label.size()));
    return n > 0 && static_cast<std::size_t>(n) < label.size() ? env->NewStringUTF(label.data()) : nullptr;
}

REALM_JNI(jshortArray, riverRushPcm)(JNIEnv* env, jclass) {
    constexpr jsize kSamples = 16128;
    static_assert(sizeof(jshort) == sizeof(std::int16_t));
    std::array<jshort, kSamples> data{};
    if (dm_apotheosis_river_rush_pcm(data.data(), kSamples) != kSamples) return nullptr;
    jshortArray out = env->NewShortArray(kSamples);
    if (!out) return nullptr;
    env->SetShortArrayRegion(out, 0, kSamples, data.data());
    return env->ExceptionCheck() ? nullptr : out;
}

REALM_JNI(jlong, audibleCascadeTick)(JNIEnv*, jclass, jlong handle) {
    const auto* host = from_handle<ApotheosisHost>(handle);
    if (!host || !host->graphics.drawable()) return 0;
    const auto tick = dm_apotheosis_audible_cascade_tick(host->session, host->graphics.width, host->graphics.height);
    return tick <= INT64_MAX ? static_cast<jlong>(tick) : 0;
}

REALM_JNI(jstring, realmChronicle)(JNIEnv* env, jclass, jlong handle) {
    const auto* host = from_handle<ApotheosisHost>(handle);
    if (!host) return nullptr;
    std::array<char, 6145> rows{};
    const auto n = dm_apotheosis_chronicle(host->session, rows.data(),
        static_cast<std::int32_t>(rows.size()));
    if (n < 0 || static_cast<std::size_t>(n) >= rows.size()) return nullptr;
    return env->NewStringUTF(rows.data());
}

REALM_JNI(jboolean, focusChronicle)(JNIEnv*, jclass, jlong handle, jlong eventId) {
    auto* host = from_handle<ApotheosisHost>(handle);
    return jbool(host && eventId != 0 && host->graphics.drawable()
        && dm_apotheosis_focus_chronicle(host->session, static_cast<std::uint64_t>(eventId)) != 0);
}

REALM_JNI(jstring, lifeRealm)(JNIEnv* env, jclass, jlong handle, jint action, jfloat x, jfloat y) {
    auto* host = from_handle<ApotheosisHost>(handle);
    if (!host || !host->graphics.drawable()) return nullptr;
    std::array<char, 2048> status{};
    const auto n = dm_apotheosis_life_screen(host->session, action, x, y,
        host->graphics.width, host->graphics.height, status.data(),
        static_cast<std::int32_t>(status.size()));
    if (n <= 0 || static_cast<std::size_t>(n) >= status.size()) return nullptr;
    return env->NewStringUTF(status.data());
}

REALM_JNI(jboolean, castRealm)(JNIEnv*, jclass, jlong handle, jfloat x, jfloat y) {
    auto* host = from_handle<ApotheosisHost>(handle);
    return jbool(host && host->graphics.drawable()
        && dm_apotheosis_cast_screen(host->session, x, y, host->graphics.width, host->graphics.height) != 0);
}

REALM_JNI(jboolean, uploadRealmAtlas)(JNIEnv* env, jclass, jlong handle, jint slot, jint w, jint h, jbyteArray rgba) {
    auto* host = from_handle<ApotheosisHost>(handle);
    if (!host || !rgba || host->graphics.attached
        || !((slot == 0 && w == kAtlasWidth && h == kAtlasHeight)
          || (slot == 1 && w == kAestheraWidth && h == kAestheraHeight))) return JNI_FALSE;
    const auto count = w * h * 4;
    if (env->GetArrayLength(rgba) != count) return JNI_FALSE;
    std::unique_ptr<std::uint8_t[]> buf(new (std::nothrow) std::uint8_t[count]);
    if (!buf) return JNI_FALSE;
    env->GetByteArrayRegion(rgba, 0, count, reinterpret_cast<jbyte*>(buf.get()));
    if (env->ExceptionCheck()) return JNI_FALSE;
    const bool accepted = slot == 0
        ? host->graphics.renderer.uploadTerrainAtlas(w, h, buf.get(), count)
        : host->graphics.renderer.uploadSurveyorAtlas(w, h, buf.get(), count);
    if (!accepted) return JNI_FALSE;
    host->atlases |= 1u << slot;
    return jbool(host->atlases != 3u || dm_apotheosis_set_painterly(host->session, 1) != 0);
}
#undef REALM_JNI
