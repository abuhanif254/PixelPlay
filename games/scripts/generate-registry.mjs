import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';
import { z } from 'zod';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const gamesDir = path.resolve(__dirname, '..');

// Mirror of @spielcade/wasm-abi GamePluginManifestSchema for zero-build ESM execution
const ManifestSchema = z.object({
  schemaVersion: z.literal(1).default(1),
  slug: z
    .string()
    .min(2)
    .max(64)
    .regex(/^[a-z0-9]+(?:-[a-z0-9]+)*$/, 'Slug must be lowercase kebab-case'),
  title: z.string().min(2).max(80),
  category: z.string().min(2).max(32),
  status: z.enum(['active', 'beta', 'coming-soon']).default('active'),
  developer: z.string().default('Spielcade Studio'),
  releaseDate: z.string().default('2026-12-01'),
  aspectRatio: z.enum(['16:9', '4:3', '9:16', 'auto']).default('16:9'),
  orientation: z.enum(['landscape', 'portrait']).default('landscape'),
  coverImage: z.string().min(1),
  heroVideoUrl: z.string().optional(),
  screenshots: z.array(z.string()).default([]),
  tags: z.array(z.string().max(32)).max(8).default([]),
  keyboardControls: z.record(z.string(), z.string()).default({}),
  gamepadControls: z.record(z.string(), z.string()).default({}),
  touchControls: z.record(z.string(), z.string()).default({}),
  theme: z
    .object({
      accent: z.string().regex(/^#[0-9A-Fa-f]{6}$/),
      accentGlow: z.string(),
      surfaceTint: z.string().optional(),
    })
    .default({ accent: '#00E5FF', accentGlow: 'rgba(0, 229, 255, 0.35)' }),
  runtime: z.object({
    engine: z.enum(['rust-wgpu', 'cpp-emscripten']).default('rust-wgpu'),
    wasmVersion: z.string().min(1).default('0.1.0'),
    assetCdnBase: z.string().min(1),
    wasmEntrypoint: z.string().default('game.wasm'),
    jsGlueEntrypoint: z.string().default('game.js'),
    webgl2WasmEntrypoint: z.string().optional(),
    webgl2JsGlue: z.string().optional(),
    bootstrapBudgetKb: z.number().int().positive().max(2048).default(1536),
    isolationMode: z
      .enum(['offscreen-worker', 'main-thread', 'isolated-subdomain'])
      .default('offscreen-worker'),
    supportsWebGpu: z.boolean().default(true),
    supportsWebGl2Fallback: z.boolean().default(true),
    requiresPointerLock: z.boolean().default(false),
    supportsGamepad: z.boolean().default(true),
    targetFps: z.number().int().min(30).max(240).default(60),
    mockRenderer: z.boolean().optional(),
  }),
  antiCheat: z
    .object({
      scoreMode: z.enum(['higher-is-better', 'lower-time-ms-is-better']).default('higher-is-better'),
      minRunDurationMs: z.number().int().min(500).default(3000),
      maxScorePerSecond: z.number().positive().default(5000),
      maxAbsoluteScore: z.number().int().positive().max(10_000_000).default(10_000_000),
    })
    .default({
      scoreMode: 'higher-is-better',
      minRunDurationMs: 3000,
      maxScorePerSecond: 5000,
      maxAbsoluteScore: 10_000_000,
    }),
  editorial: z.object({
    tagline: z.string().min(8).max(160),
    lore: z.string().min(20),
    mechanics: z.string().min(20),
    tips: z.array(z.string().min(5)).default([]),
    changelog: z
      .array(
        z.object({
          version: z.string(),
          date: z.string(),
          notes: z.array(z.string()),
        })
      )
      .default([]),
    devlogSlug: z.string().optional(),
  }),
});

const gameFolders = fs
  .readdirSync(gamesDir, { withFileTypes: true })
  .filter(
    (dirent) =>
      dirent.isDirectory() &&
      dirent.name !== 'scripts' &&
      dirent.name !== 'node_modules' &&
      !dirent.name.startsWith('.')
  )
  .map((dirent) => dirent.name)
  .sort();

const manifests = {};
let errors = 0;

for (const folder of gameFolders) {
  const manifestPath = path.join(gamesDir, folder, 'manifest.json');
  if (!fs.existsSync(manifestPath)) continue;

  try {
    const raw = JSON.parse(fs.readFileSync(manifestPath, 'utf-8'));

    // Optional external markdown editorial overrides (`content/lore.md`, `content/mechanics.md`)
    const loreMdPath = path.join(gamesDir, folder, 'content', 'lore.md');
    const mechanicsMdPath = path.join(gamesDir, folder, 'content', 'mechanics.md');
    if (fs.existsSync(loreMdPath)) {
      raw.editorial = raw.editorial || {};
      raw.editorial.lore = fs.readFileSync(loreMdPath, 'utf-8').trim();
    }
    if (fs.existsSync(mechanicsMdPath)) {
      raw.editorial = raw.editorial || {};
      raw.editorial.mechanics = fs.readFileSync(mechanicsMdPath, 'utf-8').trim();
    }

    const validated = ManifestSchema.parse(raw);
    if (validated.slug !== folder) {
      throw new Error(`Folder name "${folder}" does not match manifest slug "${validated.slug}"`);
    }
    manifests[validated.slug] = validated;
  } catch (err) {
    console.error(`[Plugin Registry Error] games/${folder}/manifest.json failed validation:`, err);
    errors++;
  }
}

if (errors > 0) {
  process.exit(1);
}

const slugs = Object.keys(manifests);

const registryContent = `// AUTO-GENERATED FILE. DO NOT EDIT DIRECTLY.
// Run 'pnpm --filter @spielcade/games generate-registry' to rebuild.
import type { GamePluginManifest, GameEngineType } from '@spielcade/wasm-abi';

export type { GamePluginManifest, GameEngineType };

export interface GameConfig {
  title: string;
  category: string;
  engine?: GameEngineType;
  wasmVersion?: string;
  assetCdnBase?: string;
  accentColor?: string;
  aspectRatio?: '16:9' | '4:3' | '9:16' | 'auto';
  orientation?: 'landscape' | 'portrait';
  rating?: number;
  description?: string;
  image?: string;
  lore?: string;
  strategy?: string;
  tips?: string[];
  keyboardControls?: Record<string, string>;
  gamepadControls?: Record<string, string>;
  touchControls?: Record<string, string>;
  faqs?: { q: string; a: string }[];
  tags?: string[];
  screenshots?: string[];
  developer?: string;
  releaseDate?: string;
  platform?: string;
}

/**
 * Modular WASM Plugin System v2 Manifest Registry.
 * Dropping a valid \`games/<slug>/manifest.json\` and running \`generate-registry\`
 * automatically activates the route, edge allowlist, sitemap, dynamic accent theme,
 * and \`<WasmGameHost />\` with ZERO changes to core Next.js files.
 */
export const gamesManifestRegistry: Record<string, GamePluginManifest> = ${JSON.stringify(manifests, null, 2)};

/**
 * Normalized view kept for compatibility with catalog & metadata helpers.
 */
export const gamesRegistry: Record<string, { config: GameConfig; manifest: GamePluginManifest }> = Object.fromEntries(
  Object.entries(gamesManifestRegistry).map(([slug, manifest]) => [
    slug,
    {
      manifest,
      config: {
        title: manifest.title,
        category: manifest.category,
        engine: manifest.runtime.engine,
        wasmVersion: manifest.runtime.wasmVersion,
        assetCdnBase: manifest.runtime.assetCdnBase,
        accentColor: manifest.theme.accent,
        aspectRatio: manifest.aspectRatio,
        orientation: manifest.orientation,
        rating: 5.0,
        description: manifest.editorial.tagline,
        image: manifest.coverImage,
        lore: manifest.editorial.lore,
        strategy: manifest.editorial.mechanics,
        tips: manifest.editorial.tips,
        keyboardControls: manifest.keyboardControls,
        gamepadControls: manifest.gamepadControls,
        touchControls: manifest.touchControls,
        tags: manifest.tags,
        screenshots: manifest.screenshots,
        developer: manifest.developer,
        releaseDate: manifest.releaseDate,
        platform: 'WebGPU / WebGL2 (WASM)',
      },
    },
  ])
);
`;

const outputPath = path.join(gamesDir, 'registry.ts');
fs.writeFileSync(outputPath, registryContent, 'utf-8');
console.log(`Generated Plugin Registry v2 with ${slugs.length} validated exclusive 3D game(s).`);
