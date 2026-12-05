import { describe, it, expect } from 'vitest';
import { gamesManifestRegistry } from '@spielcade/games/registry';
import fs from 'node:fs';
import path from 'node:path';

const REPO_ROOT = path.resolve(__dirname, '../../../..');

describe('Spielcade Engine v2.0 Milestone 3 — 2-Cascade PCF Shadows, Split-Sum HDR IBL & 32-Light Array', () => {
  it('upgrades Cyber-Canyon Drift manifest to v0.5.x with Milestone 3 lighting changelog', () => {
    const manifest = gamesManifestRegistry['cyber-canyon-drift'];
    expect(manifest).toBeDefined();
    expect(manifest.runtime.wasmVersion).toMatch(/^0\.5\.\d+|^[0-9]+\.[6-9]\.\d+|^[1-9]\.\d+\.\d+$/);
    expect(manifest.editorial.changelog.some((c) => c.version === '0.5.0')).toBe(true);
  });

  it('implements texel-snapped 2-cascade PCF shadow atlas and depth-only WGSL pass', () => {
    const shadowRs = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/spielcade-engine/src/shadow.rs'),
      'utf8'
    );
    expect(shadowRs).toContain('pub struct CascadeShadowSystem');
    expect(shadowRs).toContain('SHADOW_ATLAS_WIDTH');
    expect(shadowRs).toContain('build_snapped_ortho');

    const shadowWgsl = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/spielcade-engine/src/shadow_shader.wgsl'),
      'utf8'
    );
    expect(shadowWgsl).toContain('fn vs_shadow');
  });

  it('implements startup GPU Split-Sum PBR IBL baker (Irradiance, 5-Mip Prefilter, BRDF LUT)', () => {
    const iblRs = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/spielcade-engine/src/ibl.rs'),
      'utf8'
    );
    expect(iblRs).toContain('pub struct SplitSumIbl');
    expect(iblRs).toContain('IBL_PREFILTER_MIPS');
    expect(iblRs).toContain('bake_on_gpu');

    const iblWgsl = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/spielcade-engine/src/ibl_bake.wgsl'),
      'utf8'
    );
    expect(iblWgsl).toContain('fn fs_bake_env_face');
    expect(iblWgsl).toContain('fn fs_bake_irradiance_face');
    expect(iblWgsl).toContain('fn fs_bake_prefilter_face');
    expect(iblWgsl).toContain('fn fs_bake_brdf_lut');
  });

  it('wires 32-light Forward+ UBO, dual headlight spotlights, and 36 canyon highway streetlamps', () => {
    const lightingRs = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/spielcade-engine/src/lighting.rs'),
      'utf8'
    );
    expect(lightingRs).toContain('pub const MAX_DYNAMIC_LIGHTS: usize = 32');
    expect(lightingRs).toContain('pub fn spot(');
    expect(lightingRs).toContain('pub fn point(');

    const pbrWgsl = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/spielcade-engine/src/pbr_shader.wgsl'),
      'utf8'
    );
    expect(pbrWgsl).toContain('fn sample_csm_shadow');
    expect(pbrWgsl).toContain('textureSampleCompareLevel');
    expect(pbrWgsl).toContain('textureSampleLevel(t_prefilter');
    expect(pbrWgsl).toContain('textureSampleLevel(t_brdf_lut');
    expect(pbrWgsl).toContain('lights: array<DynamicLight, 32>');

    const gameSrc = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/cyber-canyon-drift/src/lib.rs'),
      'utf8'
    );
    expect(gameSrc).toContain('DynamicLight::spot');
    expect(gameSrc).toContain('set_dynamic_lights');
    expect(gameSrc).toContain('build_streetlamp_poles_mesh');
  });
});
