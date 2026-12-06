import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { getAllBlogPosts, getBlogPost } from '@/lib/blogData';
import { GET as getSitemap } from '@/app/sitemap.xml/route';

const repoRoot = path.resolve(process.cwd(), '..', '..');

describe('Spielcade Engine v2.0 Milestone 6 — Cyber-Canyon Drift v1.0.0 Production Launch & Engine v2.0 Freeze', () => {
  it('freezes Spielcade Engine v2.0 workspace crates at version 2.0.0 with API freeze contract', () => {
    const cargoToml = fs.readFileSync(path.join(repoRoot, 'engines', 'Cargo.toml'), 'utf8');
    expect(cargoToml).toContain('version = "2.0.0"');
    expect(cargoToml).toContain('"spielcade-abi"');
    expect(cargoToml).toContain('"spielcade-physics"');
    expect(cargoToml).toContain('"spielcade-scene"');
    expect(cargoToml).toContain('"spielcade-engine"');

    const freezeDoc = fs.readFileSync(path.join(repoRoot, 'engines', 'ENGINE_V2_FREEZE.md'), 'utf8');
    expect(freezeDoc).toContain('Spielcade Engine v2.0');
    expect(freezeDoc).toContain('Cyber-Canyon Drift v1.0.0');
    expect(freezeDoc).toContain('Drop-In Blender');
  });

  it('promotes Cyber-Canyon Drift manifest to v1.0.0 linked to Studio Devlog #5', () => {
    const manifest = JSON.parse(
      fs.readFileSync(path.join(repoRoot, 'games', 'cyber-canyon-drift', 'manifest.json'), 'utf8')
    );
    expect(manifest.status).toBe('active');
    expect(manifest.runtime.wasmVersion).toMatch(/^[1-9]\.\d+\.\d+$/);
    expect(manifest.editorial.devlogSlug).toBe('spielcade-engine-v2-rapier3d-csm-gltf-v1-launch');
    expect(manifest.editorial.changelog.some((c: { version: string }) => c.version === '1.0.0')).toBe(true);

    const mechanics = fs.readFileSync(
      path.join(repoRoot, 'games', 'cyber-canyon-drift', 'content', 'mechanics.md'),
      'utf8'
    );
    expect(mechanics).toContain('120 HZ RAPIER3D');
    expect(mechanics).toContain('cable-stayed suspension bridge');
  });

  it('publishes authoritative Studio Engineering Devlog #5 (600+ words) and indexes it in /sitemap.xml', async () => {
    const devlog = getBlogPost('spielcade-engine-v2-rapier3d-csm-gltf-v1-launch');
    expect(devlog).toBeDefined();
    const plain = (devlog?.content ?? '').replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ').trim();
    const wordCount = plain.split(' ').length;
    expect(wordCount).toBeGreaterThanOrEqual(600);
    expect(devlog?.coverImage).toBe('/games/cyber-canyon-drift/cover.webp');

    const allPosts = getAllBlogPosts();
    expect(allPosts.length).toBeGreaterThanOrEqual(5);
    expect(allPosts[0].slug).toBe('spielcade-engine-v2-rapier3d-csm-gltf-v1-launch');

    const res = await getSitemap();
    const xml = await res.text();
    expect(res.status).toBe(200);
    expect(xml).toContain('https://spielcade.com/blog/spielcade-engine-v2-rapier3d-csm-gltf-v1-launch');
  });
});
