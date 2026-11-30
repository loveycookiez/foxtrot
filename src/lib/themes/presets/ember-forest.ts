import { defineTheme } from '../types'

export default defineTheme({
  id: 'ember-forest',
  name: 'Ember Forest',
  description: 'Dark moss greens lit by a warm amber campfire glow.',
  mode: 'dark',
  order: 15,
  tags: ['warm', 'nature', 'green'],
  preview: { bg: '#0c120d', surface: '#18241a', text: '#eef0e4', accent: '#f0a52e' },
  fonts: { ui: 'inter', display: 'fraunces' },
  tokens: {
    '--accent-rgb': '240 165 46',
    '--accent-2': '#9bc46a',
    '--on-accent': '#1d1203',
    '--bg': '#0c120d',
    '--bg-2': '#111a12',
    '--bg-3': '#18241a',
    '--app-bg': 'radial-gradient(900px 560px at 85% 110%, rgb(240 165 46 / 0.14), transparent 62%), radial-gradient(900px 600px at 0% -10%, rgb(90 140 80 / 0.18), transparent 60%), #0c120d',
    '--panel': 'rgb(20 32 22 / 0.74)',
    '--surface': 'rgb(220 240 190 / 0.05)',
    '--surface-2': 'rgb(220 240 190 / 0.09)',
    '--surface-3': 'rgb(220 240 190 / 0.14)',
    '--menu-bg': 'rgb(20 32 22 / 0.95)',
    '--border': 'rgb(220 240 190 / 0.1)',
    '--border-strong': 'rgb(240 165 46 / 0.35)',
    '--text': '#eef0e4',
    '--text-2': '#b4bea6',
    '--text-3': '#8a977f',
    '--radius-scale': '1.1',
    '--shadow': '0 10px 32px rgb(0 0 0 / 0.45)',
    '--display-weight': '600',
    '--display-tracking': '-0.01em',
    '--label-tracking': '0.1em',
  },
  extraCss: `
    {root} .page-title { text-shadow: 0 2px 24px rgb(240 165 46 / 0.3); }
  `,
})
