// Look & layout preferences, shared across windows (localStorage + storage event).
export type ThemeId = 'indigo' | 'midnight' | 'graphite' | 'light'

export const THEMES: Record<ThemeId, { name: string; bg: string; surface: string; surface2: string; text: string; muted: string; light?: boolean }> = {
  indigo: { name: 'Indigo', bg: '#0f0f23', surface: '#1e1b4b', surface2: '#312e81', text: '#e8e8f5', muted: '#a5a3c9' },
  midnight: { name: 'Midnight', bg: '#0b0b0f', surface: '#17171f', surface2: '#2a2a38', text: '#ececf1', muted: '#9d9db3' },
  graphite: { name: 'Graphite', bg: '#121212', surface: '#1f1f1f', surface2: '#333333', text: '#eeeeee', muted: '#a3a3a3' },
  light: { name: 'Light', bg: '#f4f4f8', surface: '#ffffff', surface2: '#d9d9e8', text: '#14142b', muted: '#54546e', light: true },
}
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
export const ACCENTS = ['#f97316', '#22d3ee', '#a78bfa', '#34d399', '#f472b6', '#facc15']

const defaults = {
  theme: 'midnight' as ThemeId,
  accent: '#60cdff',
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
export const resetPrefs = () => Object.assign(prefs, defaults)
export const loudnessPct = (db: number) => Math.round(((db + 40) / 30) * 100)

const isLight = (hex: string) => {
  const n = parseInt(hex.slice(1), 16)
  return (0.299 * (n >> 16) + 0.587 * ((n >> 8) & 255) + 0.114 * (n & 255)) > 140
}

/** One-click full looks: colours + accent + corners + font + pill style. */
export const PRESETS: { name: string; set: Partial<Prefs> }[] = [
  { name: 'Mine', set: { custom: false, theme: 'midnight', accent: '#60cdff', radius: 0, font: 'mono', pillStyle: 'accent', pillW: 56, pillH: 45, gap: 14, scale: 0.95 } },
  { name: 'Neon', set: { custom: true, cBg: '#07070f', cSurface: '#14142b', cText: '#f1f5ff', accent: '#22d3ee', radius: 10, font: 'mono', pillStyle: 'glow', pillW: 46 } },
  { name: 'Win 11', set: { custom: true, cBg: '#202020', cSurface: '#2c2c2c', cText: '#ffffff', accent: '#60cdff', radius: 8, font: 'system', pillStyle: 'accent', pillW: 56 } },
  { name: 'Sunset', set: { custom: true, cBg: '#1a0f1f', cSurface: '#2d1b3a', cText: '#fff1e6', accent: '#f472b6', radius: 20, font: 'inter', pillStyle: 'gradient', pillW: 54 } },
  { name: 'Forest', set: { custom: true, cBg: '#0c1510', cSurface: '#16261c', cText: '#e6f4ea', accent: '#34d399', radius: 12, font: 'inter', pillStyle: 'accent', pillW: 50 } },
  { name: 'Paper', set: { custom: false, theme: 'light', accent: '#4f46e5', radius: 12, font: 'system', pillStyle: 'accent', pillW: 52 } },
]
export const applyPreset = (i: number) => Object.assign(prefs, PRESETS[i].set)

function apply() {
  const t = THEMES[prefs.theme] ?? THEMES.indigo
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
  s.setProperty('--on-accent', isLight(prefs.accent) ? '#0b0b0f' : '#ffffff')
  s.setProperty('--radius', prefs.radius + 'px')
  const light = prefs.custom ? isLight(prefs.cBg) : !!t.light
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
