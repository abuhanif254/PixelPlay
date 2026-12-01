#!/usr/bin/env node
/**
 * Spielcade 2.0 — Rust/WASM Dual-Backend Build & Budget Gate Pipeline
 *
 * Usage:
 *   node tools/build-wasm.mjs --crate foundry-benchmark --slug spielcade-foundry --version 0.1.0 [--with-webgl-fallback]
 *
 * What it does:
 *   1. Auto-detects GNU Rust toolchain on Windows if MSVC `link.exe` is unavailable.
 *   2. Compiles the target crate to `wasm32-unknown-unknown` in release profile (`opt-level="z"`, fat LTO).
 *   3. Runs `wasm-bindgen --target web --no-typescript` to generate zero-bundler ESM glue.
 *   4. Runs `wasm-opt -Oz` if Binaryen is installed on PATH.
 *   5. Compresses `.wasm` with Brotli-11 (`.wasm.br`) & Gzip-9 (`.wasm.gz`) using Node zlib.
 *   6. Enforces the hard `<= 1,536 KB` Brotli bootstrap budget gate (fails CI if exceeded!).
 *   7. Publishes artifacts to BOTH `dist/r2/games/<slug>/v<version>/` (R2 staging)
 *      and `apps/web/public/wasm-local/<slug>/v<version>/` (local dev preview).
 */

import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';
import { execFileSync, spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const repoRoot = path.resolve(__dirname, '..');
const enginesDir = path.join(repoRoot, 'engines');

function parseArgs(argv) {
  const args = {
    crate: 'foundry-benchmark',
    slug: 'spielcade-foundry',
    version: '0.1.0',
    budgetKb: 1536,
    withWebglFallback: false,
  };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === '--crate') args.crate = argv[++i];
    else if (a === '--slug') args.slug = argv[++i];
    else if (a === '--version') args.version = argv[++i];
    else if (a === '--budget-kb') args.budgetKb = Number(argv[++i]);
    else if (a === '--with-webgl-fallback') args.withWebglFallback = true;
  }
  return args;
}

function hasCommand(cmd) {
  const finder = process.platform === 'win32' ? 'where' : 'which';
  const probe = spawnSync(finder, [cmd], { stdio: 'ignore' });
  return probe.status === 0;
}

function detectCargoToolchain() {
  if (process.env.RUSTUP_TOOLCHAIN) return [`+${process.env.RUSTUP_TOOLCHAIN}`];
  if (process.platform === 'win32') {
    const linkCheck = spawnSync('where', ['link.exe'], { stdio: 'ignore' });
    if (linkCheck.status !== 0) {
      const gnuCheck = spawnSync('rustc', ['+stable-x86_64-pc-windows-gnu', '--version'], { stdio: 'ignore' });
      if (gnuCheck.status === 0) {
        console.log('[build-wasm] MSVC link.exe not found; using installed stable-x86_64-pc-windows-gnu toolchain.');
        return ['+stable-x86_64-pc-windows-gnu'];
      }
    }
  }
  return [];
}

