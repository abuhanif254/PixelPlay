/**
 * Whitelist of trusted first-party & auth avatar image domains.
 * Third-party HTML5 aggregator CDNs (gamemonetize, gamedistribution, gamepix)
 * were permanently removed in Spielcade 2.0 Phase 1.
 */
export const WHITELISTED_IMAGE_DOMAINS = [
  'spielcade.com',
  'cdn.spielcade.com',
  'supabase.co',
  'api.dicebear.com',
  'lh3.googleusercontent.com',
  'avatars.githubusercontent.com',
];

export function isWhitelistedImage(url?: string | null): boolean {
  if (!url || typeof url !== 'string') return false;

  const trimmed = url.trim();
  if (!trimmed) return false;

  if (trimmed.startsWith('/') || trimmed.startsWith('data:') || trimmed.startsWith('blob:')) {
    return true;
  }

  try {
    const parsed = new URL(trimmed);

    if (parsed.protocol !== 'https:') {
      return false;
    }

    const host = parsed.hostname.toLowerCase();

    return WHITELISTED_IMAGE_DOMAINS.some(
      (trusted) => host === trusted || host.endsWith(`.${trusted}`)
    );
  } catch {
    return false;
  }
}
