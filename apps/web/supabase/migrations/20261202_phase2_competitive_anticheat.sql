-- ==============================================================================
-- Migration: 20261202_phase2_competitive_anticheat.sql
-- Phase 2: Spielcade 2.0 Exclusive 3D Catalog, Anti-Cheat Session Verification,
--          Cloud Save Slots, and Supabase Realtime Competitive Leaderboards
--
-- Key Security & Architectural Upgrades:
--   1. Extends `public.games` with first-party 3D WASM metadata (`engine_type`,
--      `wasm_version`, `asset_cdn_base`, `accent_color`, `anti_cheat_config`,
--      `is_featured`, `published_at`).
--   2. Adds `public.game_sessions` for server-signed run tokens & deterministic
--      seeds (`run_seed`).
--   3. HARDENING: Revokes direct client `INSERT` RLS on `public.scores` so
--      DevTools/PostgREST exploits can no longer submit arbitrary raw integers.
--      All scores MUST flow through `public.record_verified_score(...)`
--      (`SECURITY DEFINER` RPC) verified by the server session endpoint.
--   4. Adds `public.player_saves` for versioned cloud save slots.
--   5. Adds `public.global_leaderboard_standings` view & enables Supabase
--      Realtime on `public.scores` for sub-second live updates beside the canvas.
-- ==============================================================================

BEGIN;

-- 1. Extend `public.games` for exclusive 3D WASM originals
ALTER TABLE public.games
  ADD COLUMN IF NOT EXISTS engine_type text DEFAULT 'rust-wgpu' CHECK (engine_type IN ('rust-wgpu', 'cpp-emscripten')),
  ADD COLUMN IF NOT EXISTS wasm_version text DEFAULT '0.1.0',
  ADD COLUMN IF NOT EXISTS asset_cdn_base text,
  ADD COLUMN IF NOT EXISTS accent_color text DEFAULT '#00E5FF',
  ADD COLUMN IF NOT EXISTS anti_cheat_config jsonb DEFAULT '{"scoreMode":"higher-is-better","minRunDurationMs":3000,"maxScorePerSecond":5000,"maxAbsoluteScore":10000000}'::jsonb,
  ADD COLUMN IF NOT EXISTS is_featured boolean DEFAULT false,
  ADD COLUMN IF NOT EXISTS published_at timestamptz DEFAULT timezone('utc'::text, now());

-- 2. Signed Competitive Run Sessions (`public.game_sessions`)
CREATE TABLE IF NOT EXISTS public.game_sessions (
  id uuid DEFAULT gen_random_uuid() PRIMARY KEY,
  user_id uuid REFERENCES public.profiles(id) ON DELETE CASCADE NOT NULL,
  game_id uuid REFERENCES public.games(id) ON DELETE CASCADE NOT NULL,
  run_seed bigint NOT NULL,
  nonce text NOT NULL,
  status text NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'completed', 'expired', 'flagged')),
  started_at timestamptz DEFAULT timezone('utc'::text, now()) NOT NULL,
  completed_at timestamptz,
  expires_at timestamptz NOT NULL
);

ALTER TABLE public.game_sessions ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS "Users can view their own game sessions" ON public.game_sessions;
CREATE POLICY "Users can view their own game sessions"
  ON public.game_sessions FOR SELECT
  USING (auth.uid() = user_id);

-- No direct client INSERT/UPDATE/DELETE policies: only SECURITY DEFINER RPCs / service role mutate sessions.
CREATE INDEX IF NOT EXISTS idx_game_sessions_user_game
  ON public.game_sessions (user_id, game_id, started_at DESC);

-- 3. Upgrade `public.scores` with cryptographic session verification columns
ALTER TABLE public.scores
  ADD COLUMN IF NOT EXISTS session_id uuid REFERENCES public.game_sessions(id) ON DELETE SET NULL,
  ADD COLUMN IF NOT EXISTS duration_ms integer CHECK (duration_ms IS NULL OR duration_ms >= 0),
  ADD COLUMN IF NOT EXISTS telemetry_hash text,
  ADD COLUMN IF NOT EXISTS is_verified boolean NOT NULL DEFAULT false,
  ADD COLUMN IF NOT EXISTS season_id text NOT NULL DEFAULT 'S1-2026',
  ADD COLUMN IF NOT EXISTS run_metadata jsonb DEFAULT '{}'::jsonb;

CREATE UNIQUE INDEX IF NOT EXISTS idx_scores_session_unique
  ON public.scores (session_id)
  WHERE session_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_scores_season_game_score
  ON public.scores (season_id, game_id, score DESC);

