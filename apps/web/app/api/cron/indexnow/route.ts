export const runtime = 'edge';

import { NextRequest, NextResponse } from 'next/server';
import { gamesRegistry } from '@spielcade/games/registry';
import { submitUrlsToIndexNow, INDEXNOW_HOST, sanitizeAndFilterIndexNowUrls } from '@/lib/indexnow';

/**
 * IndexNow Cron Endpoint — Paused by default during Spielcade 2.0 Phase 1-4.
 * Set INDEXNOW_ENABLED=true in Phase 5 to submit curated exclusive game URLs.
 */
export async function GET(request: NextRequest) {
  return handleIndexNowCron(request);
}

export async function POST(request: NextRequest) {
  return handleIndexNowCron(request);
}

async function handleIndexNowCron(request: NextRequest) {
  if (process.env.INDEXNOW_ENABLED !== 'true') {
    return NextResponse.json(
      {
        paused: true,
        message: 'IndexNow automated submission is paused during Spielcade 2.0 reboot.',
      },
      { status: 200 }
    );
  }

  const authHeader = request.headers.get('authorization');
  const cronSecretHeader = request.headers.get('x-cron-secret');
  const { searchParams } = new URL(request.url);
  const querySecret = searchParams.get('secret');
  const configuredSecret = process.env.CRON_SECRET || process.env.INDEXNOW_SECRET;

  if (configuredSecret) {
    const bearer = authHeader?.startsWith('Bearer ') ? authHeader.substring(7) : null;
    const provided = bearer || cronSecretHeader || querySecret;
    if (provided !== configuredSecret) {
      return NextResponse.json(
        { error: 'Unauthorized. Invalid cron authorization secret.' },
        { status: 401 }
      );
    }
  }

  const host = INDEXNOW_HOST || 'spielcade.com';
  const urls: string[] = [
    `https://${host}/`,
    `https://${host}/games`,
    `https://${host}/leaderboard`,
    ...Object.keys(gamesRegistry).map((slug) => `https://${host}/games/${slug}`),
  ];

  const validUrls = sanitizeAndFilterIndexNowUrls(urls);
  const result = await submitUrlsToIndexNow(validUrls);

  return NextResponse.json({
    success: result.ok,
    submitted: result.submitted,
    indexnowStatus: result.status,
    count: validUrls.length,
    timestamp: new Date().toISOString(),
  });
}
