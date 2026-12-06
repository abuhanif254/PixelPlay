'use client';

import React, { useCallback, useEffect, useRef, useState } from 'react';
import {
  Play,
  Pause,
  RotateCcw,
  Maximize2,
  Minimize2,
  Volume2,
  VolumeX,
  Activity,
  Camera,
  PanelRightClose,
  PanelRightOpen,
  ShieldCheck,
  Cpu,
  Gamepad2,
  Cloud,
  AlertTriangle,
} from 'lucide-react';
import type {
  GamePluginManifest,
  RunCompletionPayload,
  TelemetryFrame,
} from '@spielcade/wasm-abi';
import {
  SpielcadeHostBridge,
  type VerifiedSubmissionResult,
} from '@/lib/wasm/spielcade-host-bridge';
import { SpielcadeSynthAudio } from '@/lib/audio/spielcade-synth-audio';

function formatRunClock(ms?: number): string {
  if (typeof ms !== 'number' || !Number.isFinite(ms)) return '00:00.0';
  const totalSec = Math.max(0, ms / 1000);
  const mins = Math.floor(totalSec / 60);
  const secs = Math.floor(totalSec % 60);
  const tenths = Math.floor((totalSec * 10) % 10);
  return `${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}.${tenths}`;
}

function formatWorldClock(hours?: number): string {
  if (typeof hours !== 'number' || !Number.isFinite(hours)) return '16:30';
  const wrapped = ((hours % 24) + 24) % 24;
  const hh = Math.floor(wrapped);
  const mm = Math.floor((wrapped - hh) * 60);
  return `${String(hh).padStart(2, '0')}:${String(mm).padStart(2, '0')}`;
}

function safeLocaleInt(value: unknown, fallback = 0): string {
  const n = typeof value === 'number' && Number.isFinite(value) ? value : fallback;
  return Math.round(n).toLocaleString();
}

interface WasmGameHostProps {
  manifest: GamePluginManifest;
  isTheater: boolean;
  onToggleTheater: () => void;
  onTelemetry?: (frame: TelemetryFrame) => void;
  onRunVerified?: (payload: RunCompletionPayload, verification: VerifiedSubmissionResult | null) => void;
}

