import { defineTheme } from '../types'

export default defineTheme({
  id: 'midnight-glass',
  name: 'Midnight Glass',
  description: 'Deep navy with heavy frosted glass and soft blue glows.',
  mode: 'dark',
  order: 10,
  tags: ['glass', 'blue'],
  preview: { bg: '#060b1a', surface: '#101b38', text: '#e8eeff', accent: '#6ea8ff' },
  fonts: { ui: 'inter', display: 'space-grotesk' },
  tokens: {
    '--accent-rgb': '110 168 255',
    '--accent-2': '#a78bfa',
    '--on-accent': '#04112b',
    '--bg': '#060b1a',
    '--bg-2': '#0a1228',
    '--bg-3': '#101a36',
    '--app-bg': 'radial-gradient(1100px 700px at 12% -10%, rgb(70 110 220 / 0.28), transparent 60%), radial-gradient(900px 600px at 100% 110%, rgb(120 80 220 / 0.20), transparent 60%), #060b1a',
    '--panel': 'rgb(14 24 52 / 0.52)',
    '--surface': 'rgb(150 180 255 / 0.06)',
    '--surface-2': 'rgb(150 180 255 / 0.10)',
    '--surface-3': 'rgb(150 180 255 / 0.16)',
    '--hover': 'rgb(150 180 255 / 0.10)',
    '--menu-bg': 'rgb(14 24 52 / 0.82)',
    '--border': 'rgb(170 200 255 / 0.12)',
    '--border-strong': 'rgb(170 200 255 / 0.24)',
    '--text': '#e8eeff',
    '--text-2': '#aebbdd',
    '--text-3': '#7f8fb8',
    '--radius-scale': '1.25',
    '--blur': '40px',
    '--blur-strong': '56px',
    '--saturate': '1.6',
    '--shadow': '0 12px 40px rgb(0 0 0 / 0.45), inset 0 1px 0 rgb(255 255 255 / 0.06)',
    '--shadow-lg': '0 28px 80px rgb(0 0 0 / 0.6), 0 0 60px rgb(80 120 255 / 0.12)',
    '--heading-tracking': '-0.01em',
    '--display-weight': '600',
  },
  extraCss: `
    {root} .page-title { text-shadow: 0 0 28px rgb(var(--accent-rgb) / 0.45); }
    {root} ::-webkit-scrollbar-thumb { box-shadow: 0 0 8px rgb(var(--accent-rgb) / 0.25); }
  `,
})
