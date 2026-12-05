#!/usr/bin/env node
/**
 * Spielcade Engine v2.0 — Seamless PBR Texture Pack Baker (`tools/bake-pbr-pack.mjs`)
 *
 * Generates mathematically seamless (toroidal-wrapped) high-craft PBR material sets
 * into `assets-raw/<slug>/textures/` (lossless PNG) and conditioned WebP maps into
 * `dist/r2/games/<slug>/v<version>/assets/` + `apps/web/public/wasm-local/<slug>/v<version>/assets/`.
 *
 * Each material produces 3 aligned maps:
 *   - `<name>_albedo.webp`  (sRGB Base Color)
 *   - `<name>_normal.webp`  (Linear Tangent-Space OpenGL Normal Map: +X right, +Y up, +Z out)
 *   - `<name>_orm.webp`     (Linear Packed: R=AO, G=Roughness, B=Metallic, A=Wetness/Clearcoat)
 *
 * Swap any raw PNG in `assets-raw/<slug>/textures/` with Blender / Poly Haven / Substance
 * exports and re-run `pnpm spielcade:assets` — zero engine code changes required.
 *
 * Usage:
 *   node tools/bake-pbr-pack.mjs --slug cyber-canyon-drift --version 0.3.0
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
  const args = {
    slug: 'cyber-canyon-drift',
    version: '0.3.0',
    budgetMb: 6.0,
  };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === '--slug') args.slug = argv[++i];
    else if (a === '--version') args.version = argv[++i];
    else if (a === '--budget-mb') args.budgetMb = Number(argv[++i]);
    else if (a === '--only') {
      args.only = new Set(argv[++i].split(',').map((s) => s.trim()).filter(Boolean));
    }
  }
  return args;
}

// ============================================================================
// Deterministic Seamless Periodic Noise & Cellular Voronoi Primitives
// ============================================================================

function clamp(v, lo, hi) {
  return v < lo ? lo : v > hi ? hi : v;
}

function lerp(a, b, t) {
  return a + (b - a) * t;
}

function smoothstep(e0, e1, x) {
  const t = clamp((x - e0) / (e1 - e0), 0, 1);
  return t * t * (3 - 2 * t);
}

function hash2Periodic(ix, iy, px, py, seed) {
  const wx = ((ix % px) + px) % px;
  const wy = ((iy % py) + py) % py;
  let n = Math.imul(wx, 374761393) ^ Math.imul(wy, 668265263) ^ Math.imul(seed, 1442695041);
  n = Math.imul(n ^ (n >>> 13), 1274126177);
  n = n ^ (n >>> 16);
  return (n >>> 0) / 4294967295;
}

function valueNoisePeriodic(u, v, px, py, seed) {
  const x = u * px;
  const y = v * py;
  const ix = Math.floor(x);
  const iy = Math.floor(y);
  const fx = x - ix;
  const fy = y - iy;
  const sx = fx * fx * (3 - 2 * fx);
  const sy = fy * fy * (3 - 2 * fy);

  const a = hash2Periodic(ix, iy, px, py, seed);
  const b = hash2Periodic(ix + 1, iy, px, py, seed);
  const c = hash2Periodic(ix, iy + 1, px, py, seed);
  const d = hash2Periodic(ix + 1, iy + 1, px, py, seed);

  return lerp(lerp(a, b, sx), lerp(c, d, sx), sy);
}

function fbmPeriodic(u, v, basePx, basePy, octaves, seed, persistence = 0.5) {
  let val = 0;
  let amp = 0.5;
  let norm = 0;
  let px = basePx;
  let py = basePy;
  for (let o = 0; o < octaves; o++) {
    val += amp * valueNoisePeriodic(u, v, px, py, seed + o * 97);
    norm += amp;
    px *= 2;
    py *= 2;
    amp *= persistence;
  }
  return val / norm;
}

/**
 * Seamless periodic Voronoi cellular distance (returns { f1, f2, edge, cellId }).
 * `edge = f2 - f1` produces crisp realistic rock fractures and asphalt tar cracks.
 */
