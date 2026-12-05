import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';

const repoRoot = path.resolve(process.cwd(), '..', '..');

describe('Spielcade Engine v2.0 Milestone 4 — glTF 2.0 Scene Graph, GPU Instancing & Authored 3D World', () => {
  it('provides reusable spielcade-scene crate with glTF 2.0 importer, SceneGraph & frustum culling', () => {
    const cargoWorkspace = fs.readFileSync(path.join(repoRoot, 'engines', 'Cargo.toml'), 'utf8');
    expect(cargoWorkspace).toContain('"spielcade-scene"');

    const gltfSrc = fs.readFileSync(
      path.join(repoRoot, 'engines', 'spielcade-scene', 'src', 'gltf.rs'),
      'utf8'
    );
    expect(gltfSrc).toContain('pub fn load_glb_scene(');
    expect(gltfSrc).toContain('_COL');
    expect(gltfSrc).toContain('pub struct GlbScene');

    const graphSrc = fs.readFileSync(
      path.join(repoRoot, 'engines', 'spielcade-scene', 'src', 'graph.rs'),
      'utf8'
    );
    expect(graphSrc).toContain('pub struct SceneGraph');
    expect(graphSrc).toContain('pub fn propagate_transforms(');

    const aabbSrc = fs.readFileSync(
      path.join(repoRoot, 'engines', 'spielcade-scene', 'src', 'aabb.rs'),
      'utf8'
    );
    expect(aabbSrc).toContain('pub struct Frustum');
    expect(aabbSrc).toContain('pub fn intersects_aabb(');
  });

  it('implements GPU hardware instancing (PBR + CSM shadows) and per-frame frustum culling in spielcade-engine', () => {
    const pbrWgsl = fs.readFileSync(
      path.join(repoRoot, 'engines', 'spielcade-engine', 'src', 'pbr_shader.wgsl'),
      'utf8'
    );
    expect(pbrWgsl).toContain('fn vs_instanced(');
    expect(pbrWgsl).toContain('struct InstanceInput');

    const shadowWgsl = fs.readFileSync(
      path.join(repoRoot, 'engines', 'spielcade-engine', 'src', 'shadow_shader.wgsl'),
      'utf8'
    );
    expect(shadowWgsl).toContain('fn vs_shadow_instanced(');

    const rendererSrc = fs.readFileSync(
      path.join(repoRoot, 'engines', 'spielcade-engine', 'src', 'renderer.rs'),
      'utf8'
    );
    expect(rendererSrc).toContain('pub fn add_instanced_batch(');
    expect(rendererSrc).toContain('pub fn update_instanced_batch(');
    expect(rendererSrc).toContain('pub fn replace_mesh(');
    expect(rendererSrc).toContain('Frustum::from_view_proj(');
    expect(rendererSrc).toContain('pub fn last_culled_objects(');
  });

  it('bakes valid binary glTF 2.0 (.glb) packs and stages scene-manifest.json within the 6 MB budget', () => {
    const bakerSrc = fs.readFileSync(path.join(repoRoot, 'tools', 'bake-glb-pack.mjs'), 'utf8');
    expect(bakerSrc).toContain('0x46546c67');
    expect(bakerSrc).toContain('Active_Wing');
    expect(bakerSrc).toContain('Tunnel_Arch');
    expect(bakerSrc).toContain('Bridge_Pylon');
    expect(bakerSrc).toContain('Chevron_Sign');
    expect(bakerSrc).toContain('Chassis_COL');

    const assetsDir = path.join(
      repoRoot,
      'dist',
      'r2',
      'games',
      'cyber-canyon-drift',
      'v0.6.0',
      'assets'
    );
    const sceneManifestPath = path.join(assetsDir, 'scene-manifest.json');
    if (fs.existsSync(sceneManifestPath)) {
      const sceneManifest = JSON.parse(fs.readFileSync(sceneManifestPath, 'utf8'));
      expect(sceneManifest.version).toBe('0.6.0');
      expect(sceneManifest.scenes.map((s: { name: string }) => s.name)).toEqual([
        'vx09_hypercar',
        'canyon_props',
      ]);

      for (const scene of sceneManifest.scenes) {
        const glbPath = path.join(assetsDir, scene.file);
        expect(fs.existsSync(glbPath)).toBe(true);
        const buf = fs.readFileSync(glbPath);
        expect(buf.readUInt32LE(0)).toBe(0x46546c67); // "glTF"
        expect(buf.readUInt32LE(4)).toBe(2); // glTF v2
        expect(buf.readUInt32LE(8)).toBe(buf.length);
      }

      let totalBytes = 0;
      for (const file of fs.readdirSync(assetsDir)) {
        const st = fs.statSync(path.join(assetsDir, file));
        if (st.isFile()) totalBytes += st.size;
      }
      expect(totalBytes).toBeLessThanOrEqual(6 * 1024 * 1024);
    }
  });

  it('streams .glb scenes off-main-thread in the worker and articulates VX-09 & 16-chunk canyon world', () => {
    const workerSrc = fs.readFileSync(
      path.join(repoRoot, 'apps', 'web', 'public', 'workers', 'spielcade-wasm-worker.js'),
      'utf8'
    );
    expect(workerSrc).toContain('async function streamGlbScenePack(');
    expect(workerSrc).toContain('spielcade_load_glb');
    expect(workerSrc).toContain('scene-manifest.json');

    const trackSrc = fs.readFileSync(
      path.join(repoRoot, 'engines', 'cyber-canyon-drift', 'src', 'track.rs'),
      'utf8'
    );
    expect(trackSrc).toContain('pub const TRACK_CHUNKS: usize = 16');
    expect(trackSrc).toContain('pub fn build_road_chunks(');
    expect(trackSrc).toContain('pub fn build_canyon_walls_chunks(');
    expect(trackSrc).toContain('pub fn tunnel_arch_instances(');
    expect(trackSrc).toContain('pub fn bridge_pylon_instances(');
    expect(trackSrc).toContain('pub fn chevron_sign_instances(');

    const gameSrc = fs.readFileSync(
      path.join(repoRoot, 'engines', 'cyber-canyon-drift', 'src', 'lib.rs'),
      'utf8'
    );
    expect(gameSrc).toContain('pub fn spielcade_load_glb(');
    expect(gameSrc).toContain('SceneGraph::new()');
    expect(gameSrc).toContain('Active_Wing');
    expect(gameSrc).toContain('Brake_Disc');
    expect(gameSrc).toContain('add_instanced_batch');
    expect(gameSrc).toContain('update_instanced_batch');
    expect(gameSrc).toContain('culledObjects');

    const manifest = JSON.parse(
      fs.readFileSync(path.join(repoRoot, 'games', 'cyber-canyon-drift', 'manifest.json'), 'utf8')
    );
    expect(manifest.runtime.wasmVersion).toMatch(/^0\.[6-9]\.\d+|^[1-9]\.\d+\.\d+$/);
    expect(manifest.editorial.changelog.some((c: { version: string }) => c.version === '0.6.0')).toBe(true);
  });
});
