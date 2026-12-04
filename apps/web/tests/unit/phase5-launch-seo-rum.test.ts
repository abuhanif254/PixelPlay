import { describe, it, expect } from 'vitest';
import { NextRequest } from 'next/server';
import { getAllBlogPosts } from '@/lib/blogData';
import { middleware } from '@/middleware';
import { GET as getSitemap } from '@/app/sitemap.xml/route';
import { POST as postRum } from '@/app/api/rum/route';
import fs from 'node:fs';
import path from 'node:path';

describe('Phase 5 Exit Gate: Launch SEO, Engineering Devlogs, RUM Telemetry & AdSense Readiness', () => {
  describe('1. Authoritative First-Party Engineering Devlogs (Zero Thin Filler)', () => {
    const posts = getAllBlogPosts();

    it('publishes 4 deep original engineering devlogs with 450+ words each and zero stock Unsplash filler', () => {
      expect(posts.length).toBeGreaterThanOrEqual(4);
      let totalWords = 0;

      for (const post of posts) {
        const plain = post.content.replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ').trim();
        const wc = plain.split(' ').length;
        totalWords += wc;

        expect(wc, `Devlog ${post.slug} too short (${wc} words)`).toBeGreaterThanOrEqual(450);
        expect(post.coverImage).not.toContain('unsplash.com');
        expect(plain.toLowerCase()).not.toContain('neon snake');
        expect(plain.toLowerCase()).not.toContain('unblocked');
        expect(post.author.name).not.toBe('Alex Gamer');
      }

      expect(totalWords).toBeGreaterThanOrEqual(2000);
    });

    it('returns 410 Gone for all 5 retired generic filler blog posts', async () => {
      const retiredSlugs = [
        '/blog/top-10-adventure-games-2024',
        '/blog/beginners-guide-rpg-games',
        '/blog/improve-reflexes-action-games',
        '/blog/top-10-puzzle-games-2026',
        '/blog/how-to-master-arcade-games',
      ];
      for (const retired of retiredSlugs) {
        const req = new NextRequest(`https://spielcade.com${retired}`);
        const res = await middleware(req);
        expect(res.status, `Expected 410 for ${retired}`).toBe(410);
      }
    });

    it('includes /blog, all 4 devlogs, and /games/cyber-canyon-drift in /sitemap.xml', async () => {
      const res = await getSitemap();
      const xml = await res.text();
      expect(res.status).toBe(200);
      expect(xml).toContain('https://spielcade.com/blog');
      expect(xml).toContain('https://spielcade.com/games/cyber-canyon-drift');

      for (const post of posts) {
        expect(xml).toContain(`https://spielcade.com/blog/${post.slug}`);
      }
      expect(xml).not.toContain('top-10-puzzle-games-2026');
    });
  });

  describe('2. Edge Real User Monitoring (RUM) Telemetry Endpoint (/api/rum)', () => {
    it('accepts valid Core Web Vitals & WebGPU telemetry beacons with 204 No Content', async () => {
      const req = new NextRequest('https://spielcade.com/api/rum', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', 'cf-ipcountry': 'US' },
        body: JSON.stringify({
          route: '/games/cyber-canyon-drift',
          lcpMs: 840,
          cls: 0,
          inpMs: 24,
          ttfbMs: 62,
          wasmTtffMs: 410,
          wasmBytes: 492069,
          fps: 60,
          backend: 'webgpu',
          gameSlug: 'cyber-canyon-drift',
        }),
      });
      const res = await postRum(req);
      expect(res.status).toBe(204);
    });

    it('rejects malformed or out-of-range RUM payloads with 400 Bad Request', async () => {
      const req = new NextRequest('https://spielcade.com/api/rum', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ route: '', fps: 99999 }),
      });
      const res = await postRum(req);
      expect(res.status).toBe(400);
    });
  });

  describe('3. Policy-Safe AdSense Architecture & Clean Studio Trust Pages', () => {
    it('keeps /about aligned with Spielcade 2.0 Rust/WebGPU studio positioning (zero legacy aggregator claims)', () => {
      const aboutSrc = fs.readFileSync(
        path.resolve(__dirname, '../../app/about/page.tsx'),
        'utf8'
      );
      expect(aboutSrc).toContain('Next.js 15');
      expect(aboutSrc).toContain('Rust + wgpu');
      expect(aboutSrc).not.toContain('Next.js 14');
      expect(aboutSrc).not.toContain('HTML5 zip bundles');
      expect(aboutSrc).not.toContain('Discover thousands of free games');
    });

    it('mounts RumTelemetryBeacon in RootLayout and keeps AdBanner gated behind NEXT_PUBLIC_ADSENSE_ENABLED', () => {
      const layoutSrc = fs.readFileSync(
        path.resolve(__dirname, '../../app/layout.tsx'),
        'utf8'
      );
      const adBannerSrc = fs.readFileSync(
        path.resolve(__dirname, '../../components/AdBanner.tsx'),
        'utf8'
      );
      expect(layoutSrc).toContain('RumTelemetryBeacon');
      expect(adBannerSrc).toContain("process.env.NEXT_PUBLIC_ADSENSE_ENABLED === 'true'");
      expect(adBannerSrc).toContain('minHeight:');
    });
  });
});
