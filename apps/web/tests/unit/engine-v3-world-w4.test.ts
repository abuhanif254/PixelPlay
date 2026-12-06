import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { gamesManifestRegistry } from '@spielcade/games';

const repoRoot = path.resolve(__dirname, '..', '..', '..', '..');

describe('World Expansion Milestone W4 — Expanded 9-Vehicle Dhaka Fleet & 80 Live Road Vehicles', () => {
  it('ships upgraded Blender 5.3 build_dhaka_vehicles.py & <= 950 KB 9-vehicle dhaka_vehicles.glb + PBR atlas', () => {
    const pyScript = fs.readFileSync(
      path.join(repoRoot, 'tools', 'blender', 'build_dhaka_vehicles.py'),
      'utf8',
    );
    for (const symbol of [
      'add_seated_rider',
      'Vehicle_Bicycle',
      'Vehicle_Motorbike',
      'Vehicle_Microbus',
      'TILE_RIDER_LUNGI_CHECK',
      'TILE_HELMET_GLOSS',
      'TILE_MICROBUS_STRIPE',
    ]) {
      expect(pyScript).toContain(symbol);
    }

    const glbPath = path.join(
      repoRoot,
      'assets-raw',
      'dhaka-horizon',
      'models',
      'dhaka_vehicles.glb',
    );
    expect(fs.existsSync(glbPath)).toBe(true);
    const bytes = fs.statSync(glbPath).size;
    expect(bytes).toBeGreaterThan(200_000);
    expect(bytes).toBeLessThanOrEqual(950 * 1024);
  });

  it('scales TrafficManager to 80 forward-biased biome-aware vehicles and wires all 9 vehicle batches into v3.13.0+', () => {
    const trafficRs = fs.readFileSync(
      path.join(repoRoot, 'engines', 'spielcade-world', 'src', 'traffic.rs'),
      'utf8',
    );
    expect(trafficRs).toContain('pub const TARGET_TRAFFIC_COUNT: usize = 80;');
    expect(trafficRs).toContain('ensure_populated_with_heading');
    expect(trafficRs).toContain('tick_with_heading');
    expect(trafficRs).toContain('pick_vehicle_spec_for_biome');

    const gameRs = fs.readFileSync(
      path.join(repoRoot, 'engines', 'dhaka-horizon', 'src', 'lib.rs'),
      'utf8',
    );
    for (const node of [
      'Vehicle_Cng_Auto',
      'Vehicle_Cycle_Rickshaw',
      'Vehicle_City_Bus',
      'Vehicle_Police_Suv',
      'Vehicle_City_Sedan',
      'Vehicle_Hatchback',
      'Vehicle_Bicycle',
      'Vehicle_Motorbike',
      'Vehicle_Microbus',
    ]) {
      expect(gameRs).toContain(`"${node}"`);
    }
    expect(gameRs).toContain('veh_bicycle_batch');
    expect(gameRs).toContain('veh_motorbike_batch');
    expect(gameRs).toContain('veh_microbus_batch');

    const manifest = gamesManifestRegistry['cyber-canyon-drift'];
    expect(manifest.runtime.wasmVersion).toMatch(/^3\.(?:1[3-9]|[2-9]\d)\.\d+$|^[4-9]\.\d+\.\d+$/);
  });
});
