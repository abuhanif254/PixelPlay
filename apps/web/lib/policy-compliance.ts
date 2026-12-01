import { gamesRegistry } from '@spielcade/games/registry';

/**
 * Spielcade 2.0 Exclusive Original Content & Publisher Policy Guard
 * Ensures only original, non-infringing first-party titles are surfaced.
 */

export const FORBIDDEN_TRADEMARK_PATTERNS: readonly string[] = [
  'mario',
  'pokemon',
  'minecraft',
  'grand theft auto',
  'subway surfer',
  'spider-man',
  'spiderman',
  'batman',
  'roblox',
  'among us',
  'among-us',
  'fortnite',
  'brawl stars',
  'clash royale',
  'clash of clans',
  'pubg',
  'call of duty',
  'super mario',
  'geometry dash',
  'five nights at freddy',
  'fnaf',
  'poppy playtime',
  'skibidi',
  'squid game',
  'angry birds',
];

export function isPolicyCompliantGame(
  game:
    | {
        title?: string | null;
        slug?: string | null;
        source_url?: string | null;
      }
    | null
    | undefined
): boolean {
  if (!game) return false;

  const titleLower = (game.title || '').toLowerCase();
  const slugLower = (game.slug || '').toLowerCase();

  for (const pattern of FORBIDDEN_TRADEMARK_PATTERNS) {
    if (titleLower.includes(pattern) || slugLower.includes(pattern)) {
      return false;
    }
  }

  if (/\bgta\b/i.test(titleLower) || /\bgta\b/i.test(slugLower)) {
    return false;
  }
  if (/\bsonic\b/i.test(titleLower) || /\bsonic\b/i.test(slugLower)) {
    return false;
  }

  // First-party exclusive WASM games registered in @spielcade/games/registry do not require an external iframe source_url.
  const isRegisteredOriginal = Boolean(slugLower && gamesRegistry[slugLower]);
  if (!isRegisteredOriginal && game.source_url !== undefined) {
    if (typeof game.source_url !== 'string' || game.source_url.trim() === '') {
      return false;
    }
  }

  return true;
}
