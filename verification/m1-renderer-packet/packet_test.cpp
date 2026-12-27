#include "render_packet.hpp"

#include <algorithm>
#include <cassert>
#include <cstdio>
#include <vector>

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
std::int32_t dm_world_frame(DmWorld*, std::int32_t, std::int32_t, DmWorldPacket*);
std::int32_t dm_world_toolbar(const DmWorld*, std::int32_t, std::int32_t, float*, std::int32_t*, std::int32_t);
std::int32_t dm_world_scene_v2(const DmWorld*, std::int32_t, std::int32_t, float*, std::int32_t*, std::int32_t, float*);
std::int32_t dm_world_upgrade_pantheon(DmWorld*);
std::int32_t dm_world_set_daynight(DmWorld*, std::int32_t);
std::int32_t dm_world_set_render_profile(DmWorld*, std::int32_t);
std::int32_t dm_world_tap(DmWorld*, std::int32_t, std::int32_t, float, float);
std::int32_t dm_world_pan(DmWorld*, float, float, std::int32_t, std::int32_t);
std::int32_t dm_world_zoom(DmWorld*, float, float, float, std::int32_t, std::int32_t);
}

using namespace demiurge::wire;
static_assert(kMaxBytes == 118832);
static_assert(sizeof(DmWorldPacket) == 48);

void generated_round_trip(DmWorld* world, int w, int h, bool expect_fauna = false, bool expect_wet_glints = false, bool expect_drain_hint = false) {
    Frame decoded;
    std::array<float, kMaxQuads * kFloatLanes> hud{};
    std::array<std::int32_t, kMaxQuads> flags{};
    const auto quads = dm_world_toolbar(world, w, h, hud.data(), flags.data(), kMaxQuads);
    assert(quads > 0);
    if (expect_wet_glints) {
        const auto particles = std::count(flags.begin(), flags.begin() + quads, kParticleForeground);
        assert(particles >= 1 && particles <= 6);
    }
    if (expect_fauna) assert(std::find(flags.begin(), flags.begin() + quads, 1) != flags.begin() + quads);
    DmWorldPacket packet{};
    assert(dm_world_frame(world, w, h, &packet));
    const Meta m{unsigned(w), unsigned(h), unsigned(packet.cols), unsigned(packet.rows), unsigned(quads),
                 packet.origin_x, packet.origin_y, packet.pitch, packet.revision};
    std::vector<std::uint8_t> storage(kMaxBytes + 2, 0xcc);
    auto* wire = storage.data() + 1; // an IPC buffer need not be native-aligned
    const auto used = encode(m, packet.terrain, packet.lights, hud.data(), flags.data(), wire, kMaxBytes);
    assert(used > 0 && used == byte_count(m));
    assert(storage.front() == 0xcc && storage[used + 1] == 0xcc);
    assert(decode(wire, used, decoded));
    assert(decoded.meta.width == m.width && decoded.meta.height == m.height);
    assert(decoded.meta.cols == m.cols && decoded.meta.rows == m.rows);
    assert(decoded.meta.quads == m.quads && decoded.meta.revision == m.revision);
    assert(decoded.meta.origin_x == m.origin_x && decoded.meta.origin_y == m.origin_y &&
           decoded.meta.pitch == m.pitch);
    assert(std::equal(packet.terrain, packet.terrain + m.cols*m.rows, decoded.terrain.data()));
    assert(std::equal(packet.lights, packet.lights + m.cols*m.rows, decoded.lights.data()));
    assert(std::equal(hud.data(), hud.data() + quads*kFloatLanes, decoded.foreground.data()));
    assert(std::equal(flags.data(), flags.data() + quads, decoded.flags.data()));

    // Inspect actual DMR1-decoded solid foreground, not a screenshot or mocked panel.
    unsigned hint_quads = 0;
    for (unsigned i = 0; i < m.quads; ++i) {
        const auto* q = decoded.foreground.data() + i*kFloatLanes;
        if (q[8] == .77f && q[9] == .92f && q[10] == 1.f && q[11] == 1.f) {
            ++hint_quads;
            assert(decoded.flags[i] == 0); // same legacy solid-quad renderer
            assert(q[1] < h/2.f); // inspector, not interaction toolbar / world
        }
    }
    assert((hint_quads > 0) == expect_drain_hint);

    assert(!decode(wire, used - 1, decoded) && !decoded.meta.revision);
    assert(!decode(wire, used + 1, decoded));
    assert(!decode(nullptr, used, decoded));
    const auto reject = [&](unsigned offset, std::uint32_t replacement) {
        const auto original = u32(wire + offset);
        put32(wire + offset, replacement);
        assert(!decode(wire, used, decoded) && !decoded.meta.revision);
        put32(wire + offset, original);
    };
    reject(0, 0); reject(16, 0xffffffff); reject(24, kMaxQuads + 1);
    reject(28, 0x7f800000); reject(36, 0x7fc00000);
    reject(kHeaderBytes, 0x00001000);
    reject(kHeaderBytes + m.cols*m.rows*3, 0x7f800000);
    reject(kHeaderBytes + m.cols*m.rows*3 + 64, 2);
    assert(decode(wire, used, decoded));
    assert(!encode(m, packet.terrain, packet.lights, hud.data(), flags.data(), wire, used - 1));
    assert(decode(wire, used, decoded)); // failed encode didn't change the packet
}

