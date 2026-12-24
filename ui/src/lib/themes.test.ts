import { describe, expect, it } from 'vitest'
import { ACCENTS, contrast, inkOn, isLight, READABLE, THEMES } from './themes'

/** The WCAG minimum for borders, icons and other shapes. */
const VISIBLE = 3

describe('themes', () => {
  it('measures contrast like WCAG', () => {
    expect(contrast('#000000', '#ffffff')).toBeCloseTo(21)
    expect(contrast('#777777', '#ffffff')).toBeCloseTo(4.48, 1)
    expect(contrast('#123456', '#123456')).toBe(1)
  })

  it.each(Object.values(THEMES))('$name is readable', (t) => {
    for (const back of [t.bg, t.surface]) {
      expect(contrast(t.text, back)).toBeGreaterThanOrEqual(READABLE)
      expect(contrast(t.muted, back)).toBeGreaterThanOrEqual(READABLE)
      expect(contrast(t.accent, back)).toBeGreaterThanOrEqual(VISIBLE)
    }
  })

  it('puts readable text on every accent', () => {
    for (const hex of [...ACCENTS.map((a) => a.hex), ...Object.values(THEMES).map((t) => t.accent), '#767676']) {
      expect(contrast(inkOn(hex), hex)).toBeGreaterThanOrEqual(4.2)
    }
  })

  it('tells light backgrounds from dark ones', () => {
    expect(isLight(THEMES.paper.bg) && isLight(THEMES.light.bg)).toBe(true)
    expect(isLight(THEMES.windows.bg) || isLight(THEMES.sunset.bg)).toBe(false)
  })
})
