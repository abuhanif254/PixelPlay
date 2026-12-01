import React from 'react';
import Link from 'next/link';
import { notFound } from 'next/navigation';
import type { Metadata } from 'next';
import { Trophy, ShieldCheck, Award, Flame, ArrowLeft, Clock } from 'lucide-react';
import { createPublicClient } from '@/lib/supabase/server';

export const revalidate = 60;

interface ProfilePageProps {
  params: Promise<{ username: string }>;
}

function getRankTier(level: number): { name: string; color: string } {
  if (level >= 40) return { name: 'APEX', color: '#FF2E54' };
  if (level >= 25) return { name: 'DIAMOND', color: '#00E5FF' };
  if (level >= 15) return { name: 'PLATINUM', color: '#C8FF00' };
  if (level >= 8) return { name: 'GOLD', color: '#FFB020' };
  if (level >= 3) return { name: 'SILVER', color: '#CBD5E1' };
  return { name: 'ROOKIE', color: '#94A3B8' };
}

export async function generateMetadata({ params }: ProfilePageProps): Promise<Metadata> {
  const { username } = await params;
  const supabase = createPublicClient();
  const { data: profile } = await supabase
    .from('profiles')
    .select('username, full_name, bio')
    .eq('username', decodeURIComponent(username))
    .maybeSingle();

  if (!profile) {
    return {
      title: 'Player Not Found | Spielcade',
      robots: { index: false, follow: false },
    };
  }

  const displayName = profile.full_name || profile.username;
  return {
    title: `${displayName} (@${profile.username}) — Player Dossier | Spielcade`,
    description: profile.bio || `Verified competitive standings and achievements for ${displayName} on Spielcade.`,
    robots: { index: false, follow: true },
  };
}

