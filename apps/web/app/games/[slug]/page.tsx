import React, { cache } from 'react';
import Link from 'next/link';
import { notFound } from 'next/navigation';
import type { Metadata } from 'next';
import {
  ChevronRight,
  Cpu,
  Gamepad2,
  Keyboard,
  ShieldCheck,
  BookOpen,
  Sparkles,
  History,
  Smartphone,
} from 'lucide-react';
import { gamesManifestRegistry } from '@spielcade/games/registry';
import { createPublicClient } from '@/lib/supabase/server';
import GameCockpitStage from '@/components/cockpit/GameCockpitStage';
import AdBanner from '@/components/AdBanner';
import type { LiveLeaderboardEntry } from '@/hooks/useGameRealtime';

export const revalidate = 300;

interface GamePageProps {
  params: Promise<{ slug: string }>;
  searchParams: Promise<{ [key: string]: string | string[] | undefined }>;
}

const getGameRecord = cache(async (slug: string) => {
  const cleanSlug = decodeURIComponent(slug || '').trim().toLowerCase();
  const manifest = gamesManifestRegistry[cleanSlug] || null;
  if (!manifest) return { manifest: null, dbGame: null, initialLeaderboard: [] as LiveLeaderboardEntry[] };

  let dbGame: any = null;
  let initialLeaderboard: LiveLeaderboardEntry[] = [];

  try {
    const supabase = createPublicClient();
    const { data: game } = await supabase
      .from('games')
      .select('id, slug, total_plays, rating, status')
      .eq('slug', cleanSlug)
      .maybeSingle();

    dbGame = game || null;

    if (game?.id) {
      const { data: scores } = await supabase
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
        .eq('game_id', game.id)
        .order('score', { ascending: false })
        .limit(40);

      const bestByUser = new Map<string, LiveLeaderboardEntry>();
      for (const row of (scores || []) as any[]) {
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
      initialLeaderboard = Array.from(bestByUser.values());
    }
  } catch {
    // Allow local/preview WASM execution even before DB seeding
  }

  return { manifest, dbGame, initialLeaderboard };
});

export async function generateMetadata({ params, searchParams }: GamePageProps): Promise<Metadata> {
  const { slug } = await params;
  const sp = await searchParams;
  const { manifest } = await getGameRecord(slug);

  if (!manifest) {
    notFound();
  }

  const hasTrackingParam = Boolean(sp?.challenger || sp?.score || sp?.playlist || sp?.tournament);
  const canonicalUrl = `https://spielcade.com/games/${manifest.slug}`;
  const pageTitle = `${manifest.title} — Exclusive 3D WebGPU Game | Spielcade`;
  const description = manifest.editorial.tagline;

  return {
    title: pageTitle,
    description,
    keywords: [manifest.title, manifest.category, 'WebGPU', 'WebAssembly', '3D browser game', ...manifest.tags],
    alternates: {
      canonical: canonicalUrl,
    },
    robots: {
      index: !hasTrackingParam && manifest.status === 'active',
      follow: true,
      googleBot: {
        index: !hasTrackingParam && manifest.status === 'active',
        follow: true,
        'max-image-preview': 'large',
      },
    },
    openGraph: {
      title: pageTitle,
      description,
      url: canonicalUrl,
      siteName: 'Spielcade',
      type: 'website',
      images: [
        {
          url: manifest.coverImage,
          width: 1200,
          height: 630,
          alt: `${manifest.title} — Spielcade 3D Original`,
        },
      ],
    },
    twitter: {
      card: 'summary_large_image',
      title: pageTitle,
      description,
      images: [manifest.coverImage],
    },
  };
}

export default async function ExclusiveGameCockpitPage({ params }: GamePageProps) {
  const { slug } = await params;
  const { manifest, dbGame, initialLeaderboard } = await getGameRecord(slug);

  if (!manifest) {
    notFound();
  }

  const videoGameSchema = {
    '@context': 'https://schema.org',
    '@type': 'VideoGame',
    name: manifest.title,
    description: manifest.editorial.tagline,
    image: manifest.coverImage.startsWith('http')
      ? manifest.coverImage
      : `https://spielcade.com${manifest.coverImage}`,
    genre: manifest.category,
    inLanguage: 'en',
    datePublished: manifest.releaseDate,
    isAccessibleForFree: true,
    playMode: 'SinglePlayer',
    applicationCategory: 'Game',
    operatingSystem: 'Windows, macOS, Linux, Android, iOS',
    gamePlatform: ['Web Browser', 'WebGPU', 'WebAssembly'],
    url: `https://spielcade.com/games/${manifest.slug}`,
    author: { '@type': 'Organization', name: manifest.developer },
    publisher: {
      '@type': 'Organization',
      name: 'Spielcade',
      url: 'https://spielcade.com',
    },
    offers: {
      '@type': 'Offer',
      price: '0',
      priceCurrency: 'USD',
      availability: 'https://schema.org/InStock',
    },
  };

  const breadcrumbSchema = {
    '@context': 'https://schema.org',
    '@type': 'BreadcrumbList',
    itemListElement: [
      { '@type': 'ListItem', position: 1, name: 'Home', item: 'https://spielcade.com/' },
      { '@type': 'ListItem', position: 2, name: 'Originals', item: 'https://spielcade.com/games' },
      { '@type': 'ListItem', position: 3, name: manifest.title, item: `https://spielcade.com/games/${manifest.slug}` },
    ],
  };

  const accent = manifest.theme.accent;

  return (
    <>
      <script
        type="application/ld+json"
        dangerouslySetInnerHTML={{ __html: JSON.stringify(videoGameSchema) }}
      />
      <script
        type="application/ld+json"
        dangerouslySetInnerHTML={{ __html: JSON.stringify(breadcrumbSchema) }}
      />

      <div
        className="min-h-screen bg-[#06070B] text-[#F4F5F8] pt-20 pb-24 relative overflow-hidden"
        style={
          {
            '--game-accent': accent,
            '--game-accent-glow': manifest.theme.accentGlow,
          } as React.CSSProperties
        }
      >
        {/* Dynamic Per-Game Accent Ambient Spotlight */}
        <div
          className="absolute top-0 left-1/2 -translate-x-1/2 w-[1000px] h-[380px] rounded-full blur-[160px] opacity-20 pointer-events-none"
          style={{ background: `radial-gradient(circle, ${accent} 0%, transparent 70%)` }}
        />

        <div className="relative max-w-[1440px] mx-auto px-4 sm:px-6 lg:px-8">
          {/* Breadcrumbs + Title Header */}
          <div className="flex flex-col md:flex-row md:items-end justify-between gap-4 mb-6">
            <div>
              <nav className="flex items-center gap-1.5 text-xs font-mono text-zinc-500 mb-2">
                <Link href="/" className="hover:text-white transition-colors">
                  Home
                </Link>
                <ChevronRight className="w-3.5 h-3.5" />
                <Link href="/games" className="hover:text-white transition-colors">
                  Originals
                </Link>
                <ChevronRight className="w-3.5 h-3.5" />
                <span style={{ color: accent }}>{manifest.title}</span>
              </nav>

              <div className="flex flex-wrap items-center gap-3">
                <h1 className="text-2xl sm:text-4xl font-display font-bold tracking-tight text-white">
                  {manifest.title}
                </h1>
                <span
                  className="px-2.5 py-0.5 rounded-md text-[11px] font-mono font-bold uppercase border"
                  style={{
                    color: accent,
                    borderColor: `${accent}44`,
                    backgroundColor: `${accent}14`,
                  }}
                >
                  {manifest.category}
                </span>
                <span className="px-2.5 py-0.5 rounded-md text-[11px] font-mono text-zinc-400 bg-white/[0.04] border border-white/[0.08]">
                  v{manifest.runtime.wasmVersion}
                </span>
              </div>
            </div>

            <div className="flex flex-wrap items-center gap-3 text-xs font-mono text-zinc-400">
              <span className="inline-flex items-center gap-1.5">
                <Cpu className="w-3.5 h-3.5" style={{ color: accent }} />
                {manifest.runtime.engine === 'rust-wgpu' ? 'Rust + wgpu' : 'C++20 WASM'}
              </span>
              <span className="text-zinc-700">|</span>
              <span className="inline-flex items-center gap-1.5 text-emerald-400">
                <ShieldCheck className="w-3.5 h-3.5" />
                Signed Anti-Cheat
              </span>
            </div>
          </div>

          {/* ABOVE THE FOLD: SPLIT-STAGE GAME COCKPIT */}
          <GameCockpitStage
            manifest={manifest}
            gameId={dbGame?.id}
            initialLeaderboard={initialLeaderboard}
          />

          {/* BELOW THE FOLD: SSR AAA EDITORIAL DOSSIER */}
          <div className="mt-12 grid grid-cols-1 lg:grid-cols-12 gap-8">
            {/* Main Editorial Column (8 cols) */}
            <div className="lg:col-span-8 space-y-8">
              {/* World Lore */}
              <section className="obsidian-panel rounded-2xl p-6 sm:p-8">
                <div className="flex items-center gap-2 text-xs font-mono uppercase tracking-widest mb-3" style={{ color: accent }}>
                  <BookOpen className="w-4 h-4" />
                  <span>World Dossier &amp; Lore</span>
                </div>
                <h2 className="text-xl sm:text-2xl font-display font-bold text-white mb-4">
                  Inside {manifest.title}
                </h2>
                <div className="prose prose-invert prose-sm sm:prose-base max-w-none text-zinc-300 leading-relaxed whitespace-pre-line">
                  {manifest.editorial.lore}
                </div>
              </section>

              {/* Mechanics & Strategy */}
              <section className="obsidian-panel rounded-2xl p-6 sm:p-8">
                <div className="flex items-center gap-2 text-xs font-mono uppercase tracking-widest mb-3" style={{ color: accent }}>
                  <Sparkles className="w-4 h-4" />
                  <span>Mastery &amp; Competitive Meta</span>
                </div>
                <h2 className="text-xl sm:text-2xl font-display font-bold text-white mb-4">
                  Mechanics &amp; Pro Strategy
                </h2>
                <div className="text-sm sm:text-base text-zinc-300 leading-relaxed whitespace-pre-line">
                  {manifest.editorial.mechanics}
                </div>

                {manifest.editorial.tips.length > 0 && (
                  <div className="mt-6 pt-6 border-t border-white/[0.07]">
                    <h3 className="text-xs font-mono uppercase tracking-widest text-zinc-400 mb-3">
                      Competitive Field Tips
                    </h3>
                    <ul className="space-y-2.5">
                      {manifest.editorial.tips.map((tip, i) => (
                        <li key={i} className="flex items-start gap-3 text-sm text-zinc-300">
                          <span
                            className="font-mono text-xs font-bold mt-0.5 shrink-0"
                            style={{ color: accent }}
                          >
                            0{i + 1}
                          </span>
                          <span>{tip}</span>
                        </li>
                      ))}
                    </ul>
                  </div>
                )}
              </section>

              {/* Changelog / Patch Notes */}
              {manifest.editorial.changelog.length > 0 && (
                <section className="obsidian-panel rounded-2xl p-6 sm:p-8">
                  <div className="flex items-center gap-2 text-xs font-mono uppercase tracking-widest text-zinc-400 mb-3">
                    <History className="w-4 h-4" />
                    <span>Release History</span>
                  </div>
                  <h2 className="text-xl font-display font-bold text-white mb-5">Patch Notes</h2>
                  <div className="space-y-5">
                    {manifest.editorial.changelog.map((rel) => (
                      <div key={rel.version} className="pl-4 border-l border-white/15">
                        <div className="flex items-center gap-3 font-mono text-xs mb-2">
                          <span className="font-bold text-white">v{rel.version}</span>
                          <span className="text-zinc-500">{rel.date}</span>
                        </div>
                        <ul className="space-y-1 text-sm text-zinc-400 list-disc pl-4">
                          {rel.notes.map((note, idx) => (
                            <li key={idx}>{note}</li>
                          ))}
                        </ul>
                      </div>
                    ))}
                  </div>
                </section>
              )}

              {/* Contextual Engineering Devlog Links (E-E-A-T & Internal Topic Authority) */}
              <section className="obsidian-panel rounded-2xl p-6 sm:p-8">
                <div className="flex items-center gap-2 text-xs font-mono uppercase tracking-widest mb-3" style={{ color: accent }}>
                  <Cpu className="w-4 h-4" />
                  <span>Engineering Behind The Engine</span>
                </div>
                <h2 className="text-xl font-display font-bold text-white mb-3">
                  How We Built {manifest.title}
                </h2>
                <p className="text-sm text-zinc-400 leading-relaxed mb-5">
                  Explore our first-party technical devlogs covering Spielcade Engine v2.0 (120 Hz Rapier3D physics, 2-cascade PCF shadows, glTF 2.0 SceneGraph), OffscreenCanvas Web Worker isolation, and HMAC anti-cheat verification.
                </p>
                <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                  <Link
                    href="/blog/spielcade-engine-v2-rapier3d-csm-gltf-v1-launch"
                    className="p-4 rounded-xl bg-[#06070B]/80 border border-white/[0.08] hover:border-white/20 transition-colors"
                  >
                    <div className="text-[10px] font-mono uppercase tracking-wider text-zinc-500">Engine v2.0 Release</div>
                    <div className="text-sm font-semibold text-white mt-1">
                      Rapier3D Physics, Cascaded Shadows &amp; glTF 2.0 in 339 KB →
                    </div>
                  </Link>
                  <Link
                    href="/blog/building-sub-150kb-rust-webgpu-racing-engine"
                    className="p-4 rounded-xl bg-[#06070B]/80 border border-white/[0.08] hover:border-white/20 transition-colors"
                  >
                    <div className="text-[10px] font-mono uppercase tracking-wider text-zinc-500">Engine Devlog</div>
                    <div className="text-sm font-semibold text-white mt-1">
                      How We Built a WebGPU 3D Racing Engine in Rust &amp; WASM →
                    </div>
                  </Link>
                </div>
              </section>

              {/* Policy-Safe Below-The-Fold Ad Container (hidden until NEXT_PUBLIC_ADSENSE_ENABLED=true) */}
              <AdBanner width={728} height={90} slotName="game-below-dossier" />
            </div>

            {/* Right Technical & Controls Sidebar (4 cols) */}
            <div className="lg:col-span-4 space-y-6">
              {/* Controls Matrix */}
              {Object.keys(manifest.keyboardControls).length > 0 && (
                <section className="obsidian-panel rounded-2xl p-6">
                  <div className="flex items-center gap-2 text-xs font-mono uppercase tracking-widest text-zinc-400 mb-4">
                    <Keyboard className="w-4 h-4" style={{ color: accent }} />
                    <span>Keyboard Controls</span>
                  </div>
                  <ul className="space-y-2.5">
                    {Object.entries(manifest.keyboardControls).map(([key, action]) => (
                      <li key={key} className="flex items-center justify-between gap-3 text-sm">
                        <kbd className="px-2.5 py-1 rounded-lg bg-[#06070B] border border-white/15 font-mono text-xs font-bold text-white">
                          {key}
                        </kbd>
                        <span className="text-zinc-400 text-right">{action}</span>
                      </li>
                    ))}
                  </ul>

                  {Object.keys(manifest.gamepadControls).length > 0 && (
                    <div className="mt-6 pt-5 border-t border-white/[0.07]">
                      <div className="flex items-center gap-2 text-xs font-mono uppercase tracking-widest text-zinc-400 mb-3">
                        <Gamepad2 className="w-4 h-4" style={{ color: accent }} />
                        <span>Gamepad Controls</span>
                      </div>
                      <ul className="space-y-2">
                        {Object.entries(manifest.gamepadControls).map(([key, action]) => (
                          <li key={key} className="flex items-center justify-between gap-3 text-xs">
                            <span className="font-mono text-zinc-200">{key}</span>
                            <span className="text-zinc-400">{action}</span>
                          </li>
                        ))}
                      </ul>
                    </div>
                  )}

                  {Object.keys(manifest.touchControls).length > 0 && (
                    <div className="mt-6 pt-5 border-t border-white/[0.07]">
                      <div className="flex items-center gap-2 text-xs font-mono uppercase tracking-widest text-zinc-400 mb-3">
                        <Smartphone className="w-4 h-4" style={{ color: accent }} />
                        <span>Touch Controls</span>
                      </div>
                      <ul className="space-y-2">
                        {Object.entries(manifest.touchControls).map(([key, action]) => (
                          <li key={key} className="flex items-center justify-between gap-3 text-xs">
                            <span className="font-mono text-zinc-200">{key}</span>
                            <span className="text-zinc-400">{action}</span>
                          </li>
                        ))}
                      </ul>
                    </div>
                  )}
                </section>
              )}

              {/* Engine Telemetry Spec Sheet */}
              <section className="obsidian-panel rounded-2xl p-6 font-mono text-xs">
                <div className="text-zinc-400 uppercase tracking-widest mb-4">
                  Engine Specifications
                </div>
                <dl className="space-y-3">
                  <div className="flex justify-between">
                    <dt className="text-zinc-500">Studio</dt>
                    <dd className="text-white">{manifest.developer}</dd>
                  </div>
                  <div className="flex justify-between">
                    <dt className="text-zinc-500">Runtime</dt>
                    <dd className="text-white uppercase">{manifest.runtime.engine}</dd>
                  </div>
                  <div className="flex justify-between">
                    <dt className="text-zinc-500">GPU API</dt>
                    <dd className="text-white">
                      {manifest.runtime.supportsWebGpu ? 'WebGPU / WebGL2' : 'WebGL2'}
                    </dd>
                  </div>
                  <div className="flex justify-between">
                    <dt className="text-zinc-500">Threading</dt>
                    <dd className="text-white">{manifest.runtime.isolationMode}</dd>
                  </div>
                  <div className="flex justify-between">
                    <dt className="text-zinc-500">Bootstrap Cap</dt>
                    <dd className="text-[#00E5FF] tabular-nums">
                      &le; {manifest.runtime.bootstrapBudgetKb} KB
                    </dd>
                  </div>
                  <div className="flex justify-between">
                    <dt className="text-zinc-500">Anti-Cheat</dt>
                    <dd className="text-emerald-400">HMAC + Digest RPC</dd>
                  </div>
                </dl>
              </section>
            </div>
          </div>
        </div>
      </div>
    </>
  );
}
