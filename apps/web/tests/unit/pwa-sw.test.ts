import { describe, it, expect } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';

describe('Offline Service Worker & PWA Subsystem (Spielcade 2.0)', () => {
  const publicDir = path.resolve(__dirname, '../../public');
  const manifestPath = path.join(publicDir, 'manifest.json');
  const swPath = path.join(publicDir, 'sw.js');

  describe('1. Web App Manifest 2.0 Specification & Installability', () => {
    it('should have a physically valid public/manifest.json', () => {
      expect(fs.existsSync(manifestPath)).toBe(true);
    });

    it('should satisfy all W3C PWA Installability requirements', () => {
      const manifest = JSON.parse(fs.readFileSync(manifestPath, 'utf8'));

      expect(typeof manifest.name).toBe('string');
      expect(typeof manifest.short_name).toBe('string');
      expect(manifest.start_url).toBe('/');
      expect(manifest.id).toBe('/');
      expect(manifest.scope).toBe('/');
      expect(manifest.display).toBe('standalone');
      expect(Array.isArray(manifest.display_override)).toBe(true);
      expect(manifest.display_override).toContain('standalone');
      expect(manifest.theme_color).toBe('#06070B');
      expect(manifest.background_color).toBe('#06070B');
      expect(Array.isArray(manifest.categories)).toBe(true);
      expect(manifest.categories).toContain('games');
    });

    it('should include valid 192x192 and 512x512 maskable icons', () => {
      const manifest = JSON.parse(fs.readFileSync(manifestPath, 'utf8'));
      expect(Array.isArray(manifest.icons)).toBe(true);

      const has192 = manifest.icons.some(
        (icon: any) => icon.sizes === '192x192' && icon.purpose.includes('maskable')
      );
      const has512 = manifest.icons.some(
        (icon: any) => icon.sizes === '512x512' && icon.purpose.includes('maskable')
      );

      expect(has192).toBe(true);
      expect(has512).toBe(true);
    });

    it('should verify physical existence of all manifest icons on disk', () => {
      const manifest = JSON.parse(fs.readFileSync(manifestPath, 'utf8'));
      manifest.icons.forEach((icon: any) => {
        const iconFile = path.join(publicDir, icon.src);
        expect(fs.existsSync(iconFile)).toBe(true);
      });
    });

    it('should define clean shortcuts without retired legacy 2D slugs', () => {
      const manifest = JSON.parse(fs.readFileSync(manifestPath, 'utf8'));
      expect(Array.isArray(manifest.shortcuts)).toBe(true);
      expect(manifest.shortcuts.length).toBeGreaterThanOrEqual(3);

      const urls = manifest.shortcuts.map((s: any) => s.url);
      expect(urls).toContain('/games');
      expect(urls).toContain('/leaderboard');
      expect(urls).toContain('/offline');
      expect(urls).not.toContain('/games/snake');
      expect(urls).not.toContain('/games/2048');
      expect(urls).not.toContain('/games/flappy-bird');
    });
  });

  describe('2. Evergreen Service Worker Invariants (public/sw.js)', () => {
    it('should have a physically valid public/sw.js', () => {
      expect(fs.existsSync(swPath)).toBe(true);
    });

    it('should use spielcade-v7 cache identifier and skipWaiting to flush legacy caches', () => {
      const swContent = fs.readFileSync(swPath, 'utf8');
      expect(swContent).toContain("CACHE_NAME = 'spielcade-v7'");
      expect(swContent).toContain('self.skipWaiting()');
      expect(swContent).toContain('url.origin !== self.location.origin');
    });

    it('should precache core offline assets without retired 2D games', () => {
      const swContent = fs.readFileSync(swPath, 'utf8');
      expect(swContent).toContain("'/offline'");
      expect(swContent).not.toContain('/images/games/snake.svg');
      expect(swContent).not.toContain('/images/games/2048.svg');
      expect(swContent).not.toContain('/images/games/flappy-bird.svg');
    });

    it('should register install, activate, and fetch lifecycle listeners', () => {
      const swContent = fs.readFileSync(swPath, 'utf8');
      expect(swContent).toContain("self.addEventListener('install'");
      expect(swContent).toContain("self.addEventListener('activate'");
      expect(swContent).toContain("self.addEventListener('fetch'");
    });

    it('should handle SKIP_WAITING client signals and claim clients immediately', () => {
      const swContent = fs.readFileSync(swPath, 'utf8');
      expect(swContent).toContain('SKIP_WAITING');
      expect(swContent).toContain('self.clients.claim()');
    });

    it('should automatically prune obsolete caches on activation', () => {
      const swContent = fs.readFileSync(swPath, 'utf8');
      expect(swContent).toContain('caches.delete(key)');
    });

    it('should use Promise.allSettled during precache installation for resilience', () => {
      const swContent = fs.readFileSync(swPath, 'utf8');
      expect(swContent).toContain('Promise.allSettled');
    });

    it('should verify physical existence of static assets listed in precache', () => {
      const staticAssets = [
        'manifest.json',
        'favicon.ico',
        'logo.png',
        'icons/icon-192x192.png',
        'icons/icon-512x512.png',
      ];

      staticAssets.forEach((asset) => {
        const fullPath = path.join(publicDir, asset);
        expect(fs.existsSync(fullPath)).toBe(true);
      });
    });
  });
});
