import React from 'react';
import { Search } from 'lucide-react';
import Image from 'next/image';

import Link from 'next/link';

export default function BlogHero() {
  const topics = ['Engine Engineering', 'Web Performance', 'Security & Backend', 'Game Design'];

  return (
    <div className="relative w-full bg-[#06070B] border-b border-white/[0.07] overflow-hidden">
      {/* Background glow effects */}
      <div className="absolute top-0 right-0 w-96 h-96 bg-[#00E5FF]/15 blur-[120px] rounded-full pointer-events-none" />
      <div className="absolute bottom-0 left-0 w-64 h-64 bg-[#C8FF00]/10 blur-[100px] rounded-full pointer-events-none" />

      <div className="flex flex-col md:flex-row items-center justify-between py-10 md:py-14 px-4 md:px-6 lg:px-8 max-w-[1400px] mx-auto relative z-10">
        
        {/* Left Content */}
        <div className="w-full md:w-1/2 flex flex-col gap-4 mb-6 md:mb-0">
          <div className="inline-block px-3 py-1 bg-[#00E5FF]/15 border border-[#00E5FF]/30 text-[#00E5FF] text-xs font-mono font-bold rounded-lg w-fit tracking-wider uppercase">
            SPIELCADE DEVLOGS
          </div>
          
          <h1 className="text-3xl md:text-4xl lg:text-5xl font-display font-bold text-white leading-tight">
            Engineering 3D Web <br />
            <span className="text-transparent bg-clip-text bg-gradient-to-r from-[#00E5FF] to-[#C8FF00]">
              At Native Speed
            </span>
          </h1>
          
          <p className="text-zinc-400 text-sm md:text-base max-w-md leading-relaxed">
            First-party architecture breakdowns on Rust, WebAssembly, WebGPU shaders, anti-cheat verification, and flagship Spielcade Originals.
          </p>

          {/* Search Bar Form */}
          <form action="/blog" method="GET" className="relative flex items-center mt-2 max-w-md">
            <div className="absolute left-4 text-gray-400 dark:text-gray-500">
              <Search size={18} />
            </div>
            <input 
              type="text" 
              name="q"
              placeholder="Search blog articles..." 
              className="w-full bg-white dark:bg-[#111228] border border-gray-200 dark:border-white/10 text-gray-900 dark:text-white text-sm rounded-xl py-3.5 pl-12 pr-24 focus:outline-none focus:border-[#6366F1] transition-colors placeholder:text-gray-400 dark:placeholder:text-gray-500 shadow-sm"
            />
            <button type="submit" className="absolute right-2 px-4 py-1.5 bg-[#6366F1] hover:bg-[#5457DF] text-white text-sm font-bold rounded-lg transition-colors">
              Search
            </button>
          </form>

          {/* Popular Topics */}
          <div className="flex flex-wrap items-center gap-3 mt-4">
            <span className="text-xs text-gray-600 dark:text-gray-500 font-bold uppercase tracking-wider">Popular Topics:</span>
            {topics.map((topic, i) => (
              <Link 
                key={i} 
                href={`/blog?category=${encodeURIComponent(topic)}`}
                className="text-xs text-gray-600 dark:text-gray-400 hover:text-gray-900 dark:hover:text-white px-3 py-1 rounded-full border border-gray-300 dark:border-white/10 hover:border-[#6366F1] bg-transparent hover:bg-gray-100 dark:hover:bg-[#6366F1]/10 transition-colors"
              >
                {topic}
              </Link>
            ))}
          </div>
        </div>

        {/* Right Flagship Cover Preview */}
        <div className="w-full md:w-1/2 flex justify-center md:justify-end">
          <div className="relative w-full max-w-[420px] aspect-video rounded-2xl overflow-hidden border border-white/10 shadow-[0_20px_60px_rgba(0,229,255,0.18)]">
            <Image
              src="/games/cyber-canyon-drift/cover.webp"
              alt="Cyber-Canyon Drift — Rust and WebGPU 3D Original"
              width={640}
              height={360}
              priority
              className="w-full h-full object-cover"
            />
          </div>
        </div>

      </div>
    </div>
  );
}
