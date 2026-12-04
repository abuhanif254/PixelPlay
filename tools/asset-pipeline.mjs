#!/usr/bin/env node
/**
 * Spielcade 2.0 — Automated 3D Asset Conditioning Pipeline (`tools/asset-pipeline.mjs`)
 *
 * Processes raw Blender `.glb` models, PBR textures, and audio stems into
 * edge-ready compressed assets staged for Cloudflare R2 (`cdn.spielcade.com`):
 *   - Geometry: `gltfpack -cc -kn -km` (Meshopt quantization + vertex cache) if installed
 *   - Textures: `toktx --t2 --encode etc1s/uastc` (KTX2 GPU compression) if installed
 *   - Audio:    `ffmpeg -c:a libopus -b:a 64k` if installed
 *   - Compression & Budget Gate: Brotli-11 size reporting + hard asset cap check
 *
 * Usage:
 *   pnpm spielcade:assets -- --slug cyber-canyon-drift --version 0.2.0 --src assets-raw/cyber-canyon-drift
 */

import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';
import { execFileSync, spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const repoRoot = path.resolve(__dirname, '..');

function parseArgs(argv) {
  const args = {
    slug: '',
    version: '0.2.0',
    src: '',
    budgetMb: 12,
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

function main() {
  const args = parseArgs(process.argv.slice(2));
  const stageDir = path.join(repoRoot, 'dist', 'r2', 'games', args.slug, `v${args.version}`, 'assets');
  fs.mkdirSync(stageDir, { recursive: true });

  const hasGltfpack = hasTool('gltfpack');
  const hasToktx = hasTool('toktx');
  const hasFfmpeg = hasTool('ffmpeg');

  console.log('[asset-pipeline] Tool probe:', {
    gltfpack: hasGltfpack,
    toktx: hasToktx,
    ffmpeg: hasFfmpeg,
  });

  if (!fs.existsSync(args.src)) {
    console.log(
      `[asset-pipeline] Source directory not found (${args.src}). Nothing external to condition — procedural/embedded meshes ready.`
    );
    return;
  }

  let totalBrotliBytes = 0;
  for (const entry of fs.readdirSync(args.src, { withFileTypes: true })) {
    if (!entry.isFile()) continue;
    const inFile = path.join(args.src, entry.name);
    const ext = path.extname(entry.name).toLowerCase();
    const base = path.basename(entry.name, ext);

    let outFile = path.join(stageDir, entry.name);

    if (ext === '.glb' || ext === '.gltf') {
      outFile = path.join(stageDir, `${base}.glb`);
      if (hasGltfpack) {
        execFileSync('gltfpack', ['-i', inFile, '-o', outFile, '-cc', '-kn', '-km'], { stdio: 'inherit' });
      } else {
        fs.copyFileSync(inFile, outFile);
      }
    } else if (ext === '.png' || ext === '.jpg' || ext === '.jpeg') {
      if (hasToktx) {
        outFile = path.join(stageDir, `${base}.ktx2`);
        const isNormal = base.toLowerCase().includes('normal');
        const flags = isNormal
          ? ['--t2', '--encode', 'uastc', '--zcmp', '18', '--genmipmap', '--assign_oetf', 'linear']
          : ['--t2', '--encode', 'etc1s', '--clevel', '3', '--qlevel', '160', '--genmipmap'];
        execFileSync('toktx', [...flags, outFile, inFile], { stdio: 'inherit' });
      } else {
        fs.copyFileSync(inFile, outFile);
      }
    } else if (ext === '.wav' || ext === '.mp3') {
      if (hasFfmpeg) {
        outFile = path.join(stageDir, `${base}.opus`);
        execFileSync('ffmpeg', ['-y', '-i', inFile, '-c:a', 'libopus', '-b:a', '64k', outFile], {
          stdio: 'inherit',
        });
      } else {
        fs.copyFileSync(inFile, outFile);
      }
    } else {
      fs.copyFileSync(inFile, outFile);
    }

    const buf = fs.readFileSync(outFile);
    const br = zlib.brotliCompressSync(buf, {
      params: { [zlib.constants.BROTLI_PARAM_QUALITY]: 11 },
    });
    totalBrotliBytes += br.length;
    console.log(
      `  [staged] ${path.basename(outFile)} -> Raw: ${(buf.length / 1024).toFixed(1)} KB | Brotli-11: ${(br.length / 1024).toFixed(1)} KB`
    );
  }

  const totalMb = totalBrotliBytes / (1024 * 1024);
  console.log(`[asset-pipeline] Total conditioned assets: ${totalMb.toFixed(2)} MB Brotli (Budget <= ${args.budgetMb} MB)`);
  if (totalMb > args.budgetMb) {
    throw new Error(`ASSET BUDGET GATE FAILED: ${totalMb.toFixed(2)} MB exceeds ${args.budgetMb} MB`);
  }
}

main();
