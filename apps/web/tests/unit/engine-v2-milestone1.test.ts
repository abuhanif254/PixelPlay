import { describe, it, expect } from 'vitest';
import { gamesManifestRegistry } from '@spielcade/games/registry';
import fs from 'node:fs';
import path from 'node:path';

const REPO_ROOT = path.resolve(__dirname, '../../../..');

describe('Spielcade Engine v2.0 Milestone 1 — GPU Texture Pipeline, Tangent Normals & 60 FPS Recovery', () => {
  it('upgrades Cyber-Canyon Drift manifest to v0.3.x with Milestone 1 changelog', () => {
    const manifest = gamesManifestRegistry['cyber-canyon-drift'];
    expect(manifest).toBeDefined();
    expect(manifest.runtime.wasmVersion).toMatch(/^0\.3\.\d+|^[0-9]+\.[4-9]\.\d+|^[1-9]\.\d+\.\d+$/);
    expect(manifest.editorial.changelog.some((c) => c.version === '0.3.0')).toBe(true);
  });

  it('upgrades PbrVertex to MikkTSpace tangents and adds GPU mipmap texture system', () => {
    const meshSrc = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/spielcade-engine/src/mesh.rs'),
      'utf8'
    );
    expect(meshSrc).toContain('pub tangent: [f32; 4]');
    expect(meshSrc).toContain('pub uv1_ao: [f32; 2]');
    expect(meshSrc).toContain('pub fn compute_tangents');

    const texSrc = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/spielcade-engine/src/texture.rs'),
      'utf8'
    );
    expect(texSrc).toContain('pub fn upload_rgba8_with_mipmaps');
    expect(texSrc).toContain('pub fn create_material_with_fallback');

    const mipWgsl = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/spielcade-engine/src/mipmap.wgsl'),
      'utf8'
    );
    expect(mipWgsl).toContain('fn fs_mipmap_srgb');
    expect(mipWgsl).toContain('fn fs_mipmap_linear');
    expect(mipWgsl).toContain('fn fs_mipmap_normal');
  });

  it('replaces procedural FBM loops with hardware-sampled PBR maps, Early-Z Sky, Quarter-Res Kawase Bloom & FXAA', () => {
    const pbrWgsl = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/spielcade-engine/src/pbr_shader.wgsl'),
      'utf8'
    );
    expect(pbrWgsl).not.toContain('fn fbm2(');
    expect(pbrWgsl).toContain('textureSample(t_albedo');
    expect(pbrWgsl).toContain('textureSample(t_normal');
    expect(pbrWgsl).toContain('textureSample(t_orm');

    const skyWgsl = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/spielcade-engine/src/sky_shader.wgsl'),
      'utf8'
    );
    expect(skyWgsl).toContain('0.99999');
    expect(skyWgsl).not.toContain('sin(h)');

    const postWgsl = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/spielcade-engine/src/post_process.wgsl'),
      'utf8'
    );
    expect(postWgsl).toContain('fn fs_bright_down');
    expect(postWgsl).toContain('fn fs_kawase_down');
    expect(postWgsl).toContain('fn fs_kawase_up');
    expect(postWgsl).toContain('fn fs_tonemap_aces');
    expect(postWgsl).toContain('fn fs_fxaa');
  });

  it('wires off-main-thread Web Worker PBR streaming, adaptive FramePacer scaling, and PBR baker CLI', () => {
    const workerSrc = fs.readFileSync(
      path.join(REPO_ROOT, 'apps/web/public/workers/spielcade-wasm-worker.js'),
      'utf8'
    );
    expect(workerSrc).toContain('streamPbrAssetPack');
    expect(workerSrc).toContain('pbr-manifest.json');
    expect(workerSrc).toContain('createImageBitmap');
    expect(workerSrc).toContain('spielcade_upload_texture');

    const gameSrc = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/cyber-canyon-drift/src/lib.rs'),
      'utf8'
    );
    expect(gameSrc).toContain('pub fn spielcade_upload_texture');
    expect(gameSrc).toContain('take_scale_update');
    expect(gameSrc).toContain('set_render_scale');

    const bakerPath = path.join(REPO_ROOT, 'tools/bake-pbr-pack.mjs');
    expect(fs.existsSync(bakerPath)).toBe(true);
  });
});
