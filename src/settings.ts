import { tools } from './registry'

export type Theme = 'system' | 'light' | 'dark'
export type Motion = 'full' | 'reduced' | 'disabled'
export type Settings = {
  theme: Theme
  motion: Motion
  collapsed: boolean | null
  pins: string[]
  recent: string[]
}
export const defaults: Settings = {
  theme: 'system',
  motion: 'full',
  collapsed: null,
  pins: [],
  recent: [],
}
export const storageKey = 'rockykit.settings.v1'
export function readSettings(): Settings {
  try {
    const data = JSON.parse(localStorage.getItem(storageKey) || '{}')
    const ids = (value: unknown): string[] =>
      Array.isArray(value)
        ? [
            ...new Set<string>(
              value.filter((id) => tools.some((t) => t.id === id)),
            ),
          ]
        : []
    return {
      theme: ['system', 'light', 'dark'].includes(data.theme)
        ? data.theme
        : 'system',
      motion: ['full', 'reduced', 'disabled'].includes(data.motion)
        ? data.motion
        : 'full',
      collapsed: typeof data.collapsed === 'boolean' ? data.collapsed : null,
      pins: ids(data.pins),
      recent: ids(data.recent),
    }
  } catch {
    return { ...defaults }
  }
}
