#pragma once

#include "render_packet.hpp"
#include "resident_world_bridge.hpp"

namespace demiurge::origin_wire {
// DMO1 wraps the unchanged scene packet. An origin is an unsigned monotonic
// authority generation within one trusted Binder session/surface ticket.
// Native does not infer it from revision, time, camera, payload, or seed.
inline constexpr std::size_t kPrefix = 16;
inline constexpr std::size_t kMaxBytes = kPrefix + wire::kMaxBytes;
static_assert(kMaxBytes <= 120 * 1024);

inline std::uint64_t origin_of(const std::uint8_t* raw) {
    return std::uint64_t(wire::u32(raw+8)) | (std::uint64_t(wire::u32(raw+12)) << 32);
}

inline std::size_t encode(
    std::uint64_t origin, const wire::Meta& meta, const std::int16_t* terrain,
    const std::uint8_t* lights, const float* foreground, const std::int32_t* flags,
    std::uint8_t* out, std::size_t cap
) {
    if (!origin || !out || cap < kPrefix) return 0;
    const auto n = wire::encode(meta, terrain, lights, foreground, flags, out+kPrefix, cap-kPrefix);
    if (!n) return 0;
    std::memcpy(out,"DMO1",4);
    wire::put32(out+4,static_cast<std::uint32_t>(n+kPrefix));
    wire::put32(out+8,static_cast<std::uint32_t>(origin));
    wire::put32(out+12,static_cast<std::uint32_t>(origin >> 32));
    return n+kPrefix;
}

// Staging arrays may be overwritten by malformed inner packets; published
// authority, revision and previously returned dirty flags may not change.
// The caller supplies the *independently bound* session owner origin, not
// an origin parsed from the frame. Existing session/sequence admission and
// PRESENT confirmation are separate higher-layer gates.
struct Admission {
    std::uint64_t origin = 0;
    resident::RevisionGate revisions;

    bool admit(
        std::uint64_t expected_origin, unsigned width, unsigned height,
        const std::uint8_t* raw, std::size_t count, wire::Frame& scratch,
        resident::RevisionGate::Dirty& dirty
    ) {
        if (!expected_origin || expected_origin < origin || !raw || count < kPrefix
            || count > kMaxBytes || std::memcmp(raw,"DMO1",4)
            || wire::u32(raw+4) != count || origin_of(raw) != expected_origin) return false;
        if (!wire::decode(raw+kPrefix,count-kPrefix,scratch)
            || scratch.meta.width != width || scratch.meta.height != height) return false;
        if (origin != expected_origin) revisions.invalidate();
        origin = expected_origin;
        dirty = revisions.consume(scratch.meta.revision,false);
        // The isolated wire carries one revision for the terrain+light pair.
        // A changed revision must refresh both; warm identical revisions do not.
        dirty.lights = dirty.terrain;
        return true;
    }
};
}
