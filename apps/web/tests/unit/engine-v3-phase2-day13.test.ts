import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { gamesManifestRegistry } from '@spielcade/games/registry';

const REPO_ROOT = path.resolve(__dirname, '../../../..');

describe('Phase 2, Day 13 — Blender 5.3 Articulated Protagonist & Rapier3D KinematicCharacterController', () => {
  it('ships Blender 5.3 build_dhaka_protagonist.py and exported dhaka_protagonist.glb', () => {
    for (const rel of [
      'tools/blender/build_dhaka_protagonist.py',
      'assets-raw/dhaka-horizon/models/dhaka_protagonist.glb',
    ]) {
      const full = path.join(REPO_ROOT, rel);
      expect(fs.existsSync(full), `Missing Day 13 asset: ${rel}`).toBe(true);
      expect(fs.statSync(full).size).toBeGreaterThan(1024);
    }
  });

  it('implements Rapier3D KinematicCharacterController with CharacterAutostep and wall sliding in spielcade-physics', () => {
    const charSrc = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/spielcade-physics/src/character.rs'),
      'utf8'
    );
    expect(charSrc).toContain('KinematicCharacterController');
    expect(charSrc).toContain('CharacterAutostep');
    expect(charSrc).toContain('snap_to_ground');
    expect(charSrc).toContain('CharacterControllerRig');
    expect(charSrc).toContain('GROUP_CHARACTER');
  });

  it('wires articulated 5-limb hot-swap, hierarchical FK walk/sprint/jump & CharacterControllerRig in dhaka-horizon', () => {
    const src = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/dhaka-horizon/src/lib.rs'),
      'utf8'
    );
    expect(src).toContain('CharacterControllerRig');
    expect(src).toContain('"Player_Torso_Head"');
    expect(src).toContain('"Player_Arm_L"');
    expect(src).toContain('"Player_Arm_R"');
    expect(src).toContain('"Player_Leg_L"');
    expect(src).toContain('"Player_Leg_R"');
    expect(src).toContain('character_rig.step');
  });

  it('stages dhaka_protagonist.glb in pack-dhaka-assets.mjs and promotes flagship to v3.5.0+', () => {
    const packerSrc = fs.readFileSync(
      path.join(REPO_ROOT, 'tools/pack-dhaka-assets.mjs'),
      'utf8'
    );
    expect(packerSrc).toContain("'dhaka_protagonist.glb'");

    const manifest = gamesManifestRegistry['cyber-canyon-drift'];
    expect(manifest.runtime.wasmVersion).toMatch(/^3\.(?:[5-9]|\d{2,})\.\d+$|^[4-9]\.\d+\.\d+$/);
    expect(manifest.keyboardControls['Space']).toContain('Jump');
    expect(manifest.keyboardControls['Shift']).toContain('Sprint');
  });
});
