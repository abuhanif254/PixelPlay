import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
// Import the exact production worker OPFS cache module directly
import { createOpfsAssetCache, sanitizeCacheKey } from '../../public/workers/opfs-cache.js';

/** Minimal in-memory mock of the Browser Origin Private File System (`FileSystemDirectoryHandle`). */
class MockFileHandle {
  public readonly kind = 'file';
  private data: Uint8Array = new Uint8Array(0);
  constructor(public readonly name: string, private readonly useSyncAccess = false) {}

  async getFile() {
    const copy = this.data;
    return {
      arrayBuffer: async () => copy.buffer.slice(copy.byteOffset, copy.byteOffset + copy.byteLength),
    };
  }

  get createWritable() {
    if (this.useSyncAccess) return undefined;
    return async () => ({
      write: async (bytes: Uint8Array) => {
        this.data = new Uint8Array(bytes);
      },
      close: async () => {},
      abort: async () => {},
    });
  }

  async createSyncAccessHandle() {
    return {
      truncate: () => {
        this.data = new Uint8Array(0);
      },
      write: (bytes: Uint8Array) => {
        this.data = new Uint8Array(bytes);
      },
      flush: () => {},
      close: () => {},
    };
  }
}

class MockDirHandle {
  public readonly kind = 'directory';
  public readonly dirs = new Map<string, MockDirHandle>();
  public readonly files = new Map<string, MockFileHandle>();

  constructor(public readonly name: string, private readonly useSyncAccess = false) {}

  async getDirectoryHandle(name: string, opts?: { create?: boolean }) {
    const existing = this.dirs.get(name);
    if (existing) return existing;
    if (!opts?.create) throw new Error(`NotFoundError: ${name}`);
    const next = new MockDirHandle(name, this.useSyncAccess);
    this.dirs.set(name, next);
    return next;
  }

  async getFileHandle(name: string, opts?: { create?: boolean }) {
    const existing = this.files.get(name);
    if (existing) return existing;
    if (!opts?.create) throw new Error(`NotFoundError: ${name}`);
    const next = new MockFileHandle(name, this.useSyncAccess);
    this.files.set(name, next);
    return next;
  }

  async removeEntry(name: string) {
    this.dirs.delete(name);
    this.files.delete(name);
  }

  async *entries() {
    for (const [k, v] of Array.from(this.dirs.entries())) yield [k, v];
    for (const [k, v] of Array.from(this.files.entries())) yield [k, v];
  }
}

