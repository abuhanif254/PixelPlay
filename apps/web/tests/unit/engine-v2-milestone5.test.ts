import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';

const repoRoot = path.resolve(process.cwd(), '..', '..');

describe('Spielcade Engine v2.0 Milestone 5 — Tactile Immersion: Skidmarks, Volumetric Smoke, WebAudio v2 & Cameras', () => {
  it('adds alpha-blended skidmark decal & volumetric smoke pipelines to spielcade-engine', () => {
    const particleWgsl = fs.readFileSync(
      path.join(repoRoot, 'engines', 'spielcade-engine', 'src', 'particle_shader.wgsl'),
      'utf8'
    );
    expect(particleWgsl).toContain('fn fs_skidmark(');
    expect(particleWgsl).toContain('fn fs_smoke(');
    expect(particleWgsl).not.toContain('= if (');

    const rendererSrc = fs.readFileSync(
      path.join(repoRoot, 'engines', 'spielcade-engine', 'src', 'renderer.rs'),
      'utf8'
    );
    expect(rendererSrc).toContain('decal_pipeline');
    expect(rendererSrc).toContain('smoke_pipeline');
    expect(rendererSrc).toContain('pub fn set_decals(');
    expect(rendererSrc).toContain('pub fn set_smoke_particles(');
  });

  it('drives persistent Pacejka skidmark ribbons & volumetric drift smoke from live 4-wheel contact normals', () => {
    const vehicleSrc = fs.readFileSync(
      path.join(repoRoot, 'engines', 'spielcade-physics', 'src', 'vehicle.rs'),
      'utf8'
    );
    expect(vehicleSrc).toContain('pub contact_normal: Vec3');

    const vfxSrc = fs.readFileSync(
      path.join(repoRoot, 'engines', 'cyber-canyon-drift', 'src', 'vfx.rs'),
      'utf8'
    );
    expect(vfxSrc).toContain('skid_quads');
    expect(vfxSrc).toContain('pub fn take_dirty_decals(');
    expect(vfxSrc).toContain('pub decal_vertices');
    expect(vfxSrc).toContain('pub smoke_vertices');
    expect(vfxSrc).toContain('SurfaceMaterial::StandingPuddle');
  });

  it('upgrades WebAudio to v2 (3-osc V10 stack, turbo BOV & curb thump) and expands 4-mode camera + G-Force HUD', () => {
    const gameSrc = fs.readFileSync(
      path.join(repoRoot, 'engines', 'cyber-canyon-drift', 'src', 'lib.rs'),
      'utf8'
    );
    expect(gameSrc).toContain('CameraMode::Bumper');
    expect(gameSrc).toContain('"ORBIT"');
    expect(gameSrc).toContain('&"longG".into()');
    expect(gameSrc).toContain('&"driftAngleDeg".into()');
    expect(gameSrc).toContain('&"cameraMode".into()');
    expect(gameSrc).toContain('set_decals');
    expect(gameSrc).toContain('set_smoke_particles');

    const audioSrc = fs.readFileSync(
      path.join(repoRoot, 'apps', 'web', 'lib', 'audio', 'spielcade-synth-audio.ts'),
      'utf8'
    );
    expect(audioSrc).toContain('scheduleTravelStep');
    expect(audioSrc).toContain('playRhodesNote');
    expect(audioSrc).toContain('triggerSoftAirRelease');
    expect(audioSrc).toContain('curbFilter');
    expect(audioSrc).toContain('driftAngleDeg');

    const hudSrc = fs.readFileSync(
      path.join(repoRoot, 'apps', 'web', 'components', 'cockpit', 'WasmGameHost.tsx'),
      'utf8'
    );
    expect(hudSrc).toContain('Live 2-Axis G-Force Meter');
    expect(hudSrc).toContain('cycleCamera');
    expect(hudSrc).toContain('telemetry.driftAngleDeg');
    expect(hudSrc).toContain('telemetry.longG');

    const manifest = JSON.parse(
      fs.readFileSync(path.join(repoRoot, 'games', 'cyber-canyon-drift', 'manifest.json'), 'utf8')
    );
    expect(manifest.runtime.wasmVersion).toMatch(/^0\.9\.\d+|^[1-9]\.\d+\.\d+$/);
    expect(manifest.editorial.changelog.some((c: { version: string }) => c.version === '0.9.0')).toBe(true);
  });
});
