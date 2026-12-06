/**
 * Spielcade 3.0 — OffscreenCanvas Dedicated Web Worker Runtime (`SpielcadeAbiV1` + OPFS Cache)
 *
 * Executes game simulation, OPFS-cached R2 asset streaming, and WebGPU/WebGL2 rendering completely
 * off the React/Next.js main thread — achieving zero JS main-thread blocking and <400ms repeat boots
 * without requiring global COOP/COEP headers that would break AdSense or OAuth.
 */

import { createOpfsAssetCache } from './opfs-cache.js';

let canvas = null;
let manifest = null;
let width = 1280;
let height = 720;
let dpr = 1;
let running = false;
let paused = false;
let rafId = null;
let runSeed = 1;
let runStartMs = 0;
let score = 0;
let checkpoints = 0;
let activeModule = null;
let pressedKeys = new Set();
let frameCount = 0;
let lastFpsSample = 0;
let measuredFps = 60;
let measuredFrameMs = 16.6;

function computeDigest(slug, seed, sc, durMs, cp) {
  const input = `${slug}|${seed}|${Math.floor(sc)}|${Math.floor(durMs)}|${Math.floor(cp)}`;
  let h1 = 0xdeadbeef ^ input.length;
  let h2 = 0x41c6ce57 ^ input.length;
  for (let i = 0; i < input.length; i++) {
    const ch = input.charCodeAt(i);
    h1 = Math.imul(h1 ^ ch, 2654435761);
    h2 = Math.imul(h2 ^ ch, 1597334677);
  }
  h1 = Math.imul(h1 ^ (h1 >>> 16), 2246822507) ^ Math.imul(h2 ^ (h2 >>> 13), 3266489909);
  h2 = Math.imul(h2 ^ (h2 >>> 16), 2246822507) ^ Math.imul(h1 ^ (h1 >>> 13), 3266489909);
  return `v1_${(h2 >>> 0).toString(16).padStart(8, '0')}${(h1 >>> 0).toString(16).padStart(8, '0')}`;
}

async function detectBackend() {
  if (typeof navigator !== 'undefined' && 'gpu' in navigator && manifest?.runtime?.supportsWebGpu) {
    try {
      const adapter = await navigator.gpu.requestAdapter({ powerPreference: 'high-performance' });
      if (adapter) return 'webgpu';
    } catch {
      // Fall through to WebGL2
    }
  }
  return 'webgl2';
}

