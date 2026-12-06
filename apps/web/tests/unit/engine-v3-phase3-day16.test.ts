import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { gamesManifestRegistry } from '@spielcade/games/registry';

const REPO_ROOT = path.resolve(__dirname, '../../../..');

describe('Phase 3, Day 16 — Blender 5.3 High-Detail Dhaka Vehicle Fleet & Roadside Street Scenery', () => {
  it('ships build_dhaka_vehicles.py, dhaka_vehicles.glb, and 1024px Dhaka Vehicle PBR atlas maps', () => {
    for (const rel of [
      'tools/blender/build_dhaka_vehicles.py',
      'assets-raw/dhaka-horizon/models/dhaka_vehicles.glb',
      'assets-raw/dhaka-horizon/textures/dhaka_vehicles_albedo.png',
      'assets-raw/dhaka-horizon/textures/dhaka_vehicles_orm.png',
      'assets-raw/dhaka-horizon/textures/dhaka_vehicles_emissive.png',
    ]) {
      const full = path.join(REPO_ROOT, rel);
      expect(fs.existsSync(full), `Missing Day 16 asset: ${rel}`).toBe(true);
      expect(fs.statSync(full).size).toBeGreaterThan(1024);
    }
  });

  it('wires all 6 Dhaka vehicle GPU-instanced batches and dhaka_vehicles PBR atlas in dhaka-horizon', () => {
    const src = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/dhaka-horizon/src/lib.rs'),
      'utf8'
    );
    for (const token of [
      '"dhaka_vehicles"',
      '"Vehicle_Cng_Auto"',
      '"Vehicle_Cycle_Rickshaw"',
      '"Vehicle_City_Bus"',
      '"Vehicle_Police_Suv"',
      '"Vehicle_City_Sedan"',
      '"Vehicle_Hatchback"',
      'veh_cng_batch',
      'veh_rickshaw_batch',
      'veh_bus_batch',
      'veh_police_suv_batch',
      'veh_sedan_batch',
      'veh_hatchback_batch',
    ]) {
      expect(src).toContain(token);
    }
  });

  it('stages dhaka_vehicles PBR & GLB in pack-dhaka-assets.mjs and promotes flagship to v3.8.0+', () => {
    const packerSrc = fs.readFileSync(
      path.join(REPO_ROOT, 'tools/pack-dhaka-assets.mjs'),
      'utf8'
    );
    expect(packerSrc).toContain("'dhaka_vehicles'");
    expect(packerSrc).toContain("'dhaka_vehicles.glb'");

    const manifest = gamesManifestRegistry['cyber-canyon-drift'];
    expect(manifest.runtime.wasmVersion).toMatch(/^3\.(?:[8-9]|\d{2,})\.\d+$|^[4-9]\.\d+\.\d+$/);
  });
});
