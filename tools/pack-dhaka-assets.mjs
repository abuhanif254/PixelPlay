#!/usr/bin/env node
/**
 * Spielcade Engine v3.0 — Dhaka Horizon Asset Packer (`tools/pack-dhaka-assets.mjs`)
 *
 * Converts Blender 5.3 1024px Dhaka PBR atlases (`dhaka_buildings_*`, `dhaka_street_life_*`)
 * into ultra-lean `.webp` maps, pairs them with Poly Haven CC0 road/concrete/grass/car PBRs,
 * stages all `.glb` packs (`vx09_hypercar.glb`, `dhaka_buildings.glb`, `dhaka_street_life.glb`),
 * and writes `pbr-manifest.json` & `scene-manifest.json` into both R2 staging and local dev preview.
 *
 * Usage:
 *   node tools/pack-dhaka-assets.mjs --version 0.1.0
 */

import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const repoRoot = path.resolve(__dirname, '..');

const require = createRequire(import.meta.url);
const sharp = require(path.join(repoRoot, 'apps', 'web', 'node_modules', 'sharp'));

function parseArgs(argv) {
  const args = { slug: 'cyber-canyon-drift', version: '3.15.0' };
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === '--version') args.version = argv[++i];
    else if (argv[i] === '--slug') args.slug = argv[++i];
  }
  return args;
}

