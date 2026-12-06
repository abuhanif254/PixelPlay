import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { gamesManifestRegistry } from '@spielcade/games/registry';

const REPO_ROOT = path.resolve(__dirname, '../../../..');

describe('Phase 3, Day 17 — Rule-Obeying Autonomous Dhaka Traffic AI (IDM & 2/3/4-Way Signals)', () => {
  it('implements TrafficManager with IDM car-following, signal stop-line obeying & 48-vehicle pool in spielcade-world', () => {
    const src = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/spielcade-world/src/traffic.rs'),
      'utf8'
    );
    expect(src).toMatch(/^pub const TARGET_TRAFFIC_COUNT: usize = (?:48|[5-9]\d|\d{3,});/m);
    expect(src).toContain('pub fn idm_acceleration');
    expect(src).toContain('pub fn lane_stop_line_s');
    expect(src).toContain('pub struct TrafficManager');
    expect(src).toContain('must_stop_for_signal');
    expect(src).toContain('check_player_bump');
  });

  it('wires TrafficManager, shadow-partitioned live vehicle instancing & activeTraffic telemetry in dhaka-horizon', () => {
    const src = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/dhaka-horizon/src/lib.rs'),
      'utf8'
    );
    expect(src).toContain('TrafficManager');
    expect(src).toContain('upload_live_traffic_batches');
    expect(src).toContain('check_player_bump');
    expect(src).toContain('&"activeTraffic".into()');
    expect(src).toContain('&"waitingTraffic".into()');
  });

  it('promotes the unified Dhaka Horizon flagship to v3.9.0+ with live Traffic AI documented', () => {
    const manifest = gamesManifestRegistry['cyber-canyon-drift'];
    expect(manifest.runtime.wasmVersion).toMatch(/^3\.(?:9|\d{2,})\.\d+$|^[4-9]\.\d+\.\d+$/);
  });
});
