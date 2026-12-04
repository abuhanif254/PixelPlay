import type {
  GamePluginManifest,
  HostToWorkerMessage,
  RunCompletionPayload,
  TelemetryFrame,
  WorkerToHostMessage,
} from '@spielcade/wasm-abi';

export interface HostBridgeCallbacks {
  onBootProgress?: (phase: string, percent: number) => void;
  onReady?: (info: { backend: string; bootTimeMs: number; wasmBytes: number }) => void;
  onTelemetry?: (frame: TelemetryFrame) => void;
  onRunComplete?: (payload: RunCompletionPayload, verification: VerifiedSubmissionResult | null) => void;
  onAchievement?: (key: string, label?: string) => void;
  onError?: (code: string, message: string, recoverable: boolean) => void;
  onSaveStatus?: (status: 'idle' | 'saving' | 'saved' | 'error') => void;
}

export interface VerifiedSubmissionResult {
  success: boolean;
  verified?: boolean;
  score?: number;
  isPersonalBest?: boolean;
  addedXp?: number;
  level?: number;
  error?: string;
}

/**
 * Typed Host Bridge connecting React `<WasmGameHost />` to the dedicated
 * OffscreenCanvas WASM Web Worker, HMAC anti-cheat session APIs, and Cloud Saves.
 */
export class SpielcadeHostBridge {
  private worker: Worker | null = null;
  private manifest: GamePluginManifest;
  private callbacks: HostBridgeCallbacks;
  private sessionToken: string | null = null;
  private runSeed = 1;
  private destroyed = false;

  constructor(manifest: GamePluginManifest, callbacks: HostBridgeCallbacks) {
    this.manifest = manifest;
    this.callbacks = callbacks;
  }

