import React from 'react';
import Link from 'next/link';
import type { Metadata } from 'next';
import {
  ArrowRight,
  Cpu,
  Gauge,
  ShieldCheck,
  Trophy,
  Zap,
  Sparkles,
  Layers,
  Radio,
} from 'lucide-react';
import { gamesManifestRegistry } from '@spielcade/games/registry';
import { createPublicClient } from '@/lib/supabase/server';

export const revalidate = 300;

export const metadata: Metadata = {
  title: 'Spielcade — Exclusive 3D WebAssembly & WebGPU Browser Games',
  description:
    'Custom-built AAA 3D browser originals powered by Rust, C++, WebAssembly, and WebGPU. Sub-2s load times, locked 60fps performance, and cryptographically verified global leaderboards.',
  alternates: {
    canonical: 'https://spielcade.com',
  },
  openGraph: {
    title: 'Spielcade — Exclusive 3D WebAssembly & WebGPU Browser Games',
    description:
      'Custom-built AAA 3D browser originals powered by Rust, WebAssembly, and WebGPU with real-time global leaderboards.',
    url: 'https://spielcade.com',
    siteName: 'Spielcade',
    locale: 'en_US',
    type: 'website',
  },
};

export default async function HomePage() {
  const registeredGames = Object.values(gamesManifestRegistry).filter((g) => g.status === 'active');
  const featuredManifest = registeredGames[0] || null;

  // Fetch top global competitors from Supabase (non-blocking)
  let topPlayers: Array<{ id: string; username: string; xp: number; level: number }> = [];
  try {
    const supabase = createPublicClient();
    const { data } = await supabase
      .from('profiles')
      .select('id, username, xp, level')
      .not('username', 'is', null)
      .order('xp', { ascending: false })
      .limit(5);
    topPlayers = (data || []).map((p: any) => ({
      id: p.id,
      username: p.username,
      xp: Number(p.xp || 0),
      level: Number(p.level || 1),
    }));
  } catch {
    topPlayers = [];
  }

  return (
    <div className="min-h-screen bg-[#06070B] text-[#F4F5F8] pt-16">
      {/* HERO: Flagship Showcase */}
      <section className="relative overflow-hidden border-b border-white/[0.07]">
        <div className="absolute inset-0 obsidian-grid opacity-70 pointer-events-none" />
        <div
          className="absolute -top-40 left-1/2 -translate-x-1/2 w-[900px] h-[460px] rounded-full blur-[160px] pointer-events-none opacity-25"
          style={{
            background: featuredManifest
              ? `radial-gradient(circle, ${featuredManifest.theme.accent} 0%, transparent 70%)`
              : 'radial-gradient(circle, #00E5FF 0%, transparent 70%)',
          }}
        />

        <div className="relative max-w-7xl mx-auto px-4 sm:px-6 lg:px-8 py-20 lg:py-28">
          <div className="grid grid-cols-1 lg:grid-cols-12 gap-12 items-center">
            {/* Left Copy */}
            <div className="lg:col-span-7 space-y-6">
              <div className="inline-flex items-center gap-2.5 px-3.5 py-1.5 rounded-full bg-white/[0.04] border border-white/10 text-xs font-mono text-zinc-300">
                <span className="w-2 h-2 rounded-full bg-[#00E5FF] shadow-[0_0_10px_#00E5FF]" />
                <span>SPIELCADE 2.0 • 100% EXCLUSIVE 3D ORIGINALS</span>
              </div>

              <h1 className="text-4xl sm:text-5xl lg:text-6xl font-display font-bold tracking-tight text-white leading-[1.05]">
                Console-Grade 3D.
                <br />
                <span className="text-transparent bg-clip-text bg-gradient-to-r from-[#00E5FF] via-white to-[#C8FF00]">
                  Instant Browser Speed.
                </span>
              </h1>

              <p className="text-base sm:text-lg text-zinc-400 max-w-xl leading-relaxed">
                Zero third-party clutter. Every game on Spielcade is engineered in-house using{' '}
                <strong className="text-zinc-200 font-semibold">Rust, C++, WebAssembly &amp; WebGPU</strong>{' '}
                for sub-2-second cold starts, locked 60 FPS frame pacing, and real-time verified global competition.
              </p>

              <div className="flex flex-wrap items-center gap-4 pt-2">
                <Link
                  href={featuredManifest ? `/games/${featuredManifest.slug}` : '/games'}
                  className="inline-flex items-center gap-2.5 px-7 py-3.5 rounded-xl bg-[#00E5FF] hover:bg-[#33ECFF] text-[#06070B] font-display font-bold text-sm tracking-wide shadow-[0_0_32px_rgba(0,229,255,0.3)] transition-all hover:scale-[1.02]"
                >
                  <span>{featuredManifest ? `PLAY ${featuredManifest.title.toUpperCase()}` : 'EXPLORE ORIGINALS'}</span>
                  <ArrowRight className="w-4 h-4" />
                </Link>

                <Link
                  href="/leaderboard"
                  className="inline-flex items-center gap-2 px-6 py-3.5 rounded-xl bg-white/[0.04] hover:bg-white/[0.08] border border-white/10 text-white font-display font-semibold text-sm transition-colors"
                >
                  <Trophy className="w-4 h-4 text-amber-400" />
                  <span>Global Arena</span>
                </Link>
              </div>
            </div>

            {/* Right Flagship Telemetry Card */}
            <div className="lg:col-span-5">
              <div className="obsidian-panel rounded-2xl p-6 sm:p-7 relative overflow-hidden">
                {featuredManifest?.coverImage && (
                  <div className="relative aspect-video rounded-xl overflow-hidden mb-5 border border-white/10 bg-[#06070B]">
                    <img
                      src={featuredManifest.coverImage}
                      alt={featuredManifest.title}
                      fetchPriority="high"
                      className="w-full h-full object-cover"
                    />
                    <div className="absolute inset-0 bg-gradient-to-t from-[#06070B]/80 via-transparent to-transparent" />
                  </div>
                )}

                <div className="flex items-center justify-between mb-4">
                  <span className="text-[11px] font-mono uppercase tracking-widest text-[#00E5FF]">
                    {featuredManifest ? 'Featured Release' : 'Flagship #1 • In Foundry'}
                  </span>
                  <span className="px-2.5 py-0.5 rounded-md bg-emerald-500/10 border border-emerald-500/20 text-emerald-400 text-[11px] font-mono">
                    {featuredManifest ? `v${featuredManifest.runtime.wasmVersion}` : 'Phase 3-4 Target'}
                  </span>
                </div>

                <h2 className="text-2xl font-display font-bold text-white tracking-tight">
                  {featuredManifest ? featuredManifest.title : 'Cyber-Canyon Drift'}
                </h2>
                <p className="text-sm text-zinc-400 mt-2 leading-relaxed">
                  {featuredManifest
                    ? featuredManifest.editorial.tagline
                    : 'Wet-asphalt PBR reflections, baked canyon global illumination, ghost racing, and millisecond Supabase Realtime time-trials.'}
                </p>

                <div className="grid grid-cols-2 gap-3 mt-6 font-mono">
                  <div className="p-3.5 rounded-xl bg-[#06070B]/80 border border-white/[0.06]">
                    <div className="text-[10px] uppercase text-zinc-500">Engine Core</div>
                    <div className="text-sm font-bold text-white mt-0.5">Rust + wgpu</div>
                  </div>
                  <div className="p-3.5 rounded-xl bg-[#06070B]/80 border border-white/[0.06]">
                    <div className="text-[10px] uppercase text-zinc-500">Frame Target</div>
                    <div className="text-sm font-bold text-emerald-400 mt-0.5 tabular-nums">60 FPS / 16.6ms</div>
                  </div>
                  <div className="p-3.5 rounded-xl bg-[#06070B]/80 border border-white/[0.06]">
                    <div className="text-[10px] uppercase text-zinc-500">WASM Bootstrap</div>
                    <div className="text-sm font-bold text-[#00E5FF] mt-0.5 tabular-nums">&le; 1.5 MB br</div>
                  </div>
                  <div className="p-3.5 rounded-xl bg-[#06070B]/80 border border-white/[0.06]">
                    <div className="text-[10px] uppercase text-zinc-500">Compression</div>
                    <div className="text-sm font-bold text-zinc-200 mt-0.5">KTX2 + Meshopt</div>
                  </div>
                </div>

                {featuredManifest && (
                  <Link
                    href={`/games/${featuredManifest.slug}`}
                    className="mt-6 w-full inline-flex items-center justify-center gap-2 py-3 rounded-xl bg-white text-[#06070B] font-display font-bold text-xs uppercase tracking-wider hover:bg-zinc-200 transition-colors"
                  >
                    <span>Enter Game Cockpit</span>
                    <ArrowRight className="w-4 h-4" />
                  </Link>
                )}
              </div>
            </div>
          </div>
        </div>
      </section>

      {/* ENGINEERING STANDARDS STRIP */}
      <section className="border-b border-white/[0.06] bg-[#090B11]">
        <div className="max-w-7xl mx-auto px-4 sm:px-6 lg:px-8 py-8 grid grid-cols-2 lg:grid-cols-5 gap-6">
          {[
            { Icon: Cpu, title: 'Rust & C++ WASM', desc: 'Native-speed execution off the JS thread' },
            { Icon: Zap, title: 'WebGPU + WebGL2', desc: 'Hardware GPU pipeline with seamless fallback' },
            { Icon: Gauge, title: 'Locked 60 FPS', desc: 'OffscreenCanvas Worker isolation' },
            { Icon: ShieldCheck, title: 'HMAC Anti-Cheat', desc: 'Server-signed runs & replay digests' },
            { Icon: Radio, title: 'Live Arena', desc: 'Supabase Realtime leaderboards beside canvas' },
          ].map(({ Icon, title, desc }) => (
            <div key={title} className="flex items-start gap-3">
              <div className="p-2 rounded-lg bg-white/[0.04] border border-white/[0.08] text-[#00E5FF] shrink-0">
                <Icon className="w-4 h-4" />
              </div>
              <div>
                <h3 className="text-xs font-mono font-bold uppercase tracking-wider text-white">
                  {title}
                </h3>
                <p className="text-xs text-zinc-500 mt-0.5 leading-snug">{desc}</p>
              </div>
            </div>
          ))}
        </div>
      </section>

      {/* EXCLUSIVE ORIGINALS SHOWCASE */}
      <section className="max-w-7xl mx-auto px-4 sm:px-6 lg:px-8 py-16">
        <div className="flex items-end justify-between mb-8">
          <div>
            <span className="text-xs font-mono uppercase tracking-widest text-[#00E5FF]">
              Curated Portfolio
            </span>
            <h2 className="text-2xl sm:text-3xl font-display font-bold text-white mt-1">
              Exclusive Originals
            </h2>
          </div>
          <Link
            href="/games"
            className="text-xs font-mono uppercase tracking-wider text-zinc-400 hover:text-white inline-flex items-center gap-1.5"
          >
            <span>All Originals</span>
            <ArrowRight className="w-3.5 h-3.5" />
          </Link>
        </div>

        {registeredGames.length > 0 ? (
          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-6">
            {registeredGames.map((game) => (
              <Link
                key={game.slug}
                href={`/games/${game.slug}`}
                className="group obsidian-panel rounded-2xl overflow-hidden flex flex-col hover:border-white/20 transition-all hover:-translate-y-1"
              >
                <div className="relative aspect-video bg-[#0A0C13] overflow-hidden">
                  <img
                    src={game.coverImage}
                    alt={game.title}
                    className="w-full h-full object-cover group-hover:scale-105 transition-transform duration-500"
                  />
                  <div className="absolute top-3 left-3 flex items-center gap-2">
                    <span
                      className="px-2.5 py-0.5 rounded-md text-[10px] font-mono font-bold uppercase backdrop-blur-md border"
                      style={{
                        color: game.theme.accent,
                        borderColor: `${game.theme.accent}55`,
                        backgroundColor: 'rgba(6,7,11,0.8)',
                      }}
                    >
                      {game.runtime.engine === 'rust-wgpu' ? 'Rust + wgpu' : 'C++ WASM'}
                    </span>
                  </div>
                </div>

                <div className="p-5 flex-1 flex flex-col justify-between">
                  <div>
                    <div className="text-[11px] font-mono uppercase tracking-wider text-zinc-500">
                      {game.category}
                    </div>
                    <h3 className="text-xl font-display font-bold text-white mt-1 group-hover:text-[#00E5FF] transition-colors">
                      {game.title}
                    </h3>
                    <p className="text-sm text-zinc-400 mt-2 line-clamp-2">
                      {game.editorial.tagline}
                    </p>
                  </div>

                  <div className="mt-5 pt-4 border-t border-white/[0.06] flex items-center justify-between text-xs font-mono">
                    <span className="text-emerald-400">{game.runtime.targetFps} FPS • WebGPU</span>
                    <span className="text-zinc-300 group-hover:text-white inline-flex items-center gap-1">
                      Play <ArrowRight className="w-3.5 h-3.5" />
                    </span>
                  </div>
                </div>
              </Link>
            ))}
          </div>
        ) : (
          <div className="obsidian-panel rounded-2xl p-8 sm:p-10 grid grid-cols-1 lg:grid-cols-12 gap-8 items-center">
            <div className="lg:col-span-8 space-y-3">
              <div className="inline-flex items-center gap-2 text-xs font-mono text-[#C8FF00]">
                <Layers className="w-4 h-4" />
                <span>FOUNDRY PRODUCTION SLATE</span>
              </div>
              <h3 className="text-2xl font-display font-bold text-white">
                Clean-Slate Reboot Active — Flagship #1 Entering Engine Foundry
              </h3>
              <p className="text-sm text-zinc-400 leading-relaxed max-w-2xl">
                We permanently retired all 18,000+ legacy third-party HTML5 imports to build a zero-compromise 3D showcase. Our first Rust + WebGPU flagship title, <strong className="text-zinc-200">Cyber-Canyon Drift</strong>, snaps directly into Spielcade&apos;s zero-touch WASM plugin architecture next.
              </p>
            </div>
            <div className="lg:col-span-4 flex flex-col gap-3">
              <Link
                href="/leaderboard"
                className="w-full inline-flex items-center justify-center gap-2 px-5 py-3 rounded-xl bg-white text-[#06070B] font-display font-bold text-xs uppercase tracking-wider hover:bg-zinc-200 transition-colors"
              >
                <Trophy className="w-4 h-4" />
                <span>Inspect Global Arena</span>
              </Link>
              <Link
                href="/about"
                className="w-full inline-flex items-center justify-center gap-2 px-5 py-3 rounded-xl bg-white/[0.05] hover:bg-white/[0.09] border border-white/10 text-zinc-200 font-mono text-xs uppercase tracking-wider transition-colors"
              >
                <Sparkles className="w-4 h-4 text-[#00E5FF]" />
                <span>Read Studio Architecture</span>
              </Link>
            </div>
          </div>
        )}
      </section>

      {/* TOP GLOBAL PILOTS STRIP */}
      {topPlayers.length > 0 && (
        <section className="max-w-7xl mx-auto px-4 sm:px-6 lg:px-8 pb-20">
          <div className="obsidian-panel rounded-2xl p-6 sm:p-8">
            <div className="flex items-center justify-between mb-6">
              <div>
                <span className="text-xs font-mono uppercase tracking-widest text-amber-400">
                  Season S1-2026
                </span>
                <h2 className="text-xl font-display font-bold text-white mt-0.5">
                  Top Ranked Players
                </h2>
              </div>
              <Link
                href="/leaderboard"
                className="text-xs font-mono text-[#00E5FF] hover:underline"
              >
                Full Leaderboard →
              </Link>
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-5 gap-3">
              {topPlayers.map((player, idx) => (
                <Link
                  key={player.id}
                  href={`/profile/${encodeURIComponent(player.username)}`}
                  className="p-4 rounded-xl bg-[#06070B]/70 border border-white/[0.06] hover:border-white/20 transition-colors flex flex-col justify-between gap-2"
                >
                  <div className="flex items-center justify-between font-mono text-xs">
                    <span className={idx === 0 ? 'text-amber-400 font-bold' : 'text-zinc-500'}>
                      #{idx + 1}
                    </span>
                    <span className="text-[#00E5FF]">LVL {player.level}</span>
                  </div>
                  <div className="text-sm font-semibold text-white truncate">{player.username}</div>
                  <div className="text-xs font-mono text-zinc-400 tabular-nums">
                    {player.xp.toLocaleString()} XP
                  </div>
                </Link>
              ))}
            </div>
          </div>
        </section>
      )}
    </div>
  );
}
