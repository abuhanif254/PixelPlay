import { NextRequest, NextResponse } from 'next/server';
import { z } from 'zod';
import { createClient } from '@/lib/supabase/server';
import { generateSessionNonce, signRunSessionToken } from '@/lib/security/session-signer';

const StartSessionBodySchema = z.object({
  slug: z
    .string()
    .min(2)
    .max(64)
    .regex(/^[a-z0-9-]+$/),
});

/**
 * Starts a competitive run session for an exclusive 3D WASM game.
 * - Authenticated users receive an HMAC-signed `sessionToken` + deterministic `runSeed`
 *   backed by `public.game_sessions` via the `start_game_session` RPC.
 * - Guests receive an unranked deterministic seed so instant-play works with zero login wall.
 */
export async function POST(request: NextRequest) {
  let rawBody: unknown;
  try {
    rawBody = await request.json();
  } catch {
    return NextResponse.json({ error: 'Invalid JSON payload' }, { status: 400 });
  }

  const parsed = StartSessionBodySchema.safeParse(rawBody);
  if (!parsed.success) {
    return NextResponse.json({ error: 'Invalid game slug' }, { status: 400 });
  }

  const { slug } = parsed.data;
  const supabase = await createClient();
  const {
    data: { user },
  } = await supabase.auth.getUser();

  // Guest instant-play mode (unranked local session)
  if (!user) {
    const guestSeed = Math.floor(Math.random() * 2_147_483_646) + 1;
    return NextResponse.json({
      ranked: false,
      runSeed: guestSeed,
      sessionToken: null,
      expiresAt: new Date(Date.now() + 30 * 60 * 1000).toISOString(),
    });
  }

  const nonce = generateSessionNonce();
  const { data, error } = await supabase.rpc('start_game_session', {
    p_game_slug: slug,
    p_nonce: nonce,
  });

  if (error || !data || (Array.isArray(data) && data.length === 0)) {
    // Graceful fallback if game is registered locally in preview/dev before DB seeding
    const fallbackSeed = Math.floor(Math.random() * 2_147_483_646) + 1;
    return NextResponse.json(
      {
        ranked: false,
        runSeed: fallbackSeed,
        sessionToken: null,
        warning: error?.message || 'Game not yet provisioned in ranked database',
      },
      { status: 200 }
    );
  }

  const row = Array.isArray(data) ? data[0] : data;
  const expMs = new Date(row.expires_at).getTime();
  const sessionToken = signRunSessionToken({
    sid: row.session_id,
    uid: user.id,
    slug,
    seed: Number(row.run_seed),
    nonce,
    exp: expMs,
  });

  return NextResponse.json({
    ranked: true,
    sessionId: row.session_id,
    runSeed: Number(row.run_seed),
    sessionToken,
    expiresAt: row.expires_at,
  });
}