// The selected native label must be a solid glyph inside the active button,
// not a leaked world/no-data quad or its large amber border.
void selected_label(DmWorld* world, int w, int h) {
    std::array<float, kMaxQuads * kFloatLanes> hud{};
    std::array<std::int32_t, kMaxQuads> flags{};
    const int n = dm_world_toolbar(world,w,h,hud.data(),flags.data(),kMaxQuads);
    assert(n>0);
    auto amber=[](const float* q) {
        return q[8]==.97f && q[9]==.69f && q[10]==.30f && q[11]==1.f;
    };
    const float* active=nullptr;
    unsigned glyphs=0;
    for(int i=0;i<n;++i) {
        const auto* q=hud.data()+i*kFloatLanes;
        if (!amber(q)) continue;
        if(q[3]-q[1]>=49.f) {
            active=q;
        } else if(active && q[0]>active[0] && q[1]>active[1] &&
                   q[2]<active[2] && q[3]<active[3]) {
            assert(flags[i]==0);
            ++glyphs;
        }
    }
    assert(active && glyphs>0);
    generated_round_trip(world,w,h);
}

int main() {
    auto* world = dm_world_create();
    assert(world);
    generated_round_trip(world, 1076, 1635);
    selected_label(world, 288, 640);   // stock Pan, compact icon-only neighbours
    selected_label(world, 320, 240);   // short two-row layout
    selected_label(world, 2076, 2152); // expanded viewport
    assert(dm_world_tap(world, 588, 1174, 249.f, 1117.f) == 2); // Rain, no Lab yet.
    selected_label(world, 288, 640);   // actual selected tool, not static onboarding text
    selected_label(world, 320, 240);
    assert(dm_world_tap(world, 588, 1174, 507.f, 1053.f) == 2); // Select Step.
    assert(dm_world_tap(world, 588, 1174, 294.f, 587.f) == 3); // Default inhabited Lab.
    generated_round_trip(world, 588, 1174, true);
    assert(dm_world_tap(world, 588, 1174, 249.f, 1117.f) == 2); // Select Rain.
    assert(dm_world_tap(world, 588, 1174, 294.f, 587.f) == 3); // Rain in actual active Lab.
    generated_round_trip(world, 588, 1174, true, true);
    assert(dm_world_tap(world, 588, 1174, 294.f, 982.f) == 2); // Select Drain above the original rows.
    assert(dm_world_tap(world, 588, 1174, 294.f, 587.f) == 3); // Drain Rain from the active Lab.
    assert(dm_world_tap(world, 588, 1174, 294.f, 587.f) == -6); // No phantom change when dry.
    generated_round_trip(world, 588, 1174, true);
    assert(dm_world_pan(world, -120.5f, 150.25f, 2152, 2076));
    assert(dm_world_zoom(world, 0.7f, 601.f, 800.f, 2152, 2076));
    generated_round_trip(world, 2152, 2076);
    assert(dm_world_zoom(world, 1.5f, 150.f, 140.f, 320, 640));
    generated_round_trip(world, 320, 640);
    dm_world_destroy(world);

    // The same real phone taps and seeded world used in the Rust Drain restore
    // fixture, with the open inspector's new hint crossing the native packet.
    world = dm_world_create();
    assert(world);
    assert(dm_world_tap(world, 588, 1174, 429.f, 1053.f) == 2); // Step
    assert(dm_world_tap(world, 588, 1174, 294.f, 587.f) == 3);
    assert(dm_world_tap(world, 588, 1174, 420.f, 1117.f) == 2); // Camp
    assert(dm_world_tap(world, 588, 1174, 294.f, 587.f) == 3);
    assert(dm_world_tap(world, 588, 1174, 429.f, 1053.f) == 2);
    for (int i=0; i<3; ++i) assert(dm_world_tap(world, 588, 1174, 294.f, 587.f) == 3);
    generated_round_trip(world, 588, 1174);
    assert(dm_world_tap(world, 588, 1174, 249.f, 1117.f) == 2); // Rain
    assert(dm_world_tap(world, 588, 1174, 294.f, 587.f) == 3);
    generated_round_trip(world, 588, 1174, true, true, true);
    generated_round_trip(world, 2076, 2152, true, false, true);
    assert(dm_world_tap(world, 588, 1174, 294.f, 982.f) == 2); // Drain
    assert(dm_world_tap(world, 588, 1174, 294.f, 587.f) == 3);
    generated_round_trip(world, 588, 1174);
    dm_world_destroy(world);
    std::puts("Camp inspector Drain hint round-trips only while the actual camp is flooded.");
    std::puts("Real Rust terrain and HUD packets and textured fauna round-trip at four viewports; malformed packets rejected.");

    // DMR2 verification: 4,096 capacity, selector=2 Aurelia quads, critical UI bit,
    // particle FX bit, daylight modulation, and strict rejection of malformed packets.
    world = dm_world_create();
    assert(world);
    assert(dm_world_tap(world, 588, 1174, 420.f, 1117.f) == 2); // Camp
    assert(dm_world_tap(world, 588, 1174, 294.f, 587.f) == 3);
    assert(dm_world_upgrade_pantheon(world) == 1);
    assert(dm_world_set_daynight(world, 1) == 1);
    assert(dm_world_set_render_profile(world, 3) == 1); // Overdrive (4,096)
    std::array<float, kMaxQuadsV2 * kFloatLanes> hud2{};
    std::array<std::int32_t, kMaxQuadsV2> flags2{};
    float daylight = 0.0f;
    const auto q2 = dm_world_scene_v2(world, 1080, 2340, hud2.data(), flags2.data(), kMaxQuadsV2, &daylight);
    assert(q2 > 0 && daylight >= 0.05f && daylight <= 1.0f);
    assert(std::find(flags2.begin(), flags2.begin() + q2, 2) != flags2.begin() + q2);
    assert(std::find(flags2.begin(), flags2.begin() + q2, static_cast<std::int32_t>(kCriticalForeground)) != flags2.begin() + q2);
    DmWorldPacket pkt2{};
    assert(dm_world_frame(world, 1080, 2340, &pkt2));
    const MetaV2 m2{1080u, 2340u, unsigned(pkt2.cols), unsigned(pkt2.rows), unsigned(q2),
                    pkt2.origin_x, pkt2.origin_y, pkt2.pitch, pkt2.revision, daylight};
    std::vector<std::uint8_t> buf2(kMaxBytesV2);
    const auto used2 = encode_v2(m2, pkt2.terrain, pkt2.lights, hud2.data(), flags2.data(), buf2.data(), buf2.size());
    assert(used2 > 0 && used2 == byte_count_v2(m2));
    FrameV2 decoded2{};
    assert(decode_any(buf2.data(), used2, decoded2));
    assert(decoded2.meta.quads == unsigned(q2) && decoded2.meta.daylight == daylight);
    // Reject bad DMR2 flags & daylight.
    assert(!valid_foreground_flag_v2(3u));
    assert(!valid_foreground_flag_v2(kParticleForeground | 2u));
    assert(valid_foreground_flag_v2(kCriticalForeground | 2u));
    const auto orig_dl = u32(buf2.data() + 48);
    putf(buf2.data() + 48, 0.01f); // below 0.05 floor
    assert(!decode_any(buf2.data(), used2, decoded2));
    putf(buf2.data() + 48, 1.5f); // above 1.0 ceiling
    assert(!decode_any(buf2.data(), used2, decoded2));
    put32(buf2.data() + 48, orig_dl);
    assert(decode_any(buf2.data(), used2, decoded2));
    dm_world_destroy(world);
    std::puts("DMR2 4096-quad Aurelia/critical/daylight packet round-trips and rejects malformed inputs.");
}