describe('Spielcade Engine v3.0 Phase 0 Day 3 — Versioned OPFS Asset Disk Cache', () => {
  it('serves cold miss from network, caches to OPFS, and hits local disk with 0 fetches on repeat boot', async () => {
    const mockRoot = new MockDirHandle('root');
    const payload = new Uint8Array([0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00]); // WASM magic header
    const fetchMock = vi.fn(async () => ({
      ok: true,
      status: 200,
      arrayBuffer: async () => payload.buffer.slice(0),
    }));

    // Boot 1 (cold cache miss)
    const cache1 = createOpfsAssetCache({
      slug: 'dhaka-horizon',
      version: '0.1.0',
      getRootDir: async () => mockRoot,
      fetchFn: fetchMock,
    });
    const first = await cache1.fetchBytes('assets/dhaka_buildings.glb', 'https://cdn.spielcade.com/dhaka_buildings.glb');
    expect(first.source).toBe('network');
    expect(Array.from(first.bytes)).toEqual(Array.from(payload));
    expect(fetchMock).toHaveBeenCalledTimes(1);

    // Allow background OPFS write microtask to settle
    await new Promise((r) => setTimeout(r, 10));

    // Boot 2 (warm cache hit — zero network calls!)
    const cache2 = createOpfsAssetCache({
      slug: 'dhaka-horizon',
      version: '0.1.0',
      getRootDir: async () => mockRoot,
      fetchFn: fetchMock,
    });
    const second = await cache2.fetchBytes('assets/dhaka_buildings.glb', 'https://cdn.spielcade.com/dhaka_buildings.glb');
    expect(second.source).toBe('opfs');
    expect(Array.from(second.bytes)).toEqual(Array.from(payload));
    expect(fetchMock).toHaveBeenCalledTimes(1); // Still only 1 network call total!
    expect(cache2.getStats().hits).toBe(1);
  });

  it('supports Safari Worker createSyncAccessHandle fallback and JSON manifest caching', async () => {
    const safariRoot = new MockDirHandle('root', true);
    const manifestJson = JSON.stringify({ schemaVersion: 1, scenes: [{ name: 'dhaka', file: 'dhaka.glb' }] });
    const fetchMock = vi.fn(async () => ({
      ok: true,
      status: 200,
      arrayBuffer: async () => new TextEncoder().encode(manifestJson).buffer,
    }));

    const cache = createOpfsAssetCache({
      slug: 'dhaka-horizon',
      version: '0.2.0',
      getRootDir: async () => safariRoot,
      fetchFn: fetchMock,
    });
    const miss = await cache.fetchJson('assets/scene-manifest.json', 'https://cdn.spielcade.com/scene-manifest.json');
    expect(miss.source).toBe('network');
    expect(miss.data.scenes[0].name).toBe('dhaka');
    await new Promise((r) => setTimeout(r, 10));

    const hit = await cache.fetchJson('assets/scene-manifest.json', 'https://cdn.spielcade.com/scene-manifest.json');
    expect(hit.source).toBe('opfs');
    expect(hit.data.scenes[0].file).toBe('dhaka.glb');
    expect(fetchMock).toHaveBeenCalledTimes(1);
  });

  it('automatically prunes stale version directories while preserving the active release', async () => {
    const mockRoot = new MockDirHandle('root');
    const cacheRoot = await mockRoot.getDirectoryHandle('spielcade-cache', { create: true });
    const slugDir = await cacheRoot.getDirectoryHandle('cyber-canyon-drift', { create: true });
    await slugDir.getDirectoryHandle('v1.1.0', { create: true });
    await slugDir.getDirectoryHandle('v2.0.0', { create: true });
    await slugDir.getDirectoryHandle('v2.5.0', { create: true });

    const cache = createOpfsAssetCache({
      slug: 'cyber-canyon-drift',
      version: '2.5.0',
      getRootDir: async () => mockRoot,
    });
    const pruned = await cache.pruneStaleVersions();
    expect(pruned.sort()).toEqual(['v1.1.0', 'v2.0.0']);
    expect(slugDir.dirs.has('v2.5.0')).toBe(true);
    expect(slugDir.dirs.has('v1.1.0')).toBe(false);
    expect(slugDir.dirs.has('v2.0.0')).toBe(false);
  });

  it('gracefully falls back to network fetch when OPFS is blocked (e.g. Private/Incognito mode)', async () => {
    const payload = new Uint8Array([1, 2, 3, 4]);
    const fetchMock = vi.fn(async () => ({
      ok: true,
      status: 200,
      arrayBuffer: async () => payload.buffer.slice(0),
    }));

    const cache = createOpfsAssetCache({
      slug: 'dhaka-horizon',
      version: '0.1.0',
      getRootDir: async () => {
        throw new Error('SecurityError: OPFS disabled in private browsing');
      },
      fetchFn: fetchMock,
    });
    const res = await cache.fetchBytes('game.wasm', 'https://cdn.spielcade.com/game.wasm');
    expect(res.source).toBe('network');
    expect(Array.from(res.bytes)).toEqual([1, 2, 3, 4]);
    expect(sanitizeCacheKey('/assets/nested/file.glb')).toBe('assets__nested__file.glb');
  });

  it('wires createOpfsAssetCache and pruneStaleVersions inside spielcade-wasm-worker.js', () => {
    const workerSrc = fs.readFileSync(
      path.join(process.cwd(), 'public', 'workers', 'spielcade-wasm-worker.js'),
      'utf8'
    );
    expect(workerSrc).toContain("import { createOpfsAssetCache } from './opfs-cache.js'");
    expect(workerSrc).toContain('opfsCache.pruneStaleVersions()');
    expect(workerSrc).toContain('opfsCache.fetchBytes');
    expect(workerSrc).toContain('opfsCache.fetchJson');
    expect(workerSrc).toContain('opfsCache.fetchBlob');
  });
});
