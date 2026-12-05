import { describe, it, expect } from 'vitest';
import { gamesManifestRegistry } from '@spielcade/games/registry';
import fs from 'node:fs';
import path from 'node:path';

const REPO_ROOT = path.resolve(__dirname, '../../../..');

describe('Spielcade Engine v2.0 Milestone 2 — Deterministic Rapier3D & 4-Wheel Pacejka Simcade Physics', () => {
  it('upgrades Cyber-Canyon Drift manifest to v0.4.x with Milestone 2 physics changelog', () => {
    const manifest = gamesManifestRegistry['cyber-canyon-drift'];
    expect(manifest).toBeDefined();
    expect(manifest.runtime.wasmVersion).toMatch(/^0\.4\.\d+|^[0-9]+\.[5-9]\.\d+|^[1-9]\.\d+\.\d+$/);
    expect(manifest.editorial.changelog.some((c) => c.version === '0.4.0')).toBe(true);
  });

  it('includes reusable deterministic spielcade-physics crate with Rapier3D enhanced-determinism', () => {
    const workspaceCargo = fs.readFileSync(path.join(REPO_ROOT, 'engines/Cargo.toml'), 'utf8');
    expect(workspaceCargo).toContain('"spielcade-physics"');
    expect(workspaceCargo).toContain('rapier3d');
    expect(workspaceCargo).toContain('enhanced-determinism');

    const worldSrc = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/spielcade-physics/src/world.rs'),
      'utf8'
    );
    expect(worldSrc).toContain('PHYSICS_FIXED_DT: f32 = 1.0 / 120.0');
    expect(worldSrc).toContain('pub fn add_static_trimesh');
    expect(worldSrc).toContain('pub fn spawn_dynamic_prop');
    expect(worldSrc).toContain('pub fn strongest_contact_for');

    const vehicleSrc = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/spielcade-physics/src/vehicle.rs'),
      'utf8'
    );
    expect(vehicleSrc).toContain('pub struct VehicleRig');
    expect(vehicleSrc).toContain('pacejka_norm');
    expect(vehicleSrc).toContain('arb_front');
    expect(vehicleSrc).toContain('GEAR_RATIOS');
  });

  it('populates BVH road/curb/guardrail colliders, 24 knockable bollards, and live suspension wheel sync', () => {
    const trackSrc = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/cyber-canyon-drift/src/track.rs'),
      'utf8'
    );
    expect(trackSrc).toContain('pub fn populate_physics_world');
    expect(trackSrc).toContain('pub fn build_apex_curbs_mesh');
    expect(trackSrc).toContain('pub fn build_bollard_mesh');
    expect(trackSrc).toContain('SurfaceMaterial::ApexCurb');
    expect(trackSrc).toContain('SurfaceMaterial::StandingPuddle');

    const gameSrc = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/cyber-canyon-drift/src/lib.rs'),
      'utf8'
    );
    expect(gameSrc).toMatch(/bollard_(objs|batch)/);
    expect(gameSrc).toContain('self.car.wheels()');
    expect(gameSrc).toContain('&"rpm".into()');
    expect(gameSrc).toContain('&"gear".into()');
  });

  it('wires live 6-speed RPM & Gear cockpit HUD and RPM-driven WebAudio synth', () => {
    const hudSrc = fs.readFileSync(
      path.join(REPO_ROOT, 'apps/web/components/cockpit/WasmGameHost.tsx'),
      'utf8'
    );
    expect(hudSrc).toContain('telemetry.gear');
    expect(hudSrc).toContain('telemetry.rpm');

    const audioSrc = fs.readFileSync(
      path.join(REPO_ROOT, 'apps/web/lib/audio/spielcade-synth-audio.ts'),
      'utf8'
    );
    expect(audioSrc).toContain('frame.rpm');
    expect(audioSrc).toContain('frame.onCurb');
    expect(audioSrc).toContain('frame.onPuddle');
  });
});
