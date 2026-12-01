export const runtime = 'edge';

/**
 * Permanent HTTP 410 Gone handler for all retired chunked/aggregator sitemaps:
 * - /sitemap/games/1.xml ... /sitemap/games/20.xml
 * - /sitemap/all-games.xml
 * - /sitemap/tags.xml
 * - /sitemap/categories.xml
 * - /sitemap/static.xml
 * - /sitemap/blog.xml
 *
 * Returning 410 Gone (instead of 503 or empty XML) ensures Googlebot removes
 * legacy child sitemaps cleanly without crawl errors.
 */
const GONE_HEADERS = {
  'Content-Type': 'text/plain; charset=utf-8',
  'X-Robots-Tag': 'noindex, nofollow',
  'Cache-Control': 'public, max-age=86400, s-maxage=604800',
  'CDN-Cache-Control': 'public, max-age=604800',
  'Cloudflare-CDN-Cache-Control': 'public, max-age=604800',
};

export async function GET() {
  return new Response('410 Gone — Legacy sitemap retired. Use /sitemap.xml', {
    status: 410,
    headers: GONE_HEADERS,
  });
}

export async function HEAD() {
  return new Response(null, {
    status: 410,
    headers: GONE_HEADERS,
  });
}
