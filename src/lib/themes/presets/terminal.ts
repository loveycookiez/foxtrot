import { defineTheme } from '../types'

export default defineTheme({
  id: 'terminal',
  name: 'Terminal',
  description: 'Green phosphor on black, monospace everywhere, square corners.',
  mode: 'dark',
  order: 13,
  tags: ['mono', 'retro', 'hacker'],
  accent: 'fixed',
  preview: { bg: '#030a05', surface: '#0a1a0e', text: '#b8f5c4', accent: '#33ff66' },
  fonts: { ui: 'jetbrains-mono', display: 'jetbrains-mono', mono: 'jetbrains-mono' },
  tokens: {
    '--accent-rgb': '51 255 102',
    '--accent-2': '#ffd23f',
    '--on-accent': '#021207',
    '--bg': '#030a05',
    '--bg-2': '#06110a',
    '--bg-3': '#0a1a0e',
    '--app-bg': 'radial-gradient(900px 600px at 50% 0%, rgb(51 255 102 / 0.07), transparent 70%), #030a05',
    '--panel': 'rgb(5 16 9 / 0.94)',
    '--surface': 'rgb(51 255 102 / 0.04)',
    '--surface-2': 'rgb(51 255 102 / 0.08)',
    '--surface-3': 'rgb(51 255 102 / 0.14)',
    '--menu-bg': '#071409',
    '--border': 'rgb(51 255 102 / 0.22)',
    '--border-strong': 'rgb(51 255 102 / 0.5)',
    '--text': '#b8f5c4',
    '--text-2': '#6fd488',
    '--text-3': '#4fa766',
    '--radius-scale': '0',
    '--radius-btn': '0px',
    '--radius-pill': '0px',
    '--radius-cover': '0px',
    '--blur': '0px',
    '--blur-strong': '0px',
    '--shadow': 'none',
    '--shadow-sm': 'none',
    '--shadow-lg': '0 0 0 1px rgb(51 255 102 / 0.4), 0 0 30px rgb(51 255 102 / 0.12)',
    '--font-size': '13px',
    '--heading-weight': '600',
    '--display-weight': '700',
    '--display-tracking': '-0.02em',
    '--label-tracking': '0.1em',
    '--focus-ring': '2px dashed #33ff66',
    '--scrollbar-size': '8px',
  },
  extraCss: `
    {root} .page-title { text-shadow: 0 0 10px rgb(51 255 102 / 0.55); text-transform: lowercase; }
    {root} ::-webkit-scrollbar-thumb { border-radius: 0; }
    {root} .page-title::before { content: '> '; color: var(--accent-2); }
    {root} .page-title::after { content: '_'; margin-left: 2px; animation: fx-term-blink 1.1s steps(1) infinite; }
    @keyframes fx-term-blink { 50% { opacity: 0; } }
    @media (prefers-reduced-motion: reduce) { {root} .page-title::after { animation: none; } }
    {root} ::selection { background: #33ff66; color: #021207; }
  `,
})
