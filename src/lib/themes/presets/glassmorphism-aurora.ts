import { defineTheme } from '../types'

/** Slow drifting aurora wallpaper behind heavily frosted glass panels. */
export default defineTheme({
  id: 'glassmorphism-aurora',
  name: 'Glass Aurora',
  description: 'A slow northern-lights wallpaper drifting behind deeply frosted glass.',
  mode: 'dark',
  order: 50,
  tags: ['glass', 'animated', 'vivid'],
  preview: { bg: '#070b1c', surface: '#16213f', text: '#f2f6ff', accent: '#5eead4' },
  fonts: { ui: 'outfit', display: 'outfit' },
  tokens: {
    '--accent-rgb': '94 234 212',
    '--accent-2': '#a78bfa',
    '--on-accent': '#04161a',
    '--bg': '#070b1c',
    '--bg-2': '#0c1230',
    '--bg-3': '#141c42',
    '--app-bg':
      'radial-gradient(ellipse 60% 50% at 18% 20%, rgb(52 211 153 / 0.42), transparent 70%), radial-gradient(ellipse 55% 60% at 82% 15%, rgb(129 140 248 / 0.40), transparent 70%), radial-gradient(ellipse 50% 45% at 65% 85%, rgb(217 70 239 / 0.28), transparent 70%), radial-gradient(ellipse 45% 50% at 10% 90%, rgb(34 211 238 / 0.26), transparent 70%), #070b1c',
    '--panel': 'rgb(16 24 54 / 0.34)',
    '--surface': 'rgb(255 255 255 / 0.07)',
    '--surface-2': 'rgb(255 255 255 / 0.12)',
    '--surface-3': 'rgb(255 255 255 / 0.18)',
    '--hover': 'rgb(255 255 255 / 0.12)',
    '--border': 'rgb(255 255 255 / 0.16)',
    '--border-strong': 'rgb(255 255 255 / 0.28)',
    '--menu-bg': 'rgb(14 20 48 / 0.78)',
    '--tooltip-bg': 'rgb(14 20 48 / 0.92)',
    '--scrim': 'rgb(4 6 20 / 0.5)',
    '--card-bg': 'rgb(255 255 255 / 0.07)',
    '--text': '#f4f7ff',
    '--text-2': '#c0cae6',
    '--text-3': '#98a5c9',
    '--blur': '44px',
    '--blur-strong': '56px',
    '--saturate': '1.8',
    '--radius-scale': '1.25',
    '--shadow': '0 10px 40px rgb(0 0 20 / 0.4), inset 0 1px 0 rgb(255 255 255 / 0.12)',
    '--shadow-lg': '0 30px 80px rgb(0 0 20 / 0.55), inset 0 1px 0 rgb(255 255 255 / 0.14)',
  },
  extraCss: `
    {root} .app { isolation: isolate; background: #070b1c; }
    {root} .app::before {
      content: ''; position: fixed; inset: -18%; z-index: -1; pointer-events: none;
      background: var(--app-bg); will-change: transform;
      animation: aurora-drift 56s ease-in-out infinite alternate;
    }
    @keyframes aurora-drift {
      0%   { transform: translate3d(-4%, -3%, 0) rotate(0deg) scale(1); }
      50%  { transform: translate3d(5%, 2%, 0) rotate(4deg) scale(1.08); }
      100% { transform: translate3d(-2%, 5%, 0) rotate(-3deg) scale(1.02); }
    }
    @media (prefers-reduced-motion: reduce) { {root} .app::before { animation: none; will-change: auto; } }
    {root} ::selection { background: rgb(var(--accent-rgb) / 0.35); }
  `,
})
