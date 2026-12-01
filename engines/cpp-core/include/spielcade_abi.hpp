#pragma once
/**
 * Spielcade 2.0 — C++20 Polyglot WASM ABI Header (`spielcade_abi_v1`)
 *
 * Bit-exact parity with Rust (`engines/spielcade-abi`) and TypeScript (`@spielcade/wasm-abi`)
 * so C++20 / Emscripten 3D titles snap into `<WasmGameHost />` identically to Rust `wgpu` titles.
 */

#include <cstdint>
#include <cstdio>
#include <string>

namespace spielcade {

struct InputState {
  uint32_t bits = 0;
  float steer_axis = 0.0f;
  float throttle_axis = 0.0f;
  float pointer_dx = 0.0f;
  float pointer_dy = 0.0f;

  static constexpr uint32_t KEY_UP     = 1u << 0;
  static constexpr uint32_t KEY_DOWN   = 1u << 1;
  static constexpr uint32_t KEY_LEFT   = 1u << 2;
  static constexpr uint32_t KEY_RIGHT  = 1u << 3;
  static constexpr uint32_t KEY_BOOST  = 1u << 4;
  static constexpr uint32_t KEY_DRIFT  = 1u << 5;
  static constexpr uint32_t KEY_ACTION = 1u << 6;
};

struct TelemetrySnapshot {
  uint32_t fps = 60;
  float frame_time_ms = 16.6f;
  uint32_t score = 0;
  float speed_kmh = 0.0f;
  float drift_multiplier = 1.0f;
  uint32_t checkpoints = 0;
  float render_scale = 1.0f;
};

/**
 * Bit-exact deterministic run digest matching `@spielcade/wasm-abi` (TS) and `spielcade-abi` (Rust).
 */
inline std::string compute_deterministic_run_digest(
    const std::string& slug,
    uint64_t run_seed,
    uint64_t score,
    uint64_t duration_ms,
    uint64_t checkpoints) {
  std::string input = slug + "|" + std::to_string(run_seed) + "|" +
                      std::to_string(score) + "|" + std::to_string(duration_ms) + "|" +
                      std::to_string(checkpoints);
  const uint32_t len = static_cast<uint32_t>(input.size());
  uint32_t h1 = 0xdeadbeefu ^ len;
  uint32_t h2 = 0x41c6ce57u ^ len;

  for (unsigned char ch : input) {
    h1 = (h1 ^ static_cast<uint32_t>(ch)) * 2654435761u;
    h2 = (h2 ^ static_cast<uint32_t>(ch)) * 1597334677u;
  }

  h1 = ((h1 ^ (h1 >> 16)) * 2246822507u) ^ ((h2 ^ (h2 >> 13)) * 3266489909u);
  h2 = ((h2 ^ (h2 >> 16)) * 2246822507u) ^ ((h1 ^ (h1 >> 13)) * 3266489909u);

  char buf[32];
  std::snprintf(buf, sizeof(buf), "v1_%08x%08x", h2, h1);
  return std::string(buf);
}

}  // namespace spielcade
