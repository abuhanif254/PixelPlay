import React, { cache } from 'react';
import { notFound, redirect } from 'next/navigation';
import { gamesRegistry } from '@spielcade/games/registry';
import { Star, ChevronRight, Clock, Gamepad2 } from 'lucide-react';
import Link from 'next/link';
import GamePlayer from '@/components/GamePlayer';
import GameDetailsTabs from '@/components/GameDetailsTabs';
import FavoriteButton from '@/components/FavoriteButton';
import ChallengerBanner from '@/components/ChallengerBanner';
import { Metadata } from 'next';
import { getGameReviews } from '../reviews-data';
import { createPublicClient } from '@/lib/supabase/server';
import { getCachedCatalogData } from '@/lib/catalog-cache';
import { isPolicyCompliantGame } from '@/lib/policy-compliance';

export const runtime = 'edge';
export const revalidate = 600;

function safeDecodeSlug(rawSlug: string): string {
  try {
    return decodeURIComponent(rawSlug || '');
  } catch {
    return rawSlug || '';
  }
}

const getRegisteredGame = (rawSlug: string) => {
  const slug = safeDecodeSlug(rawSlug).trim().toLowerCase();
  if (!slug) return { game: null, canonicalSlug: '' };
  if (gamesRegistry[slug]) return { game: gamesRegistry[slug], canonicalSlug: slug };
  return { game: null, canonicalSlug: slug };
};

const getCachedDbGame = cache(async (rawSlug: string) => {
  const slug = safeDecodeSlug(rawSlug).trim().toLowerCase();
  if (!slug) return null;

  try {
    const supabase = createPublicClient();
    const { data: match } = await supabase
      .from('games')
      .select('*')
      .eq('slug', slug)
      .eq('status', 'active')
      .maybeSingle();

    if (match && isPolicyCompliantGame(match)) {
      return match;
    }
  } catch (err) {
    console.error('[GamePage] Error fetching game by slug:', slug, err);
  }
  return null;
});

interface GamePageProps {
  params: {
    slug: string;
  };
  searchParams?: {
    challenger?: string;
    score?: string;
    playlist?: string;
    tournament?: string;
    queueIndex?: string;
    [key: string]: string | undefined;
  };
}

export async function generateMetadata({ params, searchParams }: GamePageProps): Promise<Metadata> {
  const { slug } = params;
  const localResult = getRegisteredGame(slug);
  const localGame = localResult.game;
  const dbGame = await getCachedDbGame(slug);

  if (!localGame && !dbGame) {
    notFound();
  }

  const title = dbGame?.title || localGame?.config?.title || 'Spielcade Original';
  const category = dbGame?.category || localGame?.config?.category || '3D Originals';
  const description =
    dbGame?.description ||
    localGame?.config?.description ||
    `${title} — an exclusive custom-built 3D WebAssembly game on Spielcade.`;
  const image = dbGame?.image_url || localGame?.config?.image || 'https://spielcade.com/og-default.jpg';
  const canonicalSlug = dbGame?.slug || localResult.canonicalSlug || slug;
  const canonicalUrl = `https://spielcade.com/games/${canonicalSlug}`;

  const isTrackingParam = Boolean(
    searchParams?.challenger ||
      searchParams?.score ||
      searchParams?.playlist ||
      searchParams?.tournament ||
      searchParams?.queueIndex
  );
  const isChallenge = Boolean(searchParams?.challenger || searchParams?.score);
  const challengerName = searchParams?.challenger || '';
  const rawScore = searchParams?.score || '';
  const formattedScore = !isNaN(Number(rawScore)) ? Number(rawScore).toLocaleString() : rawScore;

  const pageTitle = isChallenge
    ? `${challengerName} scored ${formattedScore} in ${title} | Spielcade`
    : `${title} — Exclusive 3D WebGPU Game | Spielcade`;

  const pageDescription = isChallenge
    ? `${challengerName} challenged you to beat ${formattedScore} in ${title} on Spielcade.`
    : description;

  const challengeOgUrl = `https://spielcade.com/api/og/challenge?slug=${canonicalSlug}&challenger=${encodeURIComponent(challengerName)}&score=${encodeURIComponent(rawScore)}`;
  const ogImageUrl = isChallenge ? challengeOgUrl : image;

  return {
    title: pageTitle,
    description: pageDescription,
    keywords: [title, category, '3d browser game', 'webgpu', 'webassembly', 'spielcade original'],
    alternates: {
      canonical: canonicalUrl,
    },
    robots: {
      index: !isTrackingParam,
      follow: true,
      googleBot: {
        index: !isTrackingParam,
        follow: true,
        'max-image-preview': 'large',
      },
    },
    openGraph: {
      title: pageTitle,
      description: pageDescription,
      url: canonicalUrl,
      siteName: 'Spielcade',
      type: 'website',
      images: [
        {
          url: ogImageUrl,
          width: 1200,
          height: 630,
          alt: `${title} — Spielcade 3D Original`,
        },
      ],
    },
    twitter: {
      card: 'summary_large_image',
      title: pageTitle,
      description: pageDescription,
      images: [ogImageUrl],
    },
  };
}

