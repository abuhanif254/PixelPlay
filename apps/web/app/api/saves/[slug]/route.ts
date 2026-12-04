import { NextRequest, NextResponse } from 'next/server';
import { z } from 'zod';
import { createClient } from '@/lib/supabase/server';

const SaveBodySchema = z.object({
  slotKey: z.string().min(1).max(32).default('primary'),
  payload: z.record(z.unknown()),
});

export async function GET(
  request: NextRequest,
  context: { params: Promise<{ slug: string }> }
) {
  const { slug } = await context.params;
  const slotKey =
    request.nextUrl.searchParams.get('slot') ||
    request.nextUrl.searchParams.get('slotKey') ||
    'primary';

  const supabase = await createClient();
  const {
    data: { user },
  } = await supabase.auth.getUser();

  if (!user) {
    return NextResponse.json({ authenticated: false, save: null }, { status: 200 });
  }

  const { data: game } = await supabase
    .from('games')
    .select('id')
    .eq('slug', slug.toLowerCase())
    .maybeSingle();

  if (!game) {
    return NextResponse.json({ authenticated: true, save: null }, { status: 200 });
  }

  const { data: save } = await supabase
    .from('player_saves')
    .select('slot_key, payload, version, updated_at')
    .eq('user_id', user.id)
    .eq('game_id', game.id)
    .eq('slot_key', slotKey)
    .maybeSingle();

  return NextResponse.json({ authenticated: true, save: save || null });
}

export async function PUT(
  request: NextRequest,
  context: { params: Promise<{ slug: string }> }
) {
  const { slug } = await context.params;
  let rawBody: unknown;
  try {
    rawBody = await request.json();
  } catch {
    return NextResponse.json({ error: 'Invalid JSON payload' }, { status: 400 });
  }

  const parsed = SaveBodySchema.safeParse(rawBody);
  if (!parsed.success) {
    return NextResponse.json({ error: 'Invalid save payload' }, { status: 400 });
  }

  const supabase = await createClient();
  const {
    data: { user },
  } = await supabase.auth.getUser();

  if (!user) {
    return NextResponse.json({ error: 'Authentication required' }, { status: 401 });
  }

  const { data: game } = await supabase
    .from('games')
    .select('id')
    .eq('slug', slug.toLowerCase())
    .maybeSingle();

  if (!game) {
    return NextResponse.json({ error: 'Game not found' }, { status: 404 });
  }

  const { data: existing } = await supabase
    .from('player_saves')
    .select('version')
    .eq('user_id', user.id)
    .eq('game_id', game.id)
    .eq('slot_key', parsed.data.slotKey)
    .maybeSingle();

  const nextVersion = (existing?.version || 0) + 1;

  const { error } = await supabase.from('player_saves').upsert(
    {
      user_id: user.id,
      game_id: game.id,
      slot_key: parsed.data.slotKey,
      payload: parsed.data.payload,
      version: nextVersion,
      updated_at: new Date().toISOString(),
    },
    { onConflict: 'user_id,game_id,slot_key' }
  );

  if (error) {
    return NextResponse.json({ error: error.message }, { status: 500 });
  }

  return NextResponse.json({ success: true, version: nextVersion });
}