function voronoiPeriodic(u, v, px, py, seed, jitter = 0.88) {
  const x = u * px;
  const y = v * py;
  const ix = Math.floor(x);
  const iy = Math.floor(y);

  let f1 = 1e9;
  let f2 = 1e9;
  let bestId = 0;

  for (let dy = -1; dy <= 1; dy++) {
    for (let dx = -1; dx <= 1; dx++) {
      const cx = ix + dx;
      const cy = iy + dy;
      const jx = (hash2Periodic(cx, cy, px, py, seed) - 0.5) * jitter + 0.5;
      const jy = (hash2Periodic(cx, cy, px, py, seed + 131) - 0.5) * jitter + 0.5;
      const pxPos = cx + jx;
      const pyPos = cy + jy;
      const ddx = pxPos - x;
      const ddy = pyPos - y;
      const dist = Math.sqrt(ddx * ddx + ddy * ddy);
      if (dist < f1) {
        f2 = f1;
        f1 = dist;
        bestId = hash2Periodic(cx, cy, px, py, seed + 577);
      } else if (dist < f2) {
        f2 = dist;
      }
    }
  }
  return { f1, f2, edge: f2 - f1, cellId: bestId };
}

/**
 * Generates a mathematically seamless tangent-space normal map from a heightfield
 * using a wrapped 3x3 Scharr gradient operator (+X right, +Y up, +Z out).
 */
function bakeNormalFromHeight(height, size, strength) {
  const normal = new Uint8Array(size * size * 4);
  const at = (x, y) => {
    const wx = ((x % size) + size) % size;
    const wy = ((y % size) + size) % size;
    return height[wy * size + wx];
  };

  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const tl = at(x - 1, y - 1);
      const t = at(x, y - 1);
      const tr = at(x + 1, y - 1);
      const l = at(x - 1, y);
      const r = at(x + 1, y);
      const bl = at(x - 1, y + 1);
      const b = at(x, y + 1);
      const br = at(x + 1, y + 1);

      // Scharr kernel for rotationally isotropic, artifact-free gradients
      const gx = (3 * tr + 10 * r + 3 * br - (3 * tl + 10 * l + 3 * bl)) / 16.0;
      const gy = (3 * bl + 10 * b + 3 * br - (3 * tl + 10 * t + 3 * tr)) / 16.0;

      const nx = -gx * strength;
      const ny = gy * strength;
      const nz = 1.0;
      const invLen = 1.0 / Math.sqrt(nx * nx + ny * ny + nz * nz);

      const idx = (y * size + x) * 4;
      normal[idx] = Math.round(clamp(nx * invLen * 0.5 + 0.5, 0, 1) * 255);
      normal[idx + 1] = Math.round(clamp(ny * invLen * 0.5 + 0.5, 0, 1) * 255);
      normal[idx + 2] = Math.round(clamp(nz * invLen * 0.5 + 0.5, 0, 1) * 255);
      normal[idx + 3] = 255;
    }
  }
  return normal;
}

function linearToSrgbByte(lin) {
  const c = clamp(lin, 0, 1);
  const s = c <= 0.0031308 ? c * 12.92 : 1.055 * Math.pow(c, 1 / 2.4) - 0.055;
  return Math.round(clamp(s, 0, 1) * 255);
}

function byte(v) {
  return Math.round(clamp(v, 0, 1) * 255);
}

// ============================================================================
// 6 Studio-Grade Seamless PBR Material Generators
// ============================================================================

