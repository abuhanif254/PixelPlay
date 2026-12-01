// AUTO-GENERATED FILE. DO NOT EDIT DIRECTLY.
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
 * Dropping a valid `games/<slug>/manifest.json` and running `generate-registry`
 * automatically activates the route, edge allowlist, sitemap, dynamic accent theme,
 * and `<WasmGameHost />` with ZERO changes to core Next.js files.
 */
export const gamesManifestRegistry: Record<string, GamePluginManifest> = {};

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
