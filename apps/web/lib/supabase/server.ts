import { createServerClient } from '@supabase/ssr';
import { createClient as createSupabaseClient, type SupabaseClient } from '@supabase/supabase-js';
import { cookies } from 'next/headers';

let publicClientSingleton: SupabaseClient | null = null;

/**
 * Cookie-free public Supabase client for Server Components and Route Handlers.
 * Allows ISR (`revalidate`) and Cloudflare Edge CDN (`s-maxage`) caching
 * without forcing `Cache-Control: private, no-store`.
 */
export function createPublicClient(): SupabaseClient {
  if (!publicClientSingleton) {
    publicClientSingleton = createSupabaseClient(
      process.env.NEXT_PUBLIC_SUPABASE_URL || 'https://placeholder.supabase.co',
      process.env.NEXT_PUBLIC_SUPABASE_ANON_KEY || 'placeholder',
      {
        auth: {
          persistSession: false,
          autoRefreshToken: false,
          detectSessionInUrl: false,
        },
      }
    );
  }
  return publicClientSingleton;
}

/**
 * Authenticated Next.js 15 Server Client (`await cookies()`).
 */
export async function createClient() {
  const cookieStore = await cookies();

  return createServerClient(
    process.env.NEXT_PUBLIC_SUPABASE_URL || 'https://placeholder.supabase.co',
    process.env.NEXT_PUBLIC_SUPABASE_ANON_KEY || 'placeholder',
    {
      cookies: {
        getAll() {
          return cookieStore.getAll();
        },
        setAll(cookiesToSet) {
          try {
            cookiesToSet.forEach(({ name, value, options }) =>
              cookieStore.set(name, value, options)
            );
          } catch {
            // Called from a Server Component where cookie mutation is handled by middleware.
          }
        },
      },
    }
  );
}
