import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { NextRequest } from 'next/server';
import { gamesManifestRegistry, gamesRegistry } from '@spielcade/games/registry';
import type { TelemetryFrame } from '@spielcade/wasm-abi';
import { middleware } from '@/middleware';
import { SpielcadeSynthAudio } from '@/lib/audio/spielcade-synth-audio';

const REPO_ROOT = path.resolve(__dirname, '../../../..');

describe('Spielcade Engine v3.0 — Unified Single Flagship Game & Zero-Crash Telemetry Gate', () => {
  it('registers strictly ONE unified flagship game (cyber-canyon-drift -> Dhaka Horizon v3.0.0)', () => {
    const slugs = Object.keys(gamesRegistry);
    expect(slugs).toEqual(['cyber-canyon-drift']);

    const manifest = gamesManifestRegistry['cyber-canyon-drift'];
    expect(manifest).toBeDefined();
    expect(manifest.title).toBe('Dhaka Horizon');
    expect(manifest.runtime.wasmVersion).toMatch(/^3\.\d+\.\d+$/);
    expect(manifest.runtime.assetCdnBase).toBe('https://cdn.spielcade.com/games/cyber-canyon-drift');
  });

  it('301-redirects legacy /games/dhaka-horizon URL straight into the unified flagship game', async () => {
    const req = new NextRequest('https://spielcade.com/games/dhaka-horizon');
    const res = await middleware(req);
    expect(res.status).toBe(301);
    expect(res.headers.get('location')).toBe('https://spielcade.com/games/cyber-canyon-drift');
  });

  it('guards WasmGameHost against undefined score/frameTimeMs and renders open-world HUD fields', () => {
    const hostSrc = fs.readFileSync(
      path.join(REPO_ROOT, 'apps/web/components/cockpit/WasmGameHost.tsx'),
      'utf8'
    );
    // Regression guard: never invoke raw unguarded `telemetry.score.toLocaleString()`
    expect(hostSrc).not.toContain('telemetry.score.toLocaleString()');
    expect(hostSrc).toContain('safeLocaleInt(telemetry.score');
    expect(hostSrc).toContain('telemetry.district');
    expect(hostSrc).toContain('telemetry.walletBdt');
    expect(hostSrc).toContain('telemetry.radioStation');
    expect(hostSrc).toContain('formatWorldClock(telemetry.timeOfDay)');
  });

  it('exports the complete SpielcadeAbiV1 worker interface and telemetry fields from dhaka-horizon Rust crate', () => {
    const rustSrc = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/dhaka-horizon/src/lib.rs'),
      'utf8'
    );
    const requiredExports = [
      'pub async fn spielcade_init',
      'pub fn spielcade_input_key',
      'pub fn spielcade_input_pointer',
      'pub fn spielcade_input_gamepad',
      'pub fn spielcade_pause()',
      'pub fn spielcade_resume()',
      'pub fn spielcade_restart',
      'pub fn spielcade_resize',
      'pub fn spielcade_set_audio',
      'pub fn spielcade_load_save',
      'pub fn spielcade_upload_texture',
      'pub fn spielcade_load_glb',
      'pub fn spielcade_destroy',
    ];
    for (const sig of requiredExports) {
      expect(rustSrc, `Missing WASM export: ${sig}`).toContain(sig);
    }
    expect(rustSrc).toContain('&"score".into()');
    expect(rustSrc).toContain('&"frameTimeMs".into()');
    expect(rustSrc).toContain('&"district".into()');
    expect(rustSrc).toContain('&"walletBdt".into()');
  });

  it('handles open-world Dhaka telemetry frames safely inside SpielcadeSynthAudio without throwing', () => {
    const audio = new SpielcadeSynthAudio();
    const openWorldFrame: TelemetryFrame = {
      fps: 60,
      frameTimeMs: 16.6,
      score: 420,
      speedKmh: 72,
      rpm: 3400,
      gear: 3,
      nitroPct: 95,
      isBoosting: false,
      isDrifting: false,
      cameraMode: 'CHASE',
      backend: 'webgpu',
      state: 'playing',
      district: 'Gulshan Avenue',
      intersectionKind: '4-Way Crossroad',
      weather: 'Golden Sun',
      timeOfDay: 16.5,
      radioStation: 'Dhaka FM 90.4',
      walletBdt: 2500,
      wantedStars: 0,
      activeChunks: 49,
      physicsChunks: 9,
    };
    expect(() => audio.update(openWorldFrame)).not.toThrow();
    audio.destroy();
  });
});