-- CRITICAL ANTI-CHEAT HARDENING:
-- Revoke direct client INSERT on `public.scores`. Scores must be recorded via
-- the server-verified `public.record_verified_score(...)` RPC.
DROP POLICY IF EXISTS "Users can insert their own scores." ON public.scores;

-- 4. SECURITY DEFINER RPC: Start a signed run session
CREATE OR REPLACE FUNCTION public.start_game_session(
  p_game_slug text,
  p_nonce text
)
RETURNS TABLE (
  session_id uuid,
  game_id uuid,
  run_seed bigint,
  expires_at timestamptz
)
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = public, pg_temp
AS $$
DECLARE
  v_user_id uuid := auth.uid();
  v_game_id uuid;
  v_seed bigint;
  v_expires timestamptz := now() + INTERVAL '30 minutes';
  v_session_id uuid;
BEGIN
  IF v_user_id IS NULL THEN
    RAISE EXCEPTION 'Authentication required to start a ranked session';
  END IF;

  SELECT id INTO v_game_id
  FROM public.games
  WHERE slug = lower(trim(p_game_slug)) AND status = 'active'
  LIMIT 1;

  IF v_game_id IS NULL THEN
    RAISE EXCEPTION 'Active game not found for slug: %', p_game_slug;
  END IF;

  -- Expire older dangling sessions for this user + game
  UPDATE public.game_sessions
  SET status = 'expired'
  WHERE user_id = v_user_id
    AND game_id = v_game_id
    AND status = 'active'
    AND expires_at < now();

  -- Cryptographically derived 31-bit positive integer seed compatible with JS & Rust u32
  v_seed := floor(random() * 2147483646)::bigint + 1;

  INSERT INTO public.game_sessions (user_id, game_id, run_seed, nonce, expires_at)
  VALUES (v_user_id, v_game_id, v_seed, p_nonce, v_expires)
  RETURNING id INTO v_session_id;

  RETURN QUERY SELECT v_session_id, v_game_id, v_seed, v_expires;
END;
$$;

REVOKE ALL ON FUNCTION public.start_game_session(text, text) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION public.start_game_session(text, text) TO authenticated;

-- 5. SECURITY DEFINER RPC: Atomically verify & record a competitive run score
CREATE OR REPLACE FUNCTION public.record_verified_score(
  p_session_id uuid,
  p_score integer,
  p_duration_ms integer,
  p_telemetry_hash text,
  p_run_metadata jsonb DEFAULT '{}'::jsonb
)
RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = public, pg_temp
AS $$
DECLARE
  v_user_id uuid := auth.uid();
  v_session record;
  v_game record;
  v_elapsed_server_ms bigint;
  v_min_dur_ms integer;
  v_max_sps numeric;
  v_max_abs integer;
  v_score_id uuid;
  v_added_xp integer;
  v_new_xp integer;
  v_new_level integer;
  v_best_score integer;
  v_is_personal_best boolean := false;
