import { defineTheme } from '../types'

/** Rainy night in the neon city. */
export default defineTheme({
  id: 'tokyo-neon',
  name: 'Tokyo Neon',
  description: 'Rain on a deep indigo night, lit by neon pink and teal signs.',
  mode: 'dark',
  order: 90,
  tags: ['neon', 'city', 'cjk'],
  preview: { bg: '#0b0a20', surface: '#1a1642', text: '#ebe9ff', accent: '#ff3da0' },
  fonts: { ui: 'noto-sans-jp', display: 'noto-sans-jp', mono: 'jetbrains-mono' },
  tokens: {
    '--accent-rgb': '255 61 160',
    '--accent-2': '#19e6d0',
    '--on-accent': '#1a0414',
    '--bg': '#0b0a20',
    '--bg-2': '#110f2c',
    '--bg-3': '#181540',
    '--app-bg':
      'radial-gradient(700px 420px at 100% 0%, rgb(25 230 208 / 0.14), transparent 70%), radial-gradient(800px 480px at 0% 105%, rgb(var(--accent-rgb) / 0.2), transparent 70%), linear-gradient(180deg, #0f0c2c, #0b0a20)',
    '--panel': 'rgb(18 15 48 / 0.74)',
    '--surface': 'rgb(170 160 255 / 0.065)',
    '--surface-2': 'rgb(170 160 255 / 0.11)',
    '--surface-3': 'rgb(170 160 255 / 0.17)',
    '--border': 'rgb(150 140 255 / 0.16)',
    '--border-strong': 'rgb(255 61 160 / 0.4)',
    '--menu-bg': 'rgb(20 17 54 / 0.95)',
    '--text': '#eceaff',
    '--text-2': '#b0acdf',
    '--text-3': '#8c88c6',
    '--danger': '#ff5c7a',
    '--success': '#19e6a0',
    '--warn': '#ffc247',
    '--radius-scale': '0.9',
    '--shadow': '0 8px 32px rgb(0 0 20 / 0.5), 0 0 0 1px rgb(150 140 255 / 0.08)',
    '--line-height': '1.5',
    '--label-tracking': '0.16em',
    '--play-bg': '#ff3da0',
    '--play-fg': '#1a0414',
    '--focus-ring': '2px solid #19e6d0',
    '--slider-thumb': '#19e6d0',
  },
  extraCss: `
    {root} .page-title { text-shadow: 0 0 22px rgb(var(--accent-rgb) / 0.55), 0 0 2px rgb(var(--accent-rgb) / 0.8); }
    {root} body::before {
      content: ''; position: fixed; inset: -200px 0 0 0; z-index: 9998; pointer-events: none; opacity: 0.35;
      background-image:
        repeating-linear-gradient(104deg, transparent 0 46px, rgb(170 190 255 / 0.07) 46px 47px, transparent 47px 91px),
        repeating-linear-gradient(104deg, transparent 0 77px, rgb(25 230 208 / 0.06) 77px 78px, transparent 78px 143px);
      background-size: 100% 200px;
      will-change: transform; contain: strict;
      animation: tokyo-rain 1.4s linear infinite;
    }
    @keyframes tokyo-rain { from { transform: translate3d(0, 0, 0); } to { transform: translate3d(0, 200px, 0); } }
    @media (prefers-reduced-motion: reduce) { {root} body::before { animation: none; } }
    {root} ::selection { background: rgb(var(--accent-rgb) / 0.4); }
  `,
})