function startMockLoop(backend) {
  const ctx = canvas ? canvas.getContext('2d') : null;
  const accent = manifest?.theme?.accent || '#00E5FF';
  let lastTs = performance.now();
  lastFpsSample = lastTs;
  let carX = 0;
  let speed = 160;
  let roadOffset = 0;
  let lastTelemetryEmit = 0;

  const step = (now) => {
    if (!running) return;
    rafId = self.requestAnimationFrame(step);

    const dt = Math.min(0.05, Math.max(0.001, (now - lastTs) / 1000));
    lastTs = now;
    frameCount++;

    if (now - lastFpsSample >= 500) {
      measuredFps = Math.round((frameCount * 1000) / (now - lastFpsSample));
      measuredFrameMs = Number((1000 / Math.max(1, measuredFps)).toFixed(1));
      frameCount = 0;
      lastFpsSample = now;
    }

    if (!paused) {
      const steer =
        (pressedKeys.has('ArrowRight') || pressedKeys.has('KeyD') ? 1 : 0) -
        (pressedKeys.has('ArrowLeft') || pressedKeys.has('KeyA') ? 1 : 0);
      const boost = pressedKeys.has('Space') || pressedKeys.has('ShiftLeft') ? 1.45 : 1.0;

      carX = Math.max(-0.85, Math.min(0.85, carX + steer * dt * 1.6));
      speed = Math.min(340, speed + (boost > 1 ? 85 : 18) * dt);
      roadOffset += speed * dt * 0.4;

      const driftMult = Math.abs(steer) > 0 ? 2.4 : 1.0;
      score += speed * dt * 0.35 * driftMult;
      checkpoints = Math.floor(roadOffset / 120);

      if (ctx && canvas) {
        const w = canvas.width;
        const h = canvas.height;
        ctx.fillStyle = '#06070B';
        ctx.fillRect(0, 0, w, h);

        // Horizon glow
        const grad = ctx.createLinearGradient(0, 0, 0, h);
        grad.addColorStop(0, '#090B14');
        grad.addColorStop(0.45, '#13172B');
        grad.addColorStop(1, '#06070B');
        ctx.fillStyle = grad;
        ctx.fillRect(0, 0, w, h);

        // Perspective wet-asphalt grid
        const horizonY = h * 0.44;
        ctx.strokeStyle = `${accent}44`;
        ctx.lineWidth = Math.max(1, dpr);
        for (let i = -8; i <= 8; i++) {
          ctx.beginPath();
          ctx.moveTo(w * 0.5 + i * (w * 0.025), horizonY);
          ctx.lineTo(w * 0.5 + i * (w * 0.19), h);
          ctx.stroke();
        }
        for (let z = 0; z < 14; z++) {
          const p = ((z * 60 + roadOffset) % 840) / 840;
          const y = horizonY + Math.pow(p, 2.2) * (h - horizonY);
          ctx.beginPath();
          ctx.moveTo(0, y);
          ctx.lineTo(w, y);
          ctx.stroke();
        }

        // Player kinetic vector craft
        const px = w * 0.5 + carX * (w * 0.32);
        const py = h * 0.78;
        ctx.save();
        ctx.translate(px, py);
        ctx.rotate(steer * 0.14);
        ctx.shadowColor = accent;
        ctx.shadowBlur = 24 * dpr;
        ctx.fillStyle = accent;
        ctx.beginPath();
        ctx.moveTo(0, -24 * dpr);
        ctx.lineTo(28 * dpr, 18 * dpr);
        ctx.lineTo(0, 10 * dpr);
        ctx.lineTo(-28 * dpr, 18 * dpr);
        ctx.closePath();
        ctx.fill();
        ctx.restore();
      }
    }

    if (now - lastTelemetryEmit >= 120) {
      lastTelemetryEmit = now;
      self.postMessage({
        type: 'TELEMETRY',
        frame: {
          fps: measuredFps,
          frameTimeMs: measuredFrameMs,
          score: Math.floor(score),
          speedKmh: Math.round(speed),
          driftMultiplier: pressedKeys.has('KeyA') || pressedKeys.has('KeyD') ? 2.4 : 1.0,
          backend,
          state: paused ? 'paused' : 'playing',
        },
      });
    }
  };

  rafId = self.requestAnimationFrame(step);
}

/**
 * Streams a game's optional PBR WebP texture pack (`assets/pbr-manifest.json`) off the main thread
 * through the versioned OPFS disk cache, decodes natively via `createImageBitmap`, and uploads raw
 * RGBA8 texels to Rust `wgpu` for hardware GPU mipmap generation.
 */
