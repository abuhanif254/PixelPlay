import React from 'react';
import Link from 'next/link';
import type { Metadata } from 'next';
import { Trophy, ShieldCheck, Clock, Flame, Award } from 'lucide-react';
import { gamesManifestRegistry } from '@spielcade/games/registry';
import { createPublicClient } from '@/lib/supabase/server';

export const revalidate = 120;

interface LeaderboardProps {
  searchParams: Promise<{ game?: string; period?: string }>;
}

export async function generateMetadata({ searchParams }: LeaderboardProps): Promise<Metadata> {
  const sp = await searchParams;
  const hasFilter = Boolean(sp?.game || sp?.period);
  const gameTitle = sp?.game && gamesManifestRegistry[sp.game]?.title;

  return {
    title: gameTitle
      ? `${gameTitle} Global Leaderboard | Spielcade Arena`
      : 'Global Arena Leaderboard — Verified High Scores | Spielcade',
    description:
      'Cryptographically verified global rankings across Spielcade exclusive 3D WebAssembly & WebGPU games.',
    alternates: {
      canonical: 'https://spielcade.com/leaderboard',
    },
    robots: {
      index: !hasFilter,
      follow: true,
    },
  };
}

interface StandingRow {
  rank: number;
  userId: string;
  username: string;
  avatarUrl?: string;
  level: number;
  score: number;
  gameTitle: string;
  gameSlug?: string;
  durationMs?: number | null;
  isVerified: boolean;
}

