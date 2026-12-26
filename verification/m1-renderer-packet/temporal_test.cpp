#include "render_packet.hpp"
#include <algorithm>
#include <array>
#include <cassert>
#include <cstdio>
#include <vector>
using namespace demiurge::wire;
extern "C" {
struct DmWorld;
struct DmWorldPacket { const std::int16_t* terrain; const std::uint8_t* lights;
    std::uint64_t revision; std::int32_t cols, rows; float origin_x, origin_y, pitch; };
DmWorld* dm_world_create();
void dm_world_destroy(DmWorld*);
std::int32_t dm_world_tap(DmWorld*,std::int32_t,std::int32_t,float,float);
std::int32_t dm_world_clock_rate(const DmWorld*);
std::int32_t dm_world_pump(DmWorld*,std::uint64_t);
void dm_world_pause_clock(DmWorld*);
std::int32_t dm_world_snapshot(const DmWorld*,std::uint8_t*,std::int32_t);
std::int32_t dm_world_restore(DmWorld*,const std::uint8_t*,std::int32_t);
std::int32_t dm_world_frame(DmWorld*,std::int32_t,std::int32_t,DmWorldPacket*);
std::int32_t dm_world_toolbar(const DmWorld*,std::int32_t,std::int32_t,float*,std::int32_t*,std::int32_t);
}
constexpr std::uint64_t T=200000000;
int tap(DmWorld* w,float x,float y) {return dm_world_tap(w,588,1174,x,y);}
void set_rate(DmWorld* w,int rate) {
    for(int i=0;i<5 && dm_world_clock_rate(w)!=rate;i++) assert(tap(w,159.f,1117.f)==4);
    assert(dm_world_clock_rate(w)==rate);
}
std::vector<std::uint8_t> save(DmWorld* w) {
    std::vector<std::uint8_t> b(1048576);
    const auto n=dm_world_snapshot(w,b.data(),int(b.size())); assert(n>0);
    b.resize(n); return b;
}
void load(DmWorld* w,const std::vector<std::uint8_t>& b) {
    assert(dm_world_restore(w,b.data(),int(b.size()))==1);
    assert(dm_world_clock_rate(w)==0);
    assert(save(w)==b);
}
void same_packet(DmWorld* a,DmWorld* b,int w,int h,bool allow_restore_pose=false) {
    auto pack=[&](DmWorld* host){
        std::array<float,kMaxQuads*kFloatLanes> q{};
        std::array<std::int32_t,kMaxQuads> flags{};
        const auto n=dm_world_toolbar(host,w,h,q.data(),flags.data(),kMaxQuads);
        assert(n>0);
        DmWorldPacket p{}; assert(dm_world_frame(host,w,h,&p)==1);
        // Dirty cache revision is an independent render ticket, not world identity.
        const Meta m{unsigned(w),unsigned(h),unsigned(p.cols),unsigned(p.rows),unsigned(n),
                     p.origin_x,p.origin_y,p.pitch,1};
        std::vector<std::uint8_t> bytes(kMaxBytes);
        const auto size=encode(m,p.terrain,p.lights,q.data(),flags.data(),bytes.data(),bytes.size());
        assert(size>0);
        Frame readback; assert(decode(bytes.data(),size,readback)); assert(readback.meta.quads==unsigned(n));
        bytes.resize(size); return bytes;
    };
    const auto left=pack(a),right=pack(b);
    assert(left.size()==right.size());
    if (!allow_restore_pose) { assert(left==right); return; }
    const auto fg=kHeaderBytes+u32(left.data()+16)*u32(left.data()+20)*3;
    unsigned pose_bytes=0;
    for(std::size_t i=0;i<left.size();i++) if(left[i]!=right[i]) {
        // Reopen initializes display-only poses to Idle/East; those sprites
        // may retain a different facing until a horizontal movement. No
        // terrain/light/geometry, color, order or descriptor byte may differ.
        assert(i>=fg);
        const auto in_quad=(i-fg)%68;
        const auto record=i-in_quad;
        assert((in_quad>=16 && in_quad<20) || (in_quad>=24 && in_quad<28));
        auto wildlife_id=[&](const std::vector<std::uint8_t>& v) {
            const auto* q=v.data()+record;
            assert(u32(q+64)==1 && f32(q+20)==86.f/420.f && f32(q+28)==110.f/420.f);
            const auto lo=std::min(f32(q+16),f32(q+24));
            const auto hi=std::max(f32(q+16),f32(q+24));
            for(int id=48;id<=58;id++){
                const int x=(id%16)*28+2;
                if(lo==float(x)/448.f && hi==float(x+24)/448.f) return id;
            }
            assert(false && "not an exact wildlife atlas crop");
            return -1;
        };
        const int left_id=wildlife_id(left), right_id=wildlife_id(right);
        const auto species=[](int id){ return id==58 ? 0 : (id-48)/5; }; // slot 58: feeding Grazer
        assert(species(left_id)==species(right_id)); // not a species or art remap
        ++pose_bytes;
    }
    std::printf("After reopen, packet parity except %u bytes of transient authored sprite UV.\n",pose_bytes);
}
int main(){
    auto* seed=dm_world_create(); assert(seed);
    assert(tap(seed,429.f,1053.f)==2); // Step (not Grazer)
    assert(tap(seed,294.f,587.f)==3);
    assert(tap(seed,420.f,1117.f)==2); // Camp
    assert(tap(seed,294.f,587.f)==3);
    assert(tap(seed,429.f,1053.f)==2);
    for(int i=0;i<3;i++) assert(tap(seed,294.f,587.f)==3);
    const auto dry=save(seed);
    assert(tap(seed,249.f,1117.f)==2); // Rain
    assert(tap(seed,294.f,587.f)==3);
    const auto wet=save(seed); assert(dry!=wet);
    dm_world_destroy(seed);

    auto *a=dm_world_create(),*b=dm_world_create(); assert(a && b);
    load(a,wet);load(b,wet);
    assert(dm_world_pump(a,900*T)==0 && dm_world_pump(b,50*T)==0);
    set_rate(a,1);set_rate(b,2);
    assert(dm_world_pump(a,1000*T)==0 && dm_world_pump(b,1000*T)==0);
    int steps_a=0,steps_b=0;
    for(std::uint64_t i=1;i<=12;i++) steps_a+=dm_world_pump(a,(1000+i)*T);
    constexpr std::array<unsigned,8> offsets_ms{17,50,190,214,350,600,953,1200};
    for(auto ms:offsets_ms) steps_b+=dm_world_pump(b,1000*T+1000000ULL*ms);
    assert(steps_a==12 && steps_b==12);
    auto settled=save(a);
    assert(settled!=wet && settled==save(b));
    set_rate(a,0);set_rate(b,0);
    for(auto wh : {std::array<int,2>{288,640},{320,240},{2076,2152}})
        same_packet(a,b,wh[0],wh[1]);

    // Reopen a naturally advanced sandbox paused. Background time must not
    // accrue through paused or suspended transitions, and re-entry is reproducible.
    load(b,settled);
    assert(dm_world_pump(b,10000*T)==0);
    assert(save(b)==settled);
    set_rate(a,1);set_rate(b,1);
    assert(dm_world_pump(a,20000*T)==0 && dm_world_pump(b,20000*T)==0);
    assert(dm_world_pump(a,20000*T+T/2)==0 && dm_world_pump(b,20000*T+T/2)==0);
    dm_world_pause_clock(a);dm_world_pause_clock(b);
    assert(dm_world_pump(a,30000*T)==0 && dm_world_pump(b,30000*T)==0);
    assert(save(a)==settled && save(b)==settled);
    assert(dm_world_pump(a,30000*T+T/2)==0 && dm_world_pump(b,30000*T+T/2)==0);
    assert(dm_world_pump(a,30001*T)==1 && dm_world_pump(b,30001*T)==1);
    assert(save(a)==save(b) && save(a)!=settled);
    same_packet(a,b,588,1174,true);
    dm_world_destroy(a);dm_world_destroy(b);
    std::printf("Native code28: rain changed %zu-byte checkpoint; regular 1x and irregular 2x both advanced 12 real ticks and produced identical checkpoint/3 decoded packets. Reopen/suspend did not leak time; next tick exact; renderer snapshot qualified separately.\n",wet.size());
}
