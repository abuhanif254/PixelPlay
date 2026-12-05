#!/usr/bin/env node
/**
 * Spielcade Engine v2.0 — Custom Blender `.glb` Drop-In Swapper & Validator (`tools/swap-custom-glb.mjs`)
 *
 * Validates artist-authored Blender binary glTF 2.0 (`.glb`) car/prop files against the frozen
 * `spielcade-scene` contract, stages an immutable versioned CDN release (preserving the frozen
 * WebGPU/WebGL2 WASM binaries & PBR texture pack), updates the game manifest & registry, and
 * optionally publishes directly to Cloudflare R2 (`cdn.spielcade.com`) — ZERO Rust recompile needed!
 *
 * Usage:
 *   # Inspect current or custom Blender .glb files before staging:
 *   pnpm spielcade:swap-glb -- --check-only
 *   pnpm spielcade:swap-glb -- --car "C:\path\my_hypercar.glb" --check-only
 *
 *   # Swap custom Blender car and/or props, bump version (e.g. 1.0.0 -> 1.0.1), and publish to R2:
 *   pnpm spielcade:swap-glb -- --car "C:\path\my_hypercar.glb" --props "C:\path\my_props.glb" --publish
 */

import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const repoRoot = path.resolve(__dirname, '..');

const KNOWN_CAR_SLOTS = new Set([
  'Chassis',
  'Canopy_Glass',
  'Carbon_Aero',
  'Active_Wing',
  'Brake_Disc',
  'Headlights',
  'Taillights',
  'Tire',
  'Rim',
]);

const KNOWN_PROP_SLOTS = new Set([
  'Chevron_Sign',
  'Tunnel_Arch',
  'Bridge_Pylon',
  'Bollard_Dynamic',
  'Coastal_Villa',
  'Modern_Tower',
  'Pit_Grandstand',
  'Pine_Tree',
]);

const ALL_KNOWN_SLOTS = new Set([...KNOWN_CAR_SLOTS, ...KNOWN_PROP_SLOTS]);

function parseArgs(argv) {
  const args = {
    slug: 'cyber-canyon-drift',
    car: '',
    props: '',
    version: '',
    budgetMb: 6.0,
    checkOnly: false,
    publish: false,
  };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === '--slug') args.slug = argv[++i];
    else if (a === '--car') args.car = argv[++i];
    else if (a === '--props') args.props = argv[++i];
    else if (a === '--version') args.version = argv[++i];
    else if (a === '--budget-mb') args.budgetMb = Number(argv[++i]);
    else if (a === '--check-only') args.checkOnly = true;
    else if (a === '--publish') args.publish = true;
  }
  return args;
}

function bumpPatch(semver) {
  const parts = semver.split('.').map((n) => Number(n));
  if (parts.length !== 3 || parts.some((n) => !Number.isFinite(n))) {
    return `${semver}.1`;
  }
  return `${parts[0]}.${parts[1]}.${parts[2] + 1}`;
}

