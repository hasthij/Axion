// Colour themes. Pure data and maths, so the tests can check that every theme is readable.
export type ThemeId = 'midnight' | 'graphite' | 'black' | 'windows' | 'indigo' | 'neon' | 'ocean' | 'forest' | 'sunset' | 'ember' | 'light' | 'paper'
export interface Theme { name: string; bg: string; surface: string; surface2: string; text: string; muted: string; accent: string }

export const THEMES: Record<ThemeId, Theme> = {
  midnight: { name: 'Midnight', bg: '#0b0b0f', surface: '#17171f', surface2: '#2a2a38', text: '#ececf1', muted: '#9d9db3', accent: '#60cdff' },
  graphite: { name: 'Graphite', bg: '#121212', surface: '#1f1f1f', surface2: '#333333', text: '#eeeeee', muted: '#a3a3a3', accent: '#facc15' },
  black: { name: 'Black', bg: '#000000', surface: '#0c0c0c', surface2: '#262626', text: '#f5f5f5', muted: '#a0a0a0', accent: '#ffffff' },
  windows: { name: 'Windows 11', bg: '#202020', surface: '#2c2c2c', surface2: '#454545', text: '#ffffff', muted: '#b4b4b4', accent: '#60cdff' },
  indigo: { name: 'Indigo', bg: '#0f0f23', surface: '#1e1b4b', surface2: '#312e81', text: '#e8e8f5', muted: '#a5a3c9', accent: '#f97316' },
  neon: { name: 'Neon', bg: '#07070f', surface: '#14142b', surface2: '#2b2b4d', text: '#f1f5ff', muted: '#9a9ec2', accent: '#22d3ee' },
  ocean: { name: 'Ocean', bg: '#07151d', surface: '#0f2530', surface2: '#1e3d4c', text: '#e3f2f7', muted: '#8fb0bd', accent: '#2dd4bf' },
  forest: { name: 'Forest', bg: '#0c1510', surface: '#16261c', surface2: '#28402f', text: '#e6f4ea', muted: '#95b39f', accent: '#34d399' },
  sunset: { name: 'Sunset', bg: '#1a0f1f', surface: '#2d1b3a', surface2: '#4a2f5c', text: '#fff1e6', muted: '#c3a5bd', accent: '#f472b6' },
  ember: { name: 'Ember', bg: '#140d0a', surface: '#241813', surface2: '#40291f', text: '#fbeee6', muted: '#bfa195', accent: '#fb7a3c' },
  light: { name: 'Light', bg: '#f4f4f8', surface: '#ffffff', surface2: '#d9d9e8', text: '#14142b', muted: '#54546e', accent: '#4f46e5' },
  paper: { name: 'Paper', bg: '#ece7dc', surface: '#f8f5ee', surface2: '#d3cbb9', text: '#26221a', muted: '#5f5746', accent: '#a8431d' },
}

export const ACCENTS: { name: string; hex: string }[] = [
  { name: 'Sky', hex: '#60cdff' },
  { name: 'Cyan', hex: '#22d3ee' },
  { name: 'Green', hex: '#34d399' },
  { name: 'Yellow', hex: '#facc15' },
  { name: 'Orange', hex: '#f97316' },
  { name: 'Red', hex: '#f87171' },
  { name: 'Pink', hex: '#f472b6' },
  { name: 'Violet', hex: '#a78bfa' },
  { name: 'Deep blue', hex: '#4f46e5' },
  { name: 'Rust', hex: '#a8431d' },
]

const INK = '#0b0b0f'
const WHITE = '#ffffff'
/** The WCAG minimum for body text. */
export const READABLE = 4.5

function luminance(hex: string): number {
  const n = parseInt(hex.slice(1), 16)
  const [r, g, b] = [n >> 16, (n >> 8) & 255, n & 255].map((v) => {
    const c = v / 255
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
  })
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}

/** WCAG contrast between two #rrggbb colours, from 1 to 21. */
export function contrast(a: string, b: string): number {
  const [x, y] = [luminance(a), luminance(b)]
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05)
}

/** Black or white, whichever reads better on the colour. */
export const inkOn = (hex: string) => (contrast(hex, INK) >= contrast(hex, WHITE) ? INK : WHITE)
export const isLight = (hex: string) => inkOn(hex) === INK
