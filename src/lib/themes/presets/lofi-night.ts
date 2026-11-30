import { defineTheme } from '../types'

/** Cozy purple dusk with film grain and soft round shapes. */
export default defineTheme({
  id: 'lofi-night',
  name: 'Lo-fi Night',
  description: 'A cozy purple dusk with soft film grain, round corners and warm peach light.',
  mode: 'dark',
  order: 70,
  tags: ['cozy', 'soft', 'grain'],
  preview: { bg: '#1c1528', surface: '#2a2040', text: '#f2e8ff', accent: '#ff9f80' },
  fonts: { ui: 'outfit', display: 'outfit' },
  tokens: {
    '--accent-rgb': '255 159 128',
    '--accent-2': '#c4a1ff',
    '--on-accent': '#2a1230',
    '--bg': '#1c1528',
    '--bg-2': '#241b34',
    '--bg-3': '#2e2342',
    '--app-bg':
      'radial-gradient(900px 520px at 85% 110%, rgb(var(--accent-rgb) / 0.16), transparent 70%), radial-gradient(800px 500px at 10% -10%, rgb(150 100 230 / 0.22), transparent 70%), linear-gradient(180deg, #261a3a 0%, #1c1528 60%)',
    '--panel': 'rgb(38 28 58 / 0.78)',
    '--surface': 'rgb(255 235 255 / 0.055)',
    '--surface-2': 'rgb(255 235 255 / 0.095)',
    '--surface-3': 'rgb(255 235 255 / 0.15)',
    '--border': 'rgb(240 220 255 / 0.1)',
    '--menu-bg': 'rgb(42 31 64 / 0.96)',
    '--text': '#f4eaff',
    '--text-2': '#c9b8e2',
    '--text-3': '#a08dbd',
    '--radius-scale': '1.5',
    '--shadow': '0 10px 30px rgb(10 4 24 / 0.45)',
    '--blur': '16px',
    '--saturate': '1.1',
    '--heading-weight': '600',
    '--label-transform': 'none',
    '--label-tracking': '0.02em',
    '--t': '260ms',
  },
  extraCss: `
    {root} body::after {
      content: ''; position: fixed; inset: -60px; z-index: 9999; pointer-events: none;
      opacity: 0.09; mix-blend-mode: overlay;
      background-image: url("data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='160' height='160'><filter id='n'><feTurbulence type='fractalNoise' baseFrequency='0.9' numOctaves='2' stitchTiles='stitch'/><feColorMatrix values='0 0 0 0 1  0 0 0 0 1  0 0 0 0 1  0 0 0 1.2 -0.1'/></filter><rect width='100%' height='100%' filter='url(%23n)'/></svg>");
      will-change: transform; contain: strict;
      animation: lofi-grain 1.2s steps(4) infinite;
    }
    @keyframes lofi-grain {
      0% { transform: translate(0, 0); } 25% { transform: translate(-40px, 30px); }
      50% { transform: translate(30px, -50px); } 75% { transform: translate(-20px, -20px); }
      100% { transform: translate(0, 0); }
    }
    @media (prefers-reduced-motion: reduce) { {root} body::after { animation: none; } }
    {root} ::selection { background: rgb(var(--accent-rgb) / 0.35); }
  `,
})
