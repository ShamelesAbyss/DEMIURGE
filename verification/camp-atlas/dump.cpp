#include <array>
#include <cstdint>
#include <cstdio>
extern "C" std::int32_t dm_make_world_atlas(std::uint8_t*,std::int32_t);
int main() {
  std::array<std::uint8_t,448*420*4> pixels{};
  if (dm_make_world_atlas(pixels.data(),pixels.size()) != 1) return 1;
  return std::fwrite(pixels.data(),1,pixels.size(),stdout) != pixels.size();
}