export default function WasmGameHost({
  manifest,
  isTheater,
  onToggleTheater,
  onTelemetry,
  onRunVerified,
}: WasmGameHostProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const bridgeRef = useRef<SpielcadeHostBridge | null>(null);
  const audioRef = useRef<SpielcadeSynthAudio | null>(null);
  const pointerOrbitRef = useRef<{ active: boolean; lastX: number; lastY: number }>({
    active: false,
    lastX: 0,
    lastY: 0,
  });

  const [phase, setPhase] = useState<'idle' | 'booting' | 'playing' | 'paused' | 'finished' | 'error'>('idle');
  const [bootStep, setBootStep] = useState<{ label: string; percent: number }>({
    label: 'Initializing',
    percent: 0,
  });
  const [backendInfo, setBackendInfo] = useState<{
    backend: string;
    bootTimeMs: number;
    wasmBytes: number;
  } | null>(null);
  const [telemetry, setTelemetry] = useState<TelemetryFrame | null>(null);
  const [showHud, setShowHud] = useState(true);
  const [isMuted, setIsMuted] = useState(false);
  const [isFullscreen, setIsFullscreen] = useState(false);
  const [saveStatus, setSaveStatus] = useState<'idle' | 'saving' | 'saved' | 'error'>('idle');
  const [lastRun, setLastRun] = useState<{
    payload: RunCompletionPayload;
    verification: VerifiedSubmissionResult | null;
  } | null>(null);
  const [errorState, setErrorState] = useState<string | null>(null);
  const [canvasKey, setCanvasKey] = useState(0);

  const cleanupBridge = useCallback(() => {
    if (bridgeRef.current) {
      bridgeRef.current.destroy();
      bridgeRef.current = null;
    }
    if (audioRef.current) {
      audioRef.current.destroy();
      audioRef.current = null;
    }
  }, []);

  const launchEngine = useCallback(async () => {
    cleanupBridge();
    const synth = new SpielcadeSynthAudio();
    synth.setMuted(isMuted);
    synth.start();
    audioRef.current = synth;

    setErrorState(null);
    setLastRun(null);
    setPhase('booting');
    setBootStep({ label: 'Allocating Worker & OffscreenCanvas', percent: 10 });

    // Wait a frame for fresh canvas element if remounting
    await new Promise((r) => requestAnimationFrame(r));
    const canvas = canvasRef.current;
    if (!canvas) {
      setErrorState('Canvas mount unavailable');
      setPhase('error');
      return;
    }

    const bridge = new SpielcadeHostBridge(manifest, {
      onBootProgress: (step, percent) => {
        const labels: Record<string, string> = {
          fetching: 'Streaming WASM & Shaders from Edge CDN',
          compiling: 'Compiling WebAssembly Module',
          streaming: 'Uploading GPU Buffers (KTX2 / Meshopt)',
          ready: 'Ready',
        };
        setBootStep({ label: labels[step] || step, percent });
      },
      onReady: (info) => {
        setBackendInfo(info);
        setPhase('playing');
        if (typeof window !== 'undefined') {
          window.dispatchEvent(
            new CustomEvent('spielcade:rum', {
              detail: {
                gameSlug: manifest.slug,
                backend: info.backend,
                wasmTtffMs: info.bootTimeMs,
                wasmBytes: info.wasmBytes,
              },
            })
          );
        }
      },
      onTelemetry: (frame) => {
        setTelemetry(frame);
        audioRef.current?.update(frame);
        onTelemetry?.(frame);
      },
      onRunComplete: (payload, verification) => {
        setLastRun({ payload, verification });
        setPhase('finished');
        onRunVerified?.(payload, verification);
      },
      onSaveStatus: setSaveStatus,
      onError: (_code, message) => {
        setErrorState(message);
        setPhase('error');
      },
    });

    bridgeRef.current = bridge;
    await bridge.mount(canvas);
  }, [cleanupBridge, isMuted, manifest, onRunVerified, onTelemetry]);

  const handleRestart = useCallback(async () => {
    if (phase === 'error' || !bridgeRef.current) {
      setCanvasKey((k) => k + 1);
      setTimeout(() => void launchEngine(), 30);
      return;
    }
    setLastRun(null);
    setPhase('playing');
    await bridgeRef.current.restart();
  }, [launchEngine, phase]);

  const togglePause = useCallback(() => {
    if (!bridgeRef.current) return;
    if (phase === 'playing') {
      bridgeRef.current.send({ type: 'PAUSE' });
      audioRef.current?.setPaused(true);
      setPhase('paused');
    } else if (phase === 'paused') {
      bridgeRef.current.send({ type: 'RESUME' });
      audioRef.current?.setPaused(false);
      setPhase('playing');
    }
  }, [phase]);

  const toggleMute = useCallback(() => {
    setIsMuted((prev) => {
      const next = !prev;
      audioRef.current?.setMuted(next);
      bridgeRef.current?.send({ type: 'SET_AUDIO', muted: next, volume: next ? 0 : 1 });
      return next;
    });
  }, []);

  const cycleCamera = useCallback(() => {
    if (!bridgeRef.current || phase !== 'playing') return;
    const now = performance.now();
    bridgeRef.current.send({ type: 'INPUT_KEY', code: 'KeyC', pressed: true, timestamp: now });
    bridgeRef.current.send({ type: 'INPUT_KEY', code: 'KeyC', pressed: false, timestamp: now + 16 });
  }, [phase]);

  const toggleFullscreen = useCallback(async () => {
    if (!containerRef.current) return;
    try {
      if (document.fullscreenElement) {
        await document.exitFullscreen();
      } else {
        await containerRef.current.requestFullscreen();
      }
    } catch {}
  }, []);

  // Resize observer -> keeps OffscreenCanvas pixel-crisp
  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const ro = new ResizeObserver((entries) => {
      const rect = entries[0]?.contentRect;
      if (!rect || !bridgeRef.current) return;
      bridgeRef.current.send({
        type: 'RESIZE',
        width: Math.max(320, Math.round(rect.width)),
        height: Math.max(180, Math.round(rect.height)),
        dpr: Math.min(2, window.devicePixelRatio || 1),
      });
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  // Fullscreen listener
  useEffect(() => {
    const onFs = () => setIsFullscreen(Boolean(document.fullscreenElement));
    document.addEventListener('fullscreenchange', onFs);
    return () => document.removeEventListener('fullscreenchange', onFs);
  }, []);

  // Zero-GC keyboard forwarding + global cockpit hotkeys
  useEffect(() => {
    if (phase !== 'playing' && phase !== 'paused' && phase !== 'finished') return;

    const onKeyDown = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement)?.tagName;
      if (tag === 'INPUT' || tag === 'TEXTAREA') return;

      const isOpenWorld = manifest.category === 'Open-World Sandbox';
      if (e.code === 'KeyF' && !e.repeat && (!isOpenWorld || e.shiftKey)) {
        e.preventDefault();
        void toggleFullscreen();
        return;
      }
      if (e.code === 'KeyT' && !e.repeat) {
        e.preventDefault();
        onToggleTheater();
        return;
      }
      if (e.code === 'KeyR' && !e.repeat) {
        e.preventDefault();
        void handleRestart();
        return;
      }
      if (e.code === 'Escape' && !e.repeat && (phase === 'playing' || phase === 'paused')) {
        e.preventDefault();
        togglePause();
        return;
      }

      if (phase === 'playing') {
        if (['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'Space', 'Tab'].includes(e.code)) {
          e.preventDefault();
        }
        bridgeRef.current?.send({
          type: 'INPUT_KEY',
          code: e.code,
          pressed: true,
          timestamp: performance.now(),
        });
      }
    };

    const onKeyUp = (e: KeyboardEvent) => {
      if (phase === 'playing') {
        bridgeRef.current?.send({
          type: 'INPUT_KEY',
          code: e.code,
          pressed: false,
          timestamp: performance.now(),
        });
      }
    };

    window.addEventListener('keydown', onKeyDown, { passive: false });
    window.addEventListener('keyup', onKeyUp);
    return () => {
      window.removeEventListener('keydown', onKeyDown);
      window.removeEventListener('keyup', onKeyUp);
    };
  }, [phase, handleRestart, onToggleTheater, toggleFullscreen, togglePause]);

  // Gamepad API polling when a controller is connected
  useEffect(() => {
    if (phase !== 'playing' || !manifest.runtime.supportsGamepad) return;
    let raf = 0;
    const poll = () => {
      const pads = typeof navigator !== 'undefined' && navigator.getGamepads ? navigator.getGamepads() : [];
      const pad = pads?.[0];
      if (pad && bridgeRef.current) {
        bridgeRef.current.send({
          type: 'INPUT_GAMEPAD',
          axes: Array.from(pad.axes),
          buttons: pad.buttons.map((b) => b.value),
        });
      }
      raf = requestAnimationFrame(poll);
    };
    raf = requestAnimationFrame(poll);
    return () => cancelAnimationFrame(raf);
  }, [manifest.runtime.supportsGamepad, phase]);

  // Cleanup worker on unmount
  useEffect(() => cleanupBridge, [cleanupBridge]);

  const accent = manifest.theme.accent;

  return (
    <div
      ref={containerRef}
      className="relative w-full aspect-video rounded-2xl overflow-hidden bg-[#06070B] border border-white/10 shadow-[0_24px_80px_rgba(0,0,0,0.75)] select-none group"
      style={{
        boxShadow: `0 0 0 1px rgba(255,255,255,0.08), 0 24px 80px -12px ${manifest.theme.accentGlow}`,
      }}
    >
      {/* Dedicated OffscreenCanvas Target (Mouse-Drag / Pointer-Lock Cinema Camera Orbit!) */}
      <canvas
        key={canvasKey}
        ref={canvasRef}
        onClick={() => {
          if (phase === 'playing' && manifest.runtime.requiresPointerLock && canvasRef.current?.requestPointerLock) {
            canvasRef.current.requestPointerLock();
          }
        }}
        onContextMenu={(e) => {
          if (phase === 'playing') e.preventDefault();
        }}
        onPointerDown={(e) => {
          if (phase !== 'playing' || (e.button !== 0 && e.button !== 2)) return;
          pointerOrbitRef.current = { active: true, lastX: e.clientX, lastY: e.clientY };
          try {
            e.currentTarget.setPointerCapture(e.pointerId);
          } catch {}
        }}
        onPointerMove={(e) => {
          if (phase !== 'playing' || !bridgeRef.current) return;
          const locked = typeof document !== 'undefined' && document.pointerLockElement === canvasRef.current;
          if (locked) {
            if (e.movementX !== 0 || e.movementY !== 0) {
              bridgeRef.current.send({
                type: 'INPUT_POINTER',
                dx: e.movementX,
                dy: e.movementY,
                buttons: e.buttons,
              });
            }
            return;
          }
          if (!pointerOrbitRef.current.active) return;
          const dx = e.clientX - pointerOrbitRef.current.lastX;
          const dy = e.clientY - pointerOrbitRef.current.lastY;
          pointerOrbitRef.current.lastX = e.clientX;
          pointerOrbitRef.current.lastY = e.clientY;
          if (dx !== 0 || dy !== 0) {
            bridgeRef.current.send({
              type: 'INPUT_POINTER',
              dx,
              dy,
              buttons: e.buttons,
            });
          }
        }}
        onPointerUp={(e) => {
          pointerOrbitRef.current.active = false;
          try {
            if (e.currentTarget.hasPointerCapture(e.pointerId)) {
              e.currentTarget.releasePointerCapture(e.pointerId);
            }
          } catch {}
        }}
        onPointerCancel={() => {
          pointerOrbitRef.current.active = false;
        }}
        className={`w-full h-full block bg-[#06070B] ${phase === 'playing' ? 'cursor-grab active:cursor-grabbing' : ''}`}
      />

      {/* IDLE COVER STAGE (Preserves <1.2s LCP; zero GPU load until user launches) */}
      {phase === 'idle' && (
        <div className="absolute inset-0 flex flex-col justify-between p-6 sm:p-8 bg-gradient-to-t from-[#06070B] via-[#06070B]/70 to-[#06070B]/40">
          {manifest.coverImage && (
            <img
              src={manifest.coverImage}
              alt={manifest.title}
              className="absolute inset-0 w-full h-full object-cover opacity-35 -z-10"
            />
          )}

          {/* Top Engine Spec Pills */}
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap items-center gap-2">
              <span
                className="inline-flex items-center gap-1.5 px-3 py-1 rounded-full text-[11px] font-mono font-semibold uppercase tracking-wider border backdrop-blur-md"
                style={{
                  color: accent,
                  borderColor: `${accent}44`,
                  backgroundColor: `${accent}14`,
                }}
              >
                <Cpu className="w-3.5 h-3.5" />
                {manifest.runtime.engine === 'rust-wgpu' ? 'Rust + wgpu' : 'C++20 WASM'}
              </span>
              <span className="px-2.5 py-1 rounded-full text-[11px] font-mono text-zinc-300 bg-white/5 border border-white/10 backdrop-blur-md">
                {manifest.runtime.supportsWebGpu ? 'WebGPU / WebGL2' : 'WebGL2'}
              </span>
              <span className="px-2.5 py-1 rounded-full text-[11px] font-mono text-emerald-400 bg-emerald-500/10 border border-emerald-500/20">
                {manifest.runtime.targetFps} FPS LOCKED
              </span>
            </div>

            <span className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full text-[11px] font-mono text-zinc-300 bg-black/50 border border-white/10">
              <ShieldCheck className="w-3.5 h-3.5 text-emerald-400" />
              Anti-Cheat Signed
            </span>
          </div>

          {/* Center Launch Action */}
          <div className="flex flex-col items-center text-center my-auto gap-4">
            <h2 className="text-3xl sm:text-5xl font-display font-bold tracking-tight text-white">
              {manifest.title}
            </h2>
            <p className="text-sm sm:text-base text-zinc-300 max-w-lg">
              {manifest.editorial.tagline}
            </p>
            <button
              type="button"
              onClick={() => void launchEngine()}
              className="mt-2 inline-flex items-center gap-3 px-8 py-4 rounded-xl font-display font-bold text-sm sm:text-base tracking-wide text-[#06070B] transition-all duration-200 hover:scale-[1.03] active:scale-[0.98] cursor-pointer"
              style={{
                backgroundColor: accent,
                boxShadow: `0 0 36px ${manifest.theme.accentGlow}`,
              }}
            >
              <Play className="w-5 h-5 fill-current" />
              <span>LAUNCH 3D ENGINE</span>
            </button>
          </div>

          {/* Bottom Controls Hint */}
          <div className="flex items-center justify-between text-xs font-mono text-zinc-400">
            <span className="inline-flex items-center gap-1.5">
              <Gamepad2 className="w-4 h-4" />
              OffscreenCanvas Worker Isolated
            </span>
            <span>Bootstrap &le; {manifest.runtime.bootstrapBudgetKb} KB</span>
          </div>
        </div>
      )}

      {/* STREAMING BOOT OVERLAY */}
      {phase === 'booting' && (
        <div className="absolute inset-0 bg-[#06070B]/95 flex flex-col items-center justify-center p-8 gap-5">
          <div className="w-12 h-12 rounded-xl border border-white/10 bg-white/5 flex items-center justify-center animate-pulse">
            <Cpu className="w-6 h-6" style={{ color: accent }} />
          </div>
          <div className="text-center">
            <p className="text-sm font-mono uppercase tracking-widest text-zinc-400 mb-1">
              Booting Spielcade Runtime v{manifest.runtime.wasmVersion}
            </p>
            <p className="text-base font-medium text-white">{bootStep.label}</p>
          </div>
          <div className="w-full max-w-xs h-1.5 rounded-full bg-white/10 overflow-hidden">
            <div
              className="h-full transition-all duration-200 rounded-full"
              style={{ width: `${bootStep.percent}%`, backgroundColor: accent }}
            />
          </div>
        </div>
      )}

      {/* LIVE TELEMETRY HUD OVERLAY */}
      {(phase === 'playing' || phase === 'paused') && showHud && telemetry && (
        <>
          <div className="absolute top-3 left-3 right-3 flex items-start justify-between gap-2 pointer-events-none">
            <div className="flex flex-col items-start gap-1.5">
              <div className="flex flex-wrap items-center gap-2 px-3 py-1.5 rounded-lg bg-[#06070B]/80 backdrop-blur-md border border-white/10 font-mono text-[11px] tabular-nums">
                <span className="text-emerald-400 font-bold">{telemetry.fps ?? 60} FPS</span>
                <span className="text-zinc-600">|</span>
                <span className="text-zinc-300">
                  {(Number.isFinite(Number(telemetry.frameTimeMs)) ? Number(telemetry.frameTimeMs) : 16.7).toFixed(1)}ms
                </span>
                <span className="text-zinc-600">|</span>
                <span className="uppercase text-zinc-400">{backendInfo?.backend || telemetry.backend || 'webgpu'}</span>
                {typeof telemetry.lap === 'number' && typeof telemetry.totalLaps === 'number' && (
                  <>
                    <span className="text-zinc-600">|</span>
                    <span className="text-white font-bold">
                      LAP {telemetry.lap}/{telemetry.totalLaps}
                    </span>
                  </>
                )}
                {typeof telemetry.lapTimeMs === 'number' && (
                  <>
                    <span className="text-zinc-600">|</span>
                    <span className="text-cyan-300">{formatRunClock(telemetry.lapTimeMs)}</span>
                  </>
                )}
                {telemetry.district && (
                  <>
                    <span className="text-zinc-600">|</span>
                    <span className="text-amber-300 font-bold uppercase tracking-wide">
                      {telemetry.district}
                    </span>
                  </>
                )}
              </div>

              {telemetry.district && (
                <div className="flex flex-wrap items-center gap-2 px-3 py-1 rounded-lg bg-[#06070B]/75 backdrop-blur-md border border-white/10 font-mono text-[10px] tabular-nums">
                  {telemetry.intersectionKind && (
                    <span className="text-zinc-300">{telemetry.intersectionKind}</span>
                  )}
                  {typeof telemetry.timeOfDay === 'number' && (
                    <>
                      <span className="text-zinc-600">•</span>
                      <span className="text-cyan-300">{formatWorldClock(telemetry.timeOfDay)}</span>
                    </>
                  )}
                  {telemetry.weather && (
                    <>
                      <span className="text-zinc-600">•</span>
                      <span className="text-sky-300">{telemetry.weather}</span>
                    </>
                  )}
                  {telemetry.playerMode && (
                    <>
                      <span className="text-zinc-600">•</span>
                      <span
                        className={`font-bold uppercase ${
                          telemetry.playerMode === 'ON FOOT'
                            ? 'text-cyan-300'
                            : telemetry.playerMode === 'RESTING'
                              ? 'text-violet-300'
                              : telemetry.playerMode === 'PARKED'
                                ? 'text-amber-400'
                                : 'text-emerald-400'
                        }`}
                      >
                        {telemetry.playerMode}
                      </span>
                    </>
                  )}
                  {telemetry.radioStation && (
                    <>
                      <span className="text-zinc-600">•</span>
                      <span className="text-emerald-300">{telemetry.radioStation}</span>
                    </>
                  )}
                  {typeof telemetry.walletBdt === 'number' && (
                    <>
                      <span className="text-zinc-600">•</span>
                      <span className="text-lime-300 font-bold">৳{safeLocaleInt(telemetry.walletBdt)}</span>
                    </>
                  )}
                  {(telemetry.wantedStars ?? 0) > 0 && (
                    <>
                      <span className="text-zinc-600">•</span>
                      <span className="text-rose-400 font-bold tracking-widest animate-pulse">
                        {'★'.repeat(Math.min(5, telemetry.wantedStars ?? 0))}
                      </span>
                    </>
                  )}
                </div>
              )}
            </div>

            <div className="flex items-center gap-3 px-3.5 py-1.5 rounded-lg bg-[#06070B]/80 backdrop-blur-md border border-white/10 font-mono tabular-nums">
              {(typeof telemetry.lateralG === 'number' || typeof telemetry.longG === 'number') && (
                <div
                  className="hidden sm:flex flex-col items-center justify-center"
                  title="Live 2-Axis G-Force Meter"
                >
                  <div className="relative w-9 h-9 rounded-full border border-white/15 bg-black/55">
                    <div className="absolute inset-x-1 top-1/2 h-px bg-white/10" />
                    <div className="absolute inset-y-1 left-1/2 w-px bg-white/10" />
                    <div
                      className="absolute w-2 h-2 rounded-full -translate-x-1/2 -translate-y-1/2 transition-transform duration-75"
                      style={{
                        left: `${50 + Math.max(-1, Math.min(1, (telemetry.lateralG ?? 0) / 2.2)) * 38}%`,
                        top: `${50 + Math.max(-1, Math.min(1, (telemetry.longG ?? 0) / 2.2)) * 38}%`,
                        backgroundColor:
                          Math.hypot(telemetry.lateralG ?? 0, telemetry.longG ?? 0) > 1.35
                            ? '#C8FF00'
                            : accent,
                        boxShadow: `0 0 8px ${accent}`,
                      }}
                    />
                  </div>
                </div>
              )}
              {typeof telemetry.gear === 'number' && (
                <div className="flex flex-col items-center justify-center px-2 py-0.5 rounded bg-white/5 border border-white/10 min-w-[34px]">
                  <span className="text-[9px] uppercase text-zinc-500 leading-none">Gear</span>
                  <span
                    className="text-sm font-black leading-tight"
                    style={{
                      color: (telemetry.rpm ?? 0) > 7700 ? '#FF2E55' : accent,
                    }}
                  >
                    {telemetry.gear < 0 ? 'R' : telemetry.gear === 0 ? 'N' : telemetry.gear}
                  </span>
                </div>
              )}
              {typeof telemetry.speedKmh === 'number' && (
                <div className="text-right">
                  <div className="text-[10px] uppercase text-zinc-500">Speed</div>
                  <div className="text-sm font-bold text-white">{telemetry.speedKmh} KM/H</div>
                  {typeof telemetry.rpm === 'number' && (
                    <div className="w-20 h-1 mt-0.5 rounded-full bg-white/10 overflow-hidden">
                      <div
                        className="h-full rounded-full transition-all duration-75"
                        style={{
                          width: `${Math.min(100, Math.max(4, ((telemetry.rpm - 1000) / 7650) * 100))}%`,
                          backgroundColor:
                            telemetry.rpm > 7700
                              ? '#FF2E55'
                              : telemetry.rpm > 6200
                                ? '#FFB020'
                                : accent,
                        }}
                      />
                    </div>
                  )}
                </div>
              )}
              <div className="text-right">
                <div className="text-[10px] uppercase text-zinc-500">
                  {telemetry.district ? 'Explore' : 'Score'}
                </div>
                <div className="text-sm font-bold" style={{ color: accent }}>
                  {safeLocaleInt(telemetry.score, telemetry.walletBdt ?? 0)}
                </div>
              </div>
            </div>
          </div>

          {/* Active Drift Chain, GTA Context Prompt, On-Foot Energy & Nitro Overdrive Pill */}
          {(typeof telemetry.nitroPct === 'number' ||
            typeof telemetry.staminaPct === 'number' ||
            (telemetry.driftScore ?? 0) > 0 ||
            Boolean(telemetry.contextPrompt)) && (
            <div className="absolute bottom-14 left-1/2 -translate-x-1/2 flex flex-col items-center gap-1.5 pointer-events-none">
              {telemetry.contextPrompt && (
                <div className="px-4 py-1.5 rounded-full bg-[#06070B]/92 border border-cyan-400/50 backdrop-blur-md font-mono text-xs font-bold text-white tracking-wide shadow-[0_0_24px_rgba(0,229,255,0.32)]">
                  {telemetry.contextPrompt}
                </div>
              )}
              {(telemetry.driftScore ?? 0) > 10 && (
                <div className="px-3 py-1 rounded-full bg-[#06070B]/85 border border-[#C8FF00]/40 backdrop-blur-md font-mono text-xs font-bold text-[#C8FF00] tabular-nums shadow-[0_0_24px_rgba(200,255,0,0.28)]">
                  x{(telemetry.driftMultiplier ?? 1).toFixed(1)} DRIFT
                  {(telemetry.driftAngleDeg ?? 0) >= 8 ? ` ${telemetry.driftAngleDeg}°` : ''} +
                  {safeLocaleInt(telemetry.driftScore)}
                </div>
              )}
              {(telemetry.playerMode === 'ON FOOT' || telemetry.playerMode === 'RESTING') &&
              typeof telemetry.staminaPct === 'number' ? (
                <div className="flex items-center gap-2 px-3 py-1 rounded-full bg-[#06070B]/80 border border-white/10 backdrop-blur-md">
                  <span className="text-[10px] font-mono font-bold tracking-wider uppercase text-emerald-300">
                    {telemetry.playerMode === 'RESTING' ? 'RESTING' : 'ENERGY'}
                  </span>
                  <div className="w-28 h-1.5 rounded-full bg-white/10 overflow-hidden">
                    <div
                      className="h-full rounded-full transition-all duration-100"
                      style={{
                        width: `${Math.min(100, Math.max(0, telemetry.staminaPct))}%`,
                        backgroundColor: telemetry.staminaPct < 25 ? '#FFB020' : '#34D399',
                      }}
                    />
                  </div>
                  <span className="text-[10px] font-mono tabular-nums text-zinc-300 w-7 text-right">
                    {telemetry.staminaPct}%
                  </span>
                </div>
              ) : (
                typeof telemetry.nitroPct === 'number' &&
                telemetry.playerMode !== 'ON FOOT' &&
                telemetry.playerMode !== 'RESTING' && (
                  <div className="flex items-center gap-2 px-3 py-1 rounded-full bg-[#06070B]/80 border border-white/10 backdrop-blur-md">
                    <span className="text-[10px] font-mono font-bold tracking-wider uppercase text-zinc-400">
                      {telemetry.isBoosting ? 'OVERDRIVE' : 'NITRO'}
                    </span>
                    <div className="w-28 h-1.5 rounded-full bg-white/10 overflow-hidden">
                      <div
                        className="h-full rounded-full transition-all duration-100"
                        style={{
                          width: `${Math.min(100, Math.max(0, telemetry.nitroPct))}%`,
                          backgroundColor: telemetry.isBoosting ? '#C8FF00' : accent,
                        }}
                      />
                    </div>
                    <span className="text-[10px] font-mono tabular-nums text-zinc-300 w-7 text-right">
                      {telemetry.nitroPct}%
                    </span>
                  </div>
                )
              )}
            </div>
          )}
        </>
      )}

      {/* TOUCH CONTROLS OVERLAY (Visible on touch / narrow viewports during active play) */}
      {phase === 'playing' && (
        <div className="md:hidden absolute inset-x-3 bottom-14 flex items-end justify-between pointer-events-none">
          <div className="flex items-center gap-2 pointer-events-auto">
            {[
              { code: 'KeyA', label: '◀' },
              { code: 'KeyD', label: '▶' },
            ].map((btn) => (
              <button
                key={btn.code}
                type="button"
                onPointerDown={() =>
                  bridgeRef.current?.send({
                    type: 'INPUT_KEY',
                    code: btn.code,
                    pressed: true,
                    timestamp: performance.now(),
                  })
                }
                onPointerUp={() =>
                  bridgeRef.current?.send({
                    type: 'INPUT_KEY',
                    code: btn.code,
                    pressed: false,
                    timestamp: performance.now(),
                  })
                }
                onPointerCancel={() =>
                  bridgeRef.current?.send({
                    type: 'INPUT_KEY',
                    code: btn.code,
                    pressed: false,
                    timestamp: performance.now(),
                  })
                }
                className="w-12 h-12 rounded-xl bg-[#06070B]/75 border border-white/15 text-white font-bold text-lg active:bg-white/20 backdrop-blur-md"
              >
                {btn.label}
              </button>
            ))}
          </div>

          <div className="flex items-center gap-2 pointer-events-auto">
            {[
              { code: 'Space', label: 'DRIFT' },
              { code: 'ShiftLeft', label: 'NITRO' },
              { code: 'KeyW', label: 'GAS' },
            ].map((btn) => (
              <button
                key={btn.code}
                type="button"
                onPointerDown={() =>
                  bridgeRef.current?.send({
                    type: 'INPUT_KEY',
                    code: btn.code,
                    pressed: true,
                    timestamp: performance.now(),
                  })
                }
                onPointerUp={() =>
                  bridgeRef.current?.send({
                    type: 'INPUT_KEY',
                    code: btn.code,
                    pressed: false,
                    timestamp: performance.now(),
                  })
                }
                onPointerCancel={() =>
                  bridgeRef.current?.send({
                    type: 'INPUT_KEY',
                    code: btn.code,
                    pressed: false,
                    timestamp: performance.now(),
                  })
                }
                className="px-3 h-12 rounded-xl bg-[#06070B]/75 border border-white/15 text-white font-mono font-bold text-[11px] active:bg-white/20 backdrop-blur-md"
              >
                {btn.label}
              </button>
            ))}
          </div>
        </div>
      )}

      {/* PAUSED OVERLAY */}
      {phase === 'paused' && (
        <div className="absolute inset-0 bg-[#06070B]/80 backdrop-blur-sm flex flex-col items-center justify-center gap-4">
          <span className="text-xs font-mono uppercase tracking-[0.2em] text-zinc-400">Simulation Paused</span>
          <h3 className="text-3xl font-display font-bold text-white">{manifest.title}</h3>
          <div className="flex items-center gap-3 mt-2">
            <button
              type="button"
              onClick={togglePause}
              className="px-6 py-2.5 rounded-xl font-semibold text-sm text-[#06070B] cursor-pointer"
              style={{ backgroundColor: accent }}
            >
              Resume
            </button>
            <button
              type="button"
              onClick={() => void handleRestart()}
              className="px-5 py-2.5 rounded-xl font-semibold text-sm text-white bg-white/10 hover:bg-white/15 border border-white/10 cursor-pointer"
            >
              Restart (R)
            </button>
          </div>
        </div>
      )}

      {/* POST-RUN VERIFIED OVERLAY */}
      {phase === 'finished' && lastRun && (
        <div className="absolute inset-0 bg-[#06070B]/90 backdrop-blur-md flex flex-col items-center justify-center p-6 text-center gap-4">
          <div className="inline-flex items-center gap-1.5 px-3 py-1 rounded-full bg-emerald-500/10 border border-emerald-500/30 text-emerald-400 text-xs font-mono">
            <ShieldCheck className="w-3.5 h-3.5" />
            {lastRun.verification?.verified
              ? 'Cryptographically Verified Run'
              : 'Unranked Session (Sign In to Rank)'}
          </div>

          <div>
            <div className="text-xs font-mono uppercase tracking-widest text-zinc-400 mb-1">
              Final Score
            </div>
            <div
              className="text-5xl font-mono font-bold tabular-nums"
              style={{ color: accent }}
            >
              {lastRun.payload.score.toLocaleString()}
            </div>
            <div className="text-xs font-mono text-zinc-400 mt-1 tabular-nums">
              Duration {(lastRun.payload.durationMs / 1000).toFixed(2)}s • Digest{' '}
              {lastRun.payload.telemetryHash.slice(0, 12)}
            </div>
          </div>

          {lastRun.verification?.isPersonalBest && (
            <div className="px-3 py-1 rounded-lg bg-amber-500/15 border border-amber-400/30 text-amber-300 text-xs font-mono font-bold">
              NEW PERSONAL BEST • +{lastRun.verification.addedXp ?? 75} XP
            </div>
          )}

          <button
            type="button"
            onClick={() => void handleRestart()}
            className="mt-2 inline-flex items-center gap-2 px-7 py-3 rounded-xl font-display font-bold text-sm text-[#06070B] cursor-pointer hover:scale-[1.02] transition-transform"
            style={{ backgroundColor: accent }}
          >
            <RotateCcw className="w-4 h-4" />
            <span>RUN AGAIN (R)</span>
          </button>
        </div>
      )}

      {/* ERROR OVERLAY */}
      {phase === 'error' && (
        <div className="absolute inset-0 bg-[#06070B]/95 flex flex-col items-center justify-center p-6 text-center gap-4">
          <AlertTriangle className="w-10 h-10 text-amber-400" />
          <div>
            <h3 className="text-lg font-display font-bold text-white">Runtime Interrupted</h3>
            <p className="text-sm text-zinc-400 mt-1 max-w-md">{errorState}</p>
          </div>
          <button
            type="button"
            onClick={() => void handleRestart()}
            className="px-5 py-2.5 rounded-xl bg-white text-[#06070B] font-semibold text-sm cursor-pointer"
          >
            Retry Boot
          </button>
        </div>
      )}

      {/* FLOATING CONTROL DECK */}
      {phase !== 'idle' && (
        <div className="absolute bottom-3 left-3 right-3 flex items-center justify-between opacity-90 sm:opacity-0 sm:group-hover:opacity-100 focus-within:opacity-100 transition-opacity duration-200">
          <div className="flex items-center gap-1.5 px-2 py-1.5 rounded-xl bg-[#06070B]/85 backdrop-blur-md border border-white/10">
            <button
              type="button"
              onClick={togglePause}
              title="Pause / Resume (Esc)"
              className="p-1.5 rounded-lg text-zinc-300 hover:text-white hover:bg-white/10 transition-colors cursor-pointer"
            >
              {phase === 'paused' ? <Play className="w-4 h-4" /> : <Pause className="w-4 h-4" />}
            </button>
            <button
              type="button"
              onClick={() => void handleRestart()}
              title="Instant Restart (R)"
              className="p-1.5 rounded-lg text-zinc-300 hover:text-white hover:bg-white/10 transition-colors cursor-pointer"
            >
              <RotateCcw className="w-4 h-4" />
            </button>
            <button
              type="button"
              onClick={toggleMute}
              title="Toggle Audio"
              className="p-1.5 rounded-lg text-zinc-300 hover:text-white hover:bg-white/10 transition-colors cursor-pointer"
            >
              {isMuted ? <VolumeX className="w-4 h-4 text-rose-400" /> : <Volume2 className="w-4 h-4" />}
            </button>
            <button
              type="button"
              onClick={cycleCamera}
              title="Switch Camera View (C)"
              className="inline-flex items-center gap-1 px-2 py-1.5 rounded-lg text-zinc-300 hover:text-white hover:bg-white/10 transition-colors cursor-pointer font-mono text-[10px] font-bold"
            >
              <Camera className="w-3.5 h-3.5" />
              <span>{telemetry?.cameraMode || 'CHASE'}</span>
            </button>
            <button
              type="button"
              onClick={() => setShowHud((s) => !s)}
              title="Toggle Telemetry HUD"
              className={`p-1.5 rounded-lg transition-colors cursor-pointer ${
                showHud ? 'text-cyan-400 bg-white/10' : 'text-zinc-400 hover:text-white hover:bg-white/10'
              }`}
            >
              <Activity className="w-4 h-4" />
            </button>
            {saveStatus !== 'idle' && (
              <span className="inline-flex items-center gap-1 px-2 text-[11px] font-mono text-zinc-400">
                <Cloud className="w-3.5 h-3.5 text-emerald-400" />
                {saveStatus === 'saving' ? 'Syncing' : saveStatus === 'saved' ? 'Saved' : 'Offline'}
              </span>
            )}
          </div>

          <div className="flex items-center gap-1.5 px-2 py-1.5 rounded-xl bg-[#06070B]/85 backdrop-blur-md border border-white/10">
            <button
              type="button"
              onClick={onToggleTheater}
              title="Theater Mode (T)"
              className="p-1.5 rounded-lg text-zinc-300 hover:text-white hover:bg-white/10 transition-colors cursor-pointer"
            >
              {isTheater ? <PanelRightOpen className="w-4 h-4" /> : <PanelRightClose className="w-4 h-4" />}
            </button>
            <button
              type="button"
              onClick={() => void toggleFullscreen()}
              title="Fullscreen (F)"
              className="p-1.5 rounded-lg text-zinc-300 hover:text-white hover:bg-white/10 transition-colors cursor-pointer"
            >
              {isFullscreen ? <Minimize2 className="w-4 h-4" /> : <Maximize2 className="w-4 h-4" />}
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
