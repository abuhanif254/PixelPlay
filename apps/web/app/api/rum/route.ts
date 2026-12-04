import { NextRequest, NextResponse } from 'next/server';
import { z } from 'zod';

const RumPayloadSchema = z.object({
  route: z.string().min(1).max(200),
  lcpMs: z.number().min(0).max(60000).optional(),
  cls: z.number().min(0).max(10).optional(),
  inpMs: z.number().min(0).max(60000).optional(),
  ttfbMs: z.number().min(0).max(60000).optional(),
  wasmTtffMs: z.number().min(0).max(60000).optional(),
  wasmBytes: z.number().min(0).max(50_000_000).optional(),
  fps: z.number().min(0).max(360).optional(),
  backend: z.enum(['webgpu', 'webgl2', 'canvas2d-mock', 'unknown']).optional(),
  gameSlug: z.string().max(64).optional(),
});

/**
 * Edge Real User Monitoring (RUM) Telemetry Receiver
 * Captures Core Web Vitals (LCP, CLS, INP, TTFB) + 3D Engine metrics
 * (WASM TTFF, WebGPU vs WebGL2 adoption, FPS) directly into Cloudflare Workers
 * Observability logs with zero database write latency.
 */
export async function POST(request: NextRequest) {
  let body: unknown;
  try {
    body = await request.json();
  } catch {
    return NextResponse.json({ error: 'Invalid RUM JSON' }, { status: 400 });
  }

  const parsed = RumPayloadSchema.safeParse(body);
  if (!parsed.success) {
    return NextResponse.json({ error: 'Malformed RUM payload' }, { status: 400 });
  }

  // Structured JSON emitted to Cloudflare Workers Observability
  console.info(
    JSON.stringify({
      event: 'spielcade_rum',
      ts: new Date().toISOString(),
      country: request.headers.get('cf-ipcountry') || 'XX',
      ...parsed.data,
    })
  );

  return new NextResponse(null, {
    status: 204,
    headers: { 'Cache-Control': 'no-store' },
  });
}