function generateAsphaltWet(size) {
  const albedo = new Uint8Array(size * size * 4);
  const orm = new Uint8Array(size * size * 4);
  const height = new Float32Array(size * size);

  for (let y = 0; y < size; y++) {
    const v = y / size;
    for (let x = 0; x < size; x++) {
      const u = x / size;
      const pIdx = y * size + x;
      const rgbaIdx = pIdx * 4;

      // Photorealistic smooth motorway tarmac: fine mineral bitumen aggregate + organic rain pools
      // (zero giant cobblestone/Voronoi polygon blocks!)
      const macroUndul = fbmPeriodic(u, v, 3, 3, 4, 11);
      const puddleField = fbmPeriodic(u, v, 2, 2, 4, 29);
      const medGrain = fbmPeriodic(u, v, 48, 48, 3, 73);
      const finePebble = valueNoisePeriodic(u, v, 192, 192, 191);
      const microGrit = valueNoisePeriodic(u, v, 384, 384, 307);
      const paverStreak = fbmPeriodic(u, v, 24, 3, 3, 419);

      // Subtle hairline longitudinal tar repair seam (rare, ultra-thin, realistic)
      const seamNoise = fbmPeriodic(u, v, 4, 8, 3, 521) * 0.04;
      const seamDist = Math.abs(((u + seamNoise) % 1.0) - 0.5);
      const hairlineSeam = (1.0 - smoothstep(0.002, 0.006, seamDist)) * smoothstep(0.45, 0.75, macroUndul);

      // Standing rain puddle sheets (glass-flat mirrors surrounded by damp satin tarmac)
      const wetness = smoothstep(0.48, 0.67, puddleField);
      const dampHalo = smoothstep(0.36, 0.58, puddleField);

      // Subtle aggregate micro-relief flattens cleanly into glass-smooth water inside puddles
      const rawH =
        macroUndul * 0.14 +
        medGrain * 0.24 +
        finePebble * 0.36 +
        microGrit * 0.26 -
        hairlineSeam * 0.18;
      height[pIdx] = lerp(rawH, 0.50, wetness * 0.96);

      // Rich dark monsoon motorway asphalt with realistic micro-aggregate sparkle
      const fleck = smoothstep(0.80, 0.97, finePebble) * 0.022;
      const dryBase = 0.036 + (medGrain - 0.5) * 0.014 + (paverStreak - 0.5) * 0.009 + fleck;
      const darkened = dryBase * lerp(1.0, 0.44, dampHalo * 0.60 + wetness * 0.40);
      const finalLum = darkened * (1.0 - hairlineSeam * 0.35);

      albedo[rgbaIdx] = linearToSrgbByte(finalLum * 0.94);
      albedo[rgbaIdx + 1] = linearToSrgbByte(finalLum * 1.0);
      albedo[rgbaIdx + 2] = linearToSrgbByte(finalLum * 1.15);
      albedo[rgbaIdx + 3] = 255;

      // glTF 2.0 standard opaque ORM (A=255 prevents Canvas2D premultiplication loss!)
      const ao = clamp(0.80 + rawH * 0.20 - hairlineSeam * 0.25, 0.45, 1.0);
      const dryRough = clamp(0.54 + (1.0 - finePebble) * 0.22 - paverStreak * 0.08, 0.40, 0.82);
      const rough = lerp(dryRough, 0.04, wetness);
      const dampRough = lerp(rough, 0.24, dampHalo * (1.0 - wetness) * 0.65);
      const metallic = lerp(0.03, 0.22, wetness);

      orm[rgbaIdx] = byte(ao);
      orm[rgbaIdx + 1] = byte(dampRough);
      orm[rgbaIdx + 2] = byte(metallic);
      orm[rgbaIdx + 3] = 255;
    }
  }

  const normal = bakeNormalFromHeight(height, size, 1.35);
  return { albedo, normal, orm };
}

