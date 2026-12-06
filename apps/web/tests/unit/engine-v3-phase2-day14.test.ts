import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { gamesManifestRegistry } from '@spielcade/games/registry';

const REPO_ROOT = path.resolve(__dirname, '../../../..');

describe('Phase 2, Day 14 — Seamless Dual-Mode Cinema Camera Rig & Building Collision Pull-In', () => {
  it('implements Rapier3D sphere-cast camera collision pull-in in spielcade-physics', () => {
    const worldSrc = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/spielcade-physics/src/world.rs'),
      'utf8'
    );
    expect(worldSrc).toContain('pub fn resolve_camera_collision');
    expect(worldSrc).toContain('cast_shape');
    expect(worldSrc).toContain('Ball::new');
  });

  it('implements CinemaCameraRig with Chase/Wide/Hood/Cockpit/Drone & Shoulder/Orbit modes in spielcade-world', () => {
    const camSrc = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/spielcade-world/src/camera.rs'),
      'utf8'
    );
    expect(camSrc).toContain('pub struct CinemaCameraRig');
    expect(camSrc).toContain('DrivingCamMode::Hood');
    expect(camSrc).toContain('DrivingCamMode::Cockpit');
    expect(camSrc).toContain('OnFootCamMode::Shoulder');
    expect(camSrc).toContain('OnFootCamMode::Orbit');
    expect(camSrc).toContain('MODE_TRANSITION_DURATION_SEC');
    expect(camSrc).toContain('finalize_with_collision');
  });

  it('wires mouse-drag / pointer-lock INPUT_POINTER forwarding in WasmGameHost and CinemaCameraRig in dhaka-horizon', () => {
    const hostSrc = fs.readFileSync(
      path.join(REPO_ROOT, 'apps/web/components/cockpit/WasmGameHost.tsx'),
      'utf8'
    );
    expect(hostSrc).toContain("type: 'INPUT_POINTER'");
    expect(hostSrc).toContain('onPointerMove');
    expect(hostSrc).toContain('setPointerCapture');

    const runtimeSrc = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/dhaka-horizon/src/lib.rs'),
      'utf8'
    );
    expect(runtimeSrc).toContain('CinemaCameraRig');
    expect(runtimeSrc).toContain('resolve_camera_collision');
    expect(runtimeSrc).toContain('consume_pointer_delta');
    expect(runtimeSrc).toContain('finalize_with_collision');
  });

  it('promotes the unified Dhaka Horizon flagship to v3.6.0+ with Hood & Mouse-Look camera controls documented', () => {
    const manifest = gamesManifestRegistry['cyber-canyon-drift'];
    expect(manifest.runtime.wasmVersion).toMatch(/^3\.(?:[6-9]|\d{2,})\.\d+$|^[4-9]\.\d+\.\d+$/);
    expect(manifest.keyboardControls['C']).toContain('Hood');
    expect(manifest.keyboardControls['C']).toContain('Cockpit');
    expect(manifest.keyboardControls['Mouse Drag / Q / G']).toContain('Orbit');
  });
});