export default async function GamePage({ params, searchParams }: GamePageProps) {
  const { slug } = params;
  const localResult = getRegisteredGame(slug);
  const localGame = localResult.game;
  const dbGame = await getCachedDbGame(slug);

  if (!localGame && !dbGame) {
    notFound();
  }

  const canonicalSlug = dbGame?.slug || localResult.canonicalSlug;
  if (canonicalSlug && params.slug !== canonicalSlug) {
    redirect(`/games/${canonicalSlug}`);
  }

  const [initialReviews, catalogData] = await Promise.all([
    getGameReviews(canonicalSlug, dbGame?.id),
    getCachedCatalogData(),
  ]);

  const rawTitle = dbGame?.title || localGame?.config?.title || 'Spielcade Original';
  const rawCat = dbGame?.category || localGame?.config?.category || '3D Originals';
  const description =
    dbGame?.description ||
    localGame?.config?.description ||
    `${rawTitle} is an exclusive 3D WebAssembly original built for Spielcade.`;

  const config = {
    ...(localGame?.config || {}),
    slug: canonicalSlug,
    gameId: dbGame?.id,
    initialReviews,
    title: rawTitle,
    description,
    image: dbGame?.image_url || localGame?.config?.image,
    category: rawCat,
    developer: (dbGame?.metadata as any)?.developer || localGame?.config?.developer || 'Spielcade Studio',
    rating: dbGame?.rating || localGame?.config?.rating || 5.0,
    sourceUrl: dbGame?.source_url || null,
    strategy: (dbGame?.metadata as any)?.strategy || localGame?.config?.strategy || '',
    keyboardControls:
      (dbGame?.metadata as any)?.keyboardControls || localGame?.config?.keyboardControls || {},
    faqs: localGame?.config?.faqs || [],
    tags: localGame?.config?.tags || [rawCat, 'WebGPU', '3D Original'],
  };

  const totalPlaysNum = dbGame?.total_plays ?? 0;
  const formattedPlays = `${totalPlaysNum.toLocaleString()} plays`;

  const videoGameSchema = {
    '@context': 'https://schema.org',
    '@type': 'VideoGame',
    name: config.title,
    description: config.description,
    image: config.image || 'https://spielcade.com/og-default.jpg',
    genre: config.category,
    inLanguage: 'en',
    datePublished: dbGame?.created_at || localGame?.config?.releaseDate || '2026-12-01',
    isAccessibleForFree: true,
    playMode: 'SinglePlayer',
    applicationCategory: 'Game',
    operatingSystem: 'Windows, macOS, Linux, Android, iOS',
    gamePlatform: ['Web Browser', 'WebGPU', 'WebAssembly'],
    url: `https://spielcade.com/games/${canonicalSlug}`,
    author: {
      '@type': 'Organization',
      name: config.developer,
    },
    publisher: {
      '@type': 'Organization',
      name: 'Spielcade',
      url: 'https://spielcade.com',
      logo: {
        '@type': 'ImageObject',
        url: 'https://spielcade.com/logo.png',
      },
    },
    offers: {
      '@type': 'Offer',
      price: '0',
      priceCurrency: 'USD',
      availability: 'https://schema.org/InStock',
    },
    ...(initialReviews && initialReviews.length > 0
      ? {
          aggregateRating: {
            '@type': 'AggregateRating',
            ratingValue: (
              initialReviews.reduce((acc: number, r: any) => acc + (Number(r.rating) || 5), 0) /
              initialReviews.length
            ).toFixed(1),
            bestRating: '5',
            worstRating: '1',
            ratingCount: initialReviews.length,
          },
        }
      : {}),
  };

  const breadcrumbSchema = {
    '@context': 'https://schema.org',
    '@type': 'BreadcrumbList',
    itemListElement: [
      {
        '@type': 'ListItem',
        position: 1,
        name: 'Home',
        item: 'https://spielcade.com/',
      },
      {
        '@type': 'ListItem',
        position: 2,
        name: 'Exclusive Originals',
        item: 'https://spielcade.com/games',
      },
      {
        '@type': 'ListItem',
        position: 3,
        name: config.title,
        item: `https://spielcade.com/games/${canonicalSlug}`,
      },
    ],
  };

  const relatedGames = (catalogData.trending || [])
    .filter((g) => g?.slug && g.slug !== canonicalSlug)
    .slice(0, 6)
    .map((g) => ({
      id: g.id,
      slug: g.slug,
      title: g.title,
      image: g.image_url || g.image || '',
      category: g.category,
      rating: g.rating || 5.0,
      totalPlays: g.total_plays ?? 0,
    }));

  const initialAspectRatio = (localGame?.config?.aspectRatio || '16:9') as
    | '16:9'
    | '4:3'
    | '9:16'
    | 'auto';
  const orientation = (localGame?.config?.orientation || 'landscape') as 'landscape' | 'portrait';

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
      <div className="bg-gray-50 dark:bg-[#06070B] min-h-screen text-gray-900 dark:text-white pt-24 pb-24 md:pb-12 transition-colors">
        <div className="container mx-auto px-4 md:px-6 lg:px-8 max-w-7xl">
          {/* Breadcrumbs */}
          <nav className="flex items-center gap-2 text-sm text-[#6366F1] font-bold mb-6">
            <Link href="/" className="hover:underline">
              Home
            </Link>
            <ChevronRight size={14} className="text-gray-400 dark:text-gray-500" />
            <Link href="/games" className="hover:underline">
              Exclusive Originals
            </Link>
            <ChevronRight size={14} className="text-gray-400 dark:text-gray-500" />
            <span className="text-[#F59E0B]">{config.title}</span>
          </nav>

          {/* Header */}
          <div className="flex flex-col md:flex-row md:items-end justify-between gap-4 sm:gap-6 mb-6 sm:mb-8">
            <div className="flex items-center gap-3 sm:gap-5">
              <div className="w-14 h-14 sm:w-20 sm:h-20 rounded-2xl overflow-hidden bg-white dark:bg-[#0E1018] border border-gray-200 dark:border-white/10 shrink-0 relative shadow-xl">
                {config.image ? (
                  <img src={config.image} alt={config.title} className="w-full h-full object-cover" />
                ) : (
                  <div className="w-full h-full flex items-center justify-center font-bold text-gray-400">
                    {config.title.substring(0, 2).toUpperCase()}
                  </div>
                )}
              </div>

              <div className="flex flex-col gap-1.5">
                <div className="flex items-center gap-2 sm:gap-3">
                  <h1 className="text-2xl sm:text-3xl md:text-4xl font-extrabold font-outfit text-gray-900 dark:text-white tracking-tight">
                    {config.title}
                  </h1>
                  <span className="px-2.5 py-0.5 bg-white dark:bg-[#0E1018] border border-white/10 text-indigo-400 text-xs font-bold rounded-lg">
                    {config.category}
                  </span>
                </div>

                <div className="flex flex-wrap items-center gap-3 text-xs sm:text-sm font-medium text-gray-400">
                  <div className="flex items-center gap-1 text-[#F59E0B]">
                    <Star size={14} className="fill-current" />
                    <span className="text-gray-900 dark:text-white font-bold">
                      {Number(config.rating || 5.0).toFixed(1)}
                    </span>
                  </div>
                  <div className="w-1 h-1 rounded-full bg-gray-600" />
                  <div className="flex items-center gap-1.5">
                    <Clock size={14} className="text-gray-500" />
                    <span>{formattedPlays}</span>
                  </div>
                  <div className="w-1 h-1 rounded-full bg-gray-600" />
                  <span className="flex items-center gap-1 text-xs font-semibold text-gray-400">
                    <Gamepad2 size={13} /> {config.developer}
                  </span>
                </div>
              </div>
            </div>

            {dbGame && <FavoriteButton gameId={dbGame.id} initialFavorited={false} />}
          </div>

          {/* Main Grid (Upgraded to Full Cockpit + Live Realtime Rail in Phase 2) */}
          <div className="grid grid-cols-1 md:grid-cols-12 gap-6 lg:gap-8 mb-10">
            <div className="md:col-span-7 lg:col-span-8 flex flex-col gap-6">
              {searchParams?.challenger && searchParams?.score && (
                <ChallengerBanner
                  challenger={searchParams.challenger}
                  score={searchParams.score}
                  gameTitle={config.title}
                />
              )}

              <GamePlayer
                title={config.title}
                slug={canonicalSlug}
                category={config.category}
                image={config.image}
                sourceUrl={config.sourceUrl || undefined}
                relatedGames={relatedGames}
                gameId={dbGame?.id}
                initialFavorited={false}
                initialAspectRatio={initialAspectRatio}
                orientation={orientation}
                challenger={searchParams?.challenger}
                challengerScore={searchParams?.score ? parseInt(searchParams.score, 10) : undefined}
              />
            </div>

            <div className="md:col-span-5 lg:col-span-4 flex flex-col gap-6">
              {config.strategy && (
                <div className="bg-white dark:bg-[#0E1018] border border-gray-200 dark:border-white/5 rounded-2xl p-6 shadow-xl">
                  <h2 className="text-lg font-bold font-outfit text-gray-900 dark:text-white mb-4">
                    Strategy &amp; Mechanics
                  </h2>
                  <div
                    className="text-sm text-gray-700 dark:text-gray-300 leading-relaxed space-y-3"
                    dangerouslySetInnerHTML={{ __html: config.strategy }}
                  />
                </div>
              )}

              {Object.keys(config.keyboardControls || {}).length > 0 && (
                <div className="bg-white dark:bg-[#0E1018] border border-gray-200 dark:border-white/5 rounded-2xl p-6 shadow-xl">
                  <h2 className="text-lg font-bold font-outfit text-gray-900 dark:text-white mb-4">
                    Controls
                  </h2>
                  <ul className="space-y-3">
                    {Object.entries(config.keyboardControls).map(([key, action]) => (
                      <li key={key} className="flex items-center gap-3">
                        <kbd className="min-w-[28px] h-7 px-2 flex items-center justify-center bg-gray-50 dark:bg-[#06070B] border border-gray-200 dark:border-white/10 rounded-lg text-xs font-bold font-mono text-gray-800 dark:text-gray-300">
                          {key}
                        </kbd>
                        <span className="text-sm text-gray-600 dark:text-gray-400">
                          {action as React.ReactNode}
                        </span>
                      </li>
                    ))}
                  </ul>
                </div>
              )}

              <div className="bg-white dark:bg-[#0E1018] border border-gray-200 dark:border-white/5 rounded-2xl p-6 shadow-xl flex-1">
                <h2 className="text-lg font-bold font-outfit text-gray-900 dark:text-white mb-4">
                  Technical Specifications
                </h2>
                <div className="grid grid-cols-2 gap-y-4 gap-x-2 text-sm">
                  <div className="flex flex-col gap-1">
                    <span className="text-gray-500 font-medium text-xs">Studio</span>
                    <span className="text-gray-800 dark:text-gray-200 font-semibold truncate">
                      {config.developer}
                    </span>
                  </div>
                  <div className="flex flex-col gap-1">
                    <span className="text-gray-500 font-medium text-xs">Genre</span>
                    <span className="text-gray-800 dark:text-gray-200 font-semibold">
                      {config.category}
                    </span>
                  </div>
                  <div className="flex flex-col gap-1">
                    <span className="text-gray-500 font-medium text-xs">Runtime</span>
                    <span className="text-gray-800 dark:text-gray-200 font-semibold">
                      Rust / WASM + WebGPU
                    </span>
                  </div>
                  <div className="flex flex-col gap-1">
                    <span className="text-gray-500 font-medium text-xs">Target Frame Rate</span>
                    <span className="text-emerald-500 font-semibold">Locked 60 FPS</span>
                  </div>
                </div>
              </div>
            </div>
          </div>

          <GameDetailsTabs config={config} relatedGames={relatedGames} />
        </div>
      </div>
    </>
  );
}
