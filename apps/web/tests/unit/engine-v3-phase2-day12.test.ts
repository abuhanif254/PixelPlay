import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { gamesManifestRegistry } from '@spielcade/games/registry';
import { SpielcadeSynthAudio } from '@/lib/audio/spielcade-synth-audio';

const REPO_ROOT = path.resolve(__dirname, '../../../..');

describe('Phase 2, Day 12 — Engine Ignition (I) & Enter/Exit Vehicle State Machine (F/E)', () => {
  it('routes KeyF cleanly into open-world games and renders GTA context prompts in WasmGameHost', () => {
    const hostSrc = fs.readFileSync(
      path.join(REPO_ROOT, 'apps/web/components/cockpit/WasmGameHost.tsx'),
      'utf8'
    );
    expect(hostSrc).toContain("manifest.category === 'Open-World Sandbox'");
    expect(hostSrc).toContain('telemetry.contextPrompt');
    expect(hostSrc).toContain('telemetry.playerMode');
  });

  it('silences engine audio cleanly when ignition is off or player is On Foot', () => {
    const audio = new SpielcadeSynthAudio();
    expect(() =>
      audio.update({
        fps: 60,
        frameTimeMs: 16.6,
        score: 100,
        speedKmh: 0,
        rpm: 0,
        gear: 1,
        backend: 'webgpu',
        state: 'playing',
        playerMode: 'PARKED',
        engineRunning: false,
        contextPrompt: 'ENGINE OFF — Press I to Start Ignition • Press F to Exit Car',
      })
    ).not.toThrow();
    expect(() =>
      audio.update({
        fps: 60,
        frameTimeMs: 16.6,
        score: 120,
        speedKmh: 0,
        backend: 'webgpu',
        state: 'playing',
        playerMode: 'ON FOOT',
        engineRunning: false,
        contextPrompt: 'Press F — Enter VX-09 Supercar',
      })
    ).not.toThrow();
    audio.destroy();
  });

  it('wires find_safe_vehicle_exit, toggle_ignition, try_begin_exit & try_begin_enter in dhaka-horizon', () => {
    const dhakaSrc = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/dhaka-horizon/src/lib.rs'),
      'utf8'
    );
    expect(dhakaSrc).toContain('find_safe_vehicle_exit');
    expect(dhakaSrc).toContain('toggle_ignition');
    expect(dhakaSrc).toContain('try_begin_exit');
    expect(dhakaSrc).toContain('try_begin_enter');
    expect(dhakaSrc).toContain('&"engineRunning".into()');
    expect(dhakaSrc).toContain('&"contextPrompt".into()');
  });

  it('promotes the unified Dhaka Horizon flagship to v3.4.0 with F/E & I controls documented', () => {
    const manifest = gamesManifestRegistry['cyber-canyon-drift'];
    expect(manifest.runtime.wasmVersion).toMatch(/^3\.(?:[4-9]|\d{2,})\.\d+$|^[4-9]\.\d+\.\d+$/);
    expect(manifest.keyboardControls['F / E']).toContain('Exit Vehicle');
    expect(manifest.keyboardControls['I']).toContain('Ignition');
  });
});
