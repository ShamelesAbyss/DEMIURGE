#include "water_audit_jni.hpp"
#include <array>
#include <vector>
extern "C" {
struct DmWorld;
DmWorld* dm_world_create();
void dm_world_destroy(DmWorld*);
int dm_world_tap(DmWorld*,int,int,float,float);
int dm_world_pump(DmWorld*,std::uint64_t);
int dm_world_select_clock_rate(DmWorld*,int);
int dm_world_snapshot(const DmWorld*,std::uint8_t*,int);
int dm_world_restore(DmWorld*,const std::uint8_t*,int);
int dm_world_last_water_audit(const DmWorld*,std::int64_t*,std::size_t);
}
namespace {
DmWorld* world(jlong h) { return reinterpret_cast<DmWorld*>(static_cast<std::uintptr_t>(h)); }
}
#define TEST_JNI(name) Java_com_shamelessabyss_demiurge_LiveWaterAuditJniTest_##name
extern "C" JNIEXPORT jlong JNICALL TEST_JNI(create)(JNIEnv*,jclass) {
    return static_cast<jlong>(reinterpret_cast<std::uintptr_t>(dm_world_create()));
}
extern "C" JNIEXPORT void JNICALL TEST_JNI(destroy)(JNIEnv*,jclass,jlong h) {
    dm_world_destroy(world(h));
}
extern "C" JNIEXPORT jint JNICALL TEST_JNI(tap)(JNIEnv*,jclass,jlong h,jfloat x,jfloat y) {
    return dm_world_tap(world(h),588,1174,x,y);
}
extern "C" JNIEXPORT jint JNICALL TEST_JNI(runTick)(JNIEnv*,jclass,jlong h) {
    if (dm_world_select_clock_rate(world(h),5)!=5 || dm_world_pump(world(h),100000000)!=0) return -1;
    return dm_world_pump(world(h),140000000);
}
extern "C" JNIEXPORT jlongArray JNICALL TEST_JNI(read)(JNIEnv* e,jclass,jlong h,jint capacity) {
    std::array<std::int64_t,water_audit_jni::width> row{};
    if (capacity<0 || static_cast<std::size_t>(capacity)>row.size()) return nullptr;
    auto n=dm_world_last_water_audit(world(h),row.data(),static_cast<std::size_t>(capacity));
    return water_audit_jni::copy(e,row.data(),n);
}
extern "C" JNIEXPORT jbyteArray JNICALL TEST_JNI(save)(JNIEnv* e,jclass,jlong h) {
    std::array<std::uint8_t,98116> bytes{};
    const auto n=dm_world_snapshot(world(h),bytes.data(),int(bytes.size()));
    if(n<=0) return nullptr;
    auto j=e->NewByteArray(n);
    if(j) e->SetByteArrayRegion(j,0,n,reinterpret_cast<const jbyte*>(bytes.data()));
    return j;
}
extern "C" JNIEXPORT jboolean JNICALL TEST_JNI(restore)(JNIEnv* e,jclass,jlong h,jbyteArray a) {
    if(!a) return JNI_FALSE;
    const auto n=e->GetArrayLength(a);
    if(n<=0 || n>98116) return JNI_FALSE;
    std::vector<std::uint8_t> bytes(n);
    e->GetByteArrayRegion(a,0,n,reinterpret_cast<jbyte*>(bytes.data()));
    return !e->ExceptionCheck() && dm_world_restore(world(h),bytes.data(),n)==1;
}