  public async startSession(): Promise<{ ranked: boolean; runSeed: number; sessionToken: string | null }> {
    try {
      const res = await fetch('/api/sessions/start', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ slug: this.manifest.slug }),
      });
      if (res.ok) {
        const data = await res.json();
        this.runSeed = Number(data.runSeed) || Math.floor(Math.random() * 2_147_483_646) + 1;
        this.sessionToken = data.sessionToken || null;
        return { ranked: Boolean(data.ranked), runSeed: this.runSeed, sessionToken: this.sessionToken };
      }
    } catch {
      // Offline / guest fallback
    }
    this.runSeed = Math.floor(Math.random() * 2_147_483_646) + 1;
    this.sessionToken = null;
    return { ranked: false, runSeed: this.runSeed, sessionToken: null };
  }

  public async mount(canvas: HTMLCanvasElement): Promise<void> {
    if (this.destroyed) return;

    await this.startSession();

    const rect = canvas.getBoundingClientRect();
    const width = Math.max(320, Math.round(rect.width || 1280));
    const height = Math.max(180, Math.round(rect.height || 720));
    const dpr = Math.min(2, typeof window !== 'undefined' ? window.devicePixelRatio || 1 : 1);

    this.worker = new Worker('/workers/spielcade-wasm-worker.js', { type: 'module' });
    this.worker.onmessage = (event: MessageEvent<WorkerToHostMessage>) => {
      void this.handleWorkerMessage(event.data);
    };
    this.worker.onerror = (err) => {
      this.callbacks.onError?.('WORKER_CRASH', err.message || 'WASM Worker terminated unexpectedly', true);
    };

    const supportsOffscreen = typeof canvas.transferControlToOffscreen === 'function';
    if (supportsOffscreen) {
      const offscreen = canvas.transferControlToOffscreen();
      const initMsg: HostToWorkerMessage = {
        type: 'INIT',
        canvas: offscreen,
        manifest: this.manifest,
        width,
        height,
        dpr,
        sessionToken: this.sessionToken || undefined,
        runSeed: this.runSeed,
      };
      this.worker.postMessage(initMsg, [offscreen]);
    } else {
      const initMsg: HostToWorkerMessage = {
        type: 'INIT',
        manifest: this.manifest,
        width,
        height,
        dpr,
        sessionToken: this.sessionToken || undefined,
        runSeed: this.runSeed,
      };
      this.worker.postMessage(initMsg);
    }
  }

  private async handleWorkerMessage(msg: WorkerToHostMessage) {
    if (this.destroyed || !msg) return;

    switch (msg.type) {
      case 'BOOT_PROGRESS':
        this.callbacks.onBootProgress?.(msg.phase, msg.percent);
        break;

      case 'READY':
        this.callbacks.onReady?.({
          backend: msg.backend,
          bootTimeMs: msg.bootTimeMs,
          wasmBytes: msg.wasmBytes,
        });
        void this.hydrateCloudSave('pb_ghost_v1');
        break;

      case 'TELEMETRY':
        this.callbacks.onTelemetry?.(msg.frame);
        break;

      case 'ACHIEVEMENT_UNLOCK':
        this.callbacks.onAchievement?.(msg.key, msg.label);
        break;

      case 'SAVE_REQUEST':
        await this.persistCloudSave(msg.slotKey, msg.payload);
        break;

      case 'RUN_COMPLETE': {
        const verification = await this.submitVerifiedRun(msg.payload);
        this.callbacks.onRunComplete?.(msg.payload, verification);
        break;
      }

      case 'ERROR':
        this.callbacks.onError?.(msg.code, msg.message, msg.recoverable);
        break;
    }
  }

  private async submitVerifiedRun(payload: RunCompletionPayload): Promise<VerifiedSubmissionResult | null> {
    if (!this.sessionToken) {
      return { success: false, verified: false, score: payload.score, error: 'Sign in for verified global ranking' };
    }

    try {
      const res = await fetch('/api/sessions/submit', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          sessionToken: this.sessionToken,
          slug: this.manifest.slug,
          score: payload.score,
          durationMs: payload.durationMs,
          checkpoints: payload.checkpoints,
          telemetryHash: payload.telemetryHash,
          metadata: payload.metadata,
        }),
      });
      const json = await res.json();
      if (!res.ok) {
        return { success: false, verified: false, error: json.error || 'Verification failed' };
      }
      return json as VerifiedSubmissionResult;
    } catch {
      return { success: false, verified: false, error: 'Network error submitting run' };
    }
  }

  private async hydrateCloudSave(slotKey: string) {
    try {
      const res = await fetch(
        `/api/saves/${encodeURIComponent(this.manifest.slug)}?slot=${encodeURIComponent(slotKey)}`
      );
      if (!res.ok) return;
      const json = await res.json();
      const rawPayload = json?.save?.payload;
      if (rawPayload) {
        const serialized = typeof rawPayload === 'string' ? rawPayload : JSON.stringify(rawPayload);
        this.send({ type: 'LOAD_SAVE_RESPONSE', slotKey, payload: serialized });
      }
    } catch {
      // Guest or no existing cloud save — fall back to built-in Studio Par Ghost
    }
  }

  private async persistCloudSave(slotKey: string, serialized: string) {
    this.callbacks.onSaveStatus?.('saving');
    try {
      const payload = JSON.parse(serialized);
      const res = await fetch(`/api/saves/${encodeURIComponent(this.manifest.slug)}`, {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ slotKey, payload }),
      });
      this.callbacks.onSaveStatus?.(res.ok ? 'saved' : 'error');
    } catch {
      this.callbacks.onSaveStatus?.('error');
    }
  }

  public send(msg: HostToWorkerMessage) {
    if (!this.destroyed && this.worker) {
      this.worker.postMessage(msg);
    }
  }

  public async restart() {
    const session = await this.startSession();
    this.send({
      type: 'RESTART',
      sessionToken: session.sessionToken || undefined,
      runSeed: session.runSeed,
    });
  }

  public destroy() {
    this.destroyed = true;
    if (this.worker) {
      try {
        this.worker.postMessage({ type: 'DESTROY' } satisfies HostToWorkerMessage);
      } catch {}
      this.worker.terminate();
      this.worker = null;
    }
  }
}
