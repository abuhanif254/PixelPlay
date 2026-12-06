import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { gamesManifestRegistry } from '@spielcade/games';

const repoRoot = path.resolve(__dirname, '..', '..', '..', '..');

describe('World Expansion Milestone W3 — High-Detail Anti-Repetition Architecture Pack', () => {
  it('ships Blender 5.3 build_dhaka_world_buildings.py, dhaka_world_buildings.glb & 1024px PBR atlas', () => {
    expect(
      fs.existsSync(path.join(repoRoot, 'tools', 'blender', 'build_dhaka_world_buildings.py')),
    ).toBe(true);
    const glbPath = path.join(
      repoRoot,
      'assets-raw',
      'dhaka-horizon',
      'models',
      'dhaka_world_buildings.glb',
    );
    expect(fs.existsSync(glbPath)).toBe(true);
    expect(fs.statSync(glbPath).size).toBeGreaterThan(80_000);

    for (const slot of ['albedo', 'orm', 'emissive']) {
      expect(
        fs.existsSync(
          path.join(
            repoRoot,
            'assets-raw',
            'dhaka-horizon',
            'textures',
            `dhaka_world_buildings_${slot}.png`,
          ),
        ),
      ).toBe(true);
    }
  });

  it('wires all 8 world building nodes, PBR atlas, packer staging & promotes flagship to v3.12.0+', () => {
    const gameRs = fs.readFileSync(
      path.join(repoRoot, 'engines', 'dhaka-horizon', 'src', 'lib.rs'),
      'utf8',
    );
    for (const node of [
      'Town_Glass_Skyscraper',
      'Town_Terrace_Midrise',
      'Market_Haat_Arcade',
      'Heritage_Mosque_Landmark',
      'Village_Tin_Bari',
      'Village_Bamboo_Cottage',
      'Field_Farmhouse_Barn',
      'Beach_Resort_Cabana',
    ]) {
      expect(gameRs).toContain(`"${node}"`);
    }
    expect(gameRs).toContain('"dhaka_world_buildings"');

    const packer = fs.readFileSync(path.join(repoRoot, 'tools', 'pack-dhaka-assets.mjs'), 'utf8');
    expect(packer).toContain('dhaka_world_buildings.glb');

    const manifest = gamesManifestRegistry['cyber-canyon-drift'];
    expect(manifest.runtime.wasmVersion).toMatch(/^3\.(?:1[2-9]|[2-9]\d)\.\d+$|^[4-9]\.\d+\.\d+$/);
  });
});
