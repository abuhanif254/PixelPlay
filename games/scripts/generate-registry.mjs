import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const gamesDir = path.resolve(__dirname, '..');

// Discover exclusive 3D game plugin directories inside games/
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

let registryContent = `// AUTO-GENERATED FILE. DO NOT EDIT DIRECTLY.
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
`;

let registeredCount = 0;

gameFolders.forEach((slug) => {
  const manifestPath = path.join(gamesDir, slug, 'manifest.json');
  const legacyConfigPath = path.join(gamesDir, slug, 'config.json');
  const resolvedPath = fs.existsSync(manifestPath)
    ? manifestPath
    : fs.existsSync(legacyConfigPath)
      ? legacyConfigPath
      : null;

  if (resolvedPath) {
    const configRaw = fs.readFileSync(resolvedPath, 'utf-8');
    const configObj = JSON.parse(configRaw);
    registeredCount++;

    registryContent += `  "${slug}": {
    config: ${JSON.stringify(configObj, null, 6).trim()}
  },
`;
  }
});

registryContent += `};
`;

const outputPath = path.join(gamesDir, 'registry.ts');
fs.writeFileSync(outputPath, registryContent);

console.log(`Generated registry.ts with ${registeredCount} exclusive 3D game(s).`);