async function streamPbrAssetPack(activeBase, glue, opfsCache) {
  if (typeof glue.spielcade_upload_texture !== 'function') return;
  if (typeof createImageBitmap !== 'function' || typeof OffscreenCanvas !== 'function') return;

  const manifestUrl = `${activeBase}/assets/pbr-manifest.json`;
  let pack;
  try {
    const res = await opfsCache.fetchJson('assets/pbr-manifest.json', manifestUrl);
    pack = res.data;
  } catch {
    return;
  }
  if (!pack || !Array.isArray(pack.materials) || pack.materials.length === 0) return;

  const jobs = [];
  for (const mat of pack.materials) {
    if (!mat?.name || !mat?.maps) continue;
    for (const slot of ['albedo', 'normal', 'orm', 'emissive']) {
      const file = mat.maps[slot];
      if (file) {
        jobs.push({
          matName: mat.name,
          slot,
          cacheKey: `assets/${file}`,
          url: `${activeBase}/assets/${file}`,
        });
      }
    }
  }
  if (jobs.length === 0) return;

  const scratch = new OffscreenCanvas(1, 1);
  const ctx = scratch.getContext('2d', { willReadFrequently: true });
  if (!ctx) return;

  let completed = 0;
  const decodeAndUpload = async (job) => {
    const { blob } = await opfsCache.fetchBlob(job.cacheKey, job.url, 'image/webp');
    const bmp = await createImageBitmap(blob, {
      colorSpaceConversion: 'none',
      premultiplyAlpha: 'none',
    });
    const w = bmp.width;
    const h = bmp.height;
    if (scratch.width !== w || scratch.height !== h) {
      scratch.width = w;
      scratch.height = h;
    }
    ctx.clearRect(0, 0, w, h);
    ctx.drawImage(bmp, 0, 0);
    bmp.close();
    const imgData = ctx.getImageData(0, 0, w, h);
    glue.spielcade_upload_texture(job.matName, job.slot, w, h, new Uint8Array(imgData.data.buffer));

    completed++;
    const pct = 82 + Math.round((completed / jobs.length) * 16);
    self.postMessage({ type: 'BOOT_PROGRESS', phase: 'streaming', percent: Math.min(98, pct) });
  };

  // Parallel fetch with fast safety timeout so flaky connections never stall launch
  const timeout = new Promise((resolve) => setTimeout(resolve, 4500));
  await Promise.race([Promise.allSettled(jobs.map(decodeAndUpload)), timeout]);
}

/**
 * Streams a game's optional binary glTF 2.0 scene pack (`assets/scene-manifest.json` + `.glb` bundles)
 * through the versioned OPFS disk cache into Rust `spielcade_load_glb` — zero main-thread stutter.
 */
async function streamGlbScenePack(activeBase, glue, opfsCache) {
  if (typeof glue.spielcade_load_glb !== 'function') return;

  const manifestUrl = `${activeBase}/assets/scene-manifest.json`;
  let pack;
  try {
    const res = await opfsCache.fetchJson('assets/scene-manifest.json', manifestUrl);
    pack = res.data;
  } catch {
    return;
  }
  if (!pack || !Array.isArray(pack.scenes) || pack.scenes.length === 0) return;

  const loadOne = async (scene) => {
    if (!scene?.name || !scene?.file) return;
    const { bytes } = await opfsCache.fetchBytes(
      `assets/${scene.file}`,
      `${activeBase}/assets/${scene.file}`
    );
    glue.spielcade_load_glb(scene.name, bytes);
  };

  const timeout = new Promise((resolve) => setTimeout(resolve, 4500));
  await Promise.race([Promise.allSettled(pack.scenes.map(loadOne)), timeout]);
}

