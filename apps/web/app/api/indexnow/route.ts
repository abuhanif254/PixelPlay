export const runtime = 'edge';

import { gamesRegistry } from '@spielcade/games/registry';
import {
  verifyIndexNowAuth,
  sanitizeAndFilterIndexNowUrls,
  submitUrlsToIndexNow,
  INDEXNOW_HOST,
} from '@/lib/indexnow';

export async function POST(request: Request) {
  if (process.env.INDEXNOW_ENABLED !== 'true') {
    return Response.json(
      { paused: true, message: 'IndexNow submissions are paused during Phase 1-4 reboot.' },
      { status: 200 }
    );
  }

  try {
    const auth = await verifyIndexNowAuth(request);
    if (!auth.authorized) {
      return Response.json({ error: auth.reason || 'Unauthorized' }, { status: 401 });
    }

    const body = await request.json().catch(() => ({}));
    const rawUrls = Array.isArray(body.urls) ? body.urls : [];

    if (rawUrls.length === 0) {
      return Response.json({ error: 'No URLs provided in payload' }, { status: 400 });
    }

    const validUrls = sanitizeAndFilterIndexNowUrls(rawUrls);
    if (validUrls.length === 0) {
      return Response.json(
        { error: `No valid https://${INDEXNOW_HOST} URLs provided in payload` },
        { status: 400 }
      );
    }

    const result = await submitUrlsToIndexNow(validUrls);
    return Response.json(
      {
        success: result.ok,
        submitted: result.submitted,
        indexnowStatus: result.status,
        urls: validUrls,
        error: result.error,
      },
      { status: result.ok ? 200 : result.status >= 400 && result.status < 600 ? result.status : 500 }
    );
  } catch (error: any) {
    return Response.json({ error: error.message || 'Submission failed' }, { status: 500 });
  }
}

export async function GET(request: Request) {
  if (process.env.INDEXNOW_ENABLED !== 'true') {
    return Response.json(
      { paused: true, message: 'IndexNow submissions are paused during Phase 1-4 reboot.' },
      { status: 200 }
    );
  }

  try {
    const auth = await verifyIndexNowAuth(request);
    if (!auth.authorized) {
      return Response.json({ error: auth.reason || 'Unauthorized' }, { status: 401 });
    }

    const rawUrls = [
      `https://${INDEXNOW_HOST}/`,
      `https://${INDEXNOW_HOST}/games`,
      `https://${INDEXNOW_HOST}/leaderboard`,
      ...Object.keys(gamesRegistry).map((slug) => `https://${INDEXNOW_HOST}/games/${slug}`),
    ];

    const validUrls = sanitizeAndFilterIndexNowUrls(rawUrls);
    const result = await submitUrlsToIndexNow(validUrls);

    return Response.json(
      {
        success: result.ok,
        submitted: result.submitted,
        indexnowStatus: result.status,
        urls: validUrls,
        error: result.error,
      },
      { status: result.ok ? 200 : result.status >= 400 && result.status < 600 ? result.status : 500 }
    );
  } catch (error: any) {
    return Response.json({ error: error.message || 'Auto-submit failed' }, { status: 500 });
  }
}
