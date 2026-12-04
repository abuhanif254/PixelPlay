import { describe, it, expect } from 'vitest';
import { NextRequest } from 'next/server';
import { gamesManifestRegistry, gamesRegistry } from '@spielcade/games/registry';
import { GamePluginManifestSchema } from '@spielcade/wasm-abi';
import { middleware } from '@/middleware';
import { GET as getSitemap } from '@/app/sitemap.xml/route';
import fs from 'node:fs';
import path from 'node:path';

const REPO_ROOT = path.resolve(__dirname, '../../../..');

describe('Phase 4 Exit Gate: Flagship #1 — Cyber-Canyon Drift', () => {
  it('auto-registers cyber-canyon-drift cleanly in @spielcade/games/registry and passes Zod validation', () => {
    const manifest = gamesManifestRegistry['cyber-canyon-drift'];
    expect(manifest).toBeDefined();
    expect(gamesRegistry['cyber-canyon-drift']).toBeDefined();

    const parsed = GamePluginManifestSchema.safeParse(manifest);
    expect(parsed.success).toBe(true);
    expect(manifest.status).toBe('active');
    expect(manifest.runtime.engine).toBe('rust-wgpu');
    expect(manifest.runtime.assetCdnBase).toBe('https://cdn.spielcade.com/games/cyber-canyon-drift');
    expect(manifest.runtime.webgl2WasmEntrypoint).toBe('game_webgl2.wasm');
    expect(manifest.runtime.webgl2JsGlue).toBe('game_webgl2.js');
  });

  it('serves /games/cyber-canyon-drift through edge middleware (not 410) while still returning 410 for legacy games', async () => {
    const flagshipReq = new NextRequest('https://spielcade.com/games/cyber-canyon-drift');
    const flagshipRes = await middleware(flagshipReq);
    expect(flagshipRes.status).not.toBe(410);

    const legacyReq = new NextRequest('https://spielcade.com/games/drift-boss');
    const legacyRes = await middleware(legacyReq);
    expect(legacyRes.status).toBe(410);
  });

  it('includes /games/cyber-canyon-drift and its cover image in /sitemap.xml', async () => {
    const res = await getSitemap();
    const xml = await res.text();
    expect(res.status).toBe(200);
    expect(xml).toContain('https://spielcade.com/games/cyber-canyon-drift');
    expect(xml).toContain('https://spielcade.com/games/cyber-canyon-drift/cover.webp');
  });

  it('ships a rich 1,000+ word original editorial dossier (lore + mechanics) free of spam keywords', () => {
    const manifest = gamesManifestRegistry['cyber-canyon-drift'];
    const combined = `${manifest.editorial.lore}\n${manifest.editorial.mechanics}`;
    const wordCount = combined.trim().split(/\s+/).length;

    expect(wordCount).toBeGreaterThanOrEqual(1000);
    expect(combined.toLowerCase()).not.toContain('unblocked');
    expect(combined.toLowerCase()).not.toContain('17,000+');
    expect(manifest.editorial.tips.length).toBeGreaterThanOrEqual(4);
  });

  it('ships lightweight LCP-optimized cover.webp and cover-og.jpg key art under 200 KB each', () => {
    const coverWebp = path.join(REPO_ROOT, 'apps/web/public/games/cyber-canyon-drift/cover.webp');
    const coverOg = path.join(REPO_ROOT, 'apps/web/public/games/cyber-canyon-drift/cover-og.jpg');

    expect(fs.existsSync(coverWebp)).toBe(true);
    expect(fs.existsSync(coverOg)).toBe(true);
    expect(fs.statSync(coverWebp).size).toBeLessThan(200 * 1024);
    expect(fs.statSync(coverOg).size).toBeLessThan(200 * 1024);
  });

  it('includes Cyber-Canyon Drift Rust crate, procedural WebAudio synth, and idempotent Supabase seed SQL', () => {
    const crateLib = path.join(REPO_ROOT, 'engines/cyber-canyon-drift/src/lib.rs');
    const synthAudio = path.join(REPO_ROOT, 'apps/web/lib/audio/spielcade-synth-audio.ts');
    const seedSql = path.join(
      REPO_ROOT,
      'apps/web/supabase/migrations/20261204_phase4_seed_cyber_canyon_drift.sql'
    );

    expect(fs.existsSync(crateLib)).toBe(true);
    expect(fs.existsSync(synthAudio)).toBe(true);
    expect(fs.existsSync(seedSql)).toBe(true);

    const rustSrc = fs.readFileSync(crateLib, 'utf8');
    expect(rustSrc).toContain('pub fn spielcade_input_gamepad');
    expect(rustSrc).toContain('pub fn spielcade_load_save');
    expect(rustSrc).toContain('SAVE_REQUEST');

    const sql = fs.readFileSync(seedSql, 'utf8');
    expect(sql).toContain("'cyber-canyon-drift'");
    expect(sql).toContain('image_url');
    expect(sql).toContain('ON CONFLICT (slug) DO UPDATE');
  });

  it('ships Phase 4B AAA Visual Overhaul (HDR Bloom, Skybox, 3D VFX, Sculpted Car, glTF Loader & Asset Pipeline)', () => {
    const manifest = gamesManifestRegistry['cyber-canyon-drift'];
    expect(manifest.runtime.wasmVersion).toMatch(/^0\.[2-9]\.\d+|^[1-9]\.\d+\.\d+$/);

    const requiredFiles = [
      'engines/spielcade-engine/src/sky_shader.wgsl',
      'engines/spielcade-engine/src/particle_shader.wgsl',
      'engines/spielcade-engine/src/post_process.wgsl',
      'engines/spielcade-engine/src/gltf_loader.rs',
      'engines/cyber-canyon-drift/src/vfx.rs',
      'tools/asset-pipeline.mjs',
    ];
    for (const rel of requiredFiles) {
      expect(fs.existsSync(path.join(REPO_ROOT, rel)), `Missing ${rel}`).toBe(true);
    }

    const carSrc = fs.readFileSync(
      path.join(REPO_ROOT, 'engines/cyber-canyon-drift/src/car_mesh.rs'),
      'utf8'
    );
    expect(carSrc).toContain('build_sculpted_hypercar_body');
    expect(carSrc).toContain('build_forged_alloy_rim');
  });
});
