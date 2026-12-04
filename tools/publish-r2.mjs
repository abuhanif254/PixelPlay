#!/usr/bin/env node
/**
 * Spielcade 2.0 — Cloudflare R2 Versioned Immutable Asset Publisher (Parallel Concurrency=4)
 *
 * Uploads staged WASM binaries, Meshopt/Draco .glb models, WebP/KTX2 textures, and Opus audio
 * from `dist/r2/games/<slug>/v<version>/` to R2 bucket `spielcade-game-assets`
 * (mapped to `https://cdn.spielcade.com`) with strict immutable cache & MIME headers.
 *
 * Usage:
 *   node tools/publish-r2.mjs --slug cyber-canyon-drift --version 0.3.1 [--bucket spielcade-game-assets] [--dry-run]
 */

import fs from 'node:fs';
import path from 'node:path';
import { spawn } from 'node:child_process';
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
    concurrency: 2,
  };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === '--slug') args.slug = argv[++i];
    else if (a === '--version') args.version = argv[++i];
    else if (a === '--bucket') args.bucket = argv[++i];
    else if (a === '--dry-run') args.dryRun = true;
    else if (a === '--concurrency') args.concurrency = Math.max(1, Number(argv[++i]) || 4);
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

function runWranglerPut(cmdArgs) {
  return new Promise((resolve, reject) => {
    const child =
      process.platform === 'win32'
        ? spawn('cmd.exe', ['/d', '/s', '/c', 'pnpm', ...cmdArgs], {
            cwd: repoRoot,
            stdio: ['ignore', 'pipe', 'pipe'],
          })
        : spawn('pnpm', cmdArgs, { cwd: repoRoot, stdio: ['ignore', 'pipe', 'pipe'] });

    let stderr = '';
    child.stderr.on('data', (d) => {
      stderr += d.toString();
    });
    child.on('error', reject);
    child.on('close', (code) => {
      if (code === 0) resolve();
      else reject(new Error(`wrangler r2 put exited ${code}: ${stderr.slice(0, 400)}`));
    });
  });
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  const stageDir = path.join(repoRoot, 'dist', 'r2', 'games', args.slug, `v${args.version}`);

  if (!fs.existsSync(stageDir)) {
    throw new Error(`Stage directory not found: ${stageDir}. Run tools/build-wasm.mjs first.`);
  }

  const files = walkFiles(stageDir).filter((f) => !f.endsWith('.br') && !f.endsWith('.gz'));
  console.log(
    `[publish-r2] Publishing ${files.length} immutable artifact(s) to R2 bucket "${args.bucket}" (concurrency=${args.concurrency})...`
  );

  let cursor = 0;
  let uploaded = 0;

  const worker = async () => {
    while (cursor < files.length) {
      const filePath = files[cursor++];
      const rel = path.relative(stageDir, filePath).replace(/\\/g, '/');
      const objectKey = `games/${args.slug}/v${args.version}/${rel}`;
      const ext = path.extname(filePath).toLowerCase();
      const contentType = MIME_MAP[ext] || 'application/octet-stream';

      if (args.dryRun) {
        console.log(`  [DRY-RUN] https://cdn.spielcade.com/${objectKey} (${contentType})`);
        continue;
      }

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

      let lastErr = null;
      for (let attempt = 1; attempt <= 3; attempt++) {
        try {
          await runWranglerPut(cmdArgs);
          lastErr = null;
          break;
        } catch (err) {
          lastErr = err;
          if (attempt < 3) {
            console.warn(`  [retry ${attempt}/3] ${objectKey} after transient error...`);
            await new Promise((r) => setTimeout(r, attempt * 1500));
          }
        }
      }
      if (lastErr) throw lastErr;
      uploaded++;
      console.log(`  [${uploaded}/${files.length}] OK -> https://cdn.spielcade.com/${objectKey}`);
    }
  };

  await Promise.all(Array.from({ length: Math.min(args.concurrency, files.length) }, worker));
  console.log(`[publish-r2] Complete. CDN Base: https://cdn.spielcade.com/games/${args.slug}`);
}

main().catch((err) => {
  console.error('[publish-r2] ERROR:', err);
  process.exit(1);
});