async function main() {
  const { slug, version } = parseArgs(process.argv.slice(2));
  const r2AssetsDir = path.join(repoRoot, 'dist', 'r2', 'games', slug, `v${version}`, 'assets');
  const localAssetsDir = path.join(repoRoot, 'apps', 'web', 'public', 'wasm-local', slug, `v${version}`, 'assets');
  fs.mkdirSync(r2AssetsDir, { recursive: true });
  fs.mkdirSync(localAssetsDir, { recursive: true });

  const copyToBoth = (srcPath, fileName) => {
    const dest1 = path.join(r2AssetsDir, fileName);
    const dest2 = path.join(localAssetsDir, fileName);
    fs.copyFileSync(srcPath, dest1);
    fs.copyFileSync(srcPath, dest2);
    return fs.statSync(dest1).size;
  };

  const writeToBoth = (fileName, content) => {
    fs.writeFileSync(path.join(r2AssetsDir, fileName), content);
    fs.writeFileSync(path.join(localAssetsDir, fileName), content);
  };

  // 1. Convert Blender 5.3 Dhaka 1024px PBR Atlases (PNG -> WebP)
  const rawTexDir = path.join(repoRoot, 'assets-raw', 'dhaka-horizon', 'textures');
  const atlasSpecs = [
    { name: 'dhaka_buildings', slots: ['albedo', 'orm', 'emissive'] },
    { name: 'dhaka_street_life', slots: ['albedo', 'orm', 'emissive'] },
    { name: 'dhaka_parks', slots: ['albedo', 'orm', 'emissive'] },
    { name: 'dhaka_cockpit', slots: ['albedo', 'orm', 'emissive'] },
    { name: 'dhaka_vehicles', slots: ['albedo', 'orm', 'emissive'] },
    { name: 'dhaka_nature_hd', slots: ['albedo', 'orm', 'emissive'] },
    { name: 'dhaka_world_buildings', slots: ['albedo', 'orm', 'emissive'] },
    { name: 'dhaka_citizens', slots: ['albedo', 'orm', 'emissive'] },
  ];

  const materials = [];
  for (const spec of atlasSpecs) {
    const maps = {};
    for (const slot of spec.slots) {
      const pngPath = path.join(rawTexDir, `${spec.name}_${slot}.png`);
      if (!fs.existsSync(pngPath)) {
        throw new Error(`Missing raw Dhaka atlas PNG: ${pngPath}`);
      }
      const webpName = `${spec.name}_${slot}.webp`;
      const quality = slot === 'orm' ? 92 : 86;
      const buf = await sharp(pngPath).webp({ quality, effort: 5 }).toBuffer();
      writeToBoth(webpName, buf);
      maps[slot] = webpName;
      console.log(`[pack-dhaka] ${webpName} -> ${(buf.length / 1024).toFixed(1)} KB`);
    }
    materials.push({ name: spec.name, size: 1024, maps });
  }

  // 2. Reuse verified Poly Haven CC0 PBR maps (asphalt, concrete, grass, car paint & carbon)
  const sharedPbrDir = path.join(repoRoot, 'dist', 'r2', 'games', 'cyber-canyon-drift', 'v2.5.0', 'assets');
  const sharedMats = [
    { name: 'asphalt_wet', size: 1024 },
    { name: 'concrete_gantry', size: 512 },
    { name: 'meadow_grass', size: 512 },
    { name: 'car_paint', size: 512 },
    { name: 'car_carbon', size: 512 },
  ];
  for (const m of sharedMats) {
    const maps = {};
    for (const slot of ['albedo', 'normal', 'orm']) {
      const fname = `${m.name}_${slot}.webp`;
      const src = path.join(sharedPbrDir, fname);
      if (fs.existsSync(src)) {
        copyToBoth(src, fname);
        maps[slot] = fname;
      }
    }
    if (Object.keys(maps).length > 0) {
      materials.push({ name: m.name, size: m.size, maps });
    }
  }

  const pbrManifest = {
    schemaVersion: 1,
    slug,
    version,
    materials,
  };
  writeToBoth('pbr-manifest.json', JSON.stringify(pbrManifest, null, 2));

  // 3. Stage Blender 5.3 modular .glb scene packs (Player Hypercar + Dhaka Buildings + Dhaka Street-Life!)
  const glbSources = [
    {
      name: 'vx09_hypercar',
      file: 'vx09_hypercar.glb',
      src: path.join(repoRoot, 'assets-raw', 'cyber-canyon-drift', 'models', 'vx09_hypercar.glb'),
    },
    {
      name: 'dhaka_buildings',
      file: 'dhaka_buildings.glb',
      src: path.join(repoRoot, 'assets-raw', 'dhaka-horizon', 'models', 'dhaka_buildings.glb'),
    },
    {
      name: 'dhaka_street_life',
      file: 'dhaka_street_life.glb',
      src: path.join(repoRoot, 'assets-raw', 'dhaka-horizon', 'models', 'dhaka_street_life.glb'),
    },
    {
      name: 'dhaka_parks',
      file: 'dhaka_parks.glb',
      src: path.join(repoRoot, 'assets-raw', 'dhaka-horizon', 'models', 'dhaka_parks.glb'),
    },
    {
      name: 'dhaka_cockpit',
      file: 'dhaka_cockpit.glb',
      src: path.join(repoRoot, 'assets-raw', 'dhaka-horizon', 'models', 'dhaka_cockpit.glb'),
    },
    {
      name: 'dhaka_protagonist',
      file: 'dhaka_protagonist.glb',
      src: path.join(repoRoot, 'assets-raw', 'dhaka-horizon', 'models', 'dhaka_protagonist.glb'),
    },
    {
      name: 'dhaka_vehicles',
      file: 'dhaka_vehicles.glb',
      src: path.join(repoRoot, 'assets-raw', 'dhaka-horizon', 'models', 'dhaka_vehicles.glb'),
    },
    {
      name: 'dhaka_nature_hd',
      file: 'dhaka_nature_hd.glb',
      src: path.join(repoRoot, 'assets-raw', 'dhaka-horizon', 'models', 'dhaka_nature_hd.glb'),
    },
    {
      name: 'dhaka_world_buildings',
      file: 'dhaka_world_buildings.glb',
      src: path.join(repoRoot, 'assets-raw', 'dhaka-horizon', 'models', 'dhaka_world_buildings.glb'),
    },
    {
      name: 'dhaka_citizens',
      file: 'dhaka_citizens.glb',
      src: path.join(repoRoot, 'assets-raw', 'dhaka-horizon', 'models', 'dhaka_citizens.glb'),
    },
  ];

  const scenes = [];
  for (const g of glbSources) {
    if (!fs.existsSync(g.src)) {
      throw new Error(`Missing GLB pack: ${g.src}`);
    }
    const bytes = copyToBoth(g.src, g.file);
    scenes.push({ name: g.name, file: g.file, bytes });
    console.log(`[pack-dhaka] ${g.file} -> ${(bytes / 1024).toFixed(1)} KB`);
  }

  const sceneManifest = {
    schemaVersion: 1,
    slug,
    version,
    scenes,
  };
  writeToBoth('scene-manifest.json', JSON.stringify(sceneManifest, null, 2));

  console.log(
    `[pack-dhaka] Staged ${materials.length} PBR materials & ${scenes.length} GLB packs for ${slug} v${version}!`
  );
}

main().catch((err) => {
  console.error('[pack-dhaka] FAILED:', err);
  process.exit(1);
});
