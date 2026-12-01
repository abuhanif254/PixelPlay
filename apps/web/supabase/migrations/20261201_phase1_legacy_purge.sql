-- ==============================================================================
-- Migration: 20261201_phase1_legacy_purge.sql
-- Phase 1: Spielcade 2.0 SEO Reset & Clean-Slate Database Purge
--
-- What this migration does:
--   1. Creates a private `legacy_archive` schema (revoked from anon/authenticated
--      so PostgREST cannot expose archived rows).
--   2. Takes an idempotent archival snapshot of all legacy games, scores,
--      reviews, and saves before purging.
--   3. Purges ALL 18,000+ third-party imported games AND legacy 2D built-in
--      games (`snake`, `2048`, `flappy-bird`, etc.) from `public.games`.
--      Foreign keys (`ON DELETE CASCADE` / `ON DELETE SET NULL`) automatically
--      clean dependent scores, reviews, and saves while preserving `auth.users`
--      and `public.profiles`.
--   4. Clears stale legacy game references from `profiles.favorite_game_ids`
--      and `user_games` (handling both `uuid[]`/`text[]` arrays and `jsonb`).
-- ==============================================================================

BEGIN;

-- 1. Create private archive schema (not exposed to PostgREST / public roles)
CREATE SCHEMA IF NOT EXISTS legacy_archive;
REVOKE ALL ON SCHEMA legacy_archive FROM PUBLIC;
DO $$
BEGIN
  IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'anon') THEN
    REVOKE ALL ON SCHEMA legacy_archive FROM anon;
  END IF;
  IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'authenticated') THEN
    REVOKE ALL ON SCHEMA legacy_archive FROM authenticated;
  END IF;
END $$;

-- 2. Idempotent archival snapshots of legacy tables prior to purge
DO $$
BEGIN
  IF to_regclass('public.games') IS NOT NULL
     AND to_regclass('legacy_archive.games_20261201') IS NULL THEN
    EXECUTE 'CREATE TABLE legacy_archive.games_20261201 AS TABLE public.games';
  END IF;

  IF to_regclass('public.scores') IS NOT NULL
     AND to_regclass('legacy_archive.scores_20261201') IS NULL THEN
    EXECUTE 'CREATE TABLE legacy_archive.scores_20261201 AS TABLE public.scores';
  END IF;

  IF to_regclass('public.game_reviews') IS NOT NULL
     AND to_regclass('legacy_archive.game_reviews_20261201') IS NULL THEN
    EXECUTE 'CREATE TABLE legacy_archive.game_reviews_20261201 AS TABLE public.game_reviews';
  END IF;

  IF to_regclass('public.game_saves') IS NOT NULL
     AND to_regclass('legacy_archive.game_saves_20261201') IS NULL THEN
    EXECUTE 'CREATE TABLE legacy_archive.game_saves_20261201 AS TABLE public.game_saves';
  END IF;
END $$;

-- 3. Purge ALL legacy third-party imported games & retired 2D built-ins
--    (Cascades cleanly to orphaned scores, game_reviews, and game_saves)
DELETE FROM public.games;

-- 4. Clear stale legacy game IDs/slugs from user profiles & user_games
--    Introspects exact column type so both `uuid[]`/`text[]` and `jsonb` succeed.
DO $$
DECLARE
  v_data_type text;
  v_udt_name text;
BEGIN
  SELECT data_type, udt_name INTO v_data_type, v_udt_name
  FROM information_schema.columns
  WHERE table_schema = 'public'
    AND table_name = 'profiles'
    AND column_name = 'favorite_game_ids';

  IF v_udt_name = '_uuid' THEN
    EXECUTE 'UPDATE public.profiles SET favorite_game_ids = ''{}''::uuid[] WHERE favorite_game_ids IS DISTINCT FROM ''{}''::uuid[]';
  ELSIF v_udt_name = '_text' THEN
    EXECUTE 'UPDATE public.profiles SET favorite_game_ids = ''{}''::text[] WHERE favorite_game_ids IS DISTINCT FROM ''{}''::text[]';
  ELSIF v_udt_name = 'jsonb' THEN
    EXECUTE 'UPDATE public.profiles SET favorite_game_ids = ''[]''::jsonb WHERE favorite_game_ids IS DISTINCT FROM ''[]''::jsonb';
  ELSIF v_udt_name = 'json' THEN
    EXECUTE 'UPDATE public.profiles SET favorite_game_ids = ''[]''::json';
  ELSIF v_data_type = 'ARRAY' THEN
    EXECUTE 'UPDATE public.profiles SET favorite_game_ids = ''{}''';
  END IF;

  IF to_regclass('public.user_games') IS NOT NULL THEN
    SELECT data_type, udt_name INTO v_data_type, v_udt_name
    FROM information_schema.columns
    WHERE table_schema = 'public'
      AND table_name = 'user_games'
      AND column_name = 'recent_games';

    IF v_udt_name = '_uuid' THEN
      EXECUTE 'UPDATE public.user_games SET recent_games = ''{}''::uuid[]';
    ELSIF v_udt_name = '_text' THEN
      EXECUTE 'UPDATE public.user_games SET recent_games = ''{}''::text[]';
    ELSIF v_udt_name = 'jsonb' THEN
      EXECUTE 'UPDATE public.user_games SET recent_games = ''[]''::jsonb';
    ELSIF v_udt_name = 'json' THEN
      EXECUTE 'UPDATE public.user_games SET recent_games = ''[]''::json';
    ELSIF v_data_type = 'ARRAY' THEN
      EXECUTE 'UPDATE public.user_games SET recent_games = ''{}''';
    END IF;

    SELECT data_type, udt_name INTO v_data_type, v_udt_name
    FROM information_schema.columns
    WHERE table_schema = 'public'
      AND table_name = 'user_games'
      AND column_name = 'favorites';

    IF v_udt_name = '_uuid' THEN
      EXECUTE 'UPDATE public.user_games SET favorites = ''{}''::uuid[]';
    ELSIF v_udt_name = '_text' THEN
      EXECUTE 'UPDATE public.user_games SET favorites = ''{}''::text[]';
    ELSIF v_udt_name = 'jsonb' THEN
      EXECUTE 'UPDATE public.user_games SET favorites = ''[]''::jsonb';
    ELSIF v_udt_name = 'json' THEN
      EXECUTE 'UPDATE public.user_games SET favorites = ''[]''::json';
    ELSIF v_data_type = 'ARRAY' THEN
      EXECUTE 'UPDATE public.user_games SET favorites = ''{}''';
    END IF;
  END IF;
END $$;

-- 5. Verification notice
DO $$
DECLARE
  v_live_games integer := 0;
  v_archived_games integer := 0;
BEGIN
  SELECT count(*) INTO v_live_games FROM public.games;
  IF to_regclass('legacy_archive.games_20261201') IS NOT NULL THEN
    SELECT count(*) INTO v_archived_games FROM legacy_archive.games_20261201;
  END IF;
  RAISE NOTICE 'Spielcade Phase 1 Purge Complete -> Live public.games: %, Archived snapshot: %',
    v_live_games, v_archived_games;
END $$;

COMMIT;

-- Post-migration storage reclamation (run outside transaction in SQL Editor if desired):
-- VACUUM ANALYZE public.games;
-- VACUUM ANALYZE public.scores;
