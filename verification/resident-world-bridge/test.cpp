#include "../../android/native/resident_world_bridge.hpp"
#include "../../android/native/render_origin_packet.hpp"
#include <algorithm>
#include <array>
#include <vector>
#include <cassert>
#include <iostream>

extern "C" {
struct DmWorldPacket {
    const std::int16_t* terrain;
    const std::uint8_t* lights;
    std::uint64_t revision;
    std::int32_t cols, rows;
    float origin_x, origin_y, pitch;
};
std::int32_t dm_world_frame(DmWorld*, std::int32_t, std::int32_t, DmWorldPacket*);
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
    // The exact legacy lab and camp nested checkpoints are real regular
    // worlds too. Preparation must bind these as ordinary, not resident.
    auto legacy_lab=prepare_typed(lab.bytes.get()+8,lab.size-12,false);
    assert(legacy_lab.world && dm_resident_world_count(legacy_lab.world.get())==-1);
    const auto* drw=camp.bytes.get();
    const auto legacy_len=static_cast<std::int32_t>(std::uint32_t(drw[4]) | std::uint32_t(drw[5])<<8
        | std::uint32_t(drw[6])<<16 | std::uint32_t(drw[7])<<24);
    auto legacy_camp=prepare_typed(drw+12,legacy_len,false);
    assert(legacy_camp.world && dm_resident_world_count(legacy_camp.world.get())==-1);
    assert(std::memcmp(legacy_camp.checkpoint.bytes.get(),drw+12,legacy_len)==0);

    // Reversible typed authority swap versus the actual packet-facing cache.
    RevisionGate cache;
    auto* live=active.release();
    DmWorldPacket before{};
    assert(dm_world_frame(live,w,h,&before)==1);
    const auto live_revision=before.revision;
    const auto tile_count=before.cols*before.rows;
    const std::vector<std::int16_t> old_terrain(before.terrain,before.terrain+tile_count);
    const std::vector<std::uint8_t> old_lights(before.lights,before.lights+tile_count);
    (void)cache.consume(live_revision,false);
    const auto* old_authority=live;
    auto broken=prepare_typed(camp.bytes.get(),camp.size,false); // valid resident, wrong expected type
    assert(!install(live,cache,std::move(broken.world)) && live==old_authority);
    DmWorldPacket after_reject{};
    assert(dm_world_frame(live,w,h,&after_reject)==1 && after_reject.revision==live_revision);
    assert(after_reject.cols*after_reject.rows==tile_count);
    assert(std::equal(old_terrain.begin(),old_terrain.end(),after_reject.terrain));
    assert(std::equal(old_lights.begin(),old_lights.end(),after_reject.lights));
    auto dirty=cache.consume(after_reject.revision,false);
    assert(!dirty.terrain && !dirty.lights);

    auto ordinary_again=prepare_typed(seed.data(),seed.size(),false);
    assert(ordinary_again.world && !prepare_typed(seed.data(),seed.size(),true).world);
    assert(install(live,cache,std::move(ordinary_again.world)));
    assert(dm_resident_world_count(live)==-1);
    DmWorldPacket ordinary_packet{};
    assert(dm_world_frame(live,w,h,&ordinary_packet)==1);
    dirty=cache.consume(ordinary_packet.revision,false);
    assert(dirty.terrain && dirty.lights);
    assert(dm_world_snapshot(live,ordinary.data(),ordinary.size())==32 && ordinary==seed);
    auto resident_again=prepare_typed(camp.bytes.get(),camp.size,true);
    assert(install(live,cache,std::move(resident_again.world)));
    assert(dm_resident_world_count(live)==2);
    DmWorldPacket resident_packet{};
    assert(dm_world_frame(live,w,h,&resident_packet)==1);
    dirty=cache.consume(resident_packet.revision,false);
    assert(dirty.terrain && dirty.lights);
    auto restored_camp=capture(live);
    assert(restored_camp.size==camp.size && std::memcmp(restored_camp.bytes.get(),camp.bytes.get(),camp.size)==0);
    // Explicitly test the collision, independent of what revisions the seed emits.
    cache.invalidate();
    dirty=cache.consume(resident_packet.revision,false);
    assert(dirty.terrain && dirty.lights);
    dirty=cache.consume(resident_packet.revision,false);
    assert(!dirty.terrain && !dirty.lights);
    active.reset(live);
    // Stamp real Rust frame data with independently selected owner generation.
    demiurge::origin_wire::Admission origin_gate;
    demiurge::wire::Frame decoded{};
    RevisionGate::Dirty origin_dirty{};
    using Packet=std::vector<std::uint8_t>;
    const auto emit_packet=[&](DmWorld* world, std::uint64_t origin) {
        DmWorldPacket frame{};
        assert(dm_world_frame(world,w,h,&frame)==1);
        const demiurge::wire::Meta meta{
            w,h,static_cast<unsigned>(frame.cols),static_cast<unsigned>(frame.rows),0,
            frame.origin_x,frame.origin_y,frame.pitch,frame.revision
        };
        Packet bytes(demiurge::origin_wire::kMaxBytes);
        const auto size=demiurge::origin_wire::encode(origin,meta,frame.terrain,frame.lights,
            nullptr,nullptr,bytes.data(),bytes.size());
        assert(size>0);
        bytes.resize(size);
        return bytes;
    };
    const auto admit=[&](std::uint64_t expected, const Packet& packet) {
        return origin_gate.admit(expected,w,h,packet.data(),packet.size(),decoded,origin_dirty);
    };
    auto first_origin=prepare_typed(seed.data(),seed.size(),false);
    auto same_revision_resident=prepare_typed(prepare(seed.data(),seed.size(),true).checkpoint.bytes.get(),16,true);
    auto initial_ordinary=emit_packet(first_origin.world.get(),1);
    auto initial_resident=emit_packet(same_revision_resident.world.get(),2);
    assert(admit(1,initial_ordinary) && origin_dirty.terrain && origin_dirty.lights);
    const auto original_revision=decoded.meta.revision;
    assert(admit(1,initial_ordinary) && !origin_dirty.terrain && !origin_dirty.lights);
    assert(!admit(2,initial_ordinary) && origin_gate.origin==1 && !origin_dirty.terrain && !origin_dirty.lights);
    assert(admit(2,initial_resident) && origin_dirty.terrain && origin_dirty.lights);
    assert(decoded.meta.revision==original_revision);
    auto progressed_resident=prepare_typed(camp.bytes.get(),camp.size,true);
    // A genuine post-Step/Camp state changes payload. Native revision can
    // restart after reopening, so capture before/after for one live authority.
    const auto prior=emit_packet(progressed_resident.world.get(),3);
    assert(admit(3,prior) && origin_dirty.lights);
    const auto prior_revision=decoded.meta.revision;
    assert(dm_world_tap(progressed_resident.world.get(),w,h,429,1046)==2);
    assert(dm_world_tap(progressed_resident.world.get(),w,h,294,587)==3);
    const auto advanced=emit_packet(progressed_resident.world.get(),3);
    assert(admit(3,advanced) && origin_dirty.terrain && origin_dirty.lights);
    assert(decoded.meta.revision!=prior_revision);
    const auto accepted_revision=decoded.meta.revision;
    assert(!admit(2,initial_resident) && origin_gate.origin==3
        && origin_gate.revisions.submitted==accepted_revision);
    auto reverted=emit_packet(first_origin.world.get(),4);
    auto malformed=reverted;
    malformed[demiurge::origin_wire::kPrefix]='X';
    assert(!admit(4,malformed) && origin_gate.origin==3
        && origin_gate.revisions.submitted==accepted_revision);
    assert(admit(4,reverted) && origin_dirty.terrain && origin_dirty.lights);
    assert(decoded.meta.revision==original_revision);
    assert(admit(4,reverted) && !origin_dirty.terrain && !origin_dirty.lights);

    std::cout << "Detached resident bridge: exact independent recapture, corruption rejection, and ownership transfer PASS\n";
}
