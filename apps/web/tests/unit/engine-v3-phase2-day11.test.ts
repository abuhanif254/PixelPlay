import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { gamesManifestRegistry } from '@spielcade/games/registry';

const REPO_ROOT = path.resolve(__dirname, '../../../..');

describe('Phase 2, Day 11 — Visible Supercar Cockpit Interior, Articulated Wheel & Seated Dhaka Driver', () => {
  it('ships Blender 5.3 dhaka_cockpit.glb and 1024px Cockpit PBR atlas maps', () => {
    for (const rel of [
      'tools/blender/build_dhaka_cockpit_and_driver.py',
      'assets-raw/dhaka-horizon/models/dhaka_cockpit.glb',
      'assets-raw/dhaka-horizon/textures/dhaka_cockpit_albedo.png',
      'assets-raw/dhaka-horizon/textures/dhaka_cockpit_orm.png',
      'assets-raw/dhaka-horizon/textures/dhaka_cockpit_emissive.png',
    ]) {
      expect(fs.existsSync(path.join(REPO_ROOT, rel)), `Missing Day 11 asset: ${rel}`).toBe(true);
    }
  });

  it('wires articulated Steering_Wheel, Seated_Driver_Hands, alpha Canopy_Glass & COCKPIT camera in dhaka-horizon', () => {
    const src = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/dhaka-horizon/src/lib.rs'),
      'utf8'
    );
    expect(src).toContain('"Car_Interior_Cockpit"');
    expect(src).toContain('"Steering_Wheel"');
    expect(src).toContain('"Seated_Driver_Body"');
    expect(src).toContain('"Seated_Driver_Hands"');
    expect(src).toContain('wheel_visual_steer_rad');
    expect(src).toContain('is_cockpit_view');
    expect(src).toContain('add_glass_object');
  });

  it('promotes the unified Dhaka Horizon flagship to v3.3.0+ with Cockpit camera documentation', () => {
    const manifest = gamesManifestRegistry['cyber-canyon-drift'];
    expect(manifest.runtime.wasmVersion).toMatch(/^3\.(?:[3-9]|\d{2,})\.\d+$|^[4-9]\.\d+\.\d+$/);
    expect(manifest.keyboardControls['C']).toContain('Cockpit');
  });
});
