#!/usr/bin/env node
/**
 * Spielcade 2.0 — Zero-Touch Exclusive 3D Game Plugin Scaffolder
 *
 * Usage:
 *   pnpm spielcade:new-game <slug> --title "Cyber-Canyon Drift" --category "3D Racing" --engine rust|cpp [--accent "#00E5FF"]
 *
 * Scaffolds `games/<slug>/manifest.json` + handcrafted editorial markdown templates
 * and automatically regenerates `games/registry.ts` — ZERO edits to `apps/web/` required!
 */

import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const repoRoot = path.resolve(__dirname, '..');

function parseArgs(argv) {
  const args = {
    slug: '',
    title: '',
    category: '3D Originals',
    engine: 'rust-wgpu',
    accent: '#00E5FF',
  };

  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (!a.startsWith('--') && !args.slug) args.slug = a.toLowerCase().trim();
    else if (a === '--title') args.title = argv[++i];
    else if (a === '--category') args.category = argv[++i];
    else if (a === '--engine') {
      const val = argv[++i];
      args.engine = val === 'cpp' || val === 'cpp-emscripten' ? 'cpp-emscripten' : 'rust-wgpu';
    } else if (a === '--accent') args.accent = argv[++i];
  }

  if (!args.slug || !/^[a-z0-9]+(?:-[a-z0-9]+)*$/.test(args.slug)) {
    throw new Error('Provide a lowercase kebab-case slug, e.g.: pnpm spielcade:new-game cyber-canyon-drift');
  }

  if (!args.title) {
    args.title = args.slug
      .split('-')
      .map((w) => w.charAt(0).toUpperCase() + w.slice(1))
      .join(' ');
  }

  return args;
}

function hexToGlow(hex) {
  const clean = hex.replace('#', '');
  const r = parseInt(clean.slice(0, 2), 16);
  const g = parseInt(clean.slice(2, 4), 16);
  const b = parseInt(clean.slice(4, 6), 16);
  return `rgba(${r}, ${g}, ${b}, 0.35)`;
}

function main() {
  const args = parseArgs(process.argv.slice(2));
  const pluginDir = path.join(repoRoot, 'games', args.slug);
  const contentDir = path.join(pluginDir, 'content');

  if (fs.existsSync(pluginDir)) {
    throw new Error(`Plugin directory already exists: games/${args.slug}`);
  }

  fs.mkdirSync(contentDir, { recursive: true });

  const manifest = {
    schemaVersion: 1,
    slug: args.slug,
    title: args.title,
    category: args.category,
    status: 'active',
    developer: 'Spielcade Studio',
    releaseDate: new Date().toISOString().split('T')[0],
    aspectRatio: '16:9',
    orientation: 'landscape',
    coverImage: '/og-default.jpg',
    screenshots: [],
    tags: [args.category, 'WebGPU', 'WebAssembly', '60FPS'],
    keyboardControls: {
      'W / S': 'Throttle / Brake',
      'A / D': 'Steer',
      Space: 'Drift / Action',
      R: 'Instant Restart',
    },
    gamepadControls: {
      'RT / LT': 'Accelerate / Brake',
      'Left Stick': 'Precision Steering',
      A: 'Engage Drift',
    },
    touchControls: {
      'Left / Right': 'Steer',
      'Hold Right': 'Boost',
    },
    theme: {
      accent: args.accent,
      accentGlow: hexToGlow(args.accent),
    },
    runtime: {
      engine: args.engine,
      wasmVersion: '0.1.0',
      assetCdnBase: `/wasm-local/${args.slug}`,
      wasmEntrypoint: 'game.wasm',
      jsGlueEntrypoint: 'game.js',
      webgl2WasmEntrypoint: 'game_webgl2.wasm',
      webgl2JsGlue: 'game_webgl2.js',
      bootstrapBudgetKb: 1536,
      isolationMode: 'offscreen-worker',
      supportsWebGpu: true,
      supportsWebGl2Fallback: true,
      requiresPointerLock: false,
      supportsGamepad: true,
      targetFps: 60,
    },
    antiCheat: {
      scoreMode: 'higher-is-better',
      minRunDurationMs: 3000,
      maxScorePerSecond: 5000,
      maxAbsoluteScore: 10000000,
    },
    editorial: {
      tagline: `${args.title} — custom-built 3D WebAssembly & WebGPU original for Spielcade.`,
      lore: 'Replace content/lore.md with handcrafted worldbuilding and narrative dossier.',
      mechanics: 'Replace content/mechanics.md with authentic gameplay systems and leaderboard tactics.',
      tips: [
        'Use R for zero-latency run resets when chasing top leaderboard splits.',
        'Enable the Telemetry HUD to monitor live FPS and GPU frame times.',
      ],
      changelog: [
        {
          version: '0.1.0',
          date: new Date().toISOString().split('T')[0],
          notes: ['Initial Spielcade 2.0 WebAssembly plugin scaffold.'],
        },
      ],
    },
  };

  fs.writeFileSync(path.join(pluginDir, 'manifest.json'), JSON.stringify(manifest, null, 2) + '\n');
  fs.writeFileSync(
    path.join(contentDir, 'lore.md'),
    `${args.title} takes place inside an exclusive custom-rendered 3D universe engineered natively in Rust/C++ WebAssembly for Spielcade.\n`
  );
  fs.writeFileSync(
    path.join(contentDir, 'mechanics.md'),
    `Master precision timing, momentum conservation, and clean line execution in ${args.title} to submit cryptographically verified scores to the Global Arena.\n`
  );

  execFileSync('node', [path.join(repoRoot, 'games', 'scripts', 'generate-registry.mjs')], {
    stdio: 'inherit',
  });

  console.log(`\nScaffolded zero-touch plugin: games/${args.slug}`);
  console.log(`Route automatically active at: /games/${args.slug}`);
}

main();
