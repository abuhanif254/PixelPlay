'use client';

import React, { useEffect, useState } from 'react';
import Link from 'next/link';
import { usePathname } from 'next/navigation';
import { Menu, X, Trophy, Gamepad2, BookOpen, Cpu, User, LogIn } from 'lucide-react';
import { createClient } from '@/lib/supabase/client';

interface NavUser {
  id: string;
  username?: string;
  avatarUrl?: string;
  level?: number;
}

const NAV_LINKS = [
  { href: '/games', label: 'Originals', Icon: Gamepad2 },
  { href: '/leaderboard', label: 'Arena', Icon: Trophy },
  { href: '/blog', label: 'Devlogs', Icon: BookOpen },
  { href: '/about', label: 'Studio', Icon: Cpu },
];

export default function Navbar() {
  const pathname = usePathname();
  const [user, setUser] = useState<NavUser | null>(null);
  const [mobileOpen, setMobileOpen] = useState(false);

  // Non-blocking deferred auth hydration via requestIdleCallback to protect LCP
  useEffect(() => {
    let cancelled = false;

    const hydrateAuth = async () => {
      try {
        const supabase = createClient();
        const {
          data: { user: authUser },
        } = await supabase.auth.getUser();
        if (!authUser || cancelled) return;

        const { data: profile } = await supabase
          .from('profiles')
          .select('username, avatar_url, level')
          .eq('id', authUser.id)
          .maybeSingle();

        if (!cancelled) {
          setUser({
            id: authUser.id,
            username: profile?.username || authUser.email?.split('@')[0] || 'Pilot',
            avatarUrl: profile?.avatar_url || undefined,
            level: profile?.level || 1,
          });
        }
      } catch {
        // Unauthenticated visitor
      }
    };

    if (typeof window !== 'undefined' && 'requestIdleCallback' in window) {
      const id = (window as any).requestIdleCallback(() => void hydrateAuth(), { timeout: 1500 });
      return () => {
        cancelled = true;
        (window as any).cancelIdleCallback?.(id);
      };
    }

    const timer = setTimeout(() => void hydrateAuth(), 200);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, []);

  if (pathname?.startsWith('/admin')) return null;

  return (
    <header className="fixed top-0 inset-x-0 z-50 h-16 bg-[#06070B]/80 backdrop-blur-xl border-b border-white/[0.07]">
      <div className="max-w-7xl mx-auto h-full px-4 sm:px-6 lg:px-8 flex items-center justify-between">
        {/* Brand Wordmark */}
        <Link href="/" className="flex items-center gap-3 group">
          <div className="w-8 h-8 rounded-lg bg-[#0D0F17] border border-white/15 flex items-center justify-center relative overflow-hidden group-hover:border-[#00E5FF]/60 transition-colors">
            <span className="w-2.5 h-2.5 rounded-sm bg-[#00E5FF] rotate-45 shadow-[0_0_12px_rgba(0,229,255,0.8)]" />
          </div>
          <div className="flex items-baseline gap-2">
            <span className="font-display font-bold text-lg tracking-[0.06em] text-white">
              SPIELCADE
            </span>
            <span className="hidden sm:inline-block text-[10px] font-mono uppercase tracking-widest px-1.5 py-0.5 rounded bg-white/[0.05] text-zinc-400 border border-white/[0.08]">
              2.0
            </span>
          </div>
        </Link>

        {/* Desktop Nav */}
        <nav className="hidden md:flex items-center gap-1">
          {NAV_LINKS.map(({ href, label, Icon }) => {
            const active = pathname === href || (href !== '/' && pathname?.startsWith(href));
            return (
              <Link
                key={href}
                href={href}
                className={`inline-flex items-center gap-2 px-3.5 py-2 rounded-lg text-xs font-mono uppercase tracking-wider transition-colors ${
                  active
                    ? 'text-white bg-white/[0.08] border border-white/10'
                    : 'text-zinc-400 hover:text-white hover:bg-white/[0.04]'
                }`}
              >
                <Icon className="w-3.5 h-3.5" />
                <span>{label}</span>
              </Link>
            );
          })}
        </nav>

        {/* Right Actions */}
        <div className="flex items-center gap-3">
          {user ? (
            <Link
              href="/profile"
              className="inline-flex items-center gap-2.5 pl-1.5 pr-3 py-1 rounded-full bg-white/[0.04] hover:bg-white/[0.08] border border-white/10 transition-colors"
            >
              <div className="w-6 h-6 rounded-full bg-cyan-500/20 border border-cyan-400/40 overflow-hidden flex items-center justify-center text-cyan-300">
                {user.avatarUrl ? (
                  <img src={user.avatarUrl} alt={user.username} className="w-full h-full object-cover" />
                ) : (
                  <User className="w-3.5 h-3.5" />
                )}
              </div>
              <span className="text-xs font-medium text-zinc-200 max-w-[110px] truncate">
                {user.username}
              </span>
              <span className="text-[10px] font-mono text-[#00E5FF] font-bold">
                L{user.level}
              </span>
            </Link>
          ) : (
            <Link
              href="/login"
              className="inline-flex items-center gap-2 px-4 py-2 rounded-lg bg-white text-[#06070B] hover:bg-zinc-200 font-display font-bold text-xs tracking-wide transition-colors"
            >
              <LogIn className="w-3.5 h-3.5" />
              <span>SIGN IN</span>
            </Link>
          )}

          <button
            type="button"
            onClick={() => setMobileOpen((o) => !o)}
            aria-label="Toggle Menu"
            className="md:hidden p-2 rounded-lg text-zinc-300 hover:text-white hover:bg-white/10"
          >
            {mobileOpen ? <X className="w-5 h-5" /> : <Menu className="w-5 h-5" />}
          </button>
        </div>
      </div>

      {/* Mobile Drawer */}
      {mobileOpen && (
        <div className="md:hidden bg-[#0A0C13] border-b border-white/10 px-4 py-4 space-y-1.5">
          {NAV_LINKS.map(({ href, label, Icon }) => (
            <Link
              key={href}
              href={href}
              onClick={() => setMobileOpen(false)}
              className="flex items-center gap-3 px-3.5 py-2.5 rounded-xl text-sm font-mono uppercase tracking-wider text-zinc-300 hover:text-white hover:bg-white/[0.06]"
            >
              <Icon className="w-4 h-4 text-[#00E5FF]" />
              <span>{label}</span>
            </Link>
          ))}
        </div>
      )}
    </header>
  );
}
