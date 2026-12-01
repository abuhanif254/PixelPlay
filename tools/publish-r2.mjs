#!/usr/bin/env node
/**
 * Spielcade 2.0 — Cloudflare R2 Versioned Immutable Asset Publisher
 *
 * Uploads staged WASM binaries, Meshopt/Draco .glb models, KTX2 textures, and Opus audio
 * from `dist/r2/games/<slug>/v<version>/` to R2 bucket `spielcade-game-assets`
 * (mapped to `https://cdn.spielcade.com`) with strict immutable cache & MIME headers.
 *
 * Usage:
 *   node tools/publish-r2.mjs --slug spielcade-foundry --version 0.1.0 [--bucket spielcade-game-assets] [--dry-run]
 */

import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const repoRoot = path.resolve(__dirname, '..');

const MIME_MAP = {
  '.wasm': 'application/wasm',
  '.js': 'application/javascript; charset=utf-8',
  '.mjs': 'application/javascript; charset=utf-8',
  '.glb': 'model/gltf-binary',
  '.ktx2': 'image/ktx2',
  '.opus': 'audio/opus',
  '.webm': 'video/webm',
  '.avif': 'image/avif',
  '.webp': 'image/webp',
  '.json': 'application/json; charset=utf-8',
  '.pak': 'application/octet-stream',
};

function parseArgs(argv) {
  const args = {
    slug: '',
    version: '0.1.0',
    bucket: process.env.R2_GAME_ASSETS_BUCKET || 'spielcade-game-assets',
    dryRun: false,
  };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === '--slug') args.slug = argv[++i];
    else if (a === '--version') args.version = argv[++i];
    else if (a === '--bucket') args.bucket = argv[++i];
    else if (a === '--dry-run') args.dryRun = true;
  }
  if (!args.slug) {
    throw new Error('Missing required --slug <game-slug>');
  }
  return args;
}

function walkFiles(dir, list = []) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) walkFiles(full, list);
    else list.push(full);
  }
  return list;
}

function main() {
  const args = parseArgs(process.argv.slice(2));
  const stageDir = path.join(repoRoot, 'dist', 'r2', 'games', args.slug, `v${args.version}`);

  if (!fs.existsSync(stageDir)) {
    throw new Error(`Stage directory not found: ${stageDir}. Run tools/build-wasm.mjs first.`);
  }

  const files = walkFiles(stageDir).filter((f) => !f.endsWith('.br') && !f.endsWith('.gz'));
  console.log(`[publish-r2] Publishing ${files.length} immutable artifact(s) to R2 bucket "${args.bucket}"...`);

  for (const filePath of files) {
    const rel = path.relative(stageDir, filePath).replace(/\\/g, '/');
    const objectKey = `games/${args.slug}/v${args.version}/${rel}`;
    const ext = path.extname(filePath).toLowerCase();
    const contentType = MIME_MAP[ext] || 'application/octet-stream';

    const cmdArgs = [
      '--filter',
      'web',
      'exec',
      'wrangler',
      'r2',
      'object',
      'put',
      `${args.bucket}/${objectKey}`,
      '--file',
      filePath,
      '--content-type',
      contentType,
      '--cache-control',
      'public, max-age=31536000, immutable',
      '--remote',
    ];

    if (args.dryRun) {
      console.log(`  [DRY-RUN] https://cdn.spielcade.com/${objectKey} (${contentType})`);
    } else {
      console.log(`  Uploading -> https://cdn.spielcade.com/${objectKey} (${contentType})`);
      if (process.platform === 'win32') {
        execFileSync('cmd.exe', ['/d', '/s', '/c', 'pnpm', ...cmdArgs], {
          cwd: repoRoot,
          stdio: 'inherit',
        });
      } else {
        execFileSync('pnpm', cmdArgs, { cwd: repoRoot, stdio: 'inherit' });
      }
    }
  }

  console.log(`[publish-r2] Complete. CDN Base: https://cdn.spielcade.com/games/${args.slug}`);
}

main();