function generateBasaltCliff(size) {
  const albedo = new Uint8Array(size * size * 4);
  const orm = new Uint8Array(size * size * 4);
  const height = new Float32Array(size * size);

  for (let y = 0; y < size; y++) {
    const v = y / size;
    for (let x = 0; x < size; x++) {
      const u = x / size;
      const pIdx = y * size + x;
      const rgbaIdx = pIdx * 4;

      // Natural dark Icelandic volcanic canyon rock: organic warped horizontal strata + soft eroded crags
      // (avoids artificial uniform Voronoi polygon/cobblestone borders!)
      const warpX = (fbmPeriodic(u, v, 3, 3, 4, 613) - 0.5) * 0.16;
      const warpY = (fbmPeriodic(u, v, 3, 3, 4, 647) - 0.5) * 0.14;
      const strataBroad = fbmPeriodic(u + warpX * 0.6, v + warpY, 3, 12, 5, 709, 0.54);
      const strataFine = fbmPeriodic(u + warpX, v + warpY * 0.8, 6, 32, 4, 773, 0.52);
      const cragMass = fbmPeriodic(u, v, 6, 6, 5, 821, 0.55);
      const shearRib = fbmPeriodic(u + warpX * 0.4, v, 16, 4, 4, 919, 0.5);
      const microStone = fbmPeriodic(u, v, 64, 64, 3, 1031);

      // Natural shadowed sedimentary overhang ledges
      const ledgeShadow = smoothstep(0.18, 0.46, strataFine) * 0.65 + 0.35;

      const h =
        strataBroad * 0.38 +
        cragMass * 0.28 +
        shearRib * 0.16 +
        strataFine * 0.12 +
        microStone * 0.06;
      height[pIdx] = h;

      // Vertical monsoon rainwater runoff streaks gleaming under moonlight
      const rainStreak = smoothstep(0.48, 0.80, fbmPeriodic(u, v, 18, 3, 4, 1151));
      const lichenMask = smoothstep(0.64, 0.86, fbmPeriodic(u, v, 10, 10, 3, 1277)) * ledgeShadow;

      const rockLuma = lerp(0.018, 0.068, smoothstep(0.22, 0.82, strataBroad * 0.60 + cragMass * 0.40));
      let r = rockLuma * 0.84;
      let g = rockLuma * 0.96;
      let b = rockLuma * 1.18;

      r = lerp(r, 0.022, lichenMask * 0.32);
      g = lerp(g, 0.044, lichenMask * 0.32);
      b = lerp(b, 0.050, lichenMask * 0.32);

      const wetDark = lerp(1.0, 0.58, rainStreak * 0.65);
      r *= wetDark * ledgeShadow;
      g *= wetDark * ledgeShadow;
      b *= wetDark * ledgeShadow;

      albedo[rgbaIdx] = linearToSrgbByte(r);
      albedo[rgbaIdx + 1] = linearToSrgbByte(g);
      albedo[rgbaIdx + 2] = linearToSrgbByte(b);
      albedo[rgbaIdx + 3] = 255;

      const ao = clamp(0.42 + ledgeShadow * 0.48 + (microStone - 0.5) * 0.14, 0.25, 1.0);
      const rough = lerp(0.86, 0.22, rainStreak * 0.78);
      const metallic = 0.05;

      orm[rgbaIdx] = byte(ao);
      orm[rgbaIdx + 1] = byte(rough);
      orm[rgbaIdx + 2] = byte(metallic);
      orm[rgbaIdx + 3] = 255;
    }
  }

  const normal = bakeNormalFromHeight(height, size, 3.8);
  return { albedo, normal, orm };
}

function generateGuardrailSteel(size) {
  const albedo = new Uint8Array(size * size * 4);
  const orm = new Uint8Array(size * size * 4);
  const height = new Float32Array(size * size);

  for (let y = 0; y < size; y++) {
    const v = y / size;
    for (let x = 0; x < size; x++) {
      const u = x / size;
      const pIdx = y * size + x;
      const rgbaIdx = pIdx * 4;

      // Corrugated W-beam guardrail horizontal ribs (along V) + splice joints (along U)
      const wBeam = 0.5 + 0.5 * Math.sin(u * Math.PI * 6.0);
      const brush = fbmPeriodic(u, v, 8, 96, 3, 1409);
      const grime = fbmPeriodic(u, v, 6, 12, 4, 1511);

      // Vertical steel section splice seam & mounting bolts
      const jointDist = Math.abs(((v * 4.0) % 1.0) - 0.5);
      const jointGroove = 1.0 - smoothstep(0.46, 0.495, jointDist);
      const seam = 1.0 - jointGroove;
      const boltU = Math.abs(((u * 3.0) % 1.0) - 0.5);
      const boltV = Math.abs(((v * 4.0) % 1.0) - 0.08);
      const bolt = 1.0 - smoothstep(0.032, 0.048, Math.sqrt(boltU * boltU + boltV * boltV));

      height[pIdx] = wBeam * 0.55 + brush * 0.12 - seam * 0.35 + bolt * 0.28;

      const steelVal = lerp(0.068, 0.135, brush * 0.5 + wBeam * 0.5) * (1.0 - grime * 0.32) * (1.0 - seam * 0.45);
      albedo[rgbaIdx] = linearToSrgbByte(steelVal * 0.88);
      albedo[rgbaIdx + 1] = linearToSrgbByte(steelVal * 0.98);
      albedo[rgbaIdx + 2] = linearToSrgbByte(steelVal * 1.15);
      albedo[rgbaIdx + 3] = 255;

      const ao = clamp(0.92 - seam * 0.45 - (1.0 - wBeam) * 0.16, 0.35, 1.0);
      const rough = clamp(0.24 + grime * 0.26 + (1.0 - brush) * 0.10, 0.18, 0.65);
      const metallic = clamp(0.88 - grime * 0.34, 0.35, 0.94);

      orm[rgbaIdx] = byte(ao);
      orm[rgbaIdx + 1] = byte(rough);
      orm[rgbaIdx + 2] = byte(metallic);
      orm[rgbaIdx + 3] = 255;
    }
  }

  const normal = bakeNormalFromHeight(height, size, 4.2);
  return { albedo, normal, orm };
}

