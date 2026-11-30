import { defineTheme } from '../types'

export default defineTheme({
  id: 'synthwave',
  name: 'Synthwave',
  description: 'Neon magenta and cyan over a dark purple horizon.',
  mode: 'dark',
  order: 12,
  tags: ['retro', 'neon', 'vivid'],
  accent: 'fixed',
  preview: { bg: '#130a26', surface: '#241046', text: '#fbeaff', accent: '#ff3ea5' },
  fonts: { ui: 'outfit', display: 'space-grotesk', mono: 'jetbrains-mono' },
  tokens: {
    '--accent-rgb': '255 62 165',
    '--accent-2': '#22e4ff',
    '--on-accent': '#1a0620',
    '--bg': '#130a26',
    '--bg-2': '#1a0d33',
    '--bg-3': '#241046',
    '--app-bg': 'linear-gradient(rgb(255 62 165 / 0.10) 1px, transparent 1px) 0 100% / 100% 44px no-repeat, radial-gradient(900px 520px at 50% -10%, rgb(255 62 165 / 0.25), transparent 65%), radial-gradient(800px 500px at 100% 100%, rgb(34 228 255 / 0.16), transparent 60%), #130a26',
    '--panel': 'rgb(36 16 70 / 0.66)',
    '--surface': 'rgb(255 140 255 / 0.06)',
    '--surface-2': 'rgb(255 140 255 / 0.11)',
    '--surface-3': 'rgb(255 140 255 / 0.17)',
    '--menu-bg': 'rgb(30 13 58 / 0.94)',
    '--border': 'rgb(255 120 230 / 0.2)',
    '--border-strong': 'rgb(34 228 255 / 0.45)',
    '--text': '#fbeaff',
    '--text-2': '#ceb0ee',
    '--text-3': '#a088c6',
    '--radius-scale': '1.1',
    '--blur': '28px',
    '--shadow': '0 10px 36px rgb(0 0 0 / 0.5), 0 0 24px rgb(255 62 165 / 0.12)',
    '--shadow-lg': '0 24px 70px rgb(0 0 0 / 0.6), 0 0 50px rgb(255 62 165 / 0.2)',
    '--display-weight': '700',
    '--display-tracking': '0.01em',
    '--label-tracking': '0.16em',
    '--focus-ring': '2px solid #22e4ff',
  },
  extraCss: `
    {root} .page-title { text-transform: uppercase; letter-spacing: 0.06em; background: linear-gradient(90deg, #ff6ec7, #22e4ff); -webkit-background-clip: text; background-clip: text; color: transparent; filter: drop-shadow(0 0 14px rgb(255 62 165 / 0.55)); }
    {root} h1:not(.page-title), {root} h2:not(.page-title) { text-shadow: 0 0 18px rgb(255 62 165 / 0.35); }
    {root} ::-webkit-scrollbar-thumb { background: linear-gradient(#ff3ea5, #22e4ff); }
  `,
})
