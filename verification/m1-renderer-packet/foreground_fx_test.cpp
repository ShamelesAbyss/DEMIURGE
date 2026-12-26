#include "render_packet.hpp"
#include "eidolith_lumen_budget.hpp"

#include <algorithm>
#include <array>
#include <cassert>
#include <cstdio>
#include <vector>

using namespace demiurge::wire;
using namespace eidolith::lumen;
static_assert(kParticleForeground == kQuadFlagParticle);
static_assert(foregroundShaderFlags(1u) == 1u);
static_assert(foregroundShaderFlags(kQuadFlagCritical | kQuadFlagParticle) == kQuadFlagParticle);
static_assert(foregroundShaderFlags(4u | kQuadFlagParticle | kQuadFlagCritical) == 4u);
static_assert(foregroundShaderFlags(1u | 0x80000000u | (1u<<9)) == 1u);

int main() {
    const Meta m{256,256,1,1,3,0.f,0.f,8.f,2};
    const std::int16_t terrain=1;
    const std::uint8_t light=15;
    std::array<float,16*3> quads{};
    for (unsigned i=0; i<3; ++i) {
        // 16 float lanes with distinct positions and reversed U on the atlas quad.
        float* q=&quads[i*16]; q[0]=float(i+1); q[1]=float(i+2);
        q[2]=q[0]+4; q[3]=q[1]+6;
        q[4]=i==1 ? 1.f : 0.f; q[6]=i==1 ? 0.f : 1.f; q[7]=1.f;
        q[8]=q[9]=q[10]=q[11]=1.f;
    }
    std::array<std::int32_t,3> flags{0,1,kParticleForeground};
    std::array<std::uint8_t,kMaxBytes> packet{};
    auto used=encode(m,&terrain,&light,quads.data(),flags.data(),packet.data(),packet.size());
    assert(used==byte_count(m));
    Frame decoded{};
    assert(decode(packet.data(),used,decoded));
    assert(std::equal(flags.begin(),flags.end(),decoded.flags.begin()));
    assert(std::equal(quads.begin(),quads.end(),decoded.foreground.begin()));
    for (unsigned i=0; i<3; ++i)
        assert(foregroundShaderFlags(static_cast<uint32_t>(decoded.flags[i])) == static_cast<uint32_t>(flags[i]));

    auto* word=packet.data()+kHeaderBytes+3+2*68+64;
    const uint32_t denied[]={2,3,4,kQuadFlagParticle|1u,kQuadFlagCritical,kQuadFlagCritical|kQuadFlagParticle,
                     1u<<9,1u<<10,1u<<11,1u<<13,0xffffffffu};
    for (uint32_t flag : denied) {
        put32(word,flag);
        assert(!decode(packet.data(),used,decoded) && !decoded.meta.revision);
        std::memcpy(&flags[2],&flag,sizeof(flag));
        assert(!encode(m,&terrain,&light,quads.data(),flags.data(),packet.data(),packet.size()));
    }
    put32(word,kQuadFlagParticle);
    assert(decode(packet.data(),used,decoded));
    put32(packet.data()+kHeaderBytes+3+2*68,0x7fc00000u);
    assert(!decode(packet.data(),used,decoded) && !decoded.meta.revision);

    std::vector<uint32_t> ingress(kMaxCosmeticOverlayQuads+3,kQuadFlagParticle);
    ingress[kMaxCosmeticOverlayQuads+1]=kQuadFlagCritical|kQuadFlagParticle;
    ingress[kMaxCosmeticOverlayQuads+2]=kQuadFlagCritical|1u|(1u<<11)|(1u<<30);
    std::vector<uint32_t> ids(ingress.size());
    for (size_t i=0;i<ids.size();++i)ids[i]=i;
    std::vector<uint32_t> normalized;
    auto st=applyOverlayBudget(ids.data(),ingress.data(),static_cast<uint32_t>(ids.size()),
        [&](uint32_t i,uint32_t flag) {
            assert(i==normalized.size()+(normalized.size()>=kMaxCosmeticOverlayQuads ? 1 : 0));
            normalized.push_back(flag);
        });
    assert(st.cosmetic_accepted==kMaxCosmeticOverlayQuads && st.cosmetic_dropped==1);
    assert(st.critical_accepted==2 && st.critical_dropped==0);
    assert(normalized.size()==kMaxCosmeticOverlayQuads+2);
    assert(std::all_of(normalized.begin(),normalized.end()-1,[](uint32_t flag) { return flag==kQuadFlagParticle; }));
    assert(normalized.back()==1u);
    std::puts("DMR1 foreground particle admission + renderer normalization; malformed flags/float rejected; HUD priority unchanged.");
}
