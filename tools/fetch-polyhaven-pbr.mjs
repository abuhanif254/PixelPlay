#!/usr/bin/env node
/**
 * Spielcade Engine v2.0 — Real Photographed CC0 Poly Haven PBR Texture Conditioner
 * (`tools/fetch-polyhaven-pbr.mjs`)
 *
 * Downloads authentic 1K laser-scanned / photographed CC0 PBR materials from Poly Haven
 * (Public Domain CC0: https://polyhaven.com/license):
 *   - `asphalt_track`       -> `asphalt_wet` (deep rain-soaked motorsport tarmac + organic puddles)
 *   - `cliff_side`          -> `basalt_cliff` (authentic dark stratified canyon rock cliff scan)
 *   - `brushed_concrete_04` -> `concrete_gantry` (architectural poured concrete for tunnel & bridge)
 *   - `metal_plate_02`      -> `guardrail_steel` (weathered galvanized steel for W-beam guardrails)
 *
 * Packs glTF 2.0 ORM maps with guaranteed opaque `A = 255` (preventing Canvas 2D premultiplication
 * alpha loss during OffscreenCanvas Worker streaming!) and keeps crisp procedural `car_paint`
 * metallic flake + `car_carbon` 2x2 woven carbon twill alongside them.
 *
 * Usage:
 *   node tools/fetch-polyhaven-pbr.mjs --slug cyber-canyon-drift --version 2.0.0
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
  const args = { slug: 'cyber-canyon-drift', version: '2.0.0' };
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === '--slug') args.slug = argv[++i];
    else if (argv[i] === '--version') args.version = argv[++i];
  }
  return args;
}

function clamp(v, lo, hi) {
  return v < lo ? lo : v > hi ? hi : v;
}

function smoothstep(e0, e1, x) {
  const t = clamp((x - e0) / (e1 - e0), 0, 1);
  return t * t * (3 - 2 * t);
}

function hash2P(ix, iy, px, py, seed) {
  const wx = ((ix % px) + px) % px;
  const wy = ((iy % py) + py) % py;
  let n = Math.imul(wx, 374761393) ^ Math.imul(wy, 668265263) ^ Math.imul(seed, 1442695041);
  n = Math.imul(n ^ (n >>> 13), 1274126177);
  n = n ^ (n >>> 16);
  return (n >>> 0) / 4294967295;
}

function fbmP(u, v, px, py, octaves, seed) {
  let val = 0;
  let amp = 0.5;
  let norm = 0;
  let cx = px;
  let cy = py;
  for (let o = 0; o < octaves; o++) {
    const x = u * cx;
    const y = v * cy;
    const ix = Math.floor(x);
    const iy = Math.floor(y);
    const fx = x - ix;
    const fy = y - iy;
    const sx = fx * fx * (3 - 2 * fx);
    const sy = fy * fy * (3 - 2 * fy);
    const a = hash2P(ix, iy, cx, cy, seed + o * 97);
    const b = hash2P(ix + 1, iy, cx, cy, seed + o * 97);
    const c = hash2P(ix, iy + 1, cx, cy, seed + o * 97);
    const d = hash2P(ix + 1, iy + 1, cx, cy, seed + o * 97);
    const n = a + (b - a) * sx + (c + (d - c) * sx - (a + (b - a) * sx)) * sy;
    val += amp * n;
    norm += amp;
    cx *= 2;
    cy *= 2;
    amp *= 0.5;
  }
  return val / norm;
}

async function fetchJson(url) {
  const res = await fetch(url, { headers: { 'User-Agent': 'SpielcadeStudio/2.0' } });
  if (!res.ok) throw new Error(`HTTP ${res.status} for ${url}`);
  return res.json();
}

async function fetchBuffer(url) {
  const res = await fetch(url, { headers: { 'User-Agent': 'SpielcadeStudio/2.0' } });
  if (!res.ok) throw new Error(`HTTP ${res.status} for ${url}`);
  return Buffer.from(await res.arrayBuffer());
}

function pickUrl(files, keys) {
  for (const k of keys) {
    const entry = files[k]?.['1k'];
    if (entry?.jpg?.url) return entry.jpg.url;
    if (entry?.png?.url) return entry.png.url;
  }
  return null;
}

async function decodeRawRgba(buf, size) {
  const { data } = await sharp(buf)
    .resize(size, size, { fit: 'fill' })
    .ensureAlpha()
    .raw()
    .toBuffer({ resolveWithObject: true });
  return data;
}

async function processPolyHavenMaterial(spec, dirs) {
  const t0 = Date.now();
  const files = await fetchJson(`https://api.polyhaven.com/files/${spec.polyId}`);

  const diffUrl = pickUrl(files, ['Diffuse', 'Col', 'Albedo']);
  const normUrl = pickUrl(files, ['nor_gl', 'Normal']);
  const armUrl = pickUrl(files, ['arm', 'ARM']);
  const roughUrl = pickUrl(files, ['Rough', 'roughness']);
  const aoUrl = pickUrl(files, ['AO', 'ao']);

  if (!diffUrl || !normUrl) {
    throw new Error(`Missing Diffuse/nor_gl on Poly Haven asset ${spec.polyId}`);
  }

  const [diffBuf, normBuf, armBuf, roughBuf, aoBuf] = await Promise.all([
    fetchBuffer(diffUrl),
    fetchBuffer(normUrl),
    armUrl ? fetchBuffer(armUrl) : Promise.resolve(null),
    !armUrl && roughUrl ? fetchBuffer(roughUrl) : Promise.resolve(null),
    !armUrl && aoUrl ? fetchBuffer(aoUrl) : Promise.resolve(null),
  ]);

  const size = spec.size;
  const diffRaw = await decodeRawRgba(diffBuf, size);
  const normRaw = await decodeRawRgba(normBuf, size);
  const armRaw = armBuf ? await decodeRawRgba(armBuf, size) : null;
  const roughRaw = roughBuf ? await decodeRawRgba(roughBuf, size) : null;
  const aoRaw = aoBuf ? await decodeRawRgba(aoBuf, size) : null;

  const albedoOut = Buffer.alloc(size * size * 4);
  const normalOut = Buffer.alloc(size * size * 4);
  const ormOut = Buffer.alloc(size * size * 4);

  for (let y = 0; y < size; y++) {
    const v = y / size;
    for (let x = 0; x < size; x++) {
      const u = x / size;
      const idx = (y * size + x) * 4;

      let r = diffRaw[idx] / 255;
      let g = diffRaw[idx + 1] / 255;
      let b = diffRaw[idx + 2] / 255;

      let nx = (normRaw[idx] / 255) * 2 - 1;
      let ny = (normRaw[idx + 1] / 255) * 2 - 1;
      let nz = (normRaw[idx + 2] / 255) * 2 - 1;

      let ao = armRaw ? armRaw[idx] / 255 : aoRaw ? aoRaw[idx] / 255 : 0.9;
      let rough = armRaw ? armRaw[idx + 1] / 255 : roughRaw ? roughRaw[idx] / 255 : 0.65;
      let metal = armRaw ? armRaw[idx + 2] / 255 : spec.metallicDefault;

      // Apply authentic cinema golden-hour grading & wet-asphalt rain-sheen conditioning
      if (spec.outName === 'asphalt_wet') {
        // Rich scenic damp motorway charcoal + reflective golden-hour rain sheen puddles!
        const puddleField = fbmP(u, v, 3, 3, 4, 4109);
        const puddle = smoothstep(0.58, 0.74, puddleField);
        const dampDarken = 0.54 * (1.0 - puddle * 0.36);
        r *= dampDarken;
        g *= dampDarken * 1.02;
        b *= dampDarken * 1.05;
        rough = clamp(rough * 0.78 * (1.0 - puddle) + 0.06 * puddle, 0.055, 0.74);
        nx *= 1.0 - puddle * 0.88;
        ny *= 1.0 - puddle * 0.88;
        nz = Math.sqrt(Math.max(0.05, 1.0 - nx * nx - ny * ny));
        metal = 0.03;
      } else if (spec.outName === 'basalt_cliff') {
        // Natural sunlit alpine granite/limestone cliff rock (keeps rich natural strata & warm sunlight response!)
        r *= 0.80;
        g *= 0.78;
        b *= 0.76;
        rough = clamp(rough * 0.92, 0.45, 0.92);
        metal = 0.03;
      } else if (spec.outName === 'meadow_grass') {
        // Lush sunlit coastal-alpine green meadow & rolling valley fields!
        r *= 0.78;
        g *= 0.98;
        b *= 0.62;
        rough = clamp(rough * 0.95, 0.62, 0.94);
        metal = 0.01;
      } else if (spec.outName === 'concrete_gantry') {
        r *= 0.82;
        g *= 0.81;
        b *= 0.80;
        rough = clamp(rough * 0.90, 0.42, 0.84);
        metal = 0.06;
      } else if (spec.outName === 'guardrail_steel') {
        r *= 0.82;
        g *= 0.84;
        b *= 0.86;
        rough = clamp(rough * 0.70, 0.22, 0.56);
        metal = clamp(Math.max(metal, 0.78), 0.0, 1.0);
      }

      albedoOut[idx] = Math.round(clamp(r, 0, 1) * 255);
      albedoOut[idx + 1] = Math.round(clamp(g, 0, 1) * 255);
      albedoOut[idx + 2] = Math.round(clamp(b, 0, 1) * 255);
      albedoOut[idx + 3] = 255;

      const nLen = Math.hypot(nx, ny, nz) || 1;
      normalOut[idx] = Math.round(clamp((nx / nLen) * 0.5 + 0.5, 0, 1) * 255);
      normalOut[idx + 1] = Math.round(clamp((ny / nLen) * 0.5 + 0.5, 0, 1) * 255);
      normalOut[idx + 2] = Math.round(clamp((nz / nLen) * 0.5 + 0.5, 0, 1) * 255);
      normalOut[idx + 3] = 255;

      // Opaque glTF 2.0 ORM (`A = 255` prevents Canvas 2D premultiplication alpha loss!)
      ormOut[idx] = Math.round(clamp(ao, 0, 1) * 255);
      ormOut[idx + 1] = Math.round(clamp(rough, 0, 1) * 255);
      ormOut[idx + 2] = Math.round(clamp(metal, 0, 1) * 255);
      ormOut[idx + 3] = 255;
    }
  }

  let totalBytes = 0;
  for (const [suffix, rawBuf, quality] of [
    ['albedo', albedoOut, 82],
    ['normal', normalOut, 88],
    ['orm', ormOut, 82],
  ]) {
    const img = sharp(rawBuf, { raw: { width: size, height: size, channels: 4 } });
    const webpFile = `${spec.outName}_${suffix}.webp`;
    const webpBuf = await img
      .clone()
      .webp({ quality, effort: 5, nearLossless: false })
      .toBuffer();

    fs.writeFileSync(path.join(dirs.r2AssetsDir, webpFile), webpBuf);
    fs.writeFileSync(path.join(dirs.localAssetsDir, webpFile), webpBuf);
    await img.clone().png({ compressionLevel: 9 }).toFile(path.join(dirs.rawDir, `${spec.outName}_${suffix}.png`));
    totalBytes += webpBuf.length;
  }

  console.log(
    `  [polyhaven-pbr] ${spec.outName.padEnd(16)} <- ${spec.polyId.padEnd(20)} ${size}x${size} -> ${(totalBytes / 1024).toFixed(1)} KB WebP (${Date.now() - t0}ms)`
  );
  return totalBytes;
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  const dirs = {
    rawDir: path.join(repoRoot, 'assets-raw', args.slug, 'textures'),
    r2AssetsDir: path.join(repoRoot, 'dist', 'r2', 'games', args.slug, `v${args.version}`, 'assets'),
    localAssetsDir: path.join(
      repoRoot,
      'apps',
      'web',
      'public',
      'wasm-local',
      args.slug,
      `v${args.version}`,
      'assets'
    ),
  };
  for (const d of Object.values(dirs)) fs.mkdirSync(d, { recursive: true });

  console.log(`[polyhaven-pbr] Downloading real CC0 scanned PBR maps from Poly Haven for ${args.slug} v${args.version}...`);

  const specs = [
    { outName: 'asphalt_wet', polyId: 'asphalt_track', size: 1024, metallicDefault: 0.03 },
    { outName: 'basalt_cliff', polyId: 'cliff_side', size: 1024, metallicDefault: 0.03 },
    { outName: 'meadow_grass', polyId: 'leafy_grass', size: 512, metallicDefault: 0.01 },
    { outName: 'concrete_gantry', polyId: 'brushed_concrete_04', size: 512, metallicDefault: 0.06 },
    { outName: 'guardrail_steel', polyId: 'metal_plate_02', size: 512, metallicDefault: 0.80 },
  ];

  let total = 0;
  const manifestMaterials = [];
  for (const s of specs) {
    total += await processPolyHavenMaterial(s, dirs);
    manifestMaterials.push({
      name: s.outName,
      size: s.size,
      maps: {
        albedo: `${s.outName}_albedo.webp`,
        normal: `${s.outName}_normal.webp`,
        orm: `${s.outName}_orm.webp`,
      },
    });
  }

  // Merge into pbr-manifest.json so car_paint & car_carbon entries stay synced cleanly
  const mPathR2 = path.join(dirs.r2AssetsDir, 'pbr-manifest.json');
  const mPathLocal = path.join(dirs.localAssetsDir, 'pbr-manifest.json');
  const existing = fs.existsSync(mPathR2) ? JSON.parse(fs.readFileSync(mPathR2, 'utf8')).materials ?? [] : [];
  const byName = new Map(existing.map((m) => [m.name, m]));
  for (const m of manifestMaterials) byName.set(m.name, m);
  const fullManifest = JSON.stringify(
    { schemaVersion: 1, slug: args.slug, version: args.version, materials: Array.from(byName.values()) },
    null,
    2
  );
  fs.writeFileSync(mPathR2, fullManifest);
  fs.writeFileSync(mPathLocal, fullManifest);
  console.log(`[polyhaven-pbr] Done! 5 real Poly Haven CC0 photographic PBR sets -> ${(total / 1024 / 1024).toFixed(2)} MB WebP.`);
}

main().catch((err) => {
  console.error('[polyhaven-pbr] ERROR:', err);
  process.exit(1);
});