function generateConcreteGantry(size) {
  const albedo = new Uint8Array(size * size * 4);
  const orm = new Uint8Array(size * size * 4);
  const height = new Float32Array(size * size);

  for (let y = 0; y < size; y++) {
    const v = y / size;
    for (let x = 0; x < size; x++) {
      const u = x / size;
      const pIdx = y * size + x;
      const rgbaIdx = pIdx * 4;

      // Industrial brutalist architectural titanium-concrete formwork panels (4x4 grid)
      const pu = (u * 4.0) % 1.0;
      const pv = (v * 4.0) % 1.0;
      const edgeU = Math.min(pu, 1.0 - pu);
      const edgeV = Math.min(pv, 1.0 - pv);
      const bevel = smoothstep(0.015, 0.045, Math.min(edgeU, edgeV));

      // Formwork tie-rod corner dimples
      const du = Math.min(Math.abs(pu - 0.18), Math.abs(pu - 0.82));
      const dv = Math.min(Math.abs(pv - 0.18), Math.abs(pv - 0.82));
      const dimple = 1.0 - smoothstep(0.022, 0.036, Math.sqrt(du * du + dv * dv));

      const grain = fbmPeriodic(u, v, 32, 32, 4, 1621);
      const streak = fbmPeriodic(u, v, 16, 4, 3, 1733);

      height[pIdx] = bevel * 0.60 + grain * 0.24 - dimple * 0.32;

      const base = lerp(0.042, 0.095, grain * 0.65 + streak * 0.35) * lerp(0.55, 1.0, bevel) * (1.0 - dimple * 0.35);
      albedo[rgbaIdx] = linearToSrgbByte(base * 0.90);
      albedo[rgbaIdx + 1] = linearToSrgbByte(base * 0.98);
      albedo[rgbaIdx + 2] = linearToSrgbByte(base * 1.15);
      albedo[rgbaIdx + 3] = 255;

      const ao = clamp(0.45 + bevel * 0.55 - dimple * 0.30, 0.25, 1.0);
      const rough = clamp(0.36 + (1.0 - streak) * 0.34, 0.28, 0.78);
      const metallic = clamp(0.52 + grain * 0.22 - (1.0 - bevel) * 0.25, 0.20, 0.80);

      orm[rgbaIdx] = byte(ao);
      orm[rgbaIdx + 1] = byte(rough);
      orm[rgbaIdx + 2] = byte(metallic);
      orm[rgbaIdx + 3] = 255;
    }
  }

  const normal = bakeNormalFromHeight(height, size, 4.5);
  return { albedo, normal, orm };
}

function generateCarCarbon(size) {
  const albedo = new Uint8Array(size * size * 4);
  const orm = new Uint8Array(size * size * 4);
  const height = new Float32Array(size * size);

  const cells = 32; // crisp 2x2 twill weave tiles seamlessly
  for (let y = 0; y < size; y++) {
    const v = y / size;
    for (let x = 0; x < size; x++) {
      const u = x / size;
      const pIdx = y * size + x;
      const rgbaIdx = pIdx * 4;

      const gx = u * cells;
      const gy = v * cells;
      const cx = Math.floor(gx);
      const cy = Math.floor(gy);
      const fx = gx - cx;
      const fy = gy - cy;

      // 2x2 twill weave phase pattern: ((cx + cy) % 4) < 2 => horizontal warp, else vertical weft
      const isWarp = (((cx + cy) % 4) + 4) % 4 < 2;
      const profile = isWarp
        ? Math.sin(fy * Math.PI) * (0.72 + 0.28 * Math.sin(fx * Math.PI))
        : Math.sin(fx * Math.PI) * (0.72 + 0.28 * Math.sin(fy * Math.PI));

      const filament = isWarp
        ? 0.5 + 0.5 * Math.sin(fy * Math.PI * 8.0)
        : 0.5 + 0.5 * Math.sin(fx * Math.PI * 8.0);

      height[pIdx] = profile * 0.82 + filament * 0.18;

      const sheen = isWarp ? 0.055 : 0.026;
      const col = sheen * (0.55 + 0.45 * profile) + filament * 0.008;
      albedo[rgbaIdx] = linearToSrgbByte(col * 0.95);
      albedo[rgbaIdx + 1] = linearToSrgbByte(col * 1.0);
      albedo[rgbaIdx + 2] = linearToSrgbByte(col * 1.12);
      albedo[rgbaIdx + 3] = 255;

      const ao = clamp(0.62 + profile * 0.38, 0.55, 1.0);
      const rough = clamp(isWarp ? 0.22 : 0.30, 0.16, 0.40);
      const metallic = isWarp ? 0.46 : 0.32;

      orm[rgbaIdx] = byte(ao);
      orm[rgbaIdx + 1] = byte(rough);
      orm[rgbaIdx + 2] = byte(metallic);
      orm[rgbaIdx + 3] = 255;
    }
  }

  const normal = bakeNormalFromHeight(height, size, 3.0);
  return { albedo, normal, orm };
}

