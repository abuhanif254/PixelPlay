'use client';

import { useEffect } from 'react';
import { usePathname } from 'next/navigation';

interface RumSnapshot {
  route: string;
  lcpMs?: number;
  cls?: number;
  inpMs?: number;
  ttfbMs?: number;
  wasmTtffMs?: number;
  wasmBytes?: number;
  fps?: number;
  backend?: 'webgpu' | 'webgl2' | 'canvas2d-mock' | 'unknown';
  gameSlug?: string;
}

/**
 * Zero-dependency Real User Monitoring (RUM) observer.
 * Captures Core Web Vitals (LCP, CLS, INP, TTFB) and 3D WASM GPU boot metrics
 * (`spielcade:rum` custom events) and flushes once on pagehide via sendBeacon.
 */
export default function RumTelemetryBeacon() {
  const pathname = usePathname() || '/';

  useEffect(() => {
    if (typeof window === 'undefined' || typeof PerformanceObserver === 'undefined') return;

    const snap: RumSnapshot = { route: pathname };
    let flushed = false;

    // Navigation TTFB
    try {
      const nav = performance.getEntriesByType('navigation')[0] as PerformanceNavigationTiming | undefined;
      if (nav && nav.responseStart > 0) {
        snap.ttfbMs = Math.round(nav.responseStart);
      }
    } catch {}

    const observers: PerformanceObserver[] = [];

    // LCP observer
    try {
      const lcpObs = new PerformanceObserver((list) => {
        const entries = list.getEntries();
        const last = entries[entries.length - 1];
        if (last) snap.lcpMs = Math.round(last.startTime);
      });
      lcpObs.observe({ type: 'largest-contentful-paint', buffered: true });
      observers.push(lcpObs);
    } catch {}

    // CLS observer
    try {
      let clsTotal = 0;
      const clsObs = new PerformanceObserver((list) => {
        for (const entry of list.getEntries() as Array<PerformanceEntry & { value?: number; hadRecentInput?: boolean }>) {
          if (!entry.hadRecentInput && typeof entry.value === 'number') {
            clsTotal += entry.value;
          }
        }
        snap.cls = Number(clsTotal.toFixed(4));
      });
      clsObs.observe({ type: 'layout-shift', buffered: true });
      observers.push(clsObs);
    } catch {}

    // INP observer (worst interaction latency)
    try {
      let worstInp = 0;
      const inpObs = new PerformanceObserver((list) => {
        for (const entry of list.getEntries() as Array<PerformanceEntry & { duration?: number }>) {
          if (typeof entry.duration === 'number' && entry.duration > worstInp) {
            worstInp = entry.duration;
          }
        }
        if (worstInp > 0) snap.inpMs = Math.round(worstInp);
      });
      inpObs.observe({ type: 'event', buffered: true });
      observers.push(inpObs);
    } catch {}

    // 3D WASM Engine metrics emitted by <WasmGameHost />
    const onGameRum = (ev: Event) => {
      const detail = (ev as CustomEvent).detail || {};
      if (typeof detail.wasmTtffMs === 'number') snap.wasmTtffMs = Math.round(detail.wasmTtffMs);
      if (typeof detail.wasmBytes === 'number') snap.wasmBytes = detail.wasmBytes;
      if (typeof detail.fps === 'number') snap.fps = Math.round(detail.fps);
      if (typeof detail.backend === 'string') snap.backend = detail.backend;
      if (typeof detail.gameSlug === 'string') snap.gameSlug = detail.gameSlug;
    };
    window.addEventListener('spielcade:rum', onGameRum);

    const flush = () => {
      if (flushed) return;
      flushed = true;
      try {
        const blob = new Blob([JSON.stringify(snap)], { type: 'application/json' });
        if (navigator.sendBeacon) {
          navigator.sendBeacon('/api/rum', blob);
        }
      } catch {}
    };

    const onVisibility = () => {
      if (document.visibilityState === 'hidden') flush();
    };
    document.addEventListener('visibilitychange', onVisibility);
    window.addEventListener('pagehide', flush);

    return () => {
      flush();
      for (const obs of observers) obs.disconnect();
      window.removeEventListener('spielcade:rum', onGameRum);
      document.removeEventListener('visibilitychange', onVisibility);
      window.removeEventListener('pagehide', flush);
    };
  }, [pathname]);

  return null;
}
