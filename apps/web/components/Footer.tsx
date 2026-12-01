'use client';

import React from 'react';
import Link from 'next/link';
import { usePathname } from 'next/navigation';
import { ShieldCheck, Cpu, Globe } from 'lucide-react';
import { openConsentModal } from '@/lib/consent';

export default function Footer() {
  const pathname = usePathname();
  if (pathname?.startsWith('/admin')) return null;

  return (
    <footer className="bg-[#06070B] border-t border-white/[0.07] mt-auto">
      <div className="max-w-7xl mx-auto px-4 sm:px-6 lg:px-8 py-14">
        <div className="grid grid-cols-1 md:grid-cols-12 gap-10 pb-10 border-b border-white/[0.07]">
          {/* Studio Identity */}
          <div className="md:col-span-5 space-y-4">
            <Link href="/" className="inline-flex items-center gap-2.5">
              <span className="w-2.5 h-2.5 rounded-sm bg-[#00E5FF] rotate-45 shadow-[0_0_12px_rgba(0,229,255,0.8)]" />
              <span className="font-display font-bold text-lg tracking-[0.08em] text-white">
                SPIELCADE
              </span>
            </Link>
            <p className="text-sm text-zinc-400 leading-relaxed max-w-sm">
              An independent 3D WebAssembly &amp; WebGPU gaming studio crafting exclusive, locked-60fps browser originals with cryptographically verified global leaderboards.
            </p>
            <div className="flex flex-wrap gap-2 pt-1">
              <span className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-white/[0.03] border border-white/[0.07] text-[11px] font-mono text-zinc-300">
                <Cpu className="w-3.5 h-3.5 text-[#00E5FF]" />
                Rust + wgpu
              </span>
              <span className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-white/[0.03] border border-white/[0.07] text-[11px] font-mono text-zinc-300">
                <ShieldCheck className="w-3.5 h-3.5 text-emerald-400" />
                100% Original
              </span>
              <span className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-white/[0.03] border border-white/[0.07] text-[11px] font-mono text-zinc-300">
                <Globe className="w-3.5 h-3.5 text-zinc-400" />
                Cloudflare Edge
              </span>
            </div>
          </div>

          {/* Platform */}
          <div className="md:col-span-3 space-y-3">
            <h3 className="text-xs font-mono font-semibold uppercase tracking-widest text-zinc-500">
              Platform
            </h3>
            <ul className="space-y-2.5 text-sm text-zinc-400">
              <li><Link href="/games" className="hover:text-white transition-colors">Exclusive Originals</Link></li>
              <li><Link href="/leaderboard" className="hover:text-white transition-colors">Global Arena</Link></li>
              <li><Link href="/blog" className="hover:text-white transition-colors">Engineering Devlogs</Link></li>
              <li><Link href="/about" className="hover:text-white transition-colors">About Spielcade</Link></li>
            </ul>
          </div>

          {/* Legal & Support */}
          <div className="md:col-span-4 space-y-3">
            <h3 className="text-xs font-mono font-semibold uppercase tracking-widest text-zinc-500">
              Trust &amp; Legal
            </h3>
            <ul className="space-y-2.5 text-sm text-zinc-400">
              <li><Link href="/contact" className="hover:text-white transition-colors">Contact Studio</Link></li>
              <li><Link href="/privacy" className="hover:text-white transition-colors">Privacy Policy</Link></li>
              <li><Link href="/terms" className="hover:text-white transition-colors">Terms of Service</Link></li>
              <li><Link href="/cookies" className="hover:text-white transition-colors">Cookie Policy</Link></li>
              <li>
                <button
                  type="button"
                  onClick={() => openConsentModal()}
                  className="hover:text-white transition-colors cursor-pointer underline underline-offset-4 decoration-zinc-700"
                >
                  Cookie Preferences
                </button>
              </li>
            </ul>
          </div>
        </div>

        <div className="pt-8 flex flex-col sm:flex-row items-center justify-between gap-4 text-xs font-mono text-zinc-500">
          <p>© {new Date().getFullYear()} Spielcade Studio. All originals engineered in-house.</p>
          <p>
            Engineered by{' '}
            <a
              href="https://abuhanifmia.com"
              target="_blank"
              rel="noopener noreferrer"
              className="text-zinc-300 hover:text-[#00E5FF] transition-colors"
            >
              MD Abu Hanif Mia
            </a>
          </p>
        </div>
      </div>
    </footer>
  );
}
