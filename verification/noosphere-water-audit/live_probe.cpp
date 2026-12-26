#include <array>
#include <cassert>
#include <cstdint>
#include <fstream>
#include <iostream>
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
#ifdef AUDIT
int dm_world_last_water_audit(const DmWorld*,std::int64_t*,std::size_t);
#endif
}
int tap(DmWorld* w,float x,float y) { return dm_world_tap(w,588,1174,x,y); }
auto capture(DmWorld* w) {
    std::vector<std::uint8_t> bytes(98116);
    auto n=dm_world_snapshot(w,bytes.data(),int(bytes.size()));
    assert(n>=32); bytes.resize(n); return bytes;
}
void write(const char* path,const char* name,const std::vector<std::uint8_t>& b) {
    std::ofstream f(std::string(path)+"/"+name,std::ios::binary);
    f.write(reinterpret_cast<const char*>(b.data()),b.size()); assert(f.good());
}
int main(int argc,char** argv) {
    assert(argc==2);
    auto* w=dm_world_create(); assert(w);
    auto plain=capture(w); assert(plain[3]=='1'); write(argv[1],"start.dme",plain);
#ifdef AUDIT
    std::array<std::int64_t,8> row{};
    row.fill(-17);
    assert(dm_world_last_water_audit(w,row.data(),7)==-1 && row[0]==-17);
    assert(dm_world_last_water_audit(w,row.data(),row.size())==0 && row[0]==-17);
#endif
    assert(tap(w,429.f,1053.f)==2); // Step
    assert(tap(w,294.f,587.f)==3);
    auto lab=capture(w); assert(lab[3]=='2'); write(argv[1],"lab.dme",lab);
#ifdef AUDIT
    assert(dm_world_last_water_audit(w,row.data(),row.size())==8 && row[0]==1 && row[6]==row[7]);
    assert(capture(w)==lab);
#endif
    assert(tap(w,420.f,1117.f)==2); // Camp
    assert(tap(w,294.f,587.f)==3);
    assert(tap(w,249.f,1117.f)==2); // Rain between ticks
    assert(tap(w,294.f,587.f)==3);
    assert(dm_world_select_clock_rate(w,5)==5);
    assert(dm_world_pump(w,100000000)==0);
    assert(dm_world_pump(w,140000000)==1);
    auto wet=capture(w); assert(wet[3]=='3'); write(argv[1],"rain_pump.dme",wet);
#ifdef AUDIT
    assert(dm_world_last_water_audit(w,row.data(),row.size())==8 && row[0]==2 && row[6]==row[7]);
    assert(row[1]>0 && row[2]==0 && row[3]==0); // Real player Rain is already in water-before.
    assert(capture(w)==wet);
    std::cout << "native clock tick " << row[0] << " water-before " << row[1]
              << " expected " << row[6] << " observed " << row[7] << '\n';
#endif
    assert(dm_world_restore(w,wet.data(),int(wet.size()))==1);
    assert(capture(w)==wet);
#ifdef AUDIT
    row.fill(-17);
    assert(dm_world_last_water_audit(w,row.data(),row.size())==0 && row[0]==-17);
#endif
    assert(tap(w,429.f,1053.f)==2 && tap(w,294.f,587.f)==3);
    auto resumed=capture(w); assert(resumed!=wet); write(argv[1],"resumed.dme",resumed);
#ifdef AUDIT
    assert(dm_world_last_water_audit(w,row.data(),row.size())==8 && row[0]==3 && row[6]==row[7]);
#endif
    assert(dm_world_restore(w,plain.data(),int(plain.size()))==1);
    assert(capture(w)==plain); write(argv[1],"switched.dme",plain);
#ifdef AUDIT
    assert(dm_world_last_water_audit(w,row.data(),row.size())==0);
#endif
    dm_world_destroy(w);
}
