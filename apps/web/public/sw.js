// ============================================================================
// Spielcade 2.0 Service Worker (v7)
// Standard: RFC-PWA-001
// Features: Immediate Takeover (skipWaiting + clients.claim), Same-Origin Only
//           (never interferes with cdn.spielcade.com WASM/R2 streaming),
//           True Network-First Navigation (never masks live HTTP responses as
//           offline), and Automatic Legacy Cache Purge.
// ============================================================================

const CACHE_NAME = 'spielcade-v7';

const PRECACHE_ASSETS = [
  '/offline',
  '/manifest.json',
  '/favicon.ico',
  '/logo.png',
  '/icons/icon-192x192.png',
  '/icons/icon-512x512.png',
];

// 1. Install: Precache offline core & activate immediately to evict stale legacy workers
self.addEventListener('install', (event) => {
  event.waitUntil(
    caches.open(CACHE_NAME).then(async (cache) => {
      await Promise.allSettled(
        PRECACHE_ASSETS.map(async (url) => {
          try {
            const response = await fetch(url, { cache: 'no-cache' });
            if (response.ok) {
              await cache.put(url, response);
            }
          } catch (err) {
            console.warn('[SW] Precache item notice for', url, err);
          }
        })
      );
    })
  );
  self.skipWaiting();
});

// 2. Activate: Prune all legacy spielcade-v* caches & claim open clients immediately
self.addEventListener('activate', (event) => {
  event.waitUntil(
    Promise.all([
      self.clients.claim(),
      caches.keys().then((keys) =>
        Promise.all(
          keys.map((key) => {
            if (key !== CACHE_NAME) {
              console.log('[SW] Pruning obsolete cache:', key);
              return caches.delete(key);
            }
          })
        )
      ),
    ])
  );
});

// 3. Message: Support explicit SKIP_WAITING trigger from client update prompts
self.addEventListener('message', (event) => {
  if (event.data && event.data.type === 'SKIP_WAITING') {
    self.skipWaiting();
  }
});

// 4. Fetch: Strict same-origin handling with true Network-First HTML navigation
self.addEventListener('fetch', (event) => {
  const { request } = event;
  const url = new URL(request.url);

  // Only handle same-origin GET requests; never intercept cdn.spielcade.com, Supabase, or ads
  if (
    request.method !== 'GET' ||
    !url.protocol.startsWith('http') ||
    url.origin !== self.location.origin
  ) {
    return;
  }

  // Never intercept APIs, auth callbacks, WASM workers, sitemaps, or local WASM streams
  if (
    url.pathname.startsWith('/api/') ||
    url.pathname.startsWith('/auth/') ||
    url.pathname.startsWith('/workers/') ||
    url.pathname.startsWith('/wasm-local/') ||
    url.pathname.startsWith('/sitemap') ||
    url.pathname === '/robots.txt'
  ) {
    return;
  }

  // A. Navigation Requests (HTML Pages): True Network-First
  // Always return the real server response (including 200, 410, 404, redirects).
  // Only fall back to cached /offline when the network itself is genuinely unreachable.
  if (request.mode === 'navigate') {
    event.respondWith(
      (async () => {
        try {
          const networkResponse = await fetch(request);
          if (networkResponse && networkResponse.status === 200 && networkResponse.type === 'basic') {
            const cache = await caches.open(CACHE_NAME);
            cache.put(request, networkResponse.clone()).catch(() => {});
          }
          return networkResponse;
        } catch {
          const cache = await caches.open(CACHE_NAME);
          const cachedPage = await cache.match(request);
          if (cachedPage) {
            return cachedPage;
          }
          const offlineFallback = await cache.match('/offline');
          if (offlineFallback) {
            return offlineFallback;
          }
          return new Response(
            '<!DOCTYPE html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Offline — Spielcade</title></head><body style="margin:0;min-height:100vh;display:grid;place-items:center;background:#06070B;color:#F4F5F8;font-family:system-ui,sans-serif;text-align:center;padding:24px;"><div><h1>Connection Interrupted</h1><p style="color:#9CA3AF;">Please check your internet connection and reload Spielcade.</p><button onclick="location.reload()" style="margin-top:16px;padding:10px 20px;border-radius:10px;border:none;background:#00E5FF;color:#06070B;font-weight:700;cursor:pointer;">Retry Connection</button></div></body></html>',
            { status: 503, headers: { 'Content-Type': 'text/html; charset=utf-8' } }
          );
        }
      })()
    );
    return;
  }

  // B. Immutable Static Assets: Stale-While-Revalidate
  if (
    url.pathname.startsWith('/_next/static/') ||
    url.pathname.startsWith('/icons/') ||
    url.pathname.startsWith('/games/') && url.pathname.endsWith('.webp')
  ) {
    event.respondWith(
      caches.open(CACHE_NAME).then(async (cache) => {
        const cachedResponse = await cache.match(request);
        const fetchPromise = fetch(request)
          .then((networkResponse) => {
            if (networkResponse && networkResponse.status === 200) {
              cache.put(request, networkResponse.clone()).catch(() => {});
            }
            return networkResponse;
          })
          .catch(() => cachedResponse);

        return cachedResponse || fetchPromise;
      })
    );
  }
});
