import { describe, expect, it } from 'vitest'
import { fence, inline, link, parse, plain, prefix, wrap, type Edit } from './markdown'

const text = (s: string) => ({ t: 'text', text: s })
const apply = (s: string, e: Edit) => s.slice(0, e.from) + e.insert + s.slice(e.to)
const selected = (s: string, e: Edit) => apply(s, e).slice(e.start, e.end)

describe('inline', () => {
  it('finds https links and leaves the rest', () => {
    expect(inline('see https://a.io/x, ok')).toEqual([text('see '), { t: 'link', text: 'https://a.io/x', url: 'https://a.io/x' }, text(', ok')])
    expect(inline('http://a.io javascript:alert(1)')).toEqual([text('http://a.io javascript:alert(1)')])
    expect(inline('[x](javascript:alert(1))')).toEqual([text('[x](javascript:alert(1))')])
    expect(inline('[docs](https://a.io)')).toEqual([{ t: 'link', text: 'docs', url: 'https://a.io' }])
  })
  it('nests marks', () => {
    expect(inline('***a***')).toEqual([{ t: 'bold', kids: [{ t: 'italic', kids: [text('a')] }] }])
    expect(inline('**a __b__**')).toEqual([{ t: 'bold', kids: [text('a '), { t: 'under', kids: [text('b')] }] }])
    expect(inline('**https://a.io**')).toEqual([{ t: 'bold', kids: [{ t: 'link', text: 'https://a.io', url: 'https://a.io' }] }])
  })
  it('leaves names, sums and escapes alone', () => {
    expect(inline('my_file_name')).toEqual([text('my_file_name')])
    expect(inline('2 * 3 * 4')).toEqual([text('2 * 3 * 4')])
    expect(inline('\\*a\\*')).toEqual([text('*a*')])
    expect(inline('**open')).toEqual([text('**open')])
  })
  it('keeps marks inside code', () => {
    expect(inline('`**a**` ||s|| ~~x~~')).toEqual([
      { t: 'code', text: '**a**' }, text(' '), { t: 'spoiler', kids: [text('s')] }, text(' '), { t: 'strike', kids: [text('x')] },
    ])
  })
  it('never lets a link name another site than it opens', () => {
    const fake = '[https://discord.com/nitro](https://evil.example)'
    expect(inline(fake)).toEqual([text(fake)])
    for (const s of ['[discord.com](https://evil.example)', '[disc\u200bord.com](https://evil.example)', '[discord.com](https://discord.com@evil.example)']) {
      expect(inline(s).map((p) => p.t)).toEqual(['text'])
    }
    expect(inline('[www.a.io/x.md](https://a.io/x.md)')).toEqual([{ t: 'link', text: 'www.a.io/x.md', url: 'https://a.io/x.md' }])
  })
  it('keeps brackets that belong to a link', () => {
    const url = 'https://en.wikipedia.org/wiki/A_(b)'
    expect(inline(`(${url}).`)).toEqual([text('('), { t: 'link', text: url, url }, text(').')])
    expect(inline(`[x](${url})`)).toEqual([{ t: 'link', text: 'x', url }])
    expect(inline(`${url}.html`)).toEqual([{ t: 'link', text: `${url}.html`, url: `${url}.html` }])
    expect(inline('(https://a.io)')).toEqual([text('('), { t: 'link', text: 'https://a.io', url: 'https://a.io' }, text(')')])
  })
  it('shows inserted names as they are', () => {
    const name = (s: string) => s.replace(/[!-/:-@[-`{-~]/g, '\uE000$&')
    for (const n of ['@[Verify](https://a.co/x)', '@__bob__', '@https://a.co', '@**x**', '@||y||']) {
      expect(inline(`hi ${name(n)}!`)).toEqual([text(`hi ${n}!`)])
      expect(plain(name(n))).toBe(n)
    }
    expect(inline(`**${name('@a*')}**`)).toEqual([{ t: 'bold', kids: [text('@a*')] }])
    expect(inline(`\`${name('@a_b')}\``)).toEqual([{ t: 'code', text: '@a_b' }])
    expect(inline(`https://a.io/${name('@b')}`)).toEqual([{ t: 'link', text: 'https://a.io/', url: 'https://a.io/' }, text('@b')])
  })
  it('stays quick on hostile text', () => {
    const at = performance.now()
    for (const s of ['**', '*a', '||', '`', '_a ', '[', '||\n', '```\n', 'https://(', '[a](https://(', 'a.a-']) parse(s.repeat(4000 / s.length))
    expect(performance.now() - at).toBeLessThan(1000)
  })
})

describe('parse', () => {
  it('splits lines into blocks', () => {
    expect(parse('# Hi\none\ntwo\n> q\n- a\n- b').map((b) => b.t)).toEqual(['h1', 'p', 'quote', 'li', 'li'])
    expect(parse('#general')).toEqual([{ t: 'p', kids: [text('#general')] }])
    expect(parse('')).toEqual([])
  })
  it('hides everything in a spoiler', () => {
    const hidden = (s: string) => parse(s).filter((b) => b.t !== 'spoiler')
    expect(parse('||\n- secret\n||')).toEqual([{ t: 'spoiler', kids: [{ t: 'li', kids: [text('secret')] }] }])
    for (const s of ['||a\n# b||', '||```\nx\n```||', '||```x```||', '||a\n> b||']) expect(hidden(s)).toEqual([])
    expect(JSON.stringify(hidden('> ||a\nsecret||'))).not.toContain('secret')
    expect(parse('```\n||a\nb||\n```')).toEqual([{ t: 'fence', text: '||a\nb||' }])
    expect(parse('a\n||b\nc||\nd').map((b) => b.t)).toEqual(['p', 'spoiler', 'p'])
  })
  it('keeps code blocks as they are', () => {
    expect(parse('a\n```js\n# **x**\n```\nb')).toEqual([
      { t: 'p', kids: [text('a')] }, { t: 'fence', text: '# **x**' }, { t: 'p', kids: [text('b')] },
    ])
  })
})

describe('wrap', () => {
  it('adds and removes a mark', () => {
    const on = wrap('say hi now', 4, 6, '**')
    expect(apply('say hi now', on)).toBe('say **hi** now')
    expect(selected('say hi now', on)).toBe('hi')
    const off = wrap('say **hi** now', 6, 8, '**')
    expect(apply('say **hi** now', off)).toBe('say hi now')
    expect(selected('say **hi** now', off)).toBe('hi')
    expect(apply('**hi**', wrap('**hi**', 0, 6, '**'))).toBe('hi')
  })
  it('tells italic from bold', () => {
    expect(apply('**hi**', wrap('**hi**', 2, 4, '*'))).toBe('***hi***')
    expect(apply('***hi***', wrap('***hi***', 3, 5, '*'))).toBe('**hi**')
    expect(apply('***hi***', wrap('***hi***', 3, 5, '**'))).toBe('*hi*')
  })
  it('keeps spaces outside, and puts the caret between empty marks', () => {
    expect(apply('a hi b', wrap('a hi b', 1, 5, '~~'))).toBe('a ~~hi~~ b')
    expect(wrap('', 0, 0, '||')).toEqual({ from: 0, to: 0, insert: '||||', start: 2, end: 2 })
  })
})

describe('line tools', () => {
  it('prefixes whole lines and takes it back', () => {
    const e = prefix('one\ntwo\nthree', 1, 5, '> ')
    expect(apply('one\ntwo\nthree', e)).toBe('> one\n> two\nthree')
    expect(apply('> one\n> two', prefix('> one\n> two', 0, 11, '> '))).toBe('one\ntwo')
    expect(apply('# a', prefix('# a', 3, 3, '## '))).toBe('## a')
  })
  it('puts a code block on its own lines', () => {
    const e = fence('see x', 4, 5)
    expect(apply('see x', e)).toBe('see \n```\nx\n```')
    expect(selected('see x', e)).toBe('x')
  })
  it('selects the missing half of a link', () => {
    expect(selected('docs', link('docs', 0, 4))).toBe('https://')
    expect(selected('https://a.io', link('https://a.io', 0, 12))).toBe('text')
  })
})