function compileVariant({ crateName, features, outDir, outName, toolchainArgs, budgetKb }) {
  console.log(`\n[build-wasm] Compiling ${crateName} (features=${features}) -> ${outName}...`);
  const cargoArgs = [
    ...toolchainArgs,
    'build',
    '--release',
    '--target',
    'wasm32-unknown-unknown',
    '--package',
    crateName,
    '--no-default-features',
    '--features',
    features,
  ];
  execFileSync('cargo', cargoArgs, { cwd: enginesDir, stdio: 'inherit' });

  const normalizedCrate = crateName.replace(/-/g, '_');
  const rawWasmPath = path.join(
    enginesDir,
    'target',
    'wasm32-unknown-unknown',
    'release',
    `${normalizedCrate}.wasm`
  );

  if (!fs.existsSync(rawWasmPath)) {
    throw new Error(`Expected compiled WASM not found at ${rawWasmPath}`);
  }

  fs.mkdirSync(outDir, { recursive: true });

  // Run wasm-bindgen to produce ESM glue + stripped wasm
  const bindgenExe = process.env.WASM_BINDGEN_BIN || 'wasm-bindgen';
  if (!hasCommand(bindgenExe) && !fs.existsSync(bindgenExe)) {
    throw new Error(
      `wasm-bindgen CLI not found. Install matching version via: cargo install --locked wasm-bindgen-cli --version 0.2.130`
    );
  }

  execFileSync(
    bindgenExe,
    [
      rawWasmPath,
      '--target',
      'web',
      '--no-typescript',
      '--out-dir',
      outDir,
      '--out-name',
      outName,
    ],
    { stdio: 'inherit' }
  );

  const boundWasmPath = path.join(outDir, `${outName}_bg.wasm`);
  const finalWasmPath = path.join(outDir, `${outName}.wasm`);
  const jsPath = path.join(outDir, `${outName}.js`);

  // Normalize wasm filename and patch glue reference so CDN paths stay clean (`game.js` + `game.wasm`)
  if (fs.existsSync(boundWasmPath)) {
    fs.renameSync(boundWasmPath, finalWasmPath);
    const jsGlue = fs.readFileSync(jsPath, 'utf8').replaceAll(`${outName}_bg.wasm`, `${outName}.wasm`);
    fs.writeFileSync(jsPath, jsGlue, 'utf8');
  }

  // Optional Binaryen wasm-opt pass
  if (hasCommand('wasm-opt')) {
    console.log('[build-wasm] Running wasm-opt -Oz --enable-bulk-memory --enable-simd...');
    execFileSync(
      'wasm-opt',
      ['-Oz', '--enable-bulk-memory', '--enable-simd', finalWasmPath, '-o', finalWasmPath],
      { stdio: 'inherit' }
    );
  }

  // Pre-compress Brotli-11 & Gzip-9 for Cloudflare R2 edge delivery + budget verification
  const wasmBuf = fs.readFileSync(finalWasmPath);
  const brBuf = zlib.brotliCompressSync(wasmBuf, {
    params: { [zlib.constants.BROTLI_PARAM_QUALITY]: 11 },
  });
  const gzBuf = zlib.gzipSync(wasmBuf, { level: 9 });

  fs.writeFileSync(`${finalWasmPath}.br`, brBuf);
  fs.writeFileSync(`${finalWasmPath}.gz`, gzBuf);

  const rawKb = (wasmBuf.length / 1024).toFixed(1);
  const brKb = Number((brBuf.length / 1024).toFixed(1));
  const gzKb = (gzBuf.length / 1024).toFixed(1);

  console.log(
    `[build-wasm] ${outName}.wasm -> Raw: ${rawKb} KB | Gzip-9: ${gzKb} KB | Brotli-11: ${brKb} KB (Budget <= ${budgetKb} KB)`
  );

  if (brKb > budgetKb) {
    throw new Error(
      `BUDGET GATE FAILED: ${outName}.wasm.br (${brKb} KB) exceeds ${budgetKb} KB limit!`
    );
  }

  return { rawKb: Number(rawKb), brKb, gzKb: Number(gzKb) };
}

function main() {
  const args = parseArgs(process.argv.slice(2));
  const toolchainArgs = detectCargoToolchain();

  const r2StageDir = path.join(repoRoot, 'dist', 'r2', 'games', args.slug, `v${args.version}`);
  const localDevDir = path.join(repoRoot, 'apps', 'web', 'public', 'wasm-local', args.slug, `v${args.version}`);

  const stats = {};
  stats.webgpu = compileVariant({
    crateName: args.crate,
    features: 'webgpu',
    outDir: r2StageDir,
    outName: 'game',
    toolchainArgs,
    budgetKb: args.budgetKb,
  });

  if (args.withWebglFallback) {
    stats.webgl2 = compileVariant({
      crateName: args.crate,
      features: 'webgl-fallback',
      outDir: r2StageDir,
      outName: 'game_webgl2',
      toolchainArgs,
      budgetKb: Math.max(args.budgetKb, 2048),
    });
  }

  // Mirror uncompressed JS + WASM into apps/web/public/wasm-local for instant local dev preview
  fs.mkdirSync(localDevDir, { recursive: true });
  for (const file of fs.readdirSync(r2StageDir)) {
    if (file.endsWith('.js') || file.endsWith('.wasm')) {
      fs.copyFileSync(path.join(r2StageDir, file), path.join(localDevDir, file));
    }
  }

  console.log(`\n[build-wasm] Staged R2 artifacts -> ${r2StageDir}`);
  console.log(`[build-wasm] Mirrored local dev preview -> ${localDevDir}`);
}

main();