function inspectGlb(filePath, label) {
  const buf = fs.readFileSync(filePath);
  if (buf.length < 20) {
    throw new Error(`[${label}] File too short (${buf.length} bytes)`);
  }
  const magic = buf.readUInt32LE(0);
  const version = buf.readUInt32LE(4);
  if (magic !== 0x46546c67 || version !== 2) {
    throw new Error(`[${label}] Not a valid binary glTF 2.0 (.glb) file`);
  }

  let offset = 12;
  let json = null;
  while (offset + 8 <= buf.length) {
    const len = buf.readUInt32LE(offset);
    const type = buf.readUInt32LE(offset + 4);
    const start = offset + 8;
    const end = Math.min(start + len, buf.length);
    if (type === 0x4e4f534a) {
      json = JSON.parse(buf.subarray(start, end).toString('utf8').replace(/\0+$/, ''));
    }
    offset = end;
  }
  if (!json) {
    throw new Error(`[${label}] GLB missing JSON chunk`);
  }

  const warnings = [];
  const errors = [];

  // Check unsupported binary mesh compression extensions
  const reqExts = json.extensionsRequired || [];
  const usedExts = json.extensionsUsed || [];
  for (const ext of ['KHR_draco_mesh_compression', 'EXT_meshopt_compression']) {
    if (reqExts.includes(ext) || usedExts.includes(ext)) {
      errors.push(
        `Uses unsupported extension "${ext}". In Blender Export glTF 2.0 -> Geometry -> UNCHECK "Compression" (Draco) so spielcade-scene can decode raw binary buffers directly.`
      );
    }
  }

  const nodes = json.nodes || [];
  const meshes = json.meshes || [];
  const accessors = json.accessors || [];

  const matchedSlots = [];
  const unmatchedNodes = [];
  const colliders = [];
  let totalTriangles = 0;

  for (const node of nodes) {
    const name = node.name || '(unnamed)';
    if (name.endsWith('_COL') || name.endsWith('_col')) {
      colliders.push(name);
      continue;
    }
    if (typeof node.mesh === 'number') {
      const m = meshes[node.mesh];
      let triCount = 0;
      let hasUv = false;
      let hasNorm = false;
      let minB = [Infinity, Infinity, Infinity];
      let maxB = [-Infinity, -Infinity, -Infinity];

      for (const prim of m?.primitives || []) {
        const attrs = prim.attributes || {};
        if (typeof attrs.NORMAL === 'number') hasNorm = true;
        if (typeof attrs.TEXCOORD_0 === 'number') hasUv = true;
        if (typeof prim.indices === 'number' && accessors[prim.indices]) {
          triCount += Math.floor((accessors[prim.indices].count || 0) / 3);
        } else if (typeof attrs.POSITION === 'number' && accessors[attrs.POSITION]) {
          triCount += Math.floor((accessors[attrs.POSITION].count || 0) / 3);
        }
        const posAcc = accessors[attrs.POSITION];
        if (posAcc?.min && posAcc?.max) {
          for (let k = 0; k < 3; k++) {
            minB[k] = Math.min(minB[k], posAcc.min[k]);
            maxB[k] = Math.max(maxB[k], posAcc.max[k]);
          }
        }
      }
      totalTriangles += triCount;

      if (!hasNorm) warnings.push(`Node "${name}" has no NORMAL attribute (engine will compute smooth normals).`);
      if (!hasUv) warnings.push(`Node "${name}" has no TEXCOORD_0 UVs (PBR textures will look flat).`);

      const dims =
        Number.isFinite(minB[0]) && Number.isFinite(maxB[0])
          ? `${(maxB[0] - minB[0]).toFixed(2)}m W x ${(maxB[1] - minB[1]).toFixed(2)}m H x ${(maxB[2] - minB[2]).toFixed(2)}m L`
          : 'n/a';

      if (name === 'Chassis' && Number.isFinite(minB[2])) {
        const lenZ = maxB[2] - minB[2];
        const widthX = maxB[0] - minB[0];
        if (lenZ < 3.4 || lenZ > 6.0 || widthX < 1.5 || widthX > 2.8) {
          warnings.push(
            `Chassis dimensions (${dims}) differ from VX-09 target (~2.1m W x 1.15m H x 4.8m L, facing +Z). Apply Scale in Blender (Ctrl+A -> Scale) before exporting.`
          );
        }
      }

      if (ALL_KNOWN_SLOTS.has(name)) {
        matchedSlots.push({ name, triCount, dims });
      } else {
        unmatchedNodes.push({ name, triCount, dims });
      }
    }
  }

  console.log(`\n[swap-glb] Inspected ${label}: ${path.basename(filePath)} (${(buf.length / 1024).toFixed(1)} KB, ${totalTriangles.toLocaleString()} tris)`);
  if (matchedSlots.length > 0) {
    console.log('  Matched Hot-Swap Slots:');
    for (const s of matchedSlots) {
      console.log(`    [OK]   ${s.name.padEnd(18)} ${String(s.triCount).padStart(6)} tris | ${s.dims}`);
    }
  } else {
    warnings.push(
      `No node names matched Spielcade hot-swap slots (${[...ALL_KNOWN_SLOTS].join(', ')}). Rename objects in Blender Outliner to match.`
    );
  }
  if (colliders.length > 0) {
    console.log(`  Embedded _COL Colliders: ${colliders.join(', ')}`);
  }
  if (unmatchedNodes.length > 0) {
    console.log('  Unmatched Mesh Nodes (ignored by engine unless renamed):');
    for (const u of unmatchedNodes) {
      console.log(`    [SKIP] ${u.name.padEnd(18)} ${String(u.triCount).padStart(6)} tris | ${u.dims}`);
    }
  }
  for (const w of warnings) console.warn(`  [WARN] ${w}`);
  for (const e of errors) console.error(`  [ERR]  ${e}`);

  if (errors.length > 0) {
    throw new Error(`[${label}] Validation failed with ${errors.length} error(s).`);
  }
  return { bytes: buf.length, matchedSlots, totalTriangles };
}

