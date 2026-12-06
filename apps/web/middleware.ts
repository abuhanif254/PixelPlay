import { NextResponse, type NextRequest } from 'next/server'
import { gamesRegistry } from '@spielcade/games/registry'
import { updateSession } from '@/lib/supabase/middleware'

/**
 * Active exclusive 3D WASM game slugs sourced directly from the plugin registry.
 * Any `/games/<slug>` NOT in this allowlist returns HTTP 410 Gone so Googlebot
 * permanently drops all 18,000+ purged legacy URLs without Soft-404 redirect loops.
 */
const ACTIVE_EXCLUSIVE_SLUGS = new Set(
  Object.keys(gamesRegistry).map((slug) => slug.toLowerCase())
)

/**
 * Retired legacy low-value filler blog slugs replaced in Phase 5 by authentic
 * Spielcade 2.0 Rust/WebGPU engineering devlogs. Returning 410 Gone ensures
 * Google drops stale generic posts immediately.
 */
const RETIRED_BLOG_SLUGS = new Set([
  'top-10-adventure-games-2024',
  'beginners-guide-rpg-games',
  'improve-reflexes-action-games',
  'top-10-puzzle-games-2026',
  'how-to-master-arcade-games',
])

const GONE_HTML = `<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <meta name="robots" content="noindex, nofollow" />
  <title>410 Gone — Spielcade 2.0</title>
  <style>
    body{margin:0;min-height:100vh;display:grid;place-items:center;background:#06070b;color:#f3f4f6;font-family:system-ui,-apple-system,sans-serif;padding:24px;text-align:center}
    main{max-width:460px;padding:32px;border:1px solid rgba(255,255,255,.08);border-radius:16px;background:#0e1018}
    h1{margin:0 0 8px;font-size:1.5rem;letter-spacing:-.02em}
    p{margin:0 0 20px;color:#9ca3af;font-size:.95rem;line-height:1.6}
    a{display:inline-block;padding:10px 20px;border-radius:10px;background:#f3f4f6;color:#06070b;text-decoration:none;font-weight:700;font-size:.875rem}
  </style>
</head>
<body>
  <main>
    <h1>410 — Legacy Page Permanently Removed</h1>
    <p>Spielcade has retired its legacy third-party catalog and is transitioning to exclusive, custom-built 3D WebAssembly originals.</p>
    <a href="/">Visit Spielcade</a>
  </main>
</body>
</html>`

function goneResponse(): NextResponse {
  return new NextResponse(GONE_HTML, {
    status: 410,
    headers: {
      'Content-Type': 'text/html; charset=utf-8',
      'X-Robots-Tag': 'noindex, nofollow',
      'Cache-Control': 'public, max-age=86400, s-maxage=604800',
      'CDN-Cache-Control': 'public, max-age=604800',
      'Cloudflare-CDN-Cache-Control': 'public, max-age=604800',
    },
  })
}

