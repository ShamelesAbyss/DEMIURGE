// Host-only exercise of the exact packet decoder used by the Android realm.
#include "render_packet.hpp"
#include <algorithm>
#include <cassert>
#include <cstdio>
#include <memory>
#include <vector>

struct Realm;
extern "C" {
Realm* dm_apotheosis_create(std::uint64_t, std::uint8_t, std::uint8_t);
void dm_apotheosis_destroy(Realm*);
std::int32_t dm_apotheosis_set_camera(Realm*, float, float, float);
std::int32_t dm_apotheosis_set_painterly(Realm*, std::int32_t);
std::int32_t dm_apotheosis_scene_v3(const Realm*, std::uint32_t, std::uint32_t, std::uint8_t*, std::int32_t);
std::int32_t dm_apotheosis_select_power(Realm*, std::uint8_t, std::uint8_t, std::uint8_t);
std::int32_t dm_apotheosis_cast_screen(Realm*, float, float, std::uint32_t, std::uint32_t);
std::int32_t dm_apotheosis_save_dme5(const Realm*, std::uint8_t*, std::int32_t);
std::int32_t dm_apotheosis_load_dme5(Realm*, const std::uint8_t*, std::int32_t);
}

int main() {
    namespace w = demiurge::wire;
    using Owner = std::unique_ptr<Realm, decltype(&dm_apotheosis_destroy)>;
    Owner realm(dm_apotheosis_create(42, 1, 0), dm_apotheosis_destroy);
    assert(realm && dm_apotheosis_set_camera(realm.get(), 119.5f, 129.5f, 32.f));
    assert(dm_apotheosis_set_painterly(realm.get(), 1));
    std::vector<std::uint8_t> bytes(512 * 1024), snap(8 * 1024 * 1024);
    auto before = std::make_unique<w::FrameV3>();
    auto after = std::make_unique<w::FrameV3>();
    auto frame = [&](const Realm* source, unsigned width, unsigned height, w::FrameV3& dst) {
        auto n = dm_apotheosis_scene_v3(source, width, height, bytes.data(), bytes.size());
        assert(n > 0 && w::decode_v3(bytes.data(), n, dst));
        assert(!w::decode_v3(bytes.data(), n - 1, dst));
        assert(w::decode_v3(bytes.data(), n, dst));
        assert(dst.meta.width == width && dst.meta.height == height);
    };
    frame(realm.get(), 1076, 1635, *before);
    assert(dm_apotheosis_select_power(realm.get(), 5, 1, 1)); // Generate lake
    assert(!dm_apotheosis_cast_screen(realm.get(), -1.f, 0.f, 1076, 1635));
    assert(dm_apotheosis_cast_screen(realm.get(), 538.f, 817.5f, 1076, 1635));
    frame(realm.get(), 1076, 1635, *after);
    auto cells = before->meta.cols * before->meta.rows;
    assert(before->meta.cols == after->meta.cols && before->meta.rows == after->meta.rows);
    assert(!std::equal(before->terrain.begin(), before->terrain.begin() + cells, after->terrain.begin()));
    auto size = dm_apotheosis_save_dme5(realm.get(), snap.data(), snap.size());
    assert(size > 4 && !std::memcmp(snap.data(), "DME5", 4));
    Owner reopen(dm_apotheosis_create(0, 0, 0), dm_apotheosis_destroy);
    assert(reopen && dm_apotheosis_load_dme5(reopen.get(), snap.data(), size));
    assert(dm_apotheosis_set_painterly(reopen.get(), 1));
    frame(reopen.get(), 1076, 1635, *before);
    assert(std::equal(before->terrain.begin(), before->terrain.begin() + cells, after->terrain.begin()));
    frame(reopen.get(), 2076, 2152, *after);
    frame(reopen.get(), 2152, 2076, *after);
    std::puts("Apotheosis Rust → Android DMR3: live lake edit, corrupt packet rejection, DME5 cold reopen and three viewport shapes passed.");
}
