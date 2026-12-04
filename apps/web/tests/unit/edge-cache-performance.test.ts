import { describe, it, expect, vi, beforeEach } from 'vitest';
import { getLocalFallbackCatalog, getCachedCatalogData } from '@/lib/catalog-cache';
import fs from 'node:fs';
import path from 'node:path';

vi.mock('@supabase/supabase-js', () => ({
  createClient: vi.fn(() => ({
    from: vi.fn().mockReturnThis(),
    select: vi.fn().mockReturnThis(),
    eq: vi.fn().mockReturnThis(),
    order: vi.fn().mockReturnThis(),
    limit: vi.fn().mockReturnThis(),
    abortSignal: vi.fn().mockResolvedValue({
      data: [
        {
          id: 'drift-canyon-1',
          title: 'Cyber-Canyon Drift',
          slug: 'cyber-canyon-drift',
          image_url: 'https://cdn.spielcade.com/games/cyber-canyon-drift/cover.avif',
          category: 'Racing',
          total_plays: 1200,
          rating: 5.0,
          description: 'Exclusive 3D WebGPU drift time-trial',
        },
      ],
      count: 1,
    }),
  })),
}));

describe('Edge CDN SWR & Clean-Slate Catalog Caching (Spielcade 2.0)', () => {
  const publicDir = path.resolve(__dirname, '../../public');
  const swPath = path.join(publicDir, 'sw.js');
  const middlewarePath = path.resolve(__dirname, '../../middleware.ts');
  const nextConfigPath = path.resolve(__dirname, '../../next.config.mjs');

  beforeEach(() => {
    vi.clearAllMocks();
  });

  describe('1. Edge In-Memory Catalog Cache (catalog-cache.ts)', () => {
    it('generates clean fallback catalog reflecting only registered exclusives (no inflated legacy count)', () => {
      const fallback = getLocalFallbackCatalog();

      expect(fallback).toBeDefined();
      expect(Array.isArray(fallback.trending)).toBe(true);
      expect(Array.isArray(fallback.newGames)).toBe(true);
      expect(Array.isArray(fallback.topRated)).toBe(true);
      expect(fallback.totalActiveGames).toBe(fallback.trending.length);
      expect(fallback.cachedAt).toBeLessThanOrEqual(Date.now());
    });

    it('returns catalog data with warm cache in < 100ms without blocking', async () => {
      const startTime = performance.now();
      const catalog = await getCachedCatalogData();
      const elapsed = performance.now() - startTime;

      expect(catalog).toBeDefined();
      expect(catalog.trending.length).toBeGreaterThan(0);
      expect(catalog.totalActiveGames).toBeGreaterThan(0);
      expect(elapsed).toBeLessThan(100);
    });

    it('reuses cached payload on subsequent calls within the 5-minute TTL window', async () => {
      const firstCall = await getCachedCatalogData();
      const secondCall = await getCachedCatalogData();

      expect(firstCall.cachedAt).toBe(secondCall.cachedAt);
      expect(firstCall.trending[0].slug).toBe(secondCall.trending[0].slug);
    });
  });

  describe('2. Edge CDN SWR Response Headers (Middleware & next.config.mjs)', () => {
    it('middleware enforces s-maxage=3600 and stale-while-revalidate=86400 on public routes', () => {
      const middlewareContent = fs.readFileSync(middlewarePath, 'utf8');

      expect(middlewareContent).toContain('s-maxage=3600');
      expect(middlewareContent).toContain('stale-while-revalidate=86400');
      expect(middlewareContent).toContain('max-age=60');
      expect(middlewareContent).toContain('public');
    });

    it('middleware targets public routes while excluding auth and api mutations', () => {
      const middlewareContent = fs.readFileSync(middlewarePath, 'utf8');

      expect(middlewareContent).toContain('!hasAuthCookie && !isProtectedRoute');
      expect(middlewareContent).toContain("!pathname.startsWith('/api') && !pathname.startsWith('/auth')");
      expect(middlewareContent).toContain('isProtectedRoute');
      expect(middlewareContent).toContain('isAdminRoute');
    });

    it('next.config.mjs specifies Edge CDN Cache-Control headers', () => {
      const nextConfigContent = fs.readFileSync(nextConfigPath, 'utf8');

      expect(nextConfigContent).toContain('Cache-Control');
      expect(nextConfigContent).toContain('s-maxage=3600');
      expect(nextConfigContent).toContain('stale-while-revalidate=86400');
    });
  });

  describe('3. Service Worker SWR Delivery & Non-blocking Auth', () => {
    it('implements network-first HTML navigation and same-origin static SWR in public/sw.js', () => {
      const swContent = fs.readFileSync(swPath, 'utf8');

      expect(swContent).toContain("request.mode === 'navigate'");
      expect(swContent).toContain('caches.open(CACHE_NAME)');
      expect(swContent).toContain('self.skipWaiting()');
      expect(swContent).toContain('url.origin !== self.location.origin');
    });

    it('Navbar defers auth check using requestIdleCallback to keep initial paint unblocked', () => {
      const navbarPath = path.resolve(__dirname, '../../components/Navbar.tsx');
      const navbarContent = fs.readFileSync(navbarPath, 'utf8');

      expect(navbarContent).toContain('requestIdleCallback');
      expect(navbarContent).toContain('supabase.auth.getUser()');
    });
  });
});
