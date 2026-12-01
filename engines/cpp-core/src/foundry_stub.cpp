#include "spielcade_abi.hpp"

#ifdef __EMSCRIPTEN__
#include <emscripten/bind.h>

static spielcade::InputState g_input{};
static uint64_t g_seed = 1;

void spielcade_resize(int /*width*/, int /*height*/, float /*dpr*/) {}
void spielcade_pause() {}
void spielcade_resume() {}
void spielcade_restart(uint32_t seed) { g_seed = seed; }
void spielcade_destroy() {}

std::string spielcade_compute_digest(
    const std::string& slug,
    uint32_t score,
    uint32_t duration_ms,
    uint32_t checkpoints) {
  return spielcade::compute_deterministic_run_digest(
      slug, g_seed, score, duration_ms, checkpoints);
}

EMSCRIPTEN_BINDINGS(spielcade_abi_v1) {
  emscripten::function("spielcade_resize", &spielcade_resize);
  emscripten::function("spielcade_pause", &spielcade_pause);
  emscripten::function("spielcade_resume", &spielcade_resume);
  emscripten::function("spielcade_restart", &spielcade_restart);
  emscripten::function("spielcade_destroy", &spielcade_destroy);
  emscripten::function("spielcade_compute_digest", &spielcade_compute_digest);
}
#endif
