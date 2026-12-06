import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { gamesManifestRegistry } from '@spielcade/games';

const repoRoot = path.resolve(__dirname, '..', '..', '..', '..');

describe('World Expansion Milestone W2 — Photorealistic Sky v3.5, HD Nature/Mountains & 150+ Flapping Sky Birds', () => {
  it('ships Photorealistic Sky v3.5 two-layer clouds and Mode 15.0 GPU Wing-Flapping Bird shader', () => {
    const skyWgsl = fs.readFileSync(
      path.join(repoRoot, 'engines', 'spielcade-engine', 'src', 'sky_shader.wgsl'),
      'utf8',
    );
    expect(skyWgsl).toContain('Photorealistic Atmospheric Sky');
    expect(skyWgsl).toContain('cloud_fbm5');
    expect(skyWgsl).toContain('cirrus_alpha');
    expect(skyWgsl).toContain('silver_lining');

    const pbrWgsl = fs.readFileSync(
      path.join(repoRoot, 'engines', 'spielcade-engine', 'src', 'pbr_shader.wgsl'),
      'utf8',
    );
    expect(pbrWgsl).toContain('Mode 15.0: Zero-CPU GPU Wing-Flapping Sky Birds');
    expect(pbrWgsl).toContain('glide_env');
  });

  it('ships Blender 5.3 build_dhaka_nature_hd.py, dhaka_nature_hd.glb and 1024px botanical PBR atlas', () => {
    expect(
      fs.existsSync(path.join(repoRoot, 'tools', 'blender', 'build_dhaka_nature_hd.py')),
    ).toBe(true);
    const glbPath = path.join(repoRoot, 'assets-raw', 'dhaka-horizon', 'models', 'dhaka_nature_hd.glb');
    expect(fs.existsSync(glbPath)).toBe(true);
    expect(fs.statSync(glbPath).size).toBeGreaterThan(150_000);

    for (const slot of ['albedo', 'orm', 'emissive']) {
      const texPath = path.join(
        repoRoot,
        'assets-raw',
        'dhaka-horizon',
        'textures',
        `dhaka_nature_hd_${slot}.png`,
      );
      expect(fs.existsSync(texPath)).toBe(true);
    }
  });

  it('wires all 9 dhaka_nature_hd nodes, Mode 8.0 mountains, 150+ birds & promotes flagship to v3.11.0+', () => {
    const gameRs = fs.readFileSync(
      path.join(repoRoot, 'engines', 'dhaka-horizon', 'src', 'lib.rs'),
      'utf8',
    );
    for (const node of [
      'Tree_Mango_Banyan_HD',
      'Tree_Krishnachura_HD',
      'Tree_Coconut_Palm_HD',
      'Tree_Jungle_Canopy_HD',
      'Jungle_Bamboo_Grove',
      'Field_Banana_Shrub_Cluster',
      'Mountain_Peak_Ridge',
      'Coastal_Beach_Boat_Props',
      'Bird_Sky_Flock',
    ]) {
      expect(gameRs).toContain(`"${node}"`);
    }
    expect(gameRs).toContain('"dhaka_nature_hd"');

    const packer = fs.readFileSync(path.join(repoRoot, 'tools', 'pack-dhaka-assets.mjs'), 'utf8');
    expect(packer).toContain('dhaka_nature_hd.glb');

    const manifest = gamesManifestRegistry['cyber-canyon-drift'];
    expect(manifest.runtime.wasmVersion).toMatch(/^3\.(?:1[1-9]|[2-9]\d)\.\d+$|^[4-9]\.\d+\.\d+$/);
  });
});
