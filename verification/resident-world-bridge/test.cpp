#include "../../android/native/resident_world_bridge.hpp"
#include <array>
#include <cassert>
#include <iostream>

extern "C" {
DmWorld* dm_world_create();
std::int32_t dm_seed_world_checkpoint(std::uint64_t, std::uint8_t*, std::int32_t);
std::int32_t dm_world_snapshot(const DmWorld*, std::uint8_t*, std::int32_t);
std::int32_t dm_resident_world_count(const DmWorld*);
std::int32_t dm_world_tap(DmWorld*, std::int32_t, std::int32_t, float, float);
}

int main() {
    using namespace demiurge::resident;
    std::array<std::uint8_t,32> seed{};
    assert(dm_seed_world_checkpoint(4507,seed.data(),seed.size())==32);
    World active(dm_world_create());
    assert(active && !capture(active.get()).bytes);
    assert(!prepare(seed.data(),seed.size(),false).world);
    auto candidate=prepare(seed.data(),seed.size(),true);
    assert(candidate.world && candidate.world.get()!=active.get());
    assert(candidate.checkpoint.size==16 && typed(candidate.checkpoint.bytes.get(),16));
    assert(dm_resident_world_count(candidate.world.get())==0);
    auto second=prepare(candidate.checkpoint.bytes.get(),candidate.checkpoint.size,false);
    assert(second.world && second.world.get()!=candidate.world.get());
    assert(std::memcmp(second.checkpoint.bytes.get(),candidate.checkpoint.bytes.get(),16)==0);
    candidate.checkpoint.bytes[5]^=1;
    assert(!prepare(candidate.checkpoint.bytes.get(),candidate.checkpoint.size,false).world);
    assert(!prepare(candidate.checkpoint.bytes.get(),15,false).world);
    assert(!prepare(candidate.checkpoint.bytes.get(),kMaxBytes+1,false).world);
    std::array<std::uint8_t,32> ordinary{};
    assert(dm_world_snapshot(active.get(),ordinary.data(),ordinary.size())==32 && ordinary==seed);
    assert(dm_resident_world_count(active.get())==-1);
    active=std::move(second.world); // transfer only after validation
    assert(dm_resident_world_count(active.get())==0);
    assert(capture(active.get()).size==16);
    constexpr int w=588, h=1174;
    // Compact toolbar fixture: Step and Camp are in consecutive rows.
    assert(dm_world_tap(active.get(),w,h,429,1046)==2);
    assert(dm_world_tap(active.get(),w,h,294,587)==3);
    auto lab=capture(active.get());
    assert(lab.bytes && std::memcmp(lab.bytes.get(),"DRU1",4)==0);
    auto lab_copy=prepare(lab.bytes.get(),lab.size,false);
    assert(lab_copy.world && dm_resident_world_count(lab_copy.world.get())==0);
    assert(dm_world_tap(lab_copy.world.get(),w,h,429,1116)==2);
    assert(dm_world_tap(lab_copy.world.get(),w,h,294,587)==3);
    auto camp=capture(lab_copy.world.get());
    assert(camp.bytes && std::memcmp(camp.bytes.get(),"DRW1",4)==0);
    auto camp_copy=prepare(camp.bytes.get(),camp.size,false);
    assert(camp_copy.world && dm_resident_world_count(camp_copy.world.get())==2);
    assert(dm_resident_world_count(active.get())==0);
    std::cout << "Detached resident bridge: exact independent recapture, corruption rejection, and ownership transfer PASS\n";
}
