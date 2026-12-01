import crypto from 'node:crypto';

export interface SignedRunSessionPayload {
  sid: string;
  uid: string;
  slug: string;
  seed: number;
  nonce: string;
  exp: number; // unix epoch ms
}

function getSigningSecret(): string {
  return (
    process.env.SESSION_SIGNING_SECRET ||
    process.env.SUPABASE_JWT_SECRET ||
    process.env.NEXT_PUBLIC_SUPABASE_ANON_KEY ||
    'spielcade-dev-session-signing-key-change-in-prod'
  );
}

function base64UrlEncode(input: string | Buffer): string {
  return Buffer.from(input)
    .toString('base64')
    .replace(/\+/g, '-')
    .replace(/\//g, '_')
    .replace(/=+$/g, '');
}

function base64UrlDecode(input: string): string {
  const padded = input.replace(/-/g, '+').replace(/_/g, '/');
  const padLen = (4 - (padded.length % 4)) % 4;
  return Buffer.from(padded + '='.repeat(padLen), 'base64').toString('utf8');
}

export function generateSessionNonce(): string {
  return crypto.randomBytes(16).toString('hex');
}

export function signRunSessionToken(payload: SignedRunSessionPayload): string {
  const body = base64UrlEncode(JSON.stringify(payload));
  const sig = crypto
    .createHmac('sha256', getSigningSecret())
    .update(body)
    .digest();
  return `${body}.${base64UrlEncode(sig)}`;
}

export function verifyRunSessionToken(
  token: string
): { valid: true; payload: SignedRunSessionPayload } | { valid: false; reason: string } {
  if (!token || typeof token !== 'string') {
    return { valid: false, reason: 'Missing session token' };
  }

  const parts = token.split('.');
  if (parts.length !== 2) {
    return { valid: false, reason: 'Malformed session token' };
  }

  const [body, providedSig] = parts;
  const expectedSig = base64UrlEncode(
    crypto.createHmac('sha256', getSigningSecret()).update(body).digest()
  );

  const a = Buffer.from(providedSig);
  const b = Buffer.from(expectedSig);
  if (a.length !== b.length || !crypto.timingSafeEqual(a, b)) {
    return { valid: false, reason: 'Invalid session signature' };
  }

  try {
    const parsed = JSON.parse(base64UrlDecode(body)) as SignedRunSessionPayload;
    if (!parsed.sid || !parsed.uid || !parsed.slug || typeof parsed.seed !== 'number') {
      return { valid: false, reason: 'Incomplete session claims' };
    }
    if (Date.now() > parsed.exp) {
      return { valid: false, reason: 'Session token expired' };
    }
    return { valid: true, payload: parsed };
  } catch {
    return { valid: false, reason: 'Corrupted session payload' };
  }
}