export default async function GlobalArenaLeaderboardPage({ searchParams }: LeaderboardProps) {
  const sp = await searchParams;
  const selectedSlug = sp?.game || 'all';
  const selectedPeriod = sp?.period || 'all';
  const exclusiveGames = Object.values(gamesManifestRegistry);

  const standings: StandingRow[] = [];

  try {
    const supabase = createPublicClient();
    let targetGameId: string | null = null;

    if (selectedSlug !== 'all') {
      const { data: g } = await supabase
        .from('games')
        .select('id')
        .eq('slug', selectedSlug)
        .maybeSingle();
      targetGameId = g?.id || null;
    }

    let query = supabase
      .from('scores')
      .select(
        `
        id,
        score,
        duration_ms,
        is_verified,
        created_at,
        user_id,
        profiles:user_id (id, username, avatar_url, level, xp),
        games:game_id (id, title, slug)
      `
      )
      .order('score', { ascending: false })
      .limit(100);

    if (targetGameId) {
      query = query.eq('game_id', targetGameId);
    }

    if (selectedPeriod === '7d') {
      query = query.gte('created_at', new Date(Date.now() - 7 * 86400_000).toISOString());
    } else if (selectedPeriod === '30d') {
      query = query.gte('created_at', new Date(Date.now() - 30 * 86400_000).toISOString());
    }

    const { data: rows } = await query;
    const seenUsers = new Set<string>();

    for (const row of (rows || []) as any[]) {
      const profile = Array.isArray(row.profiles) ? row.profiles[0] : row.profiles;
      const game = Array.isArray(row.games) ? row.games[0] : row.games;
      const uid = row.user_id || profile?.id;
      if (!uid || seenUsers.has(uid)) continue;
      seenUsers.add(uid);

      standings.push({
        rank: standings.length + 1,
        userId: uid,
        username: profile?.username || 'Pilot',
        avatarUrl: profile?.avatar_url || undefined,
        level: Number(profile?.level || 1),
        score: Number(row.score || 0),
        gameTitle: game?.title || 'Spielcade Arena',
        gameSlug: game?.slug,
        durationMs: row.duration_ms ?? null,
        isVerified: Boolean(row.is_verified),
      });
      if (standings.length >= 50) break;
    }
  } catch {
    // Render clean standby standings on transient network issue
  }

  const topThree = standings.slice(0, 3);

  return (
    <div className="min-h-screen bg-[#06070B] text-[#F4F5F8] pt-24 pb-20">
      <div className="max-w-6xl mx-auto px-4 sm:px-6 lg:px-8">
        {/* Arena Header */}
        <div className="flex flex-col md:flex-row md:items-end justify-between gap-6 mb-10">
          <div>
            <div className="inline-flex items-center gap-2 px-3 py-1 rounded-full bg-amber-500/10 border border-amber-400/25 text-amber-300 text-xs font-mono mb-3">
              <Flame className="w-3.5 h-3.5" />
              <span>SEASON S1-2026 • VERIFIED GLOBAL ARENA</span>
            </div>
            <h1 className="text-3xl sm:text-5xl font-display font-bold text-white tracking-tight">
              Global Leaderboard
            </h1>
            <p className="text-sm sm:text-base text-zinc-400 mt-2 max-w-xl">
              Every ranked run is signed via HMAC session tokens and validated server-side against deterministic WASM telemetry digests.
            </p>
          </div>

          {/* Timeframe Filter */}
          <div className="inline-flex items-center p-1 rounded-xl bg-[#0D0F17] border border-white/[0.08] font-mono text-xs">
            {[
              { key: 'all', label: 'All Time' },
              { key: '30d', label: '30 Days' },
              { key: '7d', label: '7 Days' },
            ].map((tf) => {
              const active = selectedPeriod === tf.key;
              const href =
                selectedSlug === 'all'
                  ? tf.key === 'all'
                    ? '/leaderboard'
                    : `/leaderboard?period=${tf.key}`
                  : `/leaderboard?game=${encodeURIComponent(selectedSlug)}&period=${tf.key}`;
              return (
                <Link
                  key={tf.key}
                  href={href}
                  className={`px-3.5 py-2 rounded-lg transition-colors ${
                    active ? 'bg-white text-[#06070B] font-bold' : 'text-zinc-400 hover:text-white'
                  }`}
                >
                  {tf.label}
                </Link>
              );
            })}
          </div>
        </div>

        {/* Game Filter Pills */}
        {exclusiveGames.length > 0 && (
          <div className="flex flex-wrap gap-2 mb-8">
            <Link
              href="/leaderboard"
              className={`px-3.5 py-1.5 rounded-lg text-xs font-mono border transition-colors ${
                selectedSlug === 'all'
                  ? 'bg-[#00E5FF]/15 border-[#00E5FF]/50 text-[#00E5FF]'
                  : 'bg-white/[0.03] border-white/[0.08] text-zinc-400 hover:text-white'
              }`}
            >
              All Originals
            </Link>
            {exclusiveGames.map((g) => (
              <Link
                key={g.slug}
                href={`/leaderboard?game=${encodeURIComponent(g.slug)}`}
                className={`px-3.5 py-1.5 rounded-lg text-xs font-mono border transition-colors ${
                  selectedSlug === g.slug
                    ? 'bg-white text-[#06070B] border-white font-bold'
                    : 'bg-white/[0.03] border-white/[0.08] text-zinc-400 hover:text-white'
                }`}
              >
                {g.title}
              </Link>
            ))}
          </div>
        )}

        {/* Top 3 Podium */}
        {topThree.length > 0 && (
          <div className="grid grid-cols-1 md:grid-cols-3 gap-4 mb-8">
            {topThree.map((p) => (
              <Link
                key={p.userId}
                href={`/profile/${encodeURIComponent(p.username)}`}
                className={`obsidian-panel rounded-2xl p-6 flex flex-col justify-between gap-4 hover:border-white/20 transition-all ${
                  p.rank === 1 ? 'border-amber-400/35' : ''
                }`}
              >
                <div className="flex items-center justify-between">
                  <span
                    className={`font-mono text-sm font-bold ${
                      p.rank === 1
                        ? 'text-amber-400'
                        : p.rank === 2
                          ? 'text-zinc-300'
                          : 'text-orange-400'
                    }`}
                  >
                    RANK #{p.rank}
                  </span>
                  {p.isVerified && (
                    <span className="inline-flex items-center gap-1 text-[11px] font-mono text-emerald-400">
                      <ShieldCheck className="w-3.5 h-3.5" />
                      Verified
                    </span>
                  )}
                </div>

                <div>
                  <div className="text-xl font-display font-bold text-white truncate">
                    {p.username}
                  </div>
                  <div className="text-xs font-mono text-zinc-500 mt-0.5">
                    {p.gameTitle} • LVL {p.level}
                  </div>
                </div>

                <div className="text-3xl font-mono font-bold text-[#00E5FF] tabular-nums">
                  {p.score.toLocaleString()}
                </div>
              </Link>
            ))}
          </div>
        )}

        {/* Standings Table */}
        <div className="obsidian-panel rounded-2xl overflow-hidden">
          {standings.length === 0 ? (
            <div className="py-20 px-6 text-center">
              <Award className="w-10 h-10 text-zinc-600 mx-auto mb-4" />
              <h2 className="text-xl font-display font-bold text-white">
                Season S1-2026 Standings Ready
              </h2>
              <p className="text-sm text-zinc-400 max-w-md mx-auto mt-2">
                All legacy third-party scores were archived during the Spielcade 2.0 reset. Complete a verified run in any upcoming 3D original to claim the #1 World Record.
              </p>
              <Link
                href="/games"
                className="mt-6 inline-flex items-center gap-2 px-6 py-3 rounded-xl bg-[#00E5FF] text-[#06070B] font-display font-bold text-xs uppercase tracking-wider"
              >
                <Trophy className="w-4 h-4" />
                <span>Explore Exclusive Originals</span>
              </Link>
            </div>
          ) : (
            <div className="overflow-x-auto">
              <table className="w-full text-left border-collapse">
                <thead>
                  <tr className="border-b border-white/[0.07] bg-[#090B11] text-[11px] font-mono uppercase tracking-wider text-zinc-500">
                    <th className="py-3.5 px-5">Rank</th>
                    <th className="py-3.5 px-5">Player</th>
                    <th className="py-3.5 px-5">Original</th>
                    <th className="py-3.5 px-5">Run Time</th>
                    <th className="py-3.5 px-5 text-right">Verified Score</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-white/[0.05] text-sm">
                  {standings.map((row) => (
                    <tr
                      key={`${row.userId}-${row.rank}`}
                      className="hover:bg-white/[0.03] transition-colors"
                    >
                      <td className="py-3.5 px-5 font-mono font-bold tabular-nums text-zinc-400">
                        #{row.rank}
                      </td>
                      <td className="py-3.5 px-5">
                        <Link
                          href={`/profile/${encodeURIComponent(row.username)}`}
                          className="inline-flex items-center gap-2 font-semibold text-white hover:text-[#00E5FF]"
                        >
                          <span>{row.username}</span>
                          <span className="text-[10px] font-mono text-zinc-500">L{row.level}</span>
                          {row.isVerified && (
                            <ShieldCheck className="w-3.5 h-3.5 text-emerald-400" />
                          )}
                        </Link>
                      </td>
                      <td className="py-3.5 px-5 text-zinc-400">
                        {row.gameSlug ? (
                          <Link href={`/games/${row.gameSlug}`} className="hover:text-white">
                            {row.gameTitle}
                          </Link>
                        ) : (
                          row.gameTitle
                        )}
                      </td>
                      <td className="py-3.5 px-5 font-mono text-xs text-zinc-400 tabular-nums">
                        {row.durationMs ? (
                          <span className="inline-flex items-center gap-1">
                            <Clock className="w-3 h-3" />
                            {(row.durationMs / 1000).toFixed(2)}s
                          </span>
                        ) : (
                          '—'
                        )}
                      </td>
                      <td className="py-3.5 px-5 text-right font-mono font-bold text-white tabular-nums">
                        {row.score.toLocaleString()}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
