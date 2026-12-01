import React from 'react';
import Link from 'next/link';
import { Home, Gamepad2, Trophy, Sparkles } from 'lucide-react';
import type { Metadata } from 'next';

export const metadata: Metadata = {
  title: '404 — Page Not Found | Spielcade',
  description: 'The requested page could not be found on Spielcade.',
  robots: { index: false, follow: false },
};

export default function NotFound() {
  return (
    <div className="min-h-screen bg-slate-50 dark:bg-[#06070B] pt-28 pb-20 px-4 transition-colors relative overflow-hidden">
      <div className="max-w-xl mx-auto text-center relative z-10">
        <div className="inline-flex items-center gap-2 px-3 py-1 rounded-full bg-indigo-500/10 border border-indigo-500/20 text-indigo-600 dark:text-indigo-400 text-xs font-bold uppercase tracking-wider mb-5">
          <Sparkles size={13} />
          <span>404 • Route Not Found</span>
        </div>

        <h1 className="text-4xl sm:text-5xl font-black font-outfit text-slate-900 dark:text-white tracking-tight mb-4">
          Signal Lost
        </h1>

        <p className="text-slate-600 dark:text-slate-400 text-sm sm:text-base max-w-md mx-auto mb-10 leading-relaxed">
          This route does not exist or belonged to our retired legacy catalog. Spielcade is now exclusively dedicated to custom-built 3D WebAssembly originals.
        </p>

        <div className="flex flex-wrap items-center justify-center gap-3">
          <Link
            href="/"
            className="flex items-center gap-2 px-5 py-2.5 bg-indigo-600 hover:bg-indigo-500 text-white text-xs sm:text-sm font-bold rounded-xl shadow-md transition-all"
          >
            <Home size={15} />
            <span>Return Home</span>
          </Link>
          <Link
            href="/games"
            className="flex items-center gap-2 px-5 py-2.5 bg-white dark:bg-[#0E1018] hover:bg-slate-100 dark:hover:bg-white/10 border border-slate-200 dark:border-white/10 text-slate-700 dark:text-slate-200 text-xs sm:text-sm font-semibold rounded-xl transition-all"
          >
            <Gamepad2 size={15} className="text-indigo-500" />
            <span>Exclusive Originals</span>
          </Link>
          <Link
            href="/leaderboard"
            className="flex items-center gap-2 px-5 py-2.5 bg-white dark:bg-[#0E1018] hover:bg-slate-100 dark:hover:bg-white/10 border border-slate-200 dark:border-white/10 text-slate-700 dark:text-slate-200 text-xs sm:text-sm font-semibold rounded-xl transition-all"
          >
            <Trophy size={15} className="text-amber-500" />
            <span>Global Leaderboard</span>
          </Link>
        </div>
      </div>
    </div>
  );
}
