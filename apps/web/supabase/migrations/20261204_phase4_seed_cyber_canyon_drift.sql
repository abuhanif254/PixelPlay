-- ============================================================================
-- Spielcade 2.0 — Phase 4 Flagship #1 Seed: Cyber-Canyon Drift
-- Safe & Idempotent: Upserts `cyber-canyon-drift` into `public.games` so
-- `/api/sessions/start`, `/api/sessions/submit`, and `/api/saves/cyber-canyon-drift`
-- bind immediately to the live Global Leaderboard and Cloud Ghost Saves.
-- ============================================================================

BEGIN;

-- Guarantee Phase 2 columns exist even if migrations are run out of order
ALTER TABLE public.games
  ADD COLUMN IF NOT EXISTS engine_type text DEFAULT 'rust-wgpu',
  ADD COLUMN IF NOT EXISTS wasm_version text DEFAULT '0.1.0',
  ADD COLUMN IF NOT EXISTS asset_cdn_base text,
  ADD COLUMN IF NOT EXISTS accent_color text DEFAULT '#00E5FF',
  ADD COLUMN IF NOT EXISTS anti_cheat_config jsonb DEFAULT '{}'::jsonb,
  ADD COLUMN IF NOT EXISTS is_featured boolean DEFAULT false,
  ADD COLUMN IF NOT EXISTS published_at timestamptz DEFAULT timezone('utc'::text, now());

INSERT INTO public.games (
  slug,
  title,
  description,
  category,
  image_url,
  source_url,
  engine_type,
  wasm_version,
  asset_cdn_base,
  accent_color,
  anti_cheat_config,
  is_featured,
  status,
  total_plays,
  rating,
  published_at
)
VALUES (
  'cyber-canyon-drift',
  'Cyber-Canyon Drift',
  'Monsoon wet-asphalt 3D drift time-trial powered by Rust, WebAssembly & WebGPU. Chase holographic ghosts at locked 60 FPS and submit cryptographically verified runs to the Global Arena.',
  '3D Racing',
  '/games/cyber-canyon-drift/cover.webp',
  '/games/cyber-canyon-drift',
  'rust-wgpu',
  '0.1.0',
  'https://cdn.spielcade.com/games/cyber-canyon-drift',
  '#00E5FF',
  '{"scoreMode":"higher-is-better","minRunDurationMs":15000,"maxScorePerSecond":2500,"maxAbsoluteScore":250000}'::jsonb,
  true,
  'active',
  0,
  5.0,
  timezone('utc'::text, now())
)
ON CONFLICT (slug) DO UPDATE SET
  title = EXCLUDED.title,
  description = EXCLUDED.description,
  category = EXCLUDED.category,
  image_url = EXCLUDED.image_url,
  source_url = EXCLUDED.source_url,
  engine_type = EXCLUDED.engine_type,
  wasm_version = EXCLUDED.wasm_version,
  asset_cdn_base = EXCLUDED.asset_cdn_base,
  accent_color = EXCLUDED.accent_color,
  anti_cheat_config = EXCLUDED.anti_cheat_config,
  is_featured = true,
  status = 'active';

COMMIT;
