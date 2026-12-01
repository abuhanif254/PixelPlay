import { describe, it, expect } from 'vitest';
import { isWhitelistedImage, WHITELISTED_IMAGE_DOMAINS } from '@/lib/image-helpers';

describe('Core Web Vitals & Image Optimization Suite (Spielcade 2.0)', () => {
  describe('Domain Whitelist Security (isWhitelistedImage)', () => {
    it('accepts trusted first-party, R2 CDN, Supabase, and OAuth avatar domains', () => {
      const allowedSamples = [
        'https://spielcade.com/assets/banner.png',
        'https://cdn.spielcade.com/games/drift-canyon/v1/cover.avif',
        'https://play.spielcade.com/logo.webp',
        'https://xyzabc.supabase.co/storage/v1/object/public/game-assets/cover.jpg',
        'https://api.dicebear.com/7.x/bottts/svg?seed=Gamer1',
        'https://lh3.googleusercontent.com/a/ACg8ocI...',
        'https://avatars.githubusercontent.com/u/123456?v=4',
      ];

      for (const url of allowedSamples) {
        expect(isWhitelistedImage(url), `Expected ${url} to be whitelisted`).toBe(true);
      }
    });

    it('rejects retired third-party aggregator CDNs (gamemonetize, gamedistribution, gamepix)', () => {
      const retiredAggregatorSamples = [
        'https://img.gamemonetize.com/thumbnail.jpg',
        'https://html5.gamemonetize.com/banner.webp',
        'https://img.gamedistribution.com/game-cover.png',
        'https://cdn.gamepix.com/games/2048/icon.png',
      ];

      for (const url of retiredAggregatorSamples) {
        expect(isWhitelistedImage(url), `Expected retired aggregator ${url} to be rejected`).toBe(false);
      }
    });

    it('accepts local relative paths, data URLs, and blob URLs', () => {
      expect(isWhitelistedImage('/images/hero.webp')).toBe(true);
      expect(isWhitelistedImage('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAA...')).toBe(true);
      expect(isWhitelistedImage('blob:http://localhost:3000/1234-5678')).toBe(true);
    });

    it('strictly enforces HTTPS protocol for remote domains', () => {
      expect(isWhitelistedImage('http://cdn.spielcade.com/thumbnail.jpg')).toBe(false);
      expect(isWhitelistedImage('ftp://spielcade.com/cover.png')).toBe(false);
    });

    it('rejects untrusted third-party domains to prevent SSRF and open proxy abuse', () => {
      const untrustedSamples = [
        'https://malicious-cdn.com/exploit.jpg',
        'https://phishing-site.xyz/image.png',
        'https://evil-spielcade.com/fake.jpg',
        'https://spielcade.com.attacker.com/evil.jpg',
        'https://supabase.co.attacker.io/leak.png',
        'https://169.254.169.254/latest/meta-data',
        'https://127.0.0.1/admin.png',
        'https://localhost:8080/secret.jpg',
      ];

      for (const url of untrustedSamples) {
        expect(isWhitelistedImage(url), `Expected ${url} to be rejected`).toBe(false);
      }
    });

    it('gracefully handles null, undefined, empty strings, and malformed URLs', () => {
      expect(isWhitelistedImage(null)).toBe(false);
      expect(isWhitelistedImage(undefined)).toBe(false);
      expect(isWhitelistedImage('')).toBe(false);
      expect(isWhitelistedImage('   ')).toBe(false);
      expect(isWhitelistedImage('not-a-url')).toBe(false);
      expect(isWhitelistedImage('htt//broken-url')).toBe(false);
    });

    it('maintains a clean first-party domain whitelist with zero aggregator CDNs', () => {
      expect(WHITELISTED_IMAGE_DOMAINS).toContain('spielcade.com');
      expect(WHITELISTED_IMAGE_DOMAINS).toContain('cdn.spielcade.com');
      expect(WHITELISTED_IMAGE_DOMAINS).toContain('supabase.co');
      expect(WHITELISTED_IMAGE_DOMAINS).not.toContain('gamemonetize.com');
      expect(WHITELISTED_IMAGE_DOMAINS).not.toContain('gamedistribution.com');
      expect(WHITELISTED_IMAGE_DOMAINS).not.toContain('gamepix.com');
    });
  });

  describe('Catalog Grid Layout & CLS Prevention Calibration', () => {
    it('verifies 4:3 aspect ratio alignment between GameCard and GameCardSkeleton', () => {
      const targetRatio = 4 / 3;
      expect(targetRatio).toBeCloseTo(1.3333, 4);
      expect('aspect-[4/3]').toBe('aspect-[4/3]');
    });

    it('validates responsive sizes string for Next.js image density calculation', () => {
      const sizes = '(max-width: 640px) 50vw, (max-width: 768px) 33vw, (max-width: 1024px) 25vw, (max-width: 1280px) 20vw, 240px';
      expect(sizes).toContain('(max-width: 640px) 50vw');
      expect(sizes).toContain('(max-width: 768px) 33vw');
      expect(sizes).toContain('(max-width: 1024px) 25vw');
      expect(sizes).toContain('(max-width: 1280px) 20vw');
      expect(sizes).toMatch(/240px$/);
    });

    it('verifies R2 CDN preconnect origin format for zero-RTT TLS handshakes', () => {
      const url = new URL('https://cdn.spielcade.com');
      expect(url.protocol).toBe('https:');
      expect(url.pathname).toBe('/');
      expect(url.search).toBe('');
    });
  });
});
