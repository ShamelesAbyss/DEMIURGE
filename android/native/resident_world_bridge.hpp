#pragma once

#include <cstdint>
#include <cstring>
#include <memory>
#include <new>
#include <utility>

extern "C" {
struct DmWorld;
DmWorld* dm_world_create();
void dm_world_destroy(DmWorld*);
std::int32_t dm_world_restore(DmWorld*, const std::uint8_t*, std::int32_t);
std::int32_t dm_world_snapshot(const DmWorld*, std::uint8_t*, std::int32_t);
DmWorld* dm_resident_world_open(const std::uint8_t*, std::int32_t);
std::int32_t dm_resident_world_snapshot(const DmWorld*, std::uint8_t*, std::int32_t);
}

namespace demiurge::resident {
constexpr std::int32_t kMaxOrdinaryBytes = 98116; // Rust MAX_WORLD_SNAPSHOT_BYTES
constexpr std::int32_t kMaxBytes = 99228; // Rust MAX_RESIDENT_WORLD_BYTES

struct Destroy {
    void operator()(DmWorld* world) const noexcept { dm_world_destroy(world); }
};
using World = std::unique_ptr<DmWorld, Destroy>;

struct Checkpoint {
    std::unique_ptr<std::uint8_t[]> bytes;
    std::int32_t size = 0;
};

inline bool typed(const std::uint8_t* bytes, std::int32_t len) noexcept {
    return bytes && len >= 4 && (std::memcmp(bytes, "DRS1", 4) == 0
        || std::memcmp(bytes, "DRU1", 4) == 0 || std::memcmp(bytes, "DRW1", 4) == 0);
}

inline Checkpoint capture(const DmWorld* world) noexcept {
    if (!world) return {};
    std::unique_ptr<std::uint8_t[]> bytes(new (std::nothrow) std::uint8_t[kMaxBytes]);
    if (!bytes) return {};
    const auto size = dm_resident_world_snapshot(world, bytes.get(), kMaxBytes);
    if (size <= 0 || size > kMaxBytes || !typed(bytes.get(), size)) return {};
    return {std::move(bytes), size};
}

struct Candidate {
    World world;
    Checkpoint checkpoint;
};

// Roundtrip on an isolated authority. Reject noncanonical typed bytes rather
// than install while silently rewriting their contents. Only callers explicitly
// creating a new seed may request the DME1 -> DRS1 transition.
inline Candidate prepare(const std::uint8_t* bytes, std::int32_t len, bool permit_empty_seed) noexcept {
    if (!bytes || len < 4 || len > kMaxBytes) return {};
    const bool is_typed = typed(bytes, len);
    const bool is_seed = permit_empty_seed && len == 32 && std::memcmp(bytes, "DME1", 4) == 0;
    if (!is_typed && !is_seed) return {};
    World world(dm_resident_world_open(bytes, len));
    if (!world) return {};
    auto checkpoint = capture(world.get());
    if (!checkpoint.bytes) return {};
    if (is_typed) {
        if (len != checkpoint.size || std::memcmp(bytes, checkpoint.bytes.get(), len) != 0) return {};
    } else if (checkpoint.size != 16 || std::memcmp(checkpoint.bytes.get(), "DRS1", 4) != 0) {
        return {};
    }
    return {std::move(world), std::move(checkpoint)};
}
inline Candidate prepare_typed(const std::uint8_t* bytes, std::int32_t len, bool resident_expected) noexcept {
    if (resident_expected) return prepare(bytes, len, false);
    if (!bytes || len < 4 || len > kMaxOrdinaryBytes
        || (std::memcmp(bytes, "DME1", 4) != 0 && std::memcmp(bytes, "DME2", 4) != 0
            && std::memcmp(bytes, "DME3", 4) != 0)) return {};
    World world(dm_world_create());
    if (!world || dm_world_restore(world.get(), bytes, len) == 0) return {};
    std::unique_ptr<std::uint8_t[]> copy(new (std::nothrow) std::uint8_t[kMaxOrdinaryBytes]);
    if (!copy) return {};
    const auto size = dm_world_snapshot(world.get(), copy.get(), kMaxOrdinaryBytes);
    if (size != len || std::memcmp(copy.get(), bytes, len) != 0) return {};
    return {std::move(world), {std::move(copy), size}};
}

// Same-looper terrain/light cache gate. A replacement WorldView can legitimately
// produce the same data revision as its predecessor, so mark both payloads
// dirty on the first post-install frame independently of revision equality.
struct RevisionGate {
    struct Dirty { bool terrain; bool lights; };
    std::uint64_t submitted = 0;
    bool replacement_pending = false;

    void invalidate() noexcept { replacement_pending = true; }

    Dirty consume(std::uint64_t revision, bool forced) noexcept {
        const bool refresh_both = forced || replacement_pending;
        const bool refresh_terrain = refresh_both || revision != submitted;
        submitted = revision;
        replacement_pending = false;
        return {refresh_terrain, refresh_both};
    }
};

inline bool install(DmWorld*& active, RevisionGate& cache, World replacement) noexcept {
    if (!replacement) return false;
    // Both the authority and its cache invalidation are looper-owned. The caller
    // must have finished consuming any borrowed packets before the replacement.
    cache.invalidate();
    dm_world_destroy(active);
    active = replacement.release();
    return true;
}

}
