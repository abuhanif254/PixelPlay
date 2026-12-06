import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { gamesManifestRegistry } from '@spielcade/games';

const repoRoot = path.resolve(__dirname, '..', '..', '..', '..');

describe('World Expansion Milestone W5 — Living Random People & Biome Crowds', () => {
  it('ships Blender 5.3 build_dhaka_citizens.py, dhaka_citizens.glb & 1024px citizen PBR atlas', () => {
    expect(
      fs.existsSync(path.join(repoRoot, 'tools', 'blender', 'build_dhaka_citizens.py')),
    ).toBe(true);
    const glbPath = path.join(
      repoRoot,
      'assets-raw',
      'dhaka-horizon',
      'models',
      'dhaka_citizens.glb',
    );
    expect(fs.existsSync(glbPath)).toBe(true);
    const bytes = fs.statSync(glbPath).size;
    expect(bytes).toBeGreaterThan(100_000);
    expect(bytes).toBeLessThanOrEqual(950 * 1024);

    for (const slot of ['albedo', 'orm', 'emissive']) {
      expect(
        fs.existsSync(
          path.join(
            repoRoot,
            'assets-raw',
            'dhaka-horizon',
            'textures',
            `dhaka_citizens_${slot}.png`,
          ),
        ),
      ).toBe(true);
    }
  });

  it('implements Mode 17.0 GPU citizen walk/tint shader, 168-citizen CrowdManager & promotes flagship to v3.14.0+', () => {
    const wgsl = fs.readFileSync(
      path.join(repoRoot, 'engines', 'spielcade-engine', 'src', 'pbr_shader.wgsl'),
      'utf8',
    );
    expect(wgsl).toContain('mode > 16.5 && mode < 17.5');
    expect(wgsl).toContain('arm_walk_z');
    expect(wgsl).toContain('leg_swing');

    const crowdRs = fs.readFileSync(
      path.join(repoRoot, 'engines', 'spielcade-world', 'src', 'crowd.rs'),
      'utf8',
    );
    expect(crowdRs).toContain('pub const TARGET_CROWD_COUNT: usize = 168;');
    expect(crowdRs).toContain('dhaka_citizen_garment_palette');
    expect(crowdRs).toContain('BeachShoreStroll');
    expect(crowdRs).toContain('CITIZEN_CAR_AVOID_RADIUS_M');

    const gameRs = fs.readFileSync(
      path.join(repoRoot, 'engines', 'dhaka-horizon', 'src', 'lib.rs'),
      'utf8',
    );
    for (const node of [
      'Citizen_Urban_Walker',
      'Citizen_Traditional_Local',
      'Citizen_Market_Vendor',
      'Citizen_Field_Youth',
    ]) {
      expect(gameRs).toContain(`"${node}"`);
    }
    expect(gameRs).toContain('"dhaka_citizens"');
    expect(gameRs).toContain('upload_live_crowd_batches');

    const packer = fs.readFileSync(path.join(repoRoot, 'tools', 'pack-dhaka-assets.mjs'), 'utf8');
    expect(packer).toContain('dhaka_citizens.glb');

    const manifest = gamesManifestRegistry['cyber-canyon-drift'];
    expect(manifest.runtime.wasmVersion).toMatch(/^3\.(?:1[4-9]|[2-9]\d)\.\d+$|^[4-9]\.\d+\.\d+$/);
  });
});