async function bootPluginEngine() {
  const t0 = performance.now();
  self.postMessage({ type: 'BOOT_PROGRESS', phase: 'fetching', percent: 15 });

  const backend = await detectBackend();

  if (manifest?.runtime?.mockRenderer) {
    self.postMessage({ type: 'BOOT_PROGRESS', phase: 'compiling', percent: 65 });
    self.postMessage({ type: 'BOOT_PROGRESS', phase: 'ready', percent: 100 });
    const bootTimeMs = Math.round(performance.now() - t0);
    self.postMessage({
      type: 'READY',
      backend: canvas ? 'canvas2d-mock' : backend,
      bootTimeMs,
      wasmBytes: 0,
    });
    running = true;
    runStartMs = performance.now();
    startMockLoop(canvas ? 'canvas2d-mock' : backend);
    return;
  }

  try {
    const base = manifest.runtime.assetCdnBase.replace(/\/+$/, '');
    const version = manifest.runtime.wasmVersion;
    // Smart dual-backend streaming: load tiny WebGPU-only WASM on WebGPU browsers,
    // or fallback bundle if WebGPU adapter is unavailable.
    const useFallbackBundle =
      backend === 'webgl2' && manifest.runtime.supportsWebGl2Fallback && manifest.runtime.webgl2JsGlue;
    const jsFile = useFallbackBundle
      ? manifest.runtime.webgl2JsGlue
      : manifest.runtime.jsGlueEntrypoint;
    const wasmFile = useFallbackBundle
      ? manifest.runtime.webgl2WasmEntrypoint
      : manifest.runtime.wasmEntrypoint;

    const jsUrl = `${base}/v${version}/${jsFile}`;
    const wasmUrl = `${base}/v${version}/${wasmFile}`;
    const isLocalDev =
      typeof self !== 'undefined' &&
      self.location &&
      (self.location.hostname === 'localhost' || self.location.hostname === '127.0.0.1');

    self.postMessage({ type: 'BOOT_PROGRESS', phase: 'compiling', percent: 45 });

    const opfsCache = createOpfsAssetCache({ slug: manifest.slug, version });
    // Prune older cached versions of this game asynchronously without blocking boot
    void opfsCache.pruneStaleVersions();

    // Dynamic ESM import of compiled Rust (wasm-bindgen) or C++ (Emscripten) module glue.
    // On localhost dev, falls back to `/wasm-local/<slug>/v<version>` if R2 isn't published yet.
    let glue;
    let wasmBytesBuf;
    let activeBase = `${base}/v${version}`;
    try {
      glue = await import(/* webpackIgnore: true */ jsUrl);
      const wasmRes = await opfsCache.fetchBytes(wasmFile, wasmUrl);
      wasmBytesBuf = wasmRes.bytes;
    } catch (primaryErr) {
      if (!isLocalDev) {
        throw new Error(
          `Failed to stream WASM runtime (${wasmUrl}): ${
            primaryErr instanceof Error ? primaryErr.message : String(primaryErr)
          }`
        );
      }
      const localBase = `/wasm-local/${manifest.slug}/v${version}`;
      activeBase = localBase;
      glue = await import(/* webpackIgnore: true */ `${localBase}/${jsFile}`);
      const wasmRes = await opfsCache.fetchBytes(wasmFile, `${localBase}/${wasmFile}`, {});
      wasmBytesBuf = wasmRes.bytes;
    }

    const wasmBytes = wasmBytesBuf.byteLength;
    self.postMessage({ type: 'BOOT_PROGRESS', phase: 'streaming', percent: 80 });

    const wasmInstance = await glue.default({ module_or_path: wasmBytesBuf });
    activeModule = glue;

    const onEngineEvent = (eventType, payload) => {
      if (eventType === 'TELEMETRY') {
        self.postMessage({ type: 'TELEMETRY', frame: payload });
      } else if (eventType === 'RUN_COMPLETE') {
        self.postMessage({ type: 'RUN_COMPLETE', payload });
      } else if (eventType === 'ACHIEVEMENT_UNLOCK') {
        self.postMessage({ type: 'ACHIEVEMENT_UNLOCK', ...payload });
      } else if (eventType === 'SAVE_REQUEST' && payload?.slotKey && payload?.payload) {
        self.postMessage({
          type: 'SAVE_REQUEST',
          slotKey: payload.slotKey,
          payload: payload.payload,
        });
      }
    };

    let activeBackend = backend;
    if (typeof glue.spielcade_init === 'function') {
      const negotiated = await glue.spielcade_init(
        canvas,
        {
          slug: manifest.slug,
          width,
          height,
          dpr,
          runSeed,
          backend,
          assetBase: activeBase,
        },
        onEngineEvent
      );
      if (typeof negotiated === 'string' && negotiated.length > 0) {
        activeBackend = negotiated;
      }
    }

    // Stream high-craft PBR textures & binary glTF 2.0 (.glb) scene packs in parallel through OPFS cache
    await Promise.all([
      streamPbrAssetPack(activeBase, glue, opfsCache),
      streamGlbScenePack(activeBase, glue, opfsCache),
    ]);

    const cacheStats = opfsCache.getStats();
    self.postMessage({ type: 'BOOT_PROGRESS', phase: 'ready', percent: 100 });
    self.postMessage({
      type: 'READY',
      backend: activeBackend,
      bootTimeMs: Math.round(performance.now() - t0),
      wasmBytes,
      opfsHits: cacheStats.hits,
      opfsMisses: cacheStats.misses,
    });
    running = true;
    runStartMs = performance.now();
    void wasmInstance;
  } catch (err) {
    self.postMessage({
      type: 'ERROR',
      code: 'WASM_BOOT_FAILED',
      message: err instanceof Error ? err.message : 'Unable to boot WASM runtime',
      recoverable: true,
    });
  }
}

