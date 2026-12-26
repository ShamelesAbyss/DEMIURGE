#pragma once

// Local renderer endpoint protocol. Not a saved-world file or a raw native struct.
#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <limits>

namespace demiurge::wire {
inline constexpr std::size_t kHeaderBytes = 48;
inline constexpr unsigned kViewSide = 128, kMaxQuads = 1024, kFloatLanes = 16;
inline constexpr unsigned kMaxCells = kViewSide * kViewSide;
inline constexpr std::size_t kMaxBytes = kHeaderBytes + kMaxCells * 3 + kMaxQuads * 68;
static_assert(kMaxBytes <= 120 * 1024);
static_assert(sizeof(float) == 4 && std::numeric_limits<float>::is_iec559);

struct Meta {
    std::uint32_t width, height, cols, rows, quads;
    float origin_x, origin_y, pitch;
    std::uint64_t revision;
};

// Arrays are distinct and native-aligned. Lifetime is independent of the sender.
struct Frame {
    Meta meta{};
    std::array<std::int16_t, kMaxCells> terrain{};
    std::array<std::uint8_t, kMaxCells> lights{};
    std::array<float, kMaxQuads * kFloatLanes> foreground{};
    std::array<std::int32_t, kMaxQuads> flags{};
};

inline std::size_t byte_count(const Meta& m) {
    if (!m.width || !m.height || m.width > 65536 || m.height > 65536 ||
        !m.cols || !m.rows || m.cols > kViewSide || m.rows > kViewSide ||
        m.quads > kMaxQuads || !m.revision || !std::isfinite(m.pitch) ||
        m.pitch <= 0.f || m.pitch > 65536.f || !std::isfinite(m.origin_x) ||
        !std::isfinite(m.origin_y) || std::fabs(m.origin_x) > 131072.f ||
        std::fabs(m.origin_y) > 131072.f) return 0;
    return kHeaderBytes + m.cols * m.rows * 3 + m.quads * 68;
}

inline std::uint32_t u32(const std::uint8_t* src) {
    return std::uint32_t(src[0]) | (std::uint32_t(src[1]) << 8) |
           (std::uint32_t(src[2]) << 16) | (std::uint32_t(src[3]) << 24);
}
inline void put32(std::uint8_t* out, std::uint32_t v) {
    for (unsigned i = 0; i < 4; ++i) out[i] = static_cast<std::uint8_t>(v >> (i * 8));
}
inline float f32(const std::uint8_t* src) {
    const auto bits = u32(src);
    float result;
    std::memcpy(&result, &bits, sizeof(result));
    return result;
}
inline void putf(std::uint8_t* out, float v) {
    std::uint32_t bits;
    std::memcpy(&bits, &v, sizeof(bits));
    put32(out, bits);
}
// Only the untextured particle mode is exposed through this packet. Critical
// scheduling is renderer-owned; unknown selectors and all other FX stay invalid.
inline constexpr std::uint32_t kParticleForeground = 1u << 12;
inline constexpr bool valid_foreground_flag(std::uint32_t flag) {
    return flag == 0u || flag == 1u || flag == kParticleForeground;
}
inline bool valid_quad(const float* q, std::uint32_t flag) {
    if (!valid_foreground_flag(flag) || !(q[0] < q[2]) || !(q[1] < q[3])) return false;
    for (unsigned i = 0; i < kFloatLanes; ++i) {
        if (!std::isfinite(q[i])) return false;
        if (i < 4 ? std::fabs(q[i]) > 131072.f : (q[i] < 0.f || q[i] > 1.f)) return false;
    }
    return true; // mirrored U endpoints are intentional
}

// Only encode fully initialized, borrowed native ranges. Caller owns output.
inline std::size_t encode(const Meta& m, const std::int16_t* terrain,
                          const std::uint8_t* lights, const float* foreground,
                          const std::int32_t* flags, std::uint8_t* out, std::size_t capacity) {
    const auto bytes = byte_count(m);
    if (!out || !bytes || capacity < bytes || !terrain || !lights ||
        (m.quads && (!foreground || !flags))) return 0;
    const auto cells = m.cols * m.rows;
    for (unsigned i = 0; i < cells; ++i) {
        if (terrain[i] < 0 || terrain[i] >= 240 || lights[i] > 15) return 0;
    }
    for (unsigned i = 0; i < m.quads; ++i) {
        if (!valid_quad(foreground + i * kFloatLanes, static_cast<std::uint32_t>(flags[i]))) return 0;
    }
    std::memcpy(out, "DMR1", 4);
    put32(out + 4, static_cast<std::uint32_t>(bytes));
    put32(out + 8, m.width); put32(out + 12, m.height);
    put32(out + 16, m.cols); put32(out + 20, m.rows); put32(out + 24, m.quads);
    putf(out + 28, m.origin_x); putf(out + 32, m.origin_y); putf(out + 36, m.pitch);
    put32(out + 40, static_cast<std::uint32_t>(m.revision));
    put32(out + 44, static_cast<std::uint32_t>(m.revision >> 32));
    auto* write = out + kHeaderBytes;
    for (unsigned i = 0; i < cells; ++i, write += 3) {
        write[0] = static_cast<std::uint8_t>(terrain[i]);
        write[1] = 0;
        write[2] = lights[i];
    }
    for (unsigned i = 0; i < m.quads; ++i, write += 68) {
        for (unsigned j = 0; j < kFloatLanes; ++j) putf(write + j * 4, foreground[i * kFloatLanes + j]);
        put32(write + 64, static_cast<std::uint32_t>(flags[i]));
    }
    return bytes;
}

// Does not publish a usable Meta on failure. Scratch arrays may be overwritten.
inline bool decode(const std::uint8_t* raw, std::size_t size, Frame& scratch) {
    scratch.meta = {};
    if (!raw || size < kHeaderBytes || size > kMaxBytes ||
        std::memcmp(raw, "DMR1", 4) || u32(raw + 4) != size) return false;
    const Meta m{u32(raw+8), u32(raw+12), u32(raw+16), u32(raw+20), u32(raw+24),
                 f32(raw+28), f32(raw+32), f32(raw+36),
                 std::uint64_t(u32(raw+40)) | (std::uint64_t(u32(raw+44)) << 32)};
    if (byte_count(m) != size) return false;
    const auto* read = raw + kHeaderBytes;
    for (unsigned i = 0; i < m.cols * m.rows; ++i, read += 3) {
        if (read[0] >= 240 || read[1] || read[2] > 15) return false;
        scratch.terrain[i] = read[0];
        scratch.lights[i] = read[2];
    }
    for (unsigned i = 0; i < m.quads; ++i, read += 68) {
        const auto flag = u32(read + 64);
        auto* quad = scratch.foreground.data() + i * kFloatLanes;
        for (unsigned j = 0; j < kFloatLanes; ++j) quad[j] = f32(read + j*4);
        if (!valid_quad(quad, flag)) return false;
        scratch.flags[i] = static_cast<std::int32_t>(flag);
    }
    scratch.meta = m;
    return true;
}
} // namespace demiurge::wire