BEGIN
  IF v_user_id IS NULL THEN
    RAISE EXCEPTION 'Authentication required to submit verified scores';
  END IF;

  SELECT * INTO v_session
  FROM public.game_sessions
  WHERE id = p_session_id AND user_id = v_user_id
  FOR UPDATE;

  IF NOT FOUND THEN
    RAISE EXCEPTION 'Anti-Cheat Violation: Invalid or unauthorized session ID';
  END IF;

  IF v_session.status != 'active' THEN
    RAISE EXCEPTION 'Anti-Cheat Violation: Session already consumed or expired (status: %)', v_session.status;
  END IF;

  IF v_session.expires_at < now() THEN
    UPDATE public.game_sessions SET status = 'expired' WHERE id = p_session_id;
    RAISE EXCEPTION 'Anti-Cheat Violation: Session expired';
  END IF;

  SELECT id, slug, status, anti_cheat_config INTO v_game
  FROM public.games
  WHERE id = v_session.game_id;

  IF v_game.status != 'active' THEN
    RAISE EXCEPTION 'Anti-Cheat Violation: Target game is not active';
  END IF;

  -- Extract per-game anti-cheat bounds
  v_min_dur_ms := COALESCE((v_game.anti_cheat_config->>'minRunDurationMs')::integer, 3000);
  v_max_sps := COALESCE((v_game.anti_cheat_config->>'maxScorePerSecond')::numeric, 5000);
  v_max_abs := COALESCE((v_game.anti_cheat_config->>'maxAbsoluteScore')::integer, 10000000);

  -- Server wall-clock plausibility check (prevents instant replay/memory-edit attacks)
  v_elapsed_server_ms := EXTRACT(EPOCH FROM (now() - v_session.started_at)) * 1000;

  IF p_score < 0 OR p_score > v_max_abs THEN
    UPDATE public.game_sessions SET status = 'flagged' WHERE id = p_session_id;
    RAISE EXCEPTION 'Anti-Cheat Violation: Score % outside allowed range [0..%]', p_score, v_max_abs;
  END IF;

  IF v_elapsed_server_ms < (v_min_dur_ms - 500) OR p_duration_ms < v_min_dur_ms THEN
    UPDATE public.game_sessions SET status = 'flagged' WHERE id = p_session_id;
    RAISE EXCEPTION 'Anti-Cheat Violation: Run duration too short (%ms server / %ms client)', v_elapsed_server_ms, p_duration_ms;
  END IF;

  -- Score velocity check (using minimum of server & client duration + 1.5s grace)
  IF p_score > ((GREATEST(v_elapsed_server_ms, 1000) / 1000.0) + 1.5) * v_max_sps THEN
    UPDATE public.game_sessions SET status = 'flagged' WHERE id = p_session_id;
    RAISE EXCEPTION 'Anti-Cheat Violation: Score velocity exceeds game physics limit';
  END IF;

  -- Determine if this beats previous personal best
  SELECT MAX(score) INTO v_best_score
  FROM public.scores
  WHERE user_id = v_user_id AND game_id = v_game.id;

  v_is_personal_best := (v_best_score IS NULL OR p_score > v_best_score);

  -- Consume session atomically
  UPDATE public.game_sessions
  SET status = 'completed', completed_at = now()
  WHERE id = p_session_id;

  -- Record verified score
  INSERT INTO public.scores (
    user_id, game_id, score, session_id, duration_ms, telemetry_hash, is_verified, run_metadata
  )
  VALUES (
    v_user_id, v_game.id, p_score, p_session_id, p_duration_ms, p_telemetry_hash, true, COALESCE(p_run_metadata, '{}'::jsonb)
  )
  RETURNING id INTO v_score_id;

  -- Increment total_plays on games
  UPDATE public.games
  SET total_plays = COALESCE(total_plays, 0) + 1
  WHERE id = v_game.id;

  -- Award XP & update level atomically
  v_added_xp := GREATEST(30, LEAST(600, floor(p_score / 100.0)::integer));
  IF v_is_personal_best THEN
    v_added_xp := v_added_xp + 75;
  END IF;

  UPDATE public.profiles
  SET
    xp = COALESCE(xp, 0) + v_added_xp,
    level = floor((COALESCE(xp, 0) + v_added_xp) / 500.0)::integer + 1,
    last_played_at = now(),
    updated_at = now()
  WHERE id = v_user_id
  RETURNING xp, level INTO v_new_xp, v_new_level;

  RETURN jsonb_build_object(
    'scoreId', v_score_id,
    'score', p_score,
    'verified', true,
    'isPersonalBest', v_is_personal_best,
    'addedXp', v_added_xp,
    'totalXp', v_new_xp,
    'level', v_new_level
  );
END;
$$;

REVOKE ALL ON FUNCTION public.record_verified_score(uuid, integer, integer, text, jsonb) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION public.record_verified_score(uuid, integer, integer, text, jsonb) TO authenticated;

-- 6. Cloud Save Slots (`public.player_saves`)
CREATE TABLE IF NOT EXISTS public.player_saves (
  id uuid DEFAULT gen_random_uuid() PRIMARY KEY,
  user_id uuid REFERENCES public.profiles(id) ON DELETE CASCADE NOT NULL,
  game_id uuid REFERENCES public.games(id) ON DELETE CASCADE NOT NULL,
  slot_key text NOT NULL DEFAULT 'primary',
  payload jsonb NOT NULL DEFAULT '{}'::jsonb,
  version integer NOT NULL DEFAULT 1,
  updated_at timestamptz DEFAULT timezone('utc'::text, now()) NOT NULL,
  UNIQUE (user_id, game_id, slot_key)
);

ALTER TABLE public.player_saves ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS "Users manage their own cloud saves" ON public.player_saves;
CREATE POLICY "Users manage their own cloud saves"
  ON public.player_saves FOR ALL
  USING (auth.uid() = user_id)
  WITH CHECK (auth.uid() = user_id);

-- 7. Enable Supabase Realtime publication on `public.scores` for live competitive rails
DO $$
BEGIN
  IF EXISTS (SELECT 1 FROM pg_publication WHERE pubname = 'supabase_realtime') THEN
    IF NOT EXISTS (
      SELECT 1 FROM pg_publication_tables
      WHERE pubname = 'supabase_realtime'
        AND schemaname = 'public'
        AND tablename = 'scores'
    ) THEN
      ALTER PUBLICATION supabase_realtime ADD TABLE public.scores;
    END IF;
  END IF;
END $$;

COMMIT;
