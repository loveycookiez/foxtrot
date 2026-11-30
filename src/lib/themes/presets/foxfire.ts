import { defineTheme } from '../types'

/**
 * The original Foxtrot dark look. The base tokens in src/app.css are this theme, so the values
 * here only restate the colour palette (handy as a template for new dark themes).
 */
export default defineTheme({
  id: 'foxfire',
  name: 'Foxfire',
  description: 'The classic Foxtrot look: deep ink glass with a warm ember glow.',
  mode: 'dark',
  order: 0,
  tags: ['default'],
  preview: { bg: '#09090d', surface: '#16161f', text: '#f3f3f8', accent: '#f26a28' },
  fonts: { ui: 'inter' },
  tokens: {
    '--accent-rgb': '242 106 40',
    '--bg': '#09090d',
    '--bg-2': '#0e0e14',
    '--bg-3': '#15151d',
    '--panel': 'rgb(20 20 28 / 0.72)',
    '--surface': 'rgb(255 255 255 / 0.045)',
    '--surface-2': 'rgb(255 255 255 / 0.08)',
    '--surface-3': 'rgb(255 255 255 / 0.13)',
    '--border': 'rgb(255 255 255 / 0.08)',
    '--menu-bg': 'rgb(28 28 38 / 0.92)',
    '--text': '#f3f3f8',
    '--text-2': '#a6a6b6',
    '--text-3': '#70707f',
  },
})
