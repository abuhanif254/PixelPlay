import { MetadataRoute } from 'next';
import { siteConfig } from '@/lib/seo';

/**
 * Robots policy calibrated for Phase 1 SEO Reset & De-Indexing:
 * - Retired public paths (/games/*, /categories/*, /embed/*, /sitemap/*) remain
 *   crawlable so Googlebot observes HTTP 410 Gone and purges them from the index.
 * - Private/authenticated/API/internal paths remain strictly disallowed.
 */
export default function robots(): MetadataRoute.Robots {
  const privateDisallowPaths = [
    '/api/',
    '/login',
    '/login/',
    '/auth',
    '/auth/',
    '/admin',
    '/admin/',
    '/studio',
    '/studio/',
    '/profile/achievements/',
    '/profile/activity/',
    '/profile/favorites/',
    '/profile/history/',
    '/profile/recent/',
    '/profile/settings/',
    '/settings',
    '/settings/',
    '/favorites',
    '/favorites/',
    '/maintenance',
    '/maintenance/',
    '/*?challenger=*',
    '/*?score=*',
    '/*?playlist=*',
    '/*?tournament=*',
    '/*?queueIndex=*',
    '/*opengraph-image*',
    '/*twitter-image*',
    '/_next/static/media/',
  ];

  return {
    rules: [
      {
        userAgent: 'Mediapartners-Google',
        allow: '/',
      },
      {
        userAgent: 'Googlebot',
        allow: '/',
        disallow: privateDisallowPaths,
      },
      {
        userAgent: '*',
        allow: '/',
        disallow: privateDisallowPaths,
      },
      {
        userAgent: [
          'AhrefsBot',
          'SemrushBot',
          'DotBot',
          'MJ12bot',
          'Bytespider',
          'PetalBot',
          'BLEXBot',
          'DataForSeoBot',
          'GPTBot',
          'ClaudeBot',
          'CCBot',
        ],
        disallow: '/',
      },
    ],
    sitemap: `${siteConfig.url}/sitemap.xml`,
  };
}
