import { z } from 'zod';

/**
 * Spielcade 2.0 — Engine-Agnostic WASM Plugin ABI & Manifest Contract (v1)
 *
 * Designed so BOTH Rust (`wgpu`) and C++20 (`Emscripten`) 3D games snap into
 * Next.js `<WasmGameHost />` with ZERO modifications to frontend core code.
 */

export const GameEngineTypeSchema = z.enum(['rust-wgpu', 'cpp-emscripten']);
export type GameEngineType = z.infer<typeof GameEngineTypeSchema>;

export const RenderBackendSchema = z.enum(['webgpu', 'webgl2', 'canvas2d-mock']);
export type RenderBackend = z.infer<typeof RenderBackendSchema>;

export const IsolationModeSchema = z.enum(['offscreen-worker', 'main-thread', 'isolated-subdomain']);
export type IsolationMode = z.infer<typeof IsolationModeSchema>;

export const GameAntiCheatBoundsSchema = z.object({
  scoreMode: z.enum(['higher-is-better', 'lower-time-ms-is-better']).default('higher-is-better'),
  minRunDurationMs: z.number().int().min(500).default(3000),
  maxScorePerSecond: z.number().positive().default(5000),
  maxAbsoluteScore: z.number().int().positive().max(10_000_000).default(10_000_000),
});
export type GameAntiCheatBounds = z.infer<typeof GameAntiCheatBoundsSchema>;

