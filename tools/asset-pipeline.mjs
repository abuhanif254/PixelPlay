#!/usr/bin/env node
/**
 * Spielcade Engine v2.0 — Automated 3D Asset Conditioning Pipeline (`tools/asset-pipeline.mjs`)
 *
 * Processes raw Blender `.glb` models, PBR textures (`.png`/`.jpg`/`.webp`), and audio stems
 * from `assets-raw/<slug>/` into edge-ready compressed assets staged for BOTH:
 *   - Cloudflare R2 (`dist/r2/games/<slug>/v<version>/assets/`)
 *   - Local Dev Worker (`apps/web/public/wasm-local/<slug>/v<version>/assets/`)
 *
 * Conditioning passes:
 *   - Geometry: `gltfpack -cc -kn -km` (Meshopt quantization + vertex cache) if installed
 *   - Textures: `toktx --t2` (KTX2) if installed, OR `sharp` WebP (near-lossless for Normal maps)
 *   - Audio:    `ffmpeg -c:a libopus -b:a 64k` if installed
 *   - Budget Gate: Hard asset cap check (default <= 6.0 MB)
 *
 * Usage:
 *   pnpm spielcade:assets -- --slug cyber-canyon-drift --version 0.3.0
 */

import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
import { execFileSync, spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const repoRoot = path.resolve(__dirname, '..');

const require = createRequire(import.meta.url);
let sharp = null;
try {
  sharp = require(path.join(repoRoot, 'apps', 'web', 'node_modules', 'sharp'));
} catch {
  sharp = null;
}

function parseArgs(argv) {
  const args = {
    slug: '',
    version: '0.3.0',
    src: '',
    budgetMb: 6.0,
  };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === '--slug') args.slug = argv[++i];
    else if (a === '--version') args.version = argv[++i];
    else if (a === '--src') args.src = argv[++i];
    else if (a === '--budget-mb') args.budgetMb = Number(argv[++i]);
  }
  if (!args.slug) throw new Error('Missing required --slug <game-slug>');
  if (!args.src) args.src = path.join(repoRoot, 'assets-raw', args.slug);
  return args;
}

function hasTool(cmd) {
  const finder = process.platform === 'win32' ? 'where' : 'which';
  return spawnSync(finder, [cmd], { stdio: 'ignore' }).status === 0;
}

function walkFiles(dir, out = []) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) walkFiles(full, out);
    else if (entry.isFile()) out.push(full);
  }
  return out;
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  const stageDir = path.join(repoRoot, 'dist', 'r2', 'games', args.slug, `v${args.version}`, 'assets');
  const localDir = path.join(
    repoRoot,
    'apps',
    'web',
    'public',
    'wasm-local',
    args.slug,
    `v${args.version}`,
    'assets'
  );
  fs.mkdirSync(stageDir, { recursive: true });
  fs.mkdirSync(localDir, { recursive: true });

  const hasGltfpack = hasTool('gltfpack');
  const hasToktx = hasTool('toktx');
  const hasFfmpeg = hasTool('ffmpeg');

  console.log('[asset-pipeline] Tool probe:', {
    gltfpack: hasGltfpack,
    toktx: hasToktx,
    sharpWebp: Boolean(sharp),
    ffmpeg: hasFfmpeg,
  });

  if (!fs.existsSync(args.src)) {
    console.log(
      `[asset-pipeline] Source directory not found (${args.src}). Run tools/bake-pbr-pack.mjs or drop Blender .glb/textures first.`
    );
    return;
  }

  const files = walkFiles(args.src);
  let totalWireBytes = 0;

  for (const inFile of files) {
    const ext = path.extname(inFile).toLowerCase();
    const base = path.basename(inFile, ext);
    let outName = path.basename(inFile);
    let outFile = path.join(stageDir, outName);

    if (ext === '.glb' || ext === '.gltf') {
      outName = `${base}.glb`;
      outFile = path.join(stageDir, outName);
      if (hasGltfpack) {
        execFileSync('gltfpack', ['-i', inFile, '-o', outFile, '-cc', '-kn', '-km'], { stdio: 'inherit' });
      } else {
        fs.copyFileSync(inFile, outFile);
      }
    } else if (ext === '.png' || ext === '.jpg' || ext === '.jpeg') {
      const isNormal = base.toLowerCase().includes('normal');
      if (sharp) {
        outName = `${base}.webp`;
        outFile = path.join(stageDir, outName);
        await sharp(inFile)
          .webp({
            quality: isNormal ? 92 : 86,
            effort: 5,
            nearLossless: isNormal,
          })
          .toFile(outFile);
      } else if (hasToktx) {
        outName = `${base}.ktx2`;
        outFile = path.join(stageDir, outName);
        const flags = isNormal
          ? ['--t2', '--encode', 'uastc', '--zcmp', '18', '--genmipmap', '--assign_oetf', 'linear']
          : ['--t2', '--encode', 'etc1s', '--clevel', '3', '--qlevel', '160', '--genmipmap'];
        execFileSync('toktx', [...flags, outFile, inFile], { stdio: 'inherit' });
      } else {
        fs.copyFileSync(inFile, outFile);
      }
    } else if (ext === '.wav' || ext === '.mp3') {
      if (hasFfmpeg) {
        outName = `${base}.opus`;
        outFile = path.join(stageDir, outName);
        execFileSync('ffmpeg', ['-y', '-i', inFile, '-c:a', 'libopus', '-b:a', '64k', outFile], {
          stdio: 'inherit',
        });
      } else {
        fs.copyFileSync(inFile, outFile);
      }
    } else {
      fs.copyFileSync(inFile, outFile);
    }

    // Mirror into local dev preview folder
    fs.copyFileSync(outFile, path.join(localDir, outName));

    const stat = fs.statSync(outFile);
    totalWireBytes += stat.size;
    console.log(`  [staged] ${outName.padEnd(28)} -> ${(stat.size / 1024).toFixed(1)} KB`);
  }

  const totalMb = totalWireBytes / (1024 * 1024);
  console.log(
    `[asset-pipeline] Total conditioned assets: ${totalMb.toFixed(2)} MB (Budget <= ${args.budgetMb.toFixed(2)} MB)`
  );
  if (totalMb > args.budgetMb) {
    throw new Error(`ASSET BUDGET GATE FAILED: ${totalMb.toFixed(2)} MB exceeds ${args.budgetMb} MB`);
  }
}

main().catch((err) => {
  console.error('[asset-pipeline] ERROR:', err);
  process.exit(1);
});
