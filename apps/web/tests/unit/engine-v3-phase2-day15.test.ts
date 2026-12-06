import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { gamesManifestRegistry } from '@spielcade/games/registry';
import { SpielcadeSynthAudio } from '@/lib/audio/spielcade-synth-audio';

const REPO_ROOT = path.resolve(__dirname, '../../../..');

describe('Phase 2, Day 15 Exit Gate — Roadside Street-Life Interactions, Bench Resting & Context Prompts', () => {
  it('implements Pan/Tea Stall (৳20), Street Food Cart (৳30), Park Bench & Playground Viewpoint triggers in spielcade-world', () => {
    const interactSrc = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/spielcade-world/src/interact.rs'),
      'utf8'
    );
    expect(interactSrc).toContain('Press E — Order Cha & Pan ৳20');
    expect(interactSrc).toContain('Press E — Order Fuchka & Chotpoti ৳30');
    expect(interactSrc).toContain('Press E — Rest on Bench');
    expect(interactSrc).toContain('Press E — Watch Dhaka Maidan Field');
    expect(interactSrc).toContain('pub fn find_nearest_interactable');
    expect(interactSrc).toContain('pub fn execute_interaction');

    const playerSrc = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/spielcade-world/src/player.rs'),
      'utf8'
    );
    expect(playerSrc).toContain('PlayerMode::Sitting');
    expect(playerSrc).toContain('pub fn begin_sitting');
    expect(playerSrc).toContain('pub fn stand_up');
    expect(playerSrc).toContain('pub fn tick_stamina');
  });

  it('wires street-life interactions, seated FK bench pose & stamina telemetry in dhaka-horizon', () => {
    const src = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/dhaka-horizon/src/lib.rs'),
      'utf8'
    );
    expect(src).toContain('find_nearest_interactable');
    expect(src).toContain('execute_interaction');
    expect(src).toContain('is_sitting()');
    expect(src).toContain('&"staminaPct".into()');
    expect(src).toContain('&"interactionCount".into()');
  });

  it('renders On-Foot ENERGY / RESTING bar in WasmGameHost and triggers clean chime in SpielcadeSynthAudio', () => {
    const hostSrc = fs.readFileSync(
      path.join(REPO_ROOT, 'apps/web/components/cockpit/WasmGameHost.tsx'),
      'utf8'
    );
    expect(hostSrc).toContain('telemetry.staminaPct');
    expect(hostSrc).toContain("telemetry.playerMode === 'RESTING'");

    const audio = new SpielcadeSynthAudio();
    expect(() =>
      audio.update({
        fps: 60,
        frameTimeMs: 16.6,
        score: 260,
        speedKmh: 0,
        backend: 'webgpu',
        state: 'playing',
        playerMode: 'RESTING',
        engineRunning: false,
        staminaPct: 92,
        interactionCount: 1,
        walletBdt: 4980,
        contextPrompt: 'RESTING ON BENCH — Press E or Move to Stand Up',
      })
    ).not.toThrow();
    audio.destroy();
  });

  it('promotes the unified Dhaka Horizon flagship to v3.7.0+ with street-life interaction controls documented', () => {
    const manifest = gamesManifestRegistry['cyber-canyon-drift'];
    expect(manifest.runtime.wasmVersion).toMatch(/^3\.(?:[7-9]|\d{2,})\.\d+$|^[4-9]\.\d+\.\d+$/);
    expect(manifest.keyboardControls['F / E']).toContain('Interact');
  });
});
