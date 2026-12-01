import type { Config } from 'tailwindcss';

const config: Config = {
  darkMode: 'class',
  content: [
    './app/**/*.{js,ts,jsx,tsx,mdx}',
    './components/**/*.{js,ts,jsx,tsx,mdx}',
  ],
  theme: {
    extend: {
      fontFamily: {
        sans: ['var(--font-inter)', 'system-ui', 'sans-serif'],
        display: ['var(--font-space-grotesk)', 'var(--font-inter)', 'sans-serif'],
        outfit: ['var(--font-space-grotesk)', 'var(--font-inter)', 'sans-serif'],
        mono: ['var(--font-jetbrains-mono)', 'ui-monospace', 'SFMono-Regular', 'monospace'],
      },
      colors: {
        background: 'var(--background)',
        foreground: 'var(--foreground)',
        obsidian: '#06070B',
        carbon: '#0D0F17',
        graphite: '#151926',
        primary: '#00E5FF',
        accent: '#C8FF00',
        crimson: '#FF2E54',
        warning: '#FFB020',
        danger: '#EF4444',
      },
      fontSize: {
        'fluid-sm': 'clamp(0.8rem, 0.17vw + 0.76rem, 0.89rem)',
        'fluid-base': 'clamp(1rem, 0.34vw + 0.91rem, 1.15rem)',
        'fluid-lg': 'clamp(1.25rem, 0.61vw + 1.1rem, 1.5rem)',
        'fluid-xl': 'clamp(1.56rem, 1vw + 1.31rem, 2.05rem)',
        'fluid-2xl': 'clamp(1.95rem, 1.56vw + 1.56rem, 2.75rem)',
        'fluid-3xl': 'clamp(2.44rem, 2.38vw + 1.85rem, 3.6rem)',
        'fluid-4xl': 'clamp(3.05rem, 3.54vw + 2.17rem, 4.75rem)',
      },
    },
  },
  plugins: [require('@tailwindcss/typography')],
};

export default config;