function generateCarPaint(size) {
  const albedo = new Uint8Array(size * size * 4);
  const orm = new Uint8Array(size * size * 4);
  const height = new Float32Array(size * size);

  for (let y = 0; y < size; y++) {
    const v = y / size;
    for (let x = 0; x < size; x++) {
      const u = x / size;
      const pIdx = y * size + x;
      const rgbaIdx = pIdx * 4;

      // High-frequency metallic paint flake sparkle + ultra-subtle orange-peel automotive clearcoat
      const flake = valueNoisePeriodic(u, v, 128, 128, 2111);
      const sparkle = smoothstep(0.72, 0.98, valueNoisePeriodic(u, v, 256, 256, 2237));
      const orangePeel = fbmPeriodic(u, v, 16, 16, 3, 2341);

      height[pIdx] = orangePeel * 0.55 + flake * 0.45;

      // Neutral Bright Metallic-Pearl Automotive Flake Base: multiplied by per-car `inst_tint` so
      // Player (Ferrari Crimson) + 6 AI Supercars (Pearl White, Giallo Gold, Cobalt Blue, Emerald,
      // Sunset Orange, Titanium) all share 1 single high-craft metallic clearcoat PBR texture!
      const r = 0.78 + flake * 0.10 + sparkle * 0.12;
      const g = 0.80 + flake * 0.10 + sparkle * 0.12;
      const b = 0.84 + flake * 0.10 + sparkle * 0.12;

      albedo[rgbaIdx] = linearToSrgbByte(Math.min(r, 1.0));
      albedo[rgbaIdx + 1] = linearToSrgbByte(Math.min(g, 1.0));
      albedo[rgbaIdx + 2] = linearToSrgbByte(Math.min(b, 1.0));
      albedo[rgbaIdx + 3] = 255;

      // True automotive clearcoat ORM: basecoat metallic ~0.36..0.48 so vivid color holds from every angle!
      orm[rgbaIdx] = byte(0.96 + orangePeel * 0.04);
      orm[rgbaIdx + 1] = byte(clamp(0.16 + (1.0 - flake) * 0.07 - sparkle * 0.04, 0.11, 0.26));
      orm[rgbaIdx + 2] = byte(clamp(0.36 + flake * 0.08 + sparkle * 0.06, 0.34, 0.50));
      orm[rgbaIdx + 3] = 255;
    }
  }

  const normal = bakeNormalFromHeight(height, size, 0.65);
  return { albedo, normal, orm };
}

// ============================================================================
// Main Baker Execution
// ============================================================================