function finishCurrentRun() {
  const durationMs = Math.max(500, Math.round(performance.now() - runStartMs));
  const finalScore = Math.floor(score);
  const telemetryHash = computeDigest(
    manifest?.slug || 'unknown',
    runSeed,
    finalScore,
    durationMs,
    checkpoints
  );
  self.postMessage({
    type: 'RUN_COMPLETE',
    payload: {
      score: finalScore,
      durationMs,
      telemetryHash,
      checkpoints,
    },
  });
}

self.onmessage = async (event) => {
  const msg = event.data;
  if (!msg || !msg.type) return;

  switch (msg.type) {
    case 'INIT':
      canvas = msg.canvas || null;
      manifest = msg.manifest;
      width = msg.width || 1280;
      height = msg.height || 720;
      dpr = msg.dpr || 1;
      runSeed = msg.runSeed || 1;
      if (canvas) {
        canvas.width = Math.round(width * dpr);
        canvas.height = Math.round(height * dpr);
      }
      await bootPluginEngine();
      break;

    case 'RESIZE':
      width = msg.width;
      height = msg.height;
      dpr = msg.dpr || 1;
      if (canvas) {
        canvas.width = Math.round(width * dpr);
        canvas.height = Math.round(height * dpr);
      }
      if (activeModule?.spielcade_resize) {
        activeModule.spielcade_resize(width, height, dpr);
      }
      break;

    case 'PAUSE':
      paused = true;
      if (activeModule?.spielcade_pause) activeModule.spielcade_pause();
      break;

    case 'RESUME':
      paused = false;
      if (activeModule?.spielcade_resume) activeModule.spielcade_resume();
      break;

    case 'RESTART':
      score = 0;
      checkpoints = 0;
      paused = false;
      runSeed = msg.runSeed || runSeed + 1;
      runStartMs = performance.now();
      if (activeModule?.spielcade_restart) activeModule.spielcade_restart(runSeed);
      break;

    case 'INPUT_KEY':
      if (msg.pressed) pressedKeys.add(msg.code);
      else pressedKeys.delete(msg.code);
      // In mock harness, pressing Enter completes and verifies a run
      if (manifest?.runtime?.mockRenderer && msg.pressed && msg.code === 'Enter') {
        finishCurrentRun();
      }
      if (activeModule?.spielcade_input_key) {
        activeModule.spielcade_input_key(msg.code, msg.pressed);
      }
      break;

    case 'INPUT_POINTER':
      if (activeModule?.spielcade_input_pointer) {
        activeModule.spielcade_input_pointer(msg.dx, msg.dy, msg.buttons);
      }
      break;

    case 'INPUT_GAMEPAD':
      if (activeModule?.spielcade_input_gamepad) {
        activeModule.spielcade_input_gamepad(msg.axes, msg.buttons);
      }
      break;

    case 'SET_AUDIO':
      if (activeModule?.spielcade_set_audio) {
        activeModule.spielcade_set_audio(msg.muted, msg.volume);
      }
      break;

    case 'LOAD_SAVE_RESPONSE':
      if (msg.payload && activeModule?.spielcade_load_save) {
        activeModule.spielcade_load_save(msg.slotKey, msg.payload);
      }
      break;

    case 'DESTROY':
      running = false;
      if (rafId !== null) self.cancelAnimationFrame(rafId);
      if (activeModule?.spielcade_destroy) activeModule.spielcade_destroy();
      self.close();
      break;
  }
};
