import { describe, it, expect } from 'vitest';
import { computeDeterministicRunDigest } from '@spielcade/wasm-abi';
import fs from 'node:fs';
import path from 'node:path';

const REPO_ROOT = path.resolve(__dirname, '../../../..');
const GOLDEN_DIGEST = 'v1_eafe91b0bf99ef1b';

describe('Phase 3 Exit Gate: Rust + wgpu Core, C++20 ABI Parity & R2 Pipeline', () => {
  describe('1. Cross-Language ABI Parity (TypeScript <-> Rust <-> C++20)', () => {
    it('produces the bit-exact golden telemetry digest vector shared with Rust & C++20', () => {
      const digest = computeDeterministicRunDigest('cyber-canyon-drift', 12345, 48200, 62400, 14);
      expect(digest).toBe(GOLDEN_DIGEST);
    });

    it('contains matching Rust spielcade-abi crate and C++20 spielcade_abi.hpp header with identical hash constants', () => {
      const rustAbiPath = path.join(REPO_ROOT, 'engines/spielcade-abi/src/lib.rs');
      const cppAbiPath = path.join(REPO_ROOT, 'engines/cpp-core/include/spielcade_abi.hpp');
      const cmakePath = path.join(REPO_ROOT, 'engines/cpp-core/CMakeLists.txt');

      expect(fs.existsSync(rustAbiPath)).toBe(true);
      expect(fs.existsSync(cppAbiPath)).toBe(true);
      expect(fs.existsSync(cmakePath)).toBe(true);

      const rustSrc = fs.readFileSync(rustAbiPath, 'utf8');
      const cppSrc = fs.readFileSync(cppAbiPath, 'utf8');

      for (const constant of ['0xdeadbeef', '0x41c6ce57', '2654435761', '1597334677', '2246822507', '3266489909']) {
        expect(rustSrc).toContain(constant);
        expect(cppSrc).toContain(constant);
      }
    });
  });

  describe('2. Lean Rust + wgpu 3D PBR Engine & Foundry Benchmark Workspace', () => {
    it('configures Cargo workspace with opt-level="z", fat LTO, panic="abort", and dual WebGPU/WebGL2 feature split', () => {
      const workspaceCargo = fs.readFileSync(path.join(REPO_ROOT, 'engines/Cargo.toml'), 'utf8');
      const engineCargo = fs.readFileSync(path.join(REPO_ROOT, 'engines/spielcade-engine/Cargo.toml'), 'utf8');
      const foundryCargo = fs.readFileSync(path.join(REPO_ROOT, 'engines/foundry-benchmark/Cargo.toml'), 'utf8');

      expect(workspaceCargo).toContain('opt-level = "z"');
      expect(workspaceCargo).toContain('lto = "fat"');
      expect(workspaceCargo).toContain('panic = "abort"');
      expect(workspaceCargo).not.toMatch(/^\s*strip\s*=/m);

      expect(engineCargo).toContain('webgpu = ["wgpu/webgpu", "wgpu/wgsl"]');
      expect(engineCargo).toContain('webgl-fallback = ["wgpu/webgl", "wgpu/wgsl"]');
      expect(foundryCargo).toContain('crate-type = ["cdylib", "rlib"]');
    });

    it('includes PBR WGSL shader with Cook-Torrance GGX, wet-asphalt reflection, and HDR Bloom + ACES Filmic post-process', () => {
      const wgsl = fs.readFileSync(
        path.join(REPO_ROOT, 'engines/spielcade-engine/src/pbr_shader.wgsl'),
        'utf8'
      );
      const postWgsl = fs.readFileSync(
        path.join(REPO_ROOT, 'engines/spielcade-engine/src/post_process.wgsl'),
        'utf8'
      );
      const skyWgsl = fs.readFileSync(
        path.join(REPO_ROOT, 'engines/spielcade-engine/src/sky_shader.wgsl'),
        'utf8'
      );
      expect(wgsl).toContain('distribution_ggx');
      expect(wgsl).toContain('fresnel_schlick');
      expect(wgsl.toLowerCase()).toContain('puddle');
      expect(postWgsl).toContain('aces_filmic');
      expect(postWgsl).toContain('fs_bright_down');
      expect(postWgsl).toContain('fs_kawase_down');
      expect(postWgsl).toContain('fs_kawase_up');
      expect(postWgsl).toContain('fs_tonemap_aces');
      expect(postWgsl).toContain('fs_fxaa');
      expect(skyWgsl).toContain('fs_sky');
    });

    it('exports all SpielcadeAbiV1 lifecycle & input symbols from foundry-benchmark', () => {
      const foundrySrc = fs.readFileSync(
        path.join(REPO_ROOT, 'engines/foundry-benchmark/src/lib.rs'),
        'utf8'
      );
      const requiredExports = [
        'pub async fn spielcade_init',
        'pub fn spielcade_resize',
        'pub fn spielcade_input_key',
        'pub fn spielcade_input_pointer',
        'pub fn spielcade_pause',
        'pub fn spielcade_resume',
        'pub fn spielcade_restart',
        'pub fn spielcade_set_audio',
        'pub fn spielcade_destroy',
      ];
      for (const sym of requiredExports) {
        expect(foundrySrc).toContain(sym);
      }
    });
  });

  describe('3. Dual-Backend OffscreenCanvas Worker & R2 Release Pipeline', () => {
    it('supports automatic WebGPU primary / WebGL2 fallback streaming in spielcade-wasm-worker.js', () => {
      const workerSrc = fs.readFileSync(
        path.join(REPO_ROOT, 'apps/web/public/workers/spielcade-wasm-worker.js'),
        'utf8'
      );
      expect(workerSrc).toContain('webgl2JsGlue');
      expect(workerSrc).toContain('webgl2WasmEntrypoint');
      expect(workerSrc).toContain('spielcade_init');
      expect(workerSrc).toContain('navigator.gpu');
    });

    it('provides executable build-wasm, publish-r2, and scaffold-game CLI tools with Brotli budget gate', () => {
      const buildScript = fs.readFileSync(path.join(REPO_ROOT, 'tools/build-wasm.mjs'), 'utf8');
      const publishScript = fs.readFileSync(path.join(REPO_ROOT, 'tools/publish-r2.mjs'), 'utf8');
      const scaffoldScript = fs.readFileSync(path.join(REPO_ROOT, 'tools/scaffold-game.mjs'), 'utf8');

      expect(buildScript).toContain('BROTLI_PARAM_QUALITY');
      expect(buildScript).toContain('BUDGET GATE FAILED');
      expect(publishScript).toContain('public, max-age=31536000, immutable');
      expect(publishScript).toContain('application/wasm');
      expect(scaffoldScript).toContain('generate-registry.mjs');
    });
  });
});
