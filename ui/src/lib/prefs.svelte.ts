// Look & layout preferences, shared across windows (localStorage + storage event).
import { inkOn, isLight, THEMES, type ThemeId } from './themes'

export type FontId = 'chakra' | 'inter' | 'system' | 'mono'
export type BuildPref = 'auto' | 'stable' | 'ptb' | 'canary' | 'vesktop'
export const BUILDS: Record<BuildPref, string> = { auto: 'Any (first found)', stable: 'Discord', ptb: 'Discord PTB', canary: 'Discord Canary', vesktop: 'Vesktop' }
export type PillStyle = 'solid' | 'accent' | 'glow' | 'gradient'
export const FONTS: Record<FontId, { name: string; head: string; body: string }> = {
  chakra: { name: 'Chakra + Inter', head: "'Chakra Petch', 'Inter', sans-serif", body: "'Inter', system-ui, sans-serif" },
  inter: { name: 'Inter', head: "'Inter', system-ui, sans-serif", body: "'Inter', system-ui, sans-serif" },
  system: { name: 'Windows UI', head: "'Segoe UI Variable', 'Segoe UI', sans-serif", body: "'Segoe UI Variable', 'Segoe UI', sans-serif" },
  mono: { name: 'Mono', head: "'Cascadia Mono', Consolas, monospace", body: "'Cascadia Mono', Consolas, monospace" },
}
const look = {
  theme: 'midnight' as ThemeId,
  accent: THEMES.midnight.accent,
  radius: 0,
  scale: 0.95,
  font: 'mono' as FontId,
  custom: false, // use the three colours below instead of a built-in theme
  cBg: '#0f0f23',
  cSurface: '#1e1b4b',
  cText: '#e8e8f5',
  pillStyle: 'accent' as PillStyle,
  pillW: 56,
  pillH: 45, // % of window height
  gap: 14,
  showPct: true,
}
const defaults = {
  ...look,
  build: 'auto' as BuildPref, // which Discord client to attach to
  smooth: 0.5, // Auto Mix: 0 = quick, 1 = smooth
  target: -24, // Auto Mix target, RMS dBFS (shown to the user as a 0-100% loudness)
}
export type Prefs = typeof defaults

const KEY = 'axion.prefs.v1'
function load(): Prefs {
  try { return { ...defaults, ...JSON.parse(localStorage.getItem(KEY) || '{}') } } catch { return { ...defaults } }
}

export const prefs = $state<Prefs>(load())
/** Only the look: the Discord client and Auto Mix settings stay. */
export const resetLook = () => Object.assign(prefs, look)
/** A theme brings the accent that suits it. Font, corners and size stay as they are. */
export const useTheme = (id: ThemeId) => Object.assign(prefs, { custom: false, theme: id, accent: THEMES[id].accent })
/** Fills the user's own colours with a theme's, as a starting point. */
export function copyTheme(id: ThemeId) {
  const { bg, surface, text, accent } = THEMES[id]
  Object.assign(prefs, { custom: true, cBg: bg, cSurface: surface, cText: text, accent })
}
export const loudnessPct = (db: number) => Math.round(((db + 40) / 30) * 100)

function apply() {
  const t = THEMES[prefs.theme] ?? THEMES.midnight
  const s = document.documentElement.style
  const f = FONTS[prefs.font] ?? FONTS.chakra
  s.setProperty('--font-head', f.head)
  s.setProperty('--font-body', f.body)
  s.setProperty('--pill-w', prefs.pillW + 'px')
  s.setProperty('--pill-h', `clamp(140px, ${prefs.pillH}vh, 460px)`)
  s.setProperty('--gap', prefs.gap + 'px')
  if (prefs.custom) {
    s.setProperty('--bg', prefs.cBg)
    s.setProperty('--surface', prefs.cSurface)
    s.setProperty('--surface-2', `color-mix(in srgb, ${prefs.cText} 18%, ${prefs.cSurface})`)
    s.setProperty('--text', prefs.cText)
    s.setProperty('--muted', `color-mix(in srgb, ${prefs.cText} 62%, ${prefs.cBg})`)
  } else {
    s.setProperty('--bg', t.bg)
    s.setProperty('--surface', t.surface)
    s.setProperty('--surface-2', t.surface2)
    s.setProperty('--text', t.text)
    s.setProperty('--muted', t.muted)
  }
  s.setProperty('--accent', prefs.accent)
  s.setProperty('--on-accent', inkOn(prefs.accent))
  s.setProperty('--radius', prefs.radius + 'px')
  const light = isLight(prefs.custom ? prefs.cBg : t.bg)
  s.setProperty('color-scheme', light ? 'light' : 'dark')
  s.setProperty('--err', light ? '#b91c1c' : '#f87171')
  s.setProperty('--on-err', light ? '#ffffff' : '#1a0505')
  s.setProperty('--ok', light ? '#047857' : '#34d399')
  s.setProperty('zoom', String(prefs.scale))
}

$effect.root(() => {
  $effect(() => {
    apply()
    localStorage.setItem(KEY, JSON.stringify(prefs))
  })
})

window.addEventListener('storage', (e) => {
  if (e.key === KEY && e.newValue) Object.assign(prefs, JSON.parse(e.newValue))
})
