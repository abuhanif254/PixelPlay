import { NextRequest, NextResponse } from 'next/server';
import { revalidatePath } from 'next/cache';
import { z } from 'zod';
import { computeDeterministicRunDigest } from '@spielcade/wasm-abi';
import { createClient } from '@/lib/supabase/server';
import { verifyRunSessionToken } from '@/lib/security/session-signer';

const SubmitScoreSchema = z.object({
  sessionToken: z.string().min(10),
  slug: z.string().min(2).max(64),
  score: z.number().finite().min(0).max(10_000_000),
  durationMs: z.number().int().min(500).max(3_600_000),
  checkpoints: z.number().int().min(0).max(100_000).default(0),
  telemetryHash: z.string().min(4).max(128),
  metadata: z.record(z.union([z.string(), z.number(), z.boolean()])).optional(),
});

/**
 * Cryptographically verifies a completed WASM run and records it atomically
 * via the `public.record_verified_score` SECURITY DEFINER RPC.
 */
export async function POST(request: NextRequest) {
  let rawBody: unknown;
  try {
    rawBody = await request.json();
  } catch {
    return NextResponse.json({ error: 'Invalid JSON payload' }, { status: 400 });
  }

  const parsed = SubmitScoreSchema.safeParse(rawBody);
  if (!parsed.success) {
    return NextResponse.json(
      { error: 'Invalid run submission payload', issues: parsed.error.flatten() },
      { status: 400 }
    );
  }

  const { sessionToken, slug, score, durationMs, checkpoints, telemetryHash, metadata } = parsed.data;
  const cleanScore = Math.floor(score);

  // 1. Verify HMAC-SHA256 session signature & expiry
  const verifiedToken = verifyRunSessionToken(sessionToken);
  if (!verifiedToken.valid) {
    return NextResponse.json(
      { error: `Anti-Cheat Rejection: ${verifiedToken.reason}` },
      { status: 403 }
    );
  }

  const claims = verifiedToken.payload;
  if (claims.slug !== slug.toLowerCase()) {
    return NextResponse.json(
      { error: 'Anti-Cheat Rejection: Session slug mismatch' },
      { status: 403 }
    );
  }

  // 2. Verify authenticated user matches signed session owner
  const supabase = await createClient();
  const {
    data: { user },
  } = await supabase.auth.getUser();

  if (!user || user.id !== claims.uid) {
    return NextResponse.json(
      { error: 'Authentication mismatch for signed run session' },
      { status: 401 }
    );
  }

  // 3. Recompute and verify deterministic run telemetry digest
  const expectedDigest = computeDeterministicRunDigest(
    claims.slug,
    claims.seed,
    cleanScore,
    durationMs,
    checkpoints
  );

  if (telemetryHash !== expectedDigest) {
    return NextResponse.json(
      { error: 'Anti-Cheat Rejection: Telemetry digest verification failed' },
      { status: 403 }
    );
  }

  // 4. Commit atomically via SECURITY DEFINER Postgres RPC (enforces wall-clock & velocity bounds)
  const { data, error } = await supabase.rpc('record_verified_score', {
    p_session_id: claims.sid,
    p_score: cleanScore,
    p_duration_ms: durationMs,
    p_telemetry_hash: telemetryHash,
    p_run_metadata: {
      checkpoints,
      ...(metadata || {}),
    },
  });

  if (error) {
    return NextResponse.json({ error: error.message }, { status: 403 });
  }

  revalidatePath('/leaderboard');
  revalidatePath(`/games/${claims.slug}`);
  revalidatePath('/profile');

  return NextResponse.json({
    success: true,
    ...(typeof data === 'object' && data ? data : { verified: true, score: cleanScore }),
  });
}
