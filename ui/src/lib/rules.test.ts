import { describe, expect, it } from 'vitest'
import type { Message, Person } from './api'
import { byCategory, fileSize, linkify, MAX_MESSAGES, names, recentlyLeft, timedOut, withMessage, withTimeouts } from './rules'

const msg = (id: number, text = '') => ({ id: String(id), text }) as Message
const person = (id: string, more: Partial<Person> = {}) => ({ id, name: id, avatar: '', channel: 'c', bot: false, timeout_until: null, ...more }) as Person

describe('withMessage', () => {
  it('keeps only the newest messages', () => {
    let list: Message[] = []
    for (let i = 100; i < 160; i++) list = withMessage(list, msg(i))
    expect(list).toHaveLength(MAX_MESSAGES)
    expect(list[0].id).toBe('110')
  })
  it('replaces an edited message in place', () => {
    const list = withMessage([msg(1), msg(2)], msg(1, 'new'))
    expect(list.map((m) => m.id)).toEqual(['1', '2'])
    expect(list[0].text).toBe('new')
  })
  it('ignores edits of messages that are no longer shown', () => {
    expect(withMessage([msg(10)], msg(9)).map((m) => m.id)).toEqual(['10'])
  })
})

describe('recentlyLeft', () => {
  it('lists people who left, but not bots', () => {
    const left = recentlyLeft([], 'g', [person('a'), person('b', { bot: true }), person('c')], [person('c')], 5)
    expect(left).toEqual([{ id: 'a', name: 'a', avatar: '', channel: 'c', guild: 'g', at: 5 }])
  })
  it('drops people who came back and keeps other servers', () => {
    const old = recentlyLeft([], 'g', [person('a')], [], 1)
    const other = recentlyLeft(old, 'h', [person('a')], [], 2)
    expect(recentlyLeft(other, 'g', [], [person('a')], 3).map((p) => p.guild)).toEqual(['h'])
  })
  it('does not list the same person twice', () => {
    const once = recentlyLeft([], 'g', [person('a')], [], 1)
    expect(recentlyLeft(once, 'g', [person('a')], [], 2)).toHaveLength(1)
  })
})

describe('withTimeouts', () => {
  const ids = (list: { id: string }[]) => list.map((t) => t.id)
  it('replaces a timeout and drops expired ones', () => {
    const old = withTimeouts([], 'g', [person('a'), person('b')], 10, 0)
    expect(ids(old)).toEqual(['a', 'b'])
    const next = withTimeouts(old, 'g', [person('a')], 50, 5)
    expect(next.map((t) => [t.id, t.until])).toEqual([['a', 50], ['b', 10]])
    expect(ids(withTimeouts(next, 'g', [], null, 20))).toEqual(['a'])
  })
  it('ends a timeout only on its own server', () => {
    const both = withTimeouts(withTimeouts([], 'g', [person('a')], 10, 0), 'h', [person('a')], 10, 0)
    expect(withTimeouts(both, 'g', [person('a')], null, 1).map((t) => t.guild)).toEqual(['h'])
  })
})

describe('linkify', () => {
  it('finds https links and leaves trailing punctuation out', () => {
    expect(linkify('see https://a.b/c?d=1.')).toEqual([
      { text: 'see ', url: false },
      { text: 'https://a.b/c?d=1', url: true },
      { text: '.', url: false },
    ])
  })
  it('never links other schemes', () => {
    expect(linkify('javascript:alert(1) file:///c:/x http://x.y').some((p) => p.url)).toBe(false)
  })
})

it('formats file sizes', () => {
  expect([fileSize(5), fileSize(2048), fileSize(1.5 * 1024 * 1024)]).toEqual(['5 B', '2 KB', '1.5 MB'])
})

it('groups channels by category', () => {
  const c = (id: string, category: string | null) => ({ id, category }) as never
  expect(byCategory([c('1', null), c('2', 'A'), c('3', 'A')]).map((g) => [g.name, g.channels.length])).toEqual([['', 1], ['A', 2]])
})

it('shortens long name lists', () => {
  expect(names(['a', 'b'])).toBe('a, b')
  expect(names(['a', 'b', 'c', 'd', 'e'])).toBe('a, b, c and 2 more')
})

it('ends a timeout when its time has passed', () => {
  const p = person('a', { timeout_until: '2026-01-01T00:00:00Z' })
  const end = Date.parse('2026-01-01T00:00:00Z')
  expect([timedOut(p, end - 1), timedOut(p, end), timedOut(person('b'), end)]).toEqual([true, false, false])
})