export async function middleware(request: NextRequest) {
  const { pathname } = request.nextUrl

  // 1. Single-Hop Canonical Host (www.* -> apex) & Path Case Normalization
  // Exclude %XX percent-encoded hex sequences (RFC 3986 uppercases %XX).
  const host =
    request.headers.get('x-forwarded-host') ||
    request.headers.get('host') ||
    request.nextUrl.host ||
    ''
  const isWww = host.startsWith('www.')

  const isCaseNormalizedRoute =
    !pathname.startsWith('/api') && !pathname.startsWith('/_next')

  const pathnameWithoutPercent = pathname.replace(/%[0-9A-Fa-f]{2}/g, '')
  const hasUppercaseAscii =
    isCaseNormalizedRoute && /[A-Z]/.test(pathnameWithoutPercent)

  if (isWww || hasUppercaseAscii) {
    const url = request.nextUrl.clone()
    if (isWww) {
      url.host = host.replace(/^www\./, '')
      url.protocol = 'https:'
    }
    if (hasUppercaseAscii) {
      const normalizedPathname = pathname.replace(
        /%[0-9A-Fa-f]{2}|[A-Z]+/g,
        (match) => (match.startsWith('%') ? match.toUpperCase() : match.toLowerCase())
      )
      if (normalizedPathname === pathname && !isWww) {
        return NextResponse.next()
      }
      url.pathname = normalizedPathname
    }
    return NextResponse.redirect(url, 301)
  }

  // 2. Permanent 410 Gone: Cloudflare artifacts & malformed Base64 root hashes
  if (pathname.startsWith('/cdn-cgi/')) {
    return goneResponse()
  }

  const isMalformedRootHash =
    pathname.length > 35 &&
    !pathname.slice(1).includes('/') &&
    (/[=\s\n%]/.test(pathname) || /^[a-zA-Z0-9+/=]{35,}$/.test(pathname.slice(1)))

  if (isMalformedRootHash) {
    return goneResponse()
  }

  // 3. Permanent 410 Gone: Retired Aggregator Namespaces & Legacy 18,000+ Game URLs
  if (
    pathname === '/embed' ||
    pathname.startsWith('/embed/') ||
    pathname === '/tag' ||
    pathname.startsWith('/tag/') ||
    pathname === '/tags' ||
    pathname.startsWith('/tags/') ||
    pathname === '/category' ||
    pathname.startsWith('/category/') ||
    pathname === '/categories' ||
    pathname.startsWith('/categories/') ||
    pathname === '/game' ||
    pathname.startsWith('/game/') ||
    pathname === '/play' ||
    pathname.startsWith('/play/') ||
    pathname === '/genres' ||
    pathname.startsWith('/genres/') ||
    pathname.startsWith('/admin/games/import')
  ) {
    return goneResponse()
  }

  // Retired /games/* subroutes & purged legacy game slugs
  if (pathname.startsWith('/games/')) {
    const segments = pathname.split('/').filter(Boolean)
    const slugSegment = (segments[1] || '').toLowerCase()

    // Consolidated Dhaka Horizon open-world sandbox lives directly inside Spielcade's single flagship game.
    if (slugSegment === 'dhaka-horizon') {
      const url = request.nextUrl.clone()
      url.pathname = '/games/cyber-canyon-drift'
      url.search = ''
      return NextResponse.redirect(url, 301)
    }

    // Explicitly retired sub-hubs (tags, alphabetical, category, search, new)
    // and any legacy game slug not registered in the active exclusive plugin registry.
    if (!slugSegment || !ACTIVE_EXCLUSIVE_SLUGS.has(slugSegment)) {
      return goneResponse()
    }
  }

  // Retired legacy generic filler blog slugs -> 410 Gone
  if (pathname.startsWith('/blog/')) {
    const segments = pathname.split('/').filter(Boolean)
    const blogSlug = (segments[1] || '').toLowerCase()
    if (RETIRED_BLOG_SLUGS.has(blogSlug)) {
      return goneResponse()
    }
  }

  // Legacy /search route -> canonical catalog without spam query params
  if (pathname === '/search') {
    const url = request.nextUrl.clone()
    url.pathname = '/games'
    url.search = ''
    return NextResponse.redirect(url, 301)
  }

  // 4. Non-HTML OpenGraph / Twitter Image Preview Endpoints: attach noindex
  if (
    pathname.endsWith('/opengraph-image') ||
    pathname.endsWith('/twitter-image')
  ) {
    const res = NextResponse.next()
    res.headers.set('X-Robots-Tag', 'noindex, nofollow')
    return res
  }

  // 5. Ultra Fast-Path: Static SEO, feeds, OG APIs
  if (
    pathname === '/sitemap.xml' ||
    pathname === '/robots.txt' ||
    pathname === '/ads.txt' ||
    pathname === '/feed.xml' ||
    pathname.startsWith('/api/search') ||
    pathname.startsWith('/api/og') ||
    pathname.startsWith('/api/indexnow')
  ) {
    return NextResponse.next()
  }

  // 6. Protected Route Authentication & Edge Caching
  const isAdminRoute = pathname.startsWith('/admin')
  const isProtectedProfile =
    pathname === '/profile' ||
    pathname.startsWith('/profile/achievements') ||
    pathname.startsWith('/profile/activity') ||
    pathname.startsWith('/profile/favorites') ||
    pathname.startsWith('/profile/history') ||
    pathname.startsWith('/profile/recent') ||
    pathname.startsWith('/profile/settings')
  const isProtectedRoute =
    isProtectedProfile || pathname.startsWith('/studio') || isAdminRoute

  const hasAuthCookie = request.cookies
    .getAll()
    .some((c) => c.name.includes('-auth-token') || c.name.startsWith('sb-'))

  if (pathname.startsWith('/developers/') && pathname !== '/developers') {
    const url = request.nextUrl.clone()
    url.pathname = '/developers'
    url.search = ''
    return NextResponse.redirect(url, 301)
  }

  if (!hasAuthCookie && (pathname === '/studio' || pathname.startsWith('/studio/'))) {
    const url = request.nextUrl.clone()
    url.pathname = '/developers'
    return NextResponse.redirect(url, 301)
  }

  if (!hasAuthCookie && isProtectedRoute) {
    const url = request.nextUrl.clone()
    url.pathname = '/login'
    return NextResponse.redirect(url)
  }

  if (!hasAuthCookie && !isProtectedRoute) {
    const response = NextResponse.next()

    if (isProtectedProfile) {
      response.headers.set('X-Robots-Tag', 'noindex, nofollow')
    }

    if (!pathname.startsWith('/api') && !pathname.startsWith('/auth')) {
      const cacheDirective =
        'public, max-age=60, s-maxage=3600, stale-while-revalidate=86400'
      response.headers.set('Cache-Control', cacheDirective)
      response.headers.set(
        'CDN-Cache-Control',
        'public, max-age=3600, stale-while-revalidate=86400'
      )
      response.headers.set(
        'Cloudflare-CDN-Cache-Control',
        'public, max-age=3600, stale-while-revalidate=86400'
      )
    }
    return response
  }

  return await updateSession(request)
}

export const config = {
  matcher: [
    /*
     * Match all request paths except static framework files and static assets.
     * Note: legacy `/sitemap/*` URLs are handled by `app/sitemap/[...legacy]/route.ts` (410 Gone).
     */
    '/((?!_next/static|_next/image|favicon\\.ico|sw\\.js|manifest\\.json|ads\\.txt|robots\\.txt|sitemap\\.xml|sitemap/|feed\\.xml|.*\\.(?:svg|png|jpg|jpeg|gif|webp|ico|js|css|txt|xml|json|woff2?)$).*)',
  ],
}
