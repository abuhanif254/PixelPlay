import React from 'react';
import Link from 'next/link';
import type { Metadata } from 'next';
import { ArrowRight, Cpu, Layers, ShieldCheck, Zap } from 'lucide-react';
import { gamesManifestRegistry } from '@spielcade/games/registry';

export const revalidate = 300;

export const metadata: Metadata = {
  title: 'Exclusive 3D WebAssembly Originals | Spielcade',
  description:
    'Browse Spielcade exclusive custom-built 3D WebAssembly & WebGPU browser games engineered in Rust and C++ for instant 60fps performance.',
  alternates: {
    canonical: 'https://spielcade.com/games',
  },
};

export default async function ExclusiveGamesCatalogPage() {
  const games = Object.values(gamesManifestRegistry).filter((g) => g.status === 'active');

  return (
    <div className="min-h-screen bg-[#06070B] text-[#F4F5F8] pt-24 pb-20">
      <div className="max-w-7xl mx-auto px-4 sm:px-6 lg:px-8">
        <div className="max-w-2xl mb-12">
          <span className="text-xs font-mono uppercase tracking-widest text-[#00E5FF]">
            Spielcade Originals
          </span>
          <h1 className="text-3xl sm:text-5xl font-display font-bold text-white tracking-tight mt-2">
            Exclusive 3D Catalog
          </h1>
          <p className="text-sm sm:text-base text-zinc-400 mt-3 leading-relaxed">
            Every title is custom-built for Spielcade using WebAssembly, WebGPU, KTX2 GPU-compressed textures, and verified server-signed global leaderboards.
          </p>
        </div>

        {games.length > 0 ? (
          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-6">
            {games.map((game) => (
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
                  <span
                    className="absolute top-3 left-3 px-2.5 py-0.5 rounded-md text-[10px] font-mono font-bold uppercase backdrop-blur-md border"
                    style={{
                      color: game.theme.accent,
                      borderColor: `${game.theme.accent}55`,
                      backgroundColor: 'rgba(6,7,11,0.8)',
                    }}
                  >
                    {game.runtime.engine === 'rust-wgpu' ? 'Rust + wgpu' : 'C++ WASM'}
                  </span>
                </div>

                <div className="p-5 flex-1 flex flex-col justify-between">
                  <div>
                    <div className="text-[11px] font-mono uppercase tracking-wider text-zinc-500">
                      {game.category} • v{game.runtime.wasmVersion}
                    </div>
                    <h2 className="text-xl font-display font-bold text-white mt-1 group-hover:text-[#00E5FF] transition-colors">
                      {game.title}
                    </h2>
                    <p className="text-sm text-zinc-400 mt-2">{game.editorial.tagline}</p>
                  </div>

                  <div className="mt-5 pt-4 border-t border-white/[0.06] flex items-center justify-between text-xs font-mono">
                    <span className="inline-flex items-center gap-1.5 text-emerald-400">
                      <Zap className="w-3.5 h-3.5" />
                      {game.runtime.targetFps} FPS
                    </span>
                    <span className="inline-flex items-center gap-1 text-zinc-200 group-hover:text-white">
                      Launch <ArrowRight className="w-3.5 h-3.5" />
                    </span>
                  </div>
                </div>
              </Link>
            ))}
          </div>
        ) : (
          <div className="obsidian-panel rounded-2xl p-8 sm:p-12 border border-white/10">
            <div className="inline-flex items-center gap-2 px-3 py-1 rounded-full bg-[#C8FF00]/10 border border-[#C8FF00]/25 text-[#C8FF00] text-xs font-mono mb-5">
              <Layers className="w-3.5 h-3.5" />
              <span>IN ACTIVE PRODUCTION</span>
            </div>
            <h2 className="text-2xl sm:text-3xl font-display font-bold text-white">
              Flagship #1: Cyber-Canyon Drift Time-Trial
            </h2>
            <p className="text-sm sm:text-base text-zinc-400 mt-3 max-w-2xl leading-relaxed">
              Our first exclusive 3D original is being engineered on our custom lean Rust + <code className="font-mono text-zinc-200">wgpu</code> engine — targeting sub-1 MB Brotli WASM bootstrap, wet-asphalt PBR lighting, KTX2/Meshopt streaming, and real-time Supabase ghost leaderboards.
            </p>
            <div className="mt-6 flex flex-wrap gap-3 font-mono text-xs">
              <span className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-white/[0.04] border border-white/[0.08] text-zinc-300">
                <Cpu className="w-3.5 h-3.5 text-[#00E5FF]" />
                Custom Lean Rust + wgpu
              </span>
              <span className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-white/[0.04] border border-white/[0.08] text-zinc-300">
                <ShieldCheck className="w-3.5 h-3.5 text-emerald-400" />
                Zero-Touch Plugin Architecture Ready
              </span>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
