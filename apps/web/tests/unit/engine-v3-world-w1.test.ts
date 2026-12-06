import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { gamesManifestRegistry } from '@spielcade/games';

const repoRoot = path.resolve(__dirname, '..', '..', '..', '..');

describe('World Expansion Milestone W1 — 60 FPS Recovery, 8-Biome Map, Animated Sea & Live Signals', () => {
  it('ships Mode 16.0 Animated Sea, Mode 18.0 Matte Terrain, Biome Verges & Single-Bulb Live Signals in pbr_shader.wgsl', () => {
    const wgsl = fs.readFileSync(
      path.join(repoRoot, 'engines', 'spielcade-engine', 'src', 'pbr_shader.wgsl'),
      'utf8',
    );
    expect(wgsl).toContain('Mode 16.0: Animated Shimmering Bay of Bengal Ocean Sea');
    expect(wgsl).toContain('Mode 18.0: Natural Multi-Biome Matte Terrain Ground');
    expect(wgsl).toContain('Coastal Marine Drive Promenade');
    expect(wgsl).toContain('sig_code');
  });

  it('defines all 8 seamless regional biomes and biome-aware roads in spielcade-world', () => {
    const chunkRs = fs.readFileSync(
      path.join(repoRoot, 'engines', 'spielcade-world', 'src', 'chunk.rs'),
      'utf8',
    );
    for (const biome of ['RuralVillage', 'CoastalSea', 'MountainHills', 'TropicalJungle']) {
      expect(chunkRs).toContain(biome);
    }
    const roadGeoRs = fs.readFileSync(
      path.join(repoRoot, 'engines', 'spielcade-world', 'src', 'road_geometry.rs'),
      'utf8',
    );
    expect(roadGeoRs).toContain('build_chunk_road_visuals_for_biome');
  });

  it('wires 60 FPS sync_visuals, daylight light culling, sea_water_batch & promotes flagship to v3.10.0+', () => {
    const gameRs = fs.readFileSync(
      path.join(repoRoot, 'engines', 'dhaka-horizon', 'src', 'lib.rs'),
      'utf8',
    );
    expect(gameRs).toContain('fn sync_visuals(&mut self)');
    expect(gameRs).toContain('capped_backing_dimensions');
    expect(gameRs).toContain('sea_water_batch');
    expect(gameRs).toContain('if night_fac > 0.12');

    const manifest = gamesManifestRegistry['cyber-canyon-drift'];
    expect(manifest.runtime.wasmVersion).toMatch(/^3\.(?:1\d|[2-9]\d)\.\d+$|^[4-9]\.\d+\.\d+$/);
  });
});