async function writeMaterialSet(name, size, generator, dirs) {
  const t0 = Date.now();
  const { albedo, normal, orm } = generator(size);

  const maps = [
    { suffix: 'albedo', data: albedo, quality: 86, lossless: false },
    { suffix: 'normal', data: normal, quality: 92, lossless: false },
    { suffix: 'orm', data: orm, quality: 90, lossless: false },
  ];

  let totalWebpBytes = 0;
  const manifestEntry = { name, size, maps: {} };

  for (const m of maps) {
    const fileStem = `${name}_${m.suffix}`;
    const rawPngPath = path.join(dirs.rawDir, `${fileStem}.png`);
    const webpFile = `${fileStem}.webp`;
    const r2WebpPath = path.join(dirs.r2AssetsDir, webpFile);
    const localWebpPath = path.join(dirs.localAssetsDir, webpFile);

    const img = sharp(Buffer.from(m.data.buffer), {
      raw: { width: size, height: size, channels: 4 },
    });

    // Write lossless PNG source into assets-raw/ for Blender/artist editing
    await img.clone().png({ compressionLevel: 9 }).toFile(rawPngPath);

    // Write edge-optimized WebP for Cloudflare R2 & local worker preview
    const webpBuf = await img
      .clone()
      .webp({ quality: m.quality, effort: 5, nearLossless: m.suffix === 'normal' })
      .toBuffer();

    fs.writeFileSync(r2WebpPath, webpBuf);
    fs.writeFileSync(localWebpPath, webpBuf);
    totalWebpBytes += webpBuf.length;
    manifestEntry.maps[m.suffix] = webpFile;
  }

  const elapsed = Date.now() - t0;
  console.log(
    `  [bake-pbr] ${name.padEnd(16)} ${size}x${size} -> ${(totalWebpBytes / 1024).toFixed(1)} KB WebP (${elapsed}ms)`
  );
  return { totalWebpBytes, manifestEntry };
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

  for (const d of Object.values(dirs)) {
    fs.mkdirSync(d, { recursive: true });
  }

  console.log(`[bake-pbr] Baking 6 seamless PBR material packs for ${args.slug} v${args.version}...`);

  const specs = [
    ['asphalt_wet', 1024, generateAsphaltWet],
    ['basalt_cliff', 1024, generateBasaltCliff],
    ['guardrail_steel', 512, generateGuardrailSteel],
    ['concrete_gantry', 512, generateConcreteGantry],
    ['car_carbon', 512, generateCarCarbon],
    ['car_paint', 512, generateCarPaint],
  ];

  let grandTotalBytes = 0;
  const existingManifestPath = path.join(dirs.r2AssetsDir, 'pbr-manifest.json');
  const existingMap = new Map();
  if (args.only && fs.existsSync(existingManifestPath)) {
    const prev = JSON.parse(fs.readFileSync(existingManifestPath, 'utf8'));
    for (const m of prev.materials ?? []) {
      existingMap.set(m.name, m);
    }
  }

  const materials = [];
  const handled = new Set();
  for (const [name, size, gen] of specs) {
    handled.add(name);
    if (args.only && !args.only.has(name)) {
      if (existingMap.has(name)) {
        const entry = existingMap.get(name);
        materials.push(entry);
        for (const f of Object.values(entry.maps ?? {})) {
          const fp = path.join(dirs.r2AssetsDir, f);
          if (fs.existsSync(fp)) grandTotalBytes += fs.statSync(fp).size;
        }
      }
      continue;
    }
    const res = await writeMaterialSet(name, size, gen, dirs);
    grandTotalBytes += res.totalWebpBytes;
    materials.push(res.manifestEntry);
  }
  // Preserve extra Poly Haven packs (like `meadow_grass`) present in existing manifest
  if (args.only) {
    for (const [name, entry] of existingMap.entries()) {
      if (!handled.has(name)) {
        materials.push(entry);
        for (const f of Object.values(entry.maps ?? {})) {
          const fp = path.join(dirs.r2AssetsDir, f);
          if (fs.existsSync(fp)) grandTotalBytes += fs.statSync(fp).size;
        }
      }
    }
  }

  const pbrManifest = {
    schemaVersion: 1,
    slug: args.slug,
    version: args.version,
    materials,
  };
  const manifestJson = JSON.stringify(pbrManifest, null, 2);
  fs.writeFileSync(path.join(dirs.r2AssetsDir, 'pbr-manifest.json'), manifestJson);
  fs.writeFileSync(path.join(dirs.localAssetsDir, 'pbr-manifest.json'), manifestJson);

  const totalMb = grandTotalBytes / (1024 * 1024);
  console.log(
    `[bake-pbr] Complete! 18 seamless PBR WebP maps -> ${totalMb.toFixed(2)} MB (Budget <= ${args.budgetMb.toFixed(2)} MB)`
  );
  if (totalMb > args.budgetMb) {
    throw new Error(`PBR ASSET BUDGET EXCEEDED: ${totalMb.toFixed(2)} MB > ${args.budgetMb} MB`);
  }
}

main().catch((err) => {
  console.error('[bake-pbr] ERROR:', err);
  process.exit(1);
});
