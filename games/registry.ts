// AUTO-GENERATED FILE. DO NOT EDIT DIRECTLY.
// Run 'pnpm --filter @spielcade/games generate-registry' to update this file.

export type GameEngineType = 'rust-wgpu' | 'cpp-emscripten';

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
  history?: string;
  strategy?: string;
  tips?: string[];
  keyboardControls?: Record<string, string>;
  touchControls?: Record<string, string>;
  faqs?: { q: string; a: string }[];
  tags?: string[];
  screenshots?: string[];
  trailerUrl?: string;
  developer?: string;
  releaseDate?: string;
  platform?: string;
}

export const gamesRegistry: Record<string, { config: GameConfig }> = {
};
