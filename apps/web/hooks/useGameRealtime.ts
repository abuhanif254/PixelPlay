'use client';

import { useEffect, useState, useCallback, useRef } from 'react';
import { createClient } from '@/lib/supabase/client';

export interface LiveLeaderboardEntry {
  id: string;
  rank: number;
  userId: string;
  username: string;
  avatarUrl?: string;
  score: number;
  durationMs?: number | null;
  isVerified: boolean;
  createdAt: string;
}

export interface LiveFeedEvent {
  id: string;
  username: string;
  score: number;
  isRecord?: boolean;
  timestamp: string;
}

interface UseGameRealtimeOptions {
  slug: string;
  gameId?: string;
  initialEntries?: LiveLeaderboardEntry[];
  currentUsername?: string | null;
}

export function useGameRealtime({
  slug,
  gameId,
  initialEntries = [],
  currentUsername,
}: UseGameRealtimeOptions) {
  const [entries, setEntries] = useState<LiveLeaderboardEntry[]>(initialEntries);
  const [activePlayers, setActivePlayers] = useState<number>(1);
  const [liveEvents, setLiveEvents] = useState<LiveFeedEvent[]>([]);
  const [connectionState, setConnectionState] = useState<'connecting' | 'live' | 'offline'>('connecting');
  const channelRef = useRef<any>(null);

  const refreshLeaderboard = useCallback(async () => {
    if (!gameId) return;
    try {
      const supabase = createClient();
      const { data } = await supabase
        .from('scores')
        .select(
          `
          id,
          score,
          duration_ms,
          is_verified,
          created_at,
          user_id,
          profiles:user_id (id, username, avatar_url)
        `
        )
        .eq('game_id', gameId)
        .order('score', { ascending: false })
        .limit(40);

      if (!data) return;

      // Deduplicate by userId so leaderboard shows each player's personal best
      const bestByUser = new Map<string, LiveLeaderboardEntry>();
      for (const row of data as any[]) {
        const profile = Array.isArray(row.profiles) ? row.profiles[0] : row.profiles;
        const uid = row.user_id || profile?.id;
        if (!uid || bestByUser.has(uid)) continue;
        bestByUser.set(uid, {
          id: row.id,
          rank: bestByUser.size + 1,
          userId: uid,
          username: profile?.username || 'Pilot',
          avatarUrl: profile?.avatar_url || undefined,
          score: Number(row.score || 0),
          durationMs: row.duration_ms ?? null,
          isVerified: Boolean(row.is_verified),
          createdAt: row.created_at,
        });
        if (bestByUser.size >= 15) break;
      }

      setEntries(Array.from(bestByUser.values()));
    } catch {
      // Keep current entries on transient fetch failure
    }
  }, [gameId]);

  const broadcastRunScore = useCallback(
    (username: string, score: number, isRecord = false) => {
      const evt: LiveFeedEvent = {
        id: `${Date.now()}-${Math.random().toString(36).slice(2, 7)}`,
        username,
        score,
        isRecord,
        timestamp: new Date().toISOString(),
      };
      setLiveEvents((prev) => [evt, ...prev].slice(0, 12));
      if (channelRef.current) {
        channelRef.current
          .send({
            type: 'broadcast',
            event: 'score_posted',
            payload: evt,
          })
          .catch(() => {});
      }
      refreshLeaderboard();
    },
    [refreshLeaderboard]
  );

  useEffect(() => {
    const supabase = createClient();
    const presenceKey = currentUsername || `guest-${Math.random().toString(36).slice(2, 8)}`;

    const channel = supabase.channel(`spielcade:game:${slug}`, {
      config: { presence: { key: presenceKey } },
    });
    channelRef.current = channel;

    channel.on('presence', { event: 'sync' }, () => {
      const state = channel.presenceState();
      const count = Object.keys(state).length;
      setActivePlayers(Math.max(1, count));
    });

    channel.on('broadcast', { event: 'score_posted' }, ({ payload }: any) => {
      if (!payload) return;
      setLiveEvents((prev) => [payload as LiveFeedEvent, ...prev].slice(0, 12));
      refreshLeaderboard();
    });

    if (gameId) {
      channel.on(
        'postgres_changes',
        {
          event: 'INSERT',
          schema: 'public',
          table: 'scores',
          filter: `game_id=eq.${gameId}`,
        },
        () => {
          refreshLeaderboard();
        }
      );
    }

    channel.subscribe(async (status: string) => {
      if (status === 'SUBSCRIBED') {
        setConnectionState('live');
        await channel.track({
          user: presenceKey,
          online_at: new Date().toISOString(),
        });
      } else if (status === 'CHANNEL_ERROR' || status === 'TIMED_OUT') {
        setConnectionState('offline');
      }
    });

    return () => {
      channelRef.current = null;
      supabase.removeChannel(channel);
    };
  }, [slug, gameId, currentUsername, refreshLeaderboard]);

  return {
    entries,
    activePlayers,
    liveEvents,
    connectionState,
    refreshLeaderboard,
    broadcastRunScore,
  };
}
