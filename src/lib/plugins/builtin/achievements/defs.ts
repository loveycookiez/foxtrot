import { Disc3, Flame, Trophy, Moon, Timer, Compass, Library, Heart } from '@lucide/svelte'
import type { Component } from 'svelte'

export type BadgeId = 'century' | 'thousand' | 'night-owl' | 'marathon' | 'explorer' | 'streak' | 'collector' | 'devoted'

export interface BadgeDef {
  id: BadgeId
  name: string
  blurb: string
  icon: Component<any>
  goal: number
  /** How a progress number is shown, e.g. "62 / 100 plays". */
  unit: string
  hue: number
}

export const BADGES: readonly BadgeDef[] = [
  { id: 'century', name: 'Century', blurb: 'Play 100 songs', icon: Disc3, goal: 100, unit: 'plays', hue: 28 },
  { id: 'thousand', name: 'Thousand club', blurb: 'Play 1,000 songs', icon: Trophy, goal: 1000, unit: 'plays', hue: 45 },
  { id: 'night-owl', name: 'Night owl', blurb: 'Listen for 30 minutes between midnight and 5 am', icon: Moon, goal: 30, unit: 'min', hue: 255 },
  { id: 'marathon', name: 'Marathon', blurb: 'Keep one listening session going for 2 hours', icon: Timer, goal: 120, unit: 'min', hue: 8 },
  { id: 'explorer', name: 'Explorer', blurb: 'Listen to 20 different artists', icon: Compass, goal: 20, unit: 'artists', hue: 170 },
  { id: 'streak', name: 'On a roll', blurb: 'Listen 7 days in a row', icon: Flame, goal: 7, unit: 'days', hue: 18 },
  { id: 'collector', name: 'Collector', blurb: 'Have 500 songs in your library', icon: Library, goal: 500, unit: 'songs', hue: 210 },
  { id: 'devoted', name: 'Heart on sleeve', blurb: 'Favorite 10 songs', icon: Heart, goal: 10, unit: 'favorites', hue: 340 },
]

export interface AchView {
  unlocked: Record<string, number>
  progress: Record<string, number>
}
