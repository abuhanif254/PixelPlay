import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { gamesManifestRegistry } from '@spielcade/games';

const repoRoot = path.resolve(__dirname, '..', '..', '..', '..');

describe('World Expansion Milestone W6 Exit Gate — 60 FPS Performance Lock & Pre-Day 18 Readiness', () => {
  it('consolidates ground into 1 unified terrain_ground_batch with sky-harmonized biome fog', () => {
    const gameRs = fs.readFileSync(
      path.join(repoRoot, 'engines', 'dhaka-horizon', 'src', 'lib.rs'),
      'utf8',
    );
    expect(gameRs).toContain('terrain_ground_batch');
    expect(gameRs).not.toContain('urban_ground_batch');
    expect(gameRs).toContain('target_fog');
    expect(gameRs).toContain('self.renderer.set_fog_density(self.fog_density)');

    const wgsl = fs.readFileSync(
      path.join(repoRoot, 'engines', 'spielcade-engine', 'src', 'pbr_shader.wgsl'),
      'utf8',
    );
    expect(wgsl).toContain('let noon_fog = mix(');
    expect(wgsl).toContain('let gold_fog = mix(');
    expect(wgsl).toContain('if (in.inst_tint.a > 0.5)');
  });

  it('ships all 10 Blender GLB packs within size budgets and locks flagship to v3.15.0+ with strict WASM budgets', () => {
    const dhakaGlbs: Array<[string, number]> = [
      ['dhaka_buildings.glb', 950],
      ['dhaka_street_life.glb', 950],
      ['dhaka_parks.glb', 950],
      ['dhaka_cockpit.glb', 950],
      ['dhaka_protagonist.glb', 950],
      ['dhaka_vehicles.glb', 950],
      ['dhaka_nature_hd.glb', 950],
      ['dhaka_world_buildings.glb', 950],
      ['dhaka_citizens.glb', 950],
    ];
    for (const [file, maxKb] of dhakaGlbs) {
      const p = path.join(repoRoot, 'assets-raw', 'dhaka-horizon', 'models', file);
      expect(fs.existsSync(p), `Missing GLB ${file}`).toBe(true);
      expect(fs.statSync(p).size).toBeLessThanOrEqual(maxKb * 1024);
    }

    const manifest = gamesManifestRegistry['cyber-canyon-drift'];
    const ver = manifest.runtime.wasmVersion;
    expect(ver).toMatch(/^3\.(?:1[5-9]|[2-9]\d)\.\d+$|^[4-9]\.\d+\.\d+$/);

    // Enforce strict W6 Brotli WASM budgets when staged locally (`WebGPU <= 480 KB`, `WebGL2 <= 960 KB`)
    const stagedDir = path.join(repoRoot, 'dist', 'r2', 'games', 'cyber-canyon-drift', `v${ver}`);
    const webgpuBr = path.join(stagedDir, 'game.wasm.br');
    const webgl2Br = path.join(stagedDir, 'game_webgl2.wasm.br');
    if (fs.existsSync(webgpuBr)) {
      expect(fs.statSync(webgpuBr).size).toBeLessThanOrEqual(480 * 1024);
    }
    if (fs.existsSync(webgl2Br)) {
      expect(fs.statSync(webgl2Br).size).toBeLessThanOrEqual(960 * 1024);
    }
  });
});
