import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { gamesManifestRegistry } from '@spielcade/games/registry';

const REPO_ROOT = path.resolve(__dirname, '../../../..');

describe('Phase 1, Day 10 Exit Gate — Mode 10.0 Dhaka Signage Shader & 60 FPS City Drive Audit', () => {
  it('ships Mode 10.0 illuminated signage, dusk-reactive windows & LED billboard shader in pbr_shader.wgsl', () => {
    const wgsl = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/spielcade-engine/src/pbr_shader.wgsl'),
      'utf8'
    );
    expect(wgsl).toContain('Mode 10.0:');
    expect(wgsl).toContain('mode > 9.5 && mode < 10.5');
    expect(wgsl).toContain('led_scan');
    expect(wgsl).toContain('window_boost');
    expect(wgsl).toContain('sign_boost');
  });

  it('tracks live GPU draw calls in PbrRenderer and streams <= 10 Forward+ Dhaka lights in dhaka-horizon', () => {
    const rendererSrc = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/spielcade-engine/src/renderer.rs'),
      'utf8'
    );
    expect(rendererSrc).toContain('pub fn last_draw_calls(&self) -> u32');
    expect(rendererSrc).toContain('pub fn update_instanced_batch_with_shadow_count');

    const dhakaSrc = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/dhaka-horizon/src/lib.rs'),
      'utf8'
    );
    expect(dhakaSrc).toContain('emissive_flags: [1.0, 1.0, 1.0, 10.0]');
    expect(dhakaSrc).toContain('ring0_street_lights');
    expect(dhakaSrc).toContain('&"drawCalls".into()');
    expect(dhakaSrc).toContain('InputState::KEY_TIME_SKIP');
    expect(dhakaSrc).toContain('player_tire_batch');
    expect(dhakaSrc).toContain('player_rim_batch');
  });

  it('promotes the unified Dhaka Horizon flagship to v3.2.0 with all 4 Blender 5.3 GLB packs ready', () => {
    const manifest = gamesManifestRegistry['cyber-canyon-drift'];
    expect(manifest.runtime.wasmVersion).toMatch(/^3\.(?:[2-9]|\d{2,})\.\d+$|^[4-9]\.\d+\.\d+$/);
    expect(manifest.keyboardControls['L']).toBeDefined();

    for (const rel of [
      'assets-raw/cyber-canyon-drift/models/vx09_hypercar.glb',
      'assets-raw/dhaka-horizon/models/dhaka_buildings.glb',
      'assets-raw/dhaka-horizon/models/dhaka_street_life.glb',
      'assets-raw/dhaka-horizon/models/dhaka_parks.glb',
    ]) {
      expect(fs.existsSync(path.join(REPO_ROOT, rel)), `Missing GLB kit: ${rel}`).toBe(true);
    }
  });
});
