import { defineTheme } from '../types'

/** Dark teal fading to navy with aqua accents. */
export default defineTheme({
  id: 'ocean-deep',
  name: 'Ocean Deep',
  description: 'Dark teal sinking into navy, with luminous aqua accents and cool glass.',
  mode: 'dark',
  order: 114,
  tags: ['cool', 'gradient'],
  preview: { bg: '#04161f', surface: '#0b2a38', text: '#e6fbff', accent: '#2de2e6' },
  fonts: { ui: 'outfit', display: 'outfit' },
  tokens: {
    '--accent-rgb': '45 226 230',
    '--accent-2': '#5aa9ff',
    '--on-accent': '#032026',
    '--bg': '#04141d',
    '--bg-2': '#071d29',
    '--bg-3': '#0c2a3a',
    '--app-bg':
      'radial-gradient(1000px 700px at 20% -10%, rgb(14 116 124 / 0.5), transparent 60%), linear-gradient(180deg, #06222c 0%, #05182a 55%, #030c1c 100%)',
    '--panel': 'rgb(8 34 48 / 0.68)',
    '--surface': 'rgb(150 240 255 / 0.05)',
    '--surface-2': 'rgb(150 240 255 / 0.09)',
    '--surface-3': 'rgb(150 240 255 / 0.15)',
    '--border': 'rgb(150 240 255 / 0.12)',
    '--border-strong': 'rgb(150 240 255 / 0.24)',
    '--menu-bg': 'rgb(8 32 46 / 0.94)',
    '--scrim': 'rgb(1 8 16 / 0.6)',
    '--tooltip-bg': 'rgb(8 32 46 / 0.97)',
    '--text': '#e6fbff',
    '--text-2': '#9bc7d3',
    '--text-3': '#7aa6b4',
    '--shadow': '0 10px 34px rgb(0 10 24 / 0.5)',
    '--shadow-lg': '0 28px 64px rgb(0 8 20 / 0.65)',
    '--radius-scale': '1.15',
    '--saturate': '1.3',
    '--success': '#34d399',
  },
  extraCss: `
    {root} .page-title { text-shadow: 0 0 28px rgb(45 226 230 / 0.35); }
  `,
})