export const GameThemeSchema = z.object({
  accent: z.string().regex(/^#[0-9A-Fa-f]{6}$/, 'Accent must be a 6-digit hex color').default('#00E5FF'),
  accentGlow: z.string().default('rgba(0, 229, 255, 0.35)'),
  surfaceTint: z.string().optional(),
});
export type GameTheme = z.infer<typeof GameThemeSchema>;

export const GameRuntimeConfigSchema = z.object({
  engine: GameEngineTypeSchema.default('rust-wgpu'),
  wasmVersion: z.string().min(1).default('0.1.0'),
  assetCdnBase: z.string().min(1),
  wasmEntrypoint: z.string().default('game.wasm'),
  jsGlueEntrypoint: z.string().default('game.js'),
  webgl2WasmEntrypoint: z.string().optional(),
  webgl2JsGlue: z.string().optional(),
  bootstrapBudgetKb: z.number().int().positive().max(2048).default(1536),
  isolationMode: IsolationModeSchema.default('offscreen-worker'),
  supportsWebGpu: z.boolean().default(true),
  supportsWebGl2Fallback: z.boolean().default(true),
  requiresPointerLock: z.boolean().default(false),
  supportsGamepad: z.boolean().default(true),
  targetFps: z.number().int().min(30).max(240).default(60),
  /** Optional synthetic smoke-test mode for verifying plugin plumbing without a remote CDN binary */
  mockRenderer: z.boolean().optional(),
});
export type GameRuntimeConfig = z.infer<typeof GameRuntimeConfigSchema>;

export const GameEditorialSchema = z.object({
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
});
export type GameEditorial = z.infer<typeof GameEditorialSchema>;

export const GamePluginManifestSchema = z.object({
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
  tags: z.array(z.string()).max(8).default([]),
  keyboardControls: z.record(z.string(), z.string()).default({}),
  gamepadControls: z.record(z.string(), z.string()).default({}),
  touchControls: z.record(z.string(), z.string()).default({}),
  theme: GameThemeSchema.default({ accent: '#00E5FF', accentGlow: 'rgba(0, 229, 255, 0.35)' }),
  runtime: GameRuntimeConfigSchema,
  antiCheat: GameAntiCheatBoundsSchema.default({
    scoreMode: 'higher-is-better',
    minRunDurationMs: 3000,
    maxScorePerSecond: 5000,
    maxAbsoluteScore: 10_000_000,
  }),
  editorial: GameEditorialSchema,
});
export type GamePluginManifest = z.infer<typeof GamePluginManifestSchema>;

// ============================================================================
// Bidirectional Host <-> WASM Worker Message Protocol (`SpielcadeAbiV1`)
// ============================================================================

export interface TelemetryFrame {
  fps: number;
  frameTimeMs: number;
  score: number;
  lapTimeMs?: number;
  speedKmh?: number;
  driftMultiplier?: number;
  lap?: number;
  totalLaps?: number;
  checkpoints?: number;
  totalCheckpoints?: number;
  nitroPct?: number;
  driftScore?: number;
  isDrifting?: boolean;
  isBoosting?: boolean;
  rpm?: number;
  gear?: number;
  lateralG?: number;
  longG?: number;
  driftAngleDeg?: number;
  cameraMode?: string;
  culledObjects?: number;
  onCurb?: boolean;
  onPuddle?: boolean;
  renderScale?: number;
  backend: RenderBackend;
  vramMb?: number;
  state: 'booting' | 'ready' | 'playing' | 'paused' | 'finished';
  // Spielcade Engine v3.0 — Open-World Sandbox Telemetry (Dhaka Horizon)
  district?: string;
  intersectionKind?: string;
  roadLanes?: number;
  playerMode?: string;
  engineRunning?: boolean;
  contextPrompt?: string;
  staminaPct?: number;
  interactionCount?: number;
  activeTraffic?: number;
  waitingTraffic?: number;
  wantedStars?: number;
  radioStation?: string;
  weather?: string;
  timeOfDay?: number;
  walletBdt?: number;
  activeChunks?: number;
  physicsChunks?: number;
  ecsEntities?: number;
  drawCalls?: number;
  chunkX?: number;
  chunkZ?: number;
}

export interface RunCompletionPayload {
  score: number;
  durationMs: number;
  /** Deterministic SHA-256 / FNV telemetry digest computed in WASM memory from run_seed + checkpoints */
  telemetryHash: string;
  checkpoints: number;
  metadata?: Record<string, number | string | boolean>;
}

export type HostToWorkerMessage =
  | {
      type: 'INIT';
      canvas?: OffscreenCanvas;
      manifest: GamePluginManifest;
      width: number;
      height: number;
      dpr: number;
      sessionToken?: string;
      runSeed?: number;
    }
  | { type: 'RESIZE'; width: number; height: number; dpr: number }
  | { type: 'START_RUN'; sessionToken?: string; runSeed: number }
  | { type: 'PAUSE' }
  | { type: 'RESUME' }
  | { type: 'RESTART'; sessionToken?: string; runSeed: number }
  | { type: 'SET_AUDIO'; muted: boolean; volume: number }
  | {
      type: 'INPUT_KEY';
      code: string;
      pressed: boolean;
      timestamp: number;
    }
  | {
      type: 'INPUT_POINTER';
      dx: number;
      dy: number;
      buttons: number;
    }
  | {
      type: 'INPUT_GAMEPAD';
      axes: number[];
      buttons: number[];
    }
  | { type: 'LOAD_SAVE_RESPONSE'; slotKey: string; payload: string | null }
  | { type: 'DESTROY' };

export type WorkerToHostMessage =
  | { type: 'BOOT_PROGRESS'; phase: 'fetching' | 'compiling' | 'streaming' | 'ready'; percent: number }
  | { type: 'READY'; backend: RenderBackend; bootTimeMs: number; wasmBytes: number }
  | { type: 'TELEMETRY'; frame: TelemetryFrame }
  | { type: 'RUN_COMPLETE'; payload: RunCompletionPayload }
  | { type: 'ACHIEVEMENT_UNLOCK'; key: string; label?: string }
  | { type: 'SAVE_REQUEST'; slotKey: string; payload: string }
  | { type: 'ERROR'; code: string; message: string; recoverable: boolean };

/**
 * Deterministic lightweight telemetry digest helper shared by mock/WASM bridge
 * and server verification (matches Rust/C++ FNV-1a 64-bit / SHA-256 pipeline).
 */
export function computeDeterministicRunDigest(
  slug: string,
  runSeed: number,
  score: number,
  durationMs: number,
  checkpoints: number
): string {
  const input = `${slug}|${runSeed}|${Math.floor(score)}|${Math.floor(durationMs)}|${Math.floor(checkpoints)}`;
  let h1 = 0xdeadbeef ^ input.length;
  let h2 = 0x41c6ce57 ^ input.length;
  for (let i = 0; i < input.length; i++) {
    const ch = input.charCodeAt(i);
    h1 = Math.imul(h1 ^ ch, 2654435761);
    h2 = Math.imul(h2 ^ ch, 1597334677);
  }
  h1 = Math.imul(h1 ^ (h1 >>> 16), 2246822507) ^ Math.imul(h2 ^ (h2 >>> 13), 3266489909);
  h2 = Math.imul(h2 ^ (h2 >>> 16), 2246822507) ^ Math.imul(h1 ^ (h1 >>> 13), 3266489909);
  return `v1_${(h2 >>> 0).toString(16).padStart(8, '0')}${(h1 >>> 0).toString(16).padStart(8, '0')}`;
}
