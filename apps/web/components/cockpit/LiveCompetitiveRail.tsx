'use client';

import React, { useMemo, useState } from 'react';
import Link from 'next/link';
import { Trophy, Radio, ShieldCheck, Target, Activity, Users } from 'lucide-react';
import type { TelemetryFrame } from '@spielcade/wasm-abi';
import { useGameRealtime, type LiveLeaderboardEntry } from '@/hooks/useGameRealtime';

interface LiveCompetitiveRailProps {
  slug: string;
  gameId?: string;
  accentColor: string;
  initialEntries: LiveLeaderboardEntry[];
  liveTelemetry: TelemetryFrame | null;
  personalBest?: number | null;
}

export default function LiveCompetitiveRail({
  slug,
  gameId,
  accentColor,
  initialEntries,
  liveTelemetry,
  personalBest = null,
}: LiveCompetitiveRailProps) {
  const [activeTab, setActiveTab] = useState<'ranks' | 'pulse' | 'telemetry'>('ranks');
  const { entries, activePlayers, liveEvents, connectionState } = useGameRealtime({
    slug,
    gameId,
    initialEntries,
  });

  const currentScore = liveTelemetry?.score ?? 0;

  // Determine the "Next Rival to Beat" directly above the player's current score
  const nextRival = useMemo(() => {
    if (entries.length === 0) return null;
    const higher = entries.filter((e) => e.score > currentScore);
    if (higher.length === 0) return entries[0]; // Already beating #1!
    return higher[higher.length - 1];
  }, [entries, currentScore]);

  const rivalProgress = nextRival && nextRival.score > 0
    ? Math.min(100, Math.round((currentScore / nextRival.score) * 100))
    : 0;

  return (
    <aside className="flex flex-col h-full rounded-2xl bg-[#0D0F17] border border-white/[0.08] overflow-hidden shadow-2xl">
      {/* Live Rail Header */}
      <div className="px-4 py-3.5 border-b border-white/[0.07] flex items-center justify-between bg-[#090B11]">
        <div className="flex items-center gap-2">
          <span className="relative flex h-2 w-2">
            <span
              className={`animate-ping absolute inline-flex h-full w-full rounded-full opacity-75 ${
                connectionState === 'live' ? 'bg-emerald-400' : 'bg-amber-400'
              }`}
            />
            <span
              className={`relative inline-flex rounded-full h-2 w-2 ${
                connectionState === 'live' ? 'bg-emerald-500' : 'bg-amber-500'
              }`}
            />
          </span>
          <span className="text-xs font-mono font-semibold uppercase tracking-widest text-zinc-200">
            Live Arena
          </span>
        </div>

        <div className="inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full bg-white/[0.04] border border-white/[0.08] text-[11px] font-mono text-zinc-300 tabular-nums">
          <Users className="w-3 h-3 text-emerald-400" />
          <span>{activePlayers} online</span>
        </div>
      </div>

      {/* Next Rival Tracker */}
      {nextRival && (
        <div className="px-4 py-3 border-b border-white/[0.06] bg-white/[0.015]">
          <div className="flex items-center justify-between text-[11px] font-mono mb-1.5">
            <span className="inline-flex items-center gap-1.5 text-zinc-400">
              <Target className="w-3.5 h-3.5" style={{ color: accentColor }} />
              Target #{nextRival.rank}: <strong className="text-zinc-200">{nextRival.username}</strong>
            </span>
            <span className="text-zinc-300 tabular-nums">{nextRival.score.toLocaleString()}</span>
          </div>
          <div className="w-full h-1.5 rounded-full bg-white/10 overflow-hidden">
            <div
              className="h-full rounded-full transition-all duration-300"
              style={{ width: `${rivalProgress}%`, backgroundColor: accentColor }}
            />
          </div>
        </div>
      )}

      {/* Rail Tabs */}
      <div className="grid grid-cols-3 border-b border-white/[0.06] text-[11px] font-mono uppercase tracking-wider">
        {[
          { id: 'ranks' as const, label: 'Top Ranks', Icon: Trophy },
          { id: 'pulse' as const, label: 'Live Feed', Icon: Radio },
          { id: 'telemetry' as const, label: 'Telemetry', Icon: Activity },
        ].map(({ id, label, Icon }) => {
          const active = activeTab === id;
          return (
            <button
              key={id}
              type="button"
              onClick={() => setActiveTab(id)}
              className={`py-2.5 flex items-center justify-center gap-1.5 transition-colors cursor-pointer border-b-2 ${
                active
                  ? 'text-white bg-white/[0.04]'
                  : 'text-zinc-500 hover:text-zinc-300 border-transparent'
              }`}
              style={active ? { borderBottomColor: accentColor } : undefined}
            >
              <Icon className="w-3.5 h-3.5" />
              <span>{label}</span>
            </button>
          );
        })}
      </div>

      {/* Rail Content */}
      <div className="flex-1 overflow-y-auto p-3 space-y-1.5 min-h-[300px] max-h-[460px]">
        {activeTab === 'ranks' && (
          <>
            {entries.length === 0 ? (
              <div className="h-full flex flex-col items-center justify-center text-center py-12 px-4">
                <Trophy className="w-8 h-8 text-zinc-600 mb-3" />
                <p className="text-sm font-medium text-zinc-300">World Record Unclaimed</p>
                <p className="text-xs text-zinc-500 mt-1">
                  Launch the engine and complete a verified run to take #1 on the global board.
                </p>
              </div>
            ) : (
              entries.map((entry) => (
                <Link
                  key={entry.id}
                  href={`/profile/${encodeURIComponent(entry.username)}`}
                  className="flex items-center justify-between px-3 py-2 rounded-xl bg-white/[0.02] hover:bg-white/[0.06] border border-white/[0.04] transition-colors group"
                >
                  <div className="flex items-center gap-2.5 min-w-0">
                    <span
                      className={`w-6 text-xs font-mono font-bold tabular-nums ${
                        entry.rank === 1
                          ? 'text-amber-400'
                          : entry.rank === 2
                            ? 'text-zinc-300'
                            : entry.rank === 3
                              ? 'text-orange-400'
                              : 'text-zinc-500'
                      }`}
                    >
                      #{entry.rank}
                    </span>
                    <span className="text-xs font-medium text-zinc-200 group-hover:text-white truncate">
                      {entry.username}
                    </span>
                    {entry.isVerified && (
                      <ShieldCheck className="w-3.5 h-3.5 text-emerald-400 shrink-0" />
                    )}
                  </div>
                  <span className="text-xs font-mono font-bold tabular-nums text-white ml-2">
                    {entry.score.toLocaleString()}
                  </span>
                </Link>
              ))
            )}
          </>
        )}

        {activeTab === 'pulse' && (
          <>
            {liveEvents.length === 0 ? (
              <div className="py-12 px-4 text-center">
                <Radio className="w-7 h-7 text-zinc-600 mx-auto mb-2.5" />
                <p className="text-xs text-zinc-400">Listening for live verified runs...</p>
              </div>
            ) : (
              liveEvents.map((evt) => (
                <div
                  key={evt.id}
                  className="px-3 py-2.5 rounded-xl bg-white/[0.02] border border-white/[0.05] text-xs"
                >
                  <div className="flex items-center justify-between">
                    <span className="font-semibold text-white">{evt.username}</span>
                    <span className="font-mono font-bold tabular-nums" style={{ color: accentColor }}>
                      {evt.score.toLocaleString()}
                    </span>
                  </div>
                  <div className="text-[10px] font-mono text-zinc-500 mt-0.5">
                    {evt.isRecord ? 'NEW WORLD RECORD' : 'Verified Run Posted'}
                  </div>
                </div>
              ))
            )}
          </>
        )}

        {activeTab === 'telemetry' && (
          <div className="space-y-2.5 p-1 font-mono text-xs tabular-nums">
            <div className="p-3 rounded-xl bg-white/[0.02] border border-white/[0.06] flex justify-between">
              <span className="text-zinc-400">Personal Best</span>
              <span className="text-white font-bold">
                {personalBest !== null ? personalBest.toLocaleString() : '—'}
              </span>
            </div>
            <div className="p-3 rounded-xl bg-white/[0.02] border border-white/[0.06] flex justify-between">
              <span className="text-zinc-400">Frame Rate</span>
              <span className="text-emerald-400 font-bold">
                {liveTelemetry
                  ? `${liveTelemetry.fps ?? 60} FPS (${(Number.isFinite(Number(liveTelemetry.frameTimeMs)) ? Number(liveTelemetry.frameTimeMs) : 16.7).toFixed(1)}ms)`
                  : 'Standby'}
              </span>
            </div>
            <div className="p-3 rounded-xl bg-white/[0.02] border border-white/[0.06] flex justify-between">
              <span className="text-zinc-400">GPU Backend</span>
              <span className="text-zinc-200 uppercase">
                {liveTelemetry?.backend || 'WebGPU / WebGL2'}
              </span>
            </div>
            <div className="p-3 rounded-xl bg-white/[0.02] border border-white/[0.06] flex justify-between">
              <span className="text-zinc-400">Current Score</span>
              <span className="font-bold" style={{ color: accentColor }}>
                {currentScore.toLocaleString()}
              </span>
            </div>
            {liveTelemetry?.district && (
              <>
                <div className="p-3 rounded-xl bg-white/[0.02] border border-white/[0.06] flex justify-between">
                  <span className="text-zinc-400">District</span>
                  <span className="text-amber-300 font-bold">{liveTelemetry.district}</span>
                </div>
                <div className="p-3 rounded-xl bg-white/[0.02] border border-white/[0.06] flex justify-between">
                  <span className="text-zinc-400">Weather</span>
                  <span className="text-sky-300">{liveTelemetry.weather || 'Clear'}</span>
                </div>
                <div className="p-3 rounded-xl bg-white/[0.02] border border-white/[0.06] flex justify-between">
                  <span className="text-zinc-400">Streamed Chunks</span>
                  <span className="text-zinc-200">
                    {liveTelemetry.activeChunks ?? 0} ({liveTelemetry.physicsChunks ?? 0} phys)
                  </span>
                </div>
                {typeof liveTelemetry.drawCalls === 'number' && (
                  <div className="p-3 rounded-xl bg-white/[0.02] border border-white/[0.06] flex justify-between">
                    <span className="text-zinc-400">GPU Draw Calls</span>
                    <span className="text-emerald-400 font-bold">
                      {liveTelemetry.drawCalls} / 45
                    </span>
                  </div>
                )}
                <div className="p-3 rounded-xl bg-white/[0.02] border border-white/[0.06] flex justify-between">
                  <span className="text-zinc-400">Wallet</span>
                  <span className="text-lime-300 font-bold">
                    ৳{(liveTelemetry.walletBdt ?? 0).toLocaleString()}
                  </span>
                </div>
              </>
            )}
          </div>
        )}
      </div>

      {/* Footer CTA */}
      <div className="px-4 py-3 border-t border-white/[0.07] bg-[#090B11] flex items-center justify-between text-[11px] font-mono">
        <span className="text-zinc-500">Season S1-2026</span>
        <Link
          href={`/leaderboard?game=${encodeURIComponent(slug)}`}
          className="hover:underline font-semibold"
          style={{ color: accentColor }}
        >
          Full Standings →
        </Link>
      </div>
    </aside>
  );
}
