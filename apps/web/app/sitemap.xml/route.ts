export const revalidate = 3600;

import { createClient } from '@supabase/supabase-js';
import { gamesManifestRegistry } from '@spielcade/games/registry';
import { getAllBlogPosts } from '@/lib/blogData';

const BASE_URL = (process.env.NEXT_PUBLIC_SITE_URL || 'https://spielcade.com').replace(/\/+$/, '');

function escapeXml(unsafe: string): string {
  if (!unsafe) return '';
  return unsafe
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&apos;')
    .replace(/[\x00-\x08\x0B\x0C\x0E-\x1F]/g, '');
}

function toAbsoluteUrl(rawUrl?: string): string {
  if (!rawUrl) return '';
  const trimmed = rawUrl.trim();
  if (!trimmed) return '';
  if (trimmed.startsWith('http://') || trimmed.startsWith('https://')) return trimmed;
  return `${BASE_URL}${trimmed.startsWith('/') ? '' : '/'}${trimmed}`;
}

interface SitemapEntry {
  loc: string;
  lastmod: string;
  changefreq: 'daily' | 'weekly' | 'monthly' | 'yearly';
  priority: string;
  image?: { loc: string; title: string };
}

const SITEMAP_HEADERS = {
  'Content-Type': 'application/xml; charset=utf-8',
  'Cache-Control': 'public, max-age=3600, s-maxage=86400, stale-while-revalidate=604800',
  'CDN-Cache-Control': 'public, max-age=86400, stale-while-revalidate=604800',
  'Cloudflare-CDN-Cache-Control': 'public, max-age=86400, stale-while-revalidate=604800',
};

async function buildCleanSitemapXml(): Promise<string> {
  const today = new Date().toISOString().split('T')[0];

  // 1. Core verified platform routes only (zero thin hubs, zero tag/alphabetical spam)
  const entries: SitemapEntry[] = [
    { loc: `${BASE_URL}/`, lastmod: today, changefreq: 'daily', priority: '1.0' },
    { loc: `${BASE_URL}/games`, lastmod: today, changefreq: 'daily', priority: '0.9' },
    { loc: `${BASE_URL}/leaderboard`, lastmod: today, changefreq: 'daily', priority: '0.8' },
    { loc: `${BASE_URL}/about`, lastmod: today, changefreq: 'monthly', priority: '0.7' },
    { loc: `${BASE_URL}/contact`, lastmod: today, changefreq: 'monthly', priority: '0.5' },
    { loc: `${BASE_URL}/privacy`, lastmod: today, changefreq: 'yearly', priority: '0.3' },
    { loc: `${BASE_URL}/terms`, lastmod: today, changefreq: 'yearly', priority: '0.3' },
    { loc: `${BASE_URL}/cookies`, lastmod: today, changefreq: 'yearly', priority: '0.3' },
  ];

  // 2. Active exclusive 3D WASM originals registered in @spielcade/games/registry
  //    (Draft / beta benchmarks stay excluded from sitemap.xml until promoted to `active`.)
  for (const [slug, manifest] of Object.entries(gamesManifestRegistry)) {
    if (manifest.status !== 'active') continue;
    const absImage = toAbsoluteUrl(manifest.coverImage);
    entries.push({
      loc: `${BASE_URL}/games/${encodeURIComponent(slug)}`,
      lastmod: today,
      changefreq: 'weekly',
      priority: '0.95',
      ...(absImage ? { image: { loc: absImage, title: manifest.title } } : {}),
    });
  }

  // 3. Curated First-Party Engineering Devlogs + Published Supabase Articles (deduplicated, never 503)
  const seenBlogSlugs = new Set<string>();
  const curatedPosts = getAllBlogPosts();

  if (curatedPosts.length > 0) {
    entries.push({
      loc: `${BASE_URL}/blog`,
      lastmod: today,
      changefreq: 'weekly',
      priority: '0.8',
    });

    for (const post of curatedPosts) {
      seenBlogSlugs.add(post.slug);
      const absImage = toAbsoluteUrl(post.coverImage);
      const postDate = new Date(post.date || Date.now()).toISOString().split('T')[0];
      entries.push({
        loc: `${BASE_URL}/blog/${encodeURIComponent(post.slug)}`,
        lastmod: postDate,
        changefreq: 'monthly',
        priority: '0.8',
        ...(absImage ? { image: { loc: absImage, title: post.title } } : {}),
      });
    }
  }

  const supabaseUrl = process.env.NEXT_PUBLIC_SUPABASE_URL;
  const supabaseAnonKey = process.env.NEXT_PUBLIC_SUPABASE_ANON_KEY;
  if (supabaseUrl && supabaseAnonKey && !supabaseUrl.includes('placeholder')) {
    try {
      const controller = new AbortController();
      const timeout = setTimeout(() => controller.abort(), 2000);
      const supabase = createClient(supabaseUrl, supabaseAnonKey, {
        auth: { persistSession: false, autoRefreshToken: false, detectSessionInUrl: false },
      });

      const { data: posts } = await supabase
        .from('blog_posts')
        .select('slug, title, cover_image, updated_at, created_at')
        .eq('status', 'published')
        .order('created_at', { ascending: false })
        .limit(100)
        .abortSignal(controller.signal);

      clearTimeout(timeout);

      if (posts && posts.length > 0) {
        if (curatedPosts.length === 0) {
          entries.push({
            loc: `${BASE_URL}/blog`,
            lastmod: today,
            changefreq: 'weekly',
            priority: '0.7',
          });
        }

        for (const post of posts) {
          if (!post.slug || seenBlogSlugs.has(post.slug)) continue;
          seenBlogSlugs.add(post.slug);
          const absImage = toAbsoluteUrl(post.cover_image);
          const postDate = new Date(post.updated_at || post.created_at || Date.now())
            .toISOString()
            .split('T')[0];

          entries.push({
            loc: `${BASE_URL}/blog/${encodeURIComponent(post.slug)}`,
            lastmod: postDate,
            changefreq: 'monthly',
            priority: '0.7',
            ...(absImage ? { image: { loc: absImage, title: post.title || post.slug } } : {}),
          });
        }
      }
    } catch {
      // Fail open: always return a valid 200 XML sitemap with core + registry + curated devlogs.
    }
  }

  const body = entries
    .map((entry) => {
      const imageXml = entry.image
        ? `\n    <image:image>\n      <image:loc>${escapeXml(entry.image.loc)}</image:loc>\n      <image:title>${escapeXml(entry.image.title)}</image:title>\n    </image:image>`
        : '';

      return `  <url>\n    <loc>${escapeXml(entry.loc)}</loc>\n    <lastmod>${entry.lastmod}</lastmod>\n    <changefreq>${entry.changefreq}</changefreq>\n    <priority>${entry.priority}</priority>${imageXml}\n  </url>`;
    })
    .join('\n');

  return `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:image="http://www.google.com/schemas/sitemap-image/1.1">\n${body}\n</urlset>`;
}

export async function GET() {
  const xml = await buildCleanSitemapXml();
  return new Response(xml, { status: 200, headers: SITEMAP_HEADERS });
}

export async function HEAD() {
  return new Response(null, { status: 200, headers: SITEMAP_HEADERS });
}