function copyDirRecursive(src, dst) {
  fs.mkdirSync(dst, { recursive: true });
  for (const entry of fs.readdirSync(src, { withFileTypes: true })) {
    const from = path.join(src, entry.name);
    const to = path.join(dst, entry.name);
    if (entry.isDirectory()) copyDirRecursive(from, to);
    else fs.copyFileSync(from, to);
  }
}

function main() {
  const args = parseArgs(process.argv.slice(2));
  const manifestPath = path.join(repoRoot, 'games', args.slug, 'manifest.json');
  const manifest = JSON.parse(fs.readFileSync(manifestPath, 'utf8'));
  const currentVersion = manifest.runtime.wasmVersion;
  const nextVersion = args.version || bumpPatch(currentVersion);

  const rawModelsDir = path.join(repoRoot, 'assets-raw', args.slug, 'models');
  fs.mkdirSync(rawModelsDir, { recursive: true });

  const carSrc = args.car ? path.resolve(args.car) : path.join(rawModelsDir, 'vx09_hypercar.glb');
  const propsSrc = args.props ? path.resolve(args.props) : path.join(rawModelsDir, 'canyon_props.glb');

  if (!fs.existsSync(carSrc)) throw new Error(`Car GLB not found: ${carSrc}`);
  if (!fs.existsSync(propsSrc)) throw new Error(`Props GLB not found: ${propsSrc}`);

  const carInfo = inspectGlb(carSrc, 'vx09_hypercar');
  const propsInfo = inspectGlb(propsSrc, 'canyon_props');

  if (args.checkOnly) {
    console.log('\n[swap-glb] --check-only complete. No files were modified.');
    return;
  }

  // Copy custom inputs into raw master directory if external paths were supplied
  const rawCarPath = path.join(rawModelsDir, 'vx09_hypercar.glb');
  const rawPropsPath = path.join(rawModelsDir, 'canyon_props.glb');
  if (path.resolve(carSrc) !== path.resolve(rawCarPath)) fs.copyFileSync(carSrc, rawCarPath);
  if (path.resolve(propsSrc) !== path.resolve(rawPropsPath)) fs.copyFileSync(propsSrc, rawPropsPath);

  // Clone frozen WASM + PBR assets from current staged version into new immutable version
  const prevR2Dir = path.join(repoRoot, 'dist', 'r2', 'games', args.slug, `v${currentVersion}`);
  const nextR2Dir = path.join(repoRoot, 'dist', 'r2', 'games', args.slug, `v${nextVersion}`);
  const nextLocalDir = path.join(repoRoot, 'apps', 'web', 'public', 'wasm-local', args.slug, `v${nextVersion}`);

  if (!fs.existsSync(prevR2Dir)) {
    throw new Error(
      `Previous staged release not found at ${prevR2Dir}. Run tools/build-wasm.mjs --version ${currentVersion} first.`
    );
  }

  if (path.resolve(prevR2Dir) !== path.resolve(nextR2Dir)) {
    copyDirRecursive(prevR2Dir, nextR2Dir);
  }

  const nextAssetsDir = path.join(nextR2Dir, 'assets');
  fs.mkdirSync(nextAssetsDir, { recursive: true });
  fs.copyFileSync(rawCarPath, path.join(nextAssetsDir, 'vx09_hypercar.glb'));
  fs.copyFileSync(rawPropsPath, path.join(nextAssetsDir, 'canyon_props.glb'));

  // Update scene-manifest.json and pbr-manifest.json versions
  const sceneManifest = {
    schemaVersion: 1,
    slug: args.slug,
    version: nextVersion,
    scenes: [
      { name: 'vx09_hypercar', file: 'vx09_hypercar.glb', bytes: carInfo.bytes },
      { name: 'canyon_props', file: 'canyon_props.glb', bytes: propsInfo.bytes },
    ],
  };
  fs.writeFileSync(path.join(nextAssetsDir, 'scene-manifest.json'), JSON.stringify(sceneManifest, null, 2));

  const pbrManifestPath = path.join(nextAssetsDir, 'pbr-manifest.json');
  if (fs.existsSync(pbrManifestPath)) {
    const pbrManifest = JSON.parse(fs.readFileSync(pbrManifestPath, 'utf8'));
    pbrManifest.version = nextVersion;
    fs.writeFileSync(pbrManifestPath, JSON.stringify(pbrManifest, null, 2));
  }

  // Enforce combined <= 6.0 MB asset pack budget
  let totalAssetBytes = 0;
  for (const entry of fs.readdirSync(nextAssetsDir)) {
    const st = fs.statSync(path.join(nextAssetsDir, entry));
    if (st.isFile()) totalAssetBytes += st.size;
  }
  const totalMb = totalAssetBytes / (1024 * 1024);
  console.log(
    `\n[swap-glb] Staged v${nextVersion} assets -> ${totalMb.toFixed(2)} MB (Budget <= ${args.budgetMb.toFixed(2)} MB)`
  );
  if (totalMb > args.budgetMb) {
    throw new Error(`ASSET BUDGET EXCEEDED: ${totalMb.toFixed(2)} MB > ${args.budgetMb.toFixed(2)} MB`);
  }

  // Mirror full version directory to local dev preview
  copyDirRecursive(nextR2Dir, nextLocalDir);

  // Update game manifest + regenerate TypeScript plugin registry
  if (manifest.runtime.wasmVersion !== nextVersion) {
    manifest.runtime.wasmVersion = nextVersion;
    const today = new Date().toISOString().split('T')[0];
    manifest.editorial.changelog.unshift({
      version: nextVersion,
      date: today,
      notes: [
        `Custom Blender .glb asset swap deployed (${carInfo.matchedSlots.length} vehicle mesh slots, ${propsInfo.matchedSlots.length} modular world prop slots, ${totalMb.toFixed(2)} MB total asset pack).`,
      ],
    });
    fs.writeFileSync(manifestPath, `${JSON.stringify(manifest, null, 2)}\n`);
    execFileSync(process.platform === 'win32' ? 'cmd.exe' : 'pnpm', process.platform === 'win32' ? ['/d', '/s', '/c', 'pnpm', 'generate-registry'] : ['generate-registry'], {
      cwd: repoRoot,
      stdio: 'inherit',
    });
  }

  console.log(`[swap-glb] Ready! Staged immutable release v${nextVersion} locally & for Cloudflare R2.`);
  if (args.publish) {
    console.log(`[swap-glb] Publishing v${nextVersion} to Cloudflare R2...`);
    execFileSync(
      'node',
      [path.join(repoRoot, 'tools', 'publish-r2.mjs'), '--slug', args.slug, '--version', nextVersion, '--concurrency', '2'],
      { cwd: repoRoot, stdio: 'inherit', env: { ...process.env } }
    );
  } else {
    console.log(
      `[swap-glb] Next: run \`node tools/publish-r2.mjs --slug ${args.slug} --version ${nextVersion} --concurrency 2\` (or re-run with --publish) and push to main.`
    );
  }
}

main();
