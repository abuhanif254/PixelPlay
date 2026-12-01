import { describe, it, expect } from 'vitest';
import {
  GamePluginManifestSchema,
  computeDeterministicRunDigest,
} from '@spielcade/wasm-abi';
import {
  signRunSessionToken,
  verifyRunSessionToken,
  generateSessionNonce,
} from '@/lib/security/session-signer';
import fs from 'node:fs';
import path from 'node:path';

describe('Phase 2 Exit Gate: Modular WASM Plugin v2, Anti-Cheat & OpenNext Cloudflare', () => {
  describe('1. Zod Plugin Manifest Validation (@spielcade/wasm-abi)', () => {
    const validManifest = {
      schemaVersion: 1 as const,
      slug: 'cyber-canyon-drift',
      title: 'Cyber-Canyon Drift',
      category: '3D Racing',
      status: 'active' as const,
      developer: 'Spielcade Studio',
      releaseDate: '2026-12-01',
      aspectRatio: '16:9' as const,
      orientation: 'landscape' as const,
      coverImage: 'https://cdn.spielcade.com/games/cyber-canyon-drift/v1/cover.avif',
      tags: ['Racing', 'WebGPU', 'Rust'],
      keyboardControls: { W: 'Throttle', A: 'Steer Left', D: 'Steer Right', Space: 'Drift' },
      theme: { accent: '#00E5FF', accentGlow: 'rgba(0, 229, 255, 0.35)' },
      runtime: {
        engine: 'rust-wgpu' as const,
        wasmVersion: '0.1.0',
        assetCdnBase: 'https://cdn.spielcade.com/games/cyber-canyon-drift',
        bootstrapBudgetKb: 1024,
        isolationMode: 'offscreen-worker' as const,
        supportsWebGpu: true,
        supportsWebGl2Fallback: true,
        targetFps: 60,
      },
      editorial: {
        tagline: 'Wet-asphalt cyber-canyon drift time-trial powered by Rust and WebGPU.',
        lore: 'Beneath neon monoliths and monsoon-soaked canyon highways, autonomous drift rigs compete for millisecond supremacy.',
        mechanics: 'Initiate drift angles before apex entry to chain multiplier combos while preserving turbo boost.',
        tips: ['Feather steering mid-drift to maintain peak exit speed.'],
      },
    };

    it('accepts valid Rust (wgpu) and C++20 (Emscripten) manifests', () => {
      const rustParsed = GamePluginManifestSchema.safeParse(validManifest);
      expect(rustParsed.success).toBe(true);

      const cppParsed = GamePluginManifestSchema.safeParse({
        ...validManifest,
        slug: 'cpp-arena-demo',
        runtime: { ...validManifest.runtime, engine: 'cpp-emscripten' },
      });
      expect(cppParsed.success).toBe(true);
    });

    it('rejects oversized bootstrap bundles exceeding 2048 KB budget', () => {
      const bloated = GamePluginManifestSchema.safeParse({
        ...validManifest,
        runtime: { ...validManifest.runtime, bootstrapBudgetKb: 4096 },
      });
      expect(bloated.success).toBe(false);
    });

    it('rejects non-kebab-case slugs and invalid hex accent colors', () => {
      expect(
        GamePluginManifestSchema.safeParse({ ...validManifest, slug: 'Bad_Slug!' }).success
      ).toBe(false);

      expect(
        GamePluginManifestSchema.safeParse({
          ...validManifest,
          theme: { accent: 'neon-blue', accentGlow: 'none' },
        }).success
      ).toBe(false);
    });
  });

  describe('2. HMAC-SHA256 Signed Run Sessions & Deterministic Telemetry Digest', () => {
    it('signs and verifies valid run session tokens', () => {
      const token = signRunSessionToken({
        sid: '11111111-1111-1111-1111-111111111111',
        uid: '22222222-2222-2222-2222-222222222222',
        slug: 'cyber-canyon-drift',
        seed: 987654321,
        nonce: generateSessionNonce(),
        exp: Date.now() + 60_000,
      });

      const result = verifyRunSessionToken(token);
      expect(result.valid).toBe(true);
      if (result.valid) {
        expect(result.payload.slug).toBe('cyber-canyon-drift');
        expect(result.payload.seed).toBe(987654321);
      }
    });

    it('rejects tampered tokens and expired sessions', () => {
      const validToken = signRunSessionToken({
        sid: '11111111-1111-1111-1111-111111111111',
        uid: '22222222-2222-2222-2222-222222222222',
        slug: 'cyber-canyon-drift',
        seed: 42,
        nonce: generateSessionNonce(),
        exp: Date.now() + 60_000,
      });

      const tampered = `${validToken.slice(0, -4)}AAAA`;
      expect(verifyRunSessionToken(tampered).valid).toBe(false);

      const expiredToken = signRunSessionToken({
        sid: '11111111-1111-1111-1111-111111111111',
        uid: '22222222-2222-2222-2222-222222222222',
        slug: 'cyber-canyon-drift',
        seed: 42,
        nonce: generateSessionNonce(),
        exp: Date.now() - 1000,
      });
      expect(verifyRunSessionToken(expiredToken).valid).toBe(false);
    });

    it('detects any 1-point score tampering via deterministic telemetry digest', () => {
      const honest = computeDeterministicRunDigest('cyber-canyon-drift', 12345, 48200, 62400, 14);
      const repeated = computeDeterministicRunDigest('cyber-canyon-drift', 12345, 48200, 62400, 14);
      const cheated = computeDeterministicRunDigest('cyber-canyon-drift', 12345, 48201, 62400, 14);

      expect(honest).toBe(repeated);
      expect(honest).not.toBe(cheated);
      expect(honest.startsWith('v1_')).toBe(true);
    });
  });

  describe('3. Cloudflare OpenNext & Zero-Bloat Shell Invariants', () => {
    it('contains valid open-next.config.ts, wrangler.jsonc with nodejs_compat, and OffscreenCanvas worker', () => {
      const webRoot = path.resolve(__dirname, '../..');
      expect(fs.existsSync(path.join(webRoot, 'open-next.config.ts'))).toBe(true);
      expect(fs.existsSync(path.join(webRoot, 'public/workers/spielcade-wasm-worker.js'))).toBe(true);

      const wrangler = fs.readFileSync(path.join(webRoot, 'wrangler.jsonc'), 'utf8');
      expect(wrangler).toContain('nodejs_compat');
      expect(wrangler).toContain('.open-next/worker.js');
    });

    it('confirms heavy Three.js shell dependencies are removed from apps/web/package.json', () => {
      const pkg = JSON.parse(
        fs.readFileSync(path.resolve(__dirname, '../../package.json'), 'utf8')
      );
      expect(pkg.dependencies.three).toBeUndefined();
      expect(pkg.dependencies['@react-three/fiber']).toBeUndefined();
      expect(pkg.dependencies['@react-three/drei']).toBeUndefined();
      expect(pkg.dependencies.next).toMatch(/^15\./);
      expect(pkg.dependencies['@opennextjs/cloudflare']).toBeDefined();
    });
  });
});
