export const runtime = 'edge';
export const revalidate = 3600;

import { createClient } from '@supabase/supabase-js';
import { gamesRegistry } from '@spielcade/games/registry';

const baseUrl = (process.env.NEXT_PUBLIC_SITE_URL || 'https://spielcade.com').replace(/\/+$/, '');

function escapeXml(unsafe: string): string {
  if (!unsafe) return '';
  return unsafe
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&apos;');
}

export async function GET() {
  const gameItems = Object.entries(gamesRegistry).map(([slug, { config }]) => {
    const link = `${baseUrl}/games/${slug}`;
    const pubDate = new Date(config.releaseDate || Date.now()).toUTCString();
    const mediaTag = config.image ? `<media:thumbnail url="${escapeXml(config.image)}" />` : '';

    return `    <item>
      <title>${escapeXml(config.title)}</title>
      <link>${link}</link>
      <guid isPermaLink="true">${link}</guid>
      <pubDate>${pubDate}</pubDate>
      <description>${escapeXml(config.description || `${config.title} — an exclusive 3D WebAssembly original on Spielcade.`)}</description>
      <category>${escapeXml(config.category || '3D Originals')}</category>
      ${mediaTag}
    </item>`;
  });

  let postItems: string[] = [];
  const supabaseUrl = process.env.NEXT_PUBLIC_SUPABASE_URL;
  const supabaseAnonKey = process.env.NEXT_PUBLIC_SUPABASE_ANON_KEY;
  if (supabaseUrl && supabaseAnonKey && !supabaseUrl.includes('placeholder')) {
    try {
      const supabase = createClient(supabaseUrl, supabaseAnonKey, {
        auth: { persistSession: false, autoRefreshToken: false, detectSessionInUrl: false },
      });
      const { data: posts } = await supabase
        .from('blog_posts')
        .select('title, slug, excerpt, created_at')
        .eq('status', 'published')
        .order('created_at', { ascending: false })
        .limit(20);

      postItems = (posts || []).map((post: any) => {
        const link = `${baseUrl}/blog/${post.slug}`;
        const pubDate = new Date(post.created_at || Date.now()).toUTCString();

        return `    <item>
      <title>${escapeXml(post.title)}</title>
      <link>${link}</link>
      <guid isPermaLink="true">${link}</guid>
      <pubDate>${pubDate}</pubDate>
      <description>${escapeXml(post.excerpt || post.title)}</description>
      <category>Devlog</category>
    </item>`;
      });
    } catch {
      postItems = [];
    }
  }

  const allItems = [...gameItems, ...postItems].join('\n');
  const lastBuildDate = new Date().toUTCString();

  const xml = `<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0"
     xmlns:atom="http://www.w3.org/2005/Atom"
     xmlns:media="http://search.yahoo.com/mrss/">
  <channel>
    <title>Spielcade — Exclusive 3D WebAssembly Games</title>
    <link>${baseUrl}</link>
    <description>Custom-built 3D WebAssembly and WebGPU originals engineered for instant browser play and competitive global leaderboards.</description>
    <language>en-us</language>
    <lastBuildDate>${lastBuildDate}</lastBuildDate>
    <atom:link href="${baseUrl}/feed.xml" rel="self" type="application/rss+xml" />
${allItems}
  </channel>
</rss>`;

  return new Response(xml, {
    headers: {
      'Content-Type': 'application/xml; charset=utf-8',
      'Cache-Control': 'public, max-age=3600, s-maxage=3600',
    },
  });
}