export default async function PlayerDossierPage({ params }: ProfilePageProps) {
  const { username } = await params;
  const decoded = decodeURIComponent(username);
  const supabase = createPublicClient();

  const { data: profile } = await supabase
    .from('profiles')
    .select('id, username, full_name, avatar_url, bio, xp, level, streak, created_at')
    .eq('username', decoded)
    .maybeSingle();

  if (!profile) {
    notFound();
  }

  const [{ data: scores }, { data: achievements }] = await Promise.all([
    supabase
      .from('scores')
      .select(
        `
        id,
        score,
        duration_ms,
        is_verified,
        created_at,
        games:game_id (slug, title, category)
      `
      )
      .eq('user_id', profile.id)
      .order('created_at', { ascending: false })
      .limit(20),
    supabase
      .from('user_achievements')
      .select(
        `
        unlocked_at,
        achievements:achievement_id (title, description, icon, xp_reward)
      `
      )
      .eq('user_id', profile.id)
      .limit(12),
  ]);

  const level = Number(profile.level || 1);
  const xp = Number(profile.xp || 0);
  const tier = getRankTier(level);
  const xpIntoLevel = xp % 500;
  const xpPercent = Math.min(100, Math.round((xpIntoLevel / 500) * 100));
  const bestScore = (scores || []).reduce((max: number, r: any) => Math.max(max, Number(r.score || 0)), 0);

  return (
    <div className="min-h-screen bg-[#06070B] text-[#F4F5F8] pt-24 pb-20">
      <div className="max-w-5xl mx-auto px-4 sm:px-6 lg:px-8">
        <Link
          href="/leaderboard"
          className="inline-flex items-center gap-2 text-xs font-mono text-zinc-400 hover:text-white mb-6"
        >
          <ArrowLeft className="w-3.5 h-3.5" />
          <span>Back to Global Arena</span>
        </Link>

        {/* Player Dossier Hero */}
        <section className="obsidian-panel rounded-2xl p-6 sm:p-8 mb-8">
          <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-6">
            <div className="flex items-center gap-5">
              <div
                className="w-20 h-20 rounded-2xl overflow-hidden bg-[#0D0F17] border-2 shrink-0 flex items-center justify-center text-2xl font-display font-bold text-white"
                style={{ borderColor: tier.color }}
              >
                {profile.avatar_url ? (
                  <img
                    src={profile.avatar_url}
                    alt={profile.username}
                    className="w-full h-full object-cover"
                  />
                ) : (
                  profile.username.slice(0, 2).toUpperCase()
                )}
              </div>

              <div>
                <div className="flex flex-wrap items-center gap-2.5">
                  <h1 className="text-2xl sm:text-3xl font-display font-bold text-white">
                    {profile.full_name || profile.username}
                  </h1>
                  <span
                    className="px-2.5 py-0.5 rounded-md text-[11px] font-mono font-bold border"
                    style={{
                      color: tier.color,
                      borderColor: `${tier.color}55`,
                      backgroundColor: `${tier.color}15`,
                    }}
                  >
                    {tier.name} • LVL {level}
                  </span>
                </div>
                <p className="text-xs font-mono text-zinc-500 mt-1">@{profile.username}</p>
                {profile.bio && (
                  <p className="text-sm text-zinc-300 mt-2 max-w-lg">{profile.bio}</p>
                )}
              </div>
            </div>

            <div className="grid grid-cols-3 gap-3 font-mono text-center">
              <div className="p-3 rounded-xl bg-[#06070B]/80 border border-white/[0.06]">
                <div className="text-[10px] text-zinc-500 uppercase">Total XP</div>
                <div className="text-base font-bold text-[#00E5FF] tabular-nums mt-0.5">
                  {xp.toLocaleString()}
                </div>
              </div>
              <div className="p-3 rounded-xl bg-[#06070B]/80 border border-white/[0.06]">
                <div className="text-[10px] text-zinc-500 uppercase">Peak Score</div>
                <div className="text-base font-bold text-white tabular-nums mt-0.5">
                  {bestScore.toLocaleString()}
                </div>
              </div>
              <div className="p-3 rounded-xl bg-[#06070B]/80 border border-white/[0.06]">
                <div className="text-[10px] text-zinc-500 uppercase">Streak</div>
                <div className="text-base font-bold text-amber-400 tabular-nums mt-0.5 inline-flex items-center justify-center gap-1">
                  <Flame className="w-3.5 h-3.5" />
                  {profile.streak || 0}d
                </div>
              </div>
            </div>
          </div>

          {/* Prestige Progress */}
          <div className="mt-6 pt-5 border-t border-white/[0.07]">
            <div className="flex items-center justify-between text-xs font-mono text-zinc-400 mb-2 tabular-nums">
              <span>Level {level} Progress</span>
              <span>{xpIntoLevel} / 500 XP to Level {level + 1}</span>
            </div>
            <div className="w-full h-2 rounded-full bg-white/10 overflow-hidden">
              <div
                className="h-full rounded-full"
                style={{ width: `${xpPercent}%`, backgroundColor: tier.color }}
              />
            </div>
          </div>
        </section>

        <div className="grid grid-cols-1 lg:grid-cols-12 gap-8">
          {/* Verified Runs */}
          <section className="lg:col-span-8 obsidian-panel rounded-2xl p-6">
            <div className="flex items-center justify-between mb-5">
              <h2 className="text-lg font-display font-bold text-white inline-flex items-center gap-2">
                <Trophy className="w-4 h-4 text-[#00E5FF]" />
                <span>Recent Ranked Runs</span>
              </h2>
              <span className="text-xs font-mono text-zinc-500">{(scores || []).length} runs</span>
            </div>

            {!scores || scores.length === 0 ? (
              <p className="text-sm text-zinc-500 py-8 text-center">
                No verified Spielcade 2.0 runs recorded yet.
              </p>
            ) : (
              <div className="space-y-2">
                {scores.map((row: any) => {
                  const game = Array.isArray(row.games) ? row.games[0] : row.games;
                  return (
                    <div
                      key={row.id}
                      className="flex items-center justify-between px-4 py-3 rounded-xl bg-[#06070B]/70 border border-white/[0.05]"
                    >
                      <div>
                        <div className="flex items-center gap-2">
                          <span className="text-sm font-semibold text-white">
                            {game?.title || 'Spielcade Original'}
                          </span>
                          {row.is_verified && (
                            <ShieldCheck className="w-3.5 h-3.5 text-emerald-400" />
                          )}
                        </div>
                        <div className="text-[11px] font-mono text-zinc-500 mt-0.5 flex items-center gap-2 tabular-nums">
                          <span>{new Date(row.created_at).toLocaleDateString()}</span>
                          {row.duration_ms && (
                            <span className="inline-flex items-center gap-1">
                              <Clock className="w-3 h-3" />
                              {(row.duration_ms / 1000).toFixed(2)}s
                            </span>
                          )}
                        </div>
                      </div>
                      <span className="font-mono text-base font-bold text-[#00E5FF] tabular-nums">
                        {Number(row.score || 0).toLocaleString()}
                      </span>
                    </div>
                  );
                })}
              </div>
            )}
          </section>

          {/* Trophy Cabinet */}
          <section className="lg:col-span-4 obsidian-panel rounded-2xl p-6">
            <h2 className="text-lg font-display font-bold text-white inline-flex items-center gap-2 mb-5">
              <Award className="w-4 h-4 text-amber-400" />
              <span>Trophy Cabinet</span>
            </h2>
            {!achievements || achievements.length === 0 ? (
              <p className="text-sm text-zinc-500 py-8 text-center">
                Trophies unlock automatically on verified competitive runs.
              </p>
            ) : (
              <div className="space-y-2.5">
                {achievements.map((item: any, idx: number) => {
                  const ach = Array.isArray(item.achievements) ? item.achievements[0] : item.achievements;
                  return (
                    <div
                      key={idx}
                      className="p-3 rounded-xl bg-[#06070B]/70 border border-white/[0.06]"
                    >
                      <div className="text-sm font-semibold text-white">{ach?.title || 'Achievement'}</div>
                      {ach?.description && (
                        <p className="text-xs text-zinc-400 mt-0.5">{ach.description}</p>
                      )}
                    </div>
                  );
                })}
              </div>
            )}
          </section>
        </div>
      </div>
    </div>
  );
}
