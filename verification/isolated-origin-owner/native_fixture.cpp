#include "../../android/native/render_packet.hpp"
#include <cassert>
#include <filesystem>
#include <fstream>
#include <memory>
#include <vector>
extern "C" {
struct DmWorld;
struct DmWorldPacket {
    const std::int16_t* terrain;
    const std::uint8_t* lights;
    std::uint64_t revision;
    std::int32_t cols, rows;
    float origin_x, origin_y, pitch;
};
DmWorld* dm_world_create();
void dm_world_destroy(DmWorld*);
std::int32_t dm_seed_world_checkpoint(std::uint64_t,std::uint8_t*,std::int32_t);
std::int32_t dm_world_restore(DmWorld*,const std::uint8_t*,std::int32_t);
std::int32_t dm_world_frame(DmWorld*,std::int32_t,std::int32_t,DmWorldPacket*);
}
int main(int argc,char** argv) {
    assert(argc==2);
    using namespace demiurge::wire;
    const auto emit=[&](std::uint64_t seed,const char* name) {
        std::unique_ptr<DmWorld,decltype(&dm_world_destroy)> world(dm_world_create(),dm_world_destroy);
        assert(world);
        std::uint8_t save[32]{};
        assert(dm_seed_world_checkpoint(seed,save,sizeof(save))==sizeof(save));
        assert(dm_world_restore(world.get(),save,sizeof(save))==1);
        DmWorldPacket p{};
        assert(dm_world_frame(world.get(),588,1174,&p)==1);
        const Meta meta{588,1174,static_cast<unsigned>(p.cols),static_cast<unsigned>(p.rows),0,
                        p.origin_x,p.origin_y,p.pitch,p.revision};
        std::vector<std::uint8_t> packet(kMaxBytes);
        const auto size=encode(meta,p.terrain,p.lights,nullptr,nullptr,packet.data(),packet.size());
        assert(size>0);
        Frame decoded{};
        assert(decode(packet.data(),size,decoded) && decoded.meta.revision==p.revision);
        std::ofstream file(std::filesystem::path(argv[1])/name,std::ios::binary);
        file.write(reinterpret_cast<const char*>(packet.data()),size);
        file.close();
        assert(file);
    };
    emit(4507,"ordinary.dmr");
    emit(4507,"same-packet.dmr");
    emit(887,"changed-world.dmr");
}
