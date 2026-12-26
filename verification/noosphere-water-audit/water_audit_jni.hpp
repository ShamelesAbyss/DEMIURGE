#pragma once
#include <cstddef>
#include <cstdint>
#include <jni.h>

namespace water_audit_jni {
inline constexpr std::size_t width = 8;

// Used by both Android host profiles and the JNI regression. Completion is
// explicit: absent, malformed, or short native receipts never reach Java.
inline jlongArray copy(JNIEnv* env, const std::int64_t* row, int count) {
    if (!row || count != static_cast<int>(width) || env->ExceptionCheck()) return nullptr;
    jlong values[width]{};
    for (std::size_t i = 0; i < width; ++i) values[i] = static_cast<jlong>(row[i]);
    auto out = env->NewLongArray(static_cast<jsize>(width));
    if (!out || env->ExceptionCheck()) return nullptr;
    env->SetLongArrayRegion(out, 0, static_cast<jsize>(width), values);
    return env->ExceptionCheck() ? nullptr : out;
}
}
