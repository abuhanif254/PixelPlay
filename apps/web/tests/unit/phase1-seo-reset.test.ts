import { describe, it, expect } from 'vitest';
import { NextRequest } from 'next/server';
import { middleware } from '@/middleware';
import { GET as getSitemap, HEAD as headSitemap } from '@/app/sitemap.xml/route';
import { GET as getLegacySitemap, HEAD as headLegacySitemap } from '@/app/sitemap/[...legacy]/route';
import robots from '@/app/robots';
import fs from 'node:fs';
import path from 'node:path';

describe('Phase 1 SEO Reset, 410 Gone De-Indexing & Clean Sitemap Exit Gate', () => {
  describe('1. Single-Hop HTTP 410 Gone Middleware Enforcement', () => {
    const retiredPaths = [
      '/games/blade-merge',
      '/games/train-subway-surfers',
      '/games/snake',
      '/games/2048',
      '/games/flappy-bird',
      '/games/tags/car',
      '/games/alphabetical/a',
      '/games/new',
      '/categories/unblocked-games',
      '/categories/stickman-games',
      '/categories',
      '/category/racing',
      '/embed/snake',
      '/tag/action',
      '/tags/zombie',
      '/game/slope',
      '/play/drift-boss',
      '/admin/games/import',
      '/cdn-cgi/l/email-protection',
    ];

    for (const retiredPath of retiredPaths) {
      it(`returns 410 Gone with X-Robots-Tag: noindex, nofollow for ${retiredPath}`, async () => {
        const req = new NextRequest(`https://spielcade.com${retiredPath}`);
        const res = await middleware(req);

        expect(res.status).toBe(410);
        expect(res.headers.get('X-Robots-Tag')).toBe('noindex, nofollow');
        expect(res.headers.get('Cache-Control')).toContain('s-maxage=604800');
      });
    }

    it('keeps core active routes accessible (not 410)', async () => {
      for (const activePath of ['/', '/games', '/leaderboard', '/about', '/privacy', '/terms']) {
        const req = new NextRequest(`https://spielcade.com${activePath}`);
        const res = await middleware(req);
        expect(res.status, `Expected ${activePath} not to return 410`).not.toBe(410);
      }
    });

    it('canonicalizes www.spielcade.com to apex spielcade.com with 301', async () => {
      const req = new NextRequest('https://www.spielcade.com/games', {
        headers: { host: 'www.spielcade.com' },
      });
      const res = await middleware(req);
      expect(res.status).toBe(301);
      expect(res.headers.get('location')).toBe('https://spielcade.com/games');
    });
  });

  describe('2. Clean Sitemap & Retired Child Sitemap 410 Handlers', () => {
    it('serves a single clean 200 OK XML urlset at /sitemap.xml without legacy chunk links', async () => {
      const res = await getSitemap();
      const xml = await res.text();

      expect(res.status).toBe(200);
      expect(res.headers.get('Content-Type')).toContain('application/xml');
      expect(xml).toContain('<urlset');
      expect(xml).not.toContain('<sitemapindex');
      expect(xml).toContain('https://spielcade.com/');
      expect(xml).toContain('https://spielcade.com/games');
      expect(xml).toContain('https://spielcade.com/leaderboard');
      expect(xml).not.toContain('/games/alphabetical');
      expect(xml).not.toContain('/categories/unblocked');
      expect(xml).not.toContain('/games/snake');
      expect(xml).not.toContain('/games/2048');
      expect(xml).not.toContain('/sitemap/games/');
    });

    it('responds 200 OK to HEAD /sitemap.xml', async () => {
      const res = await headSitemap();
      expect(res.status).toBe(200);
    });

    it('returns 410 Gone for retired legacy child sitemaps (/sitemap/*)', async () => {
      const getRes = await getLegacySitemap();
      const headRes = await headLegacySitemap();

      expect(getRes.status).toBe(410);
      expect(getRes.headers.get('X-Robots-Tag')).toBe('noindex, nofollow');
      expect(headRes.status).toBe(410);
    });
  });

  describe('3. Robots & Clean ads.txt Verification', () => {
    it('allows Googlebot to crawl retired paths so it observes 410 Gone', () => {
      const config = robots();
      const googleRule = Array.isArray(config.rules)
        ? config.rules.find((r) => r.userAgent === 'Googlebot')
        : config.rules;

      const disallow = Array.isArray(googleRule?.disallow) ? googleRule.disallow : [];
      expect(disallow).not.toContain('/games/');
      expect(disallow).not.toContain('/categories/');
      expect(disallow).not.toContain('/embed');
      expect(disallow).not.toContain('/embed/');
      expect(disallow).toContain('/admin');
      expect(config.sitemap).toBe('https://spielcade.com/sitemap.xml');
    });

    it('keeps only the site owner DIRECT AdSense entry in public/ads.txt (zero aggregator resellers)', () => {
      const adsPath = path.resolve(__dirname, '../../public/ads.txt');
      const content = fs.readFileSync(adsPath, 'utf8');

      expect(content).toContain('google.com, pub-9824094207004107, DIRECT, f08c47fec0942fa0');
      expect(content.toLowerCase()).not.toContain('gamemonetize');
      expect(content.toLowerCase()).not.toContain('gamepix');
      expect(content.trim().split('\n').length).toBeLessThanOrEqual(4);
    });
  });
});
