// Discord's text formatting: reading it for display, and adding it to a text box. Pure, so it can be tested.

export type Inline =
  | { t: 'text'; text: string }
  | { t: 'code'; text: string }
  | { t: 'link'; text: string; url: string }
  | { t: 'bold' | 'italic' | 'under' | 'strike' | 'spoiler'; kids: Inline[] }
export type Block =
  | { t: 'fence'; text: string }
  | { t: 'spoiler'; kids: Block[] }
  | { t: 'p' | 'h1' | 'h2' | 'h3' | 'small' | 'quote' | 'li'; kids: Inline[] }

/** The backend puts this before every symbol of a name it inserted: that symbol is never formatting. */
const LITERAL = '\uE000'
export const plain = (text: string) => text.replaceAll(LITERAL, '')

const URL_END = String.raw`[^\s<>\uE000.,;:!?)\]'"*|~]`
const IN_URL = String.raw`[^\s<>\uE000]`
// a link may end in ")" when it opened it
const URL_ = String.raw`https:\/\/(?:${IN_URL}*\([^\s<>()\uE000]+\)(?!${IN_URL}*${URL_END})|${IN_URL}+${URL_END})`
const ESCAPE = String.raw`\\(?<esc>[^0-9A-Za-z\s])`
const CODE = String.raw`(?<tick>\x60+)(?<code>[^\x60]|[^\x60][\s\S]*?[^\x60])\k<tick>(?!\x60)`
const SPOILER = String.raw`\|\|(?<spoiler>[\s\S]+?)\|\|`
const INLINE = new RegExp(
  [
    String.raw`\uE000(?<name>[\s\S])`,
    ESCAPE,
    CODE,
    String.raw`\[(?<label>[^\]\n]+)\]\(<?(?<to>https:\/\/(?:\([^\s<>()\uE000]*\)|[^\s<>()\uE000])+)>?\)`,
    `<?(?<url>${URL_})>?`,
    String.raw`\*\*(?<bold>[\s\S]+?)\*\*(?!\*)`,
    String.raw`__(?<under>[\s\S]+?)__(?!_)`,
    String.raw`~~(?<strike>[\s\S]+?)~~`,
    SPOILER,
    String.raw`\*(?<star>[^\s*]|[^\s*][\s\S]*?[^\s*])(?<!\uE000)\*(?!\*)`,
    String.raw`(?<!\w)_(?<low>[^\s_]|[^\s_][\s\S]*?[^\s_])(?<!\uE000)_(?!\w)`,
  ].join('|'),
  'g',
)

const SITE = /(?:https?:\/\/)?((?:[\p{L}\p{N}-]+\.)+\p{L}{2,})(?:[/?#:]\S*)?/giu

/** Whether a link's text names another site than the one it opens. */
function fakes(label: string, url: string): boolean {
  if (!URL.canParse(url)) return true
  const host = new URL(url).hostname
  // invisible characters could hide the name from this check
  return [...label.replace(/\p{Cf}/gu, '').matchAll(SITE)].some(([, site]) => {
    const named = site.toLowerCase().replace(/^www\./, '')
    return host !== named && !host.endsWith(`.${named}`)
  })
}

export function inline(text: string): Inline[] {
  const out: Inline[] = []
  const add = (s: string) => {
    s = plain(s)
    if (!s) return
    const last = out.at(-1)
    if (last?.t === 'text') last.text += s
    else out.push({ t: 'text', text: s })
  }
  let at = 0
  for (const m of text.matchAll(INLINE)) {
    const g = m.groups!
    add(text.slice(at, m.index))
    at = m.index + m[0].length
    if (g.name ?? g.esc) add(g.name ?? g.esc)
    else if (g.code) out.push({ t: 'code', text: plain(g.code) })
    else if (g.to) {
      const label = plain(g.label)
      if (fakes(label, g.to)) add(m[0])
      else out.push({ t: 'link', text: label, url: g.to })
    }
    else if (g.url) out.push({ t: 'link', text: g.url, url: g.url })
    else if (g.bold) out.push({ t: 'bold', kids: inline(g.bold) })
    else if (g.under) out.push({ t: 'under', kids: inline(g.under) })
    else if (g.strike) out.push({ t: 'strike', kids: inline(g.strike) })
    else if (g.spoiler) out.push({ t: 'spoiler', kids: inline(g.spoiler) })
    else out.push({ t: 'italic', kids: inline(g.star ?? g.low) })
  }
  add(text.slice(at))
  return out
}

const LINES: [RegExp, Exclude<Block['t'], 'fence' | 'spoiler' | 'p'>][] = [
  [/^# (?=\S)/, 'h1'],
  [/^## (?=\S)/, 'h2'],
  [/^### (?=\S)/, 'h3'],
  [/^-# (?=\S)/, 'small'],
  [/^> /, 'quote'],
  [/^\s*[-*] (?=\S)/, 'li'],
]

const HIDING = new RegExp([ESCAPE, String.raw`\x60{3}[\s\S]+?\x60{3}`, CODE, SPOILER].join('|'), 'g')

export function parse(text: string): Block[] {
  const out: Block[] = []
  let at = 0
  // a spoiler over several lines or a code block is taken out first: split into blocks, it would show its content
  for (const m of text.matchAll(HIDING)) {
    const hidden = m.groups!.spoiler
    if (!hidden || !/\n|\x60{3}/.test(hidden)) continue
    out.push(...lines(text.slice(at, m.index)), { t: 'spoiler', kids: lines(hidden.replace(/^\n/, '')) })
    at = m.index + m[0].length
    if (text[at] === '\n') at++
  }
  return [...out, ...lines(text.slice(at))]
}

function lines(text: string): Block[] {
  const out: Block[] = []
  // odd parts are what the fences held
  text.split(/```(?:[\w+#.-]*\n)?([\s\S]+?)```/).forEach((part, i) => {
    if (i % 2) return void out.push({ t: 'fence', text: plain(part.replace(/^\n|\n$/g, '')) })
    const runs: { t: Exclude<Block['t'], 'fence' | 'spoiler'>; lines: string[] }[] = []
    // the line breaks around a fence belong to the fence
    for (const line of part.replace(i ? /^\n/ : /^(?!)/, '').replace(/\n$/, '').split('\n')) {
      const hit = LINES.find(([re]) => re.test(line))
      const t = hit?.[1] ?? 'p'
      const body = hit ? line.replace(hit[0], '') : line
      const last = runs.at(-1)
      if (last?.t === t && (t === 'p' || t === 'quote')) last.lines.push(body)
      else runs.push({ t, lines: [body] })
    }
    for (const r of runs) {
      const body = r.lines.join('\n')
      if (body || runs.length > 1) out.push({ t: r.t, kids: inline(body) })
    }
  })
  return out
}

/** Replace `from`..`to` with `insert`, then select `start`..`end`. */
export type Edit = { from: number; to: number; insert: string; start: number; end: number }

/** Adds a mark such as ** on both sides of the selection, or takes it off when it is already there. */
export function wrap(text: string, start: number, end: number, mark: string): Edit {
  // Discord ignores marks with a space on the inside
  while (start < end && /\s/.test(text[start])) start++
  while (end > start && /\s/.test(text[end - 1])) end--
  const run = (from: number, step: 1 | -1) => {
    let n = 0
    while (text[from + n * step] === mark[0]) n++
    return n
  }
  // * alone and ** share a character: one or three of them hold an italic, two or three a bold
  const has = (n: number) => (mark.length === 1 ? n % 2 === 1 : n >= mark.length)
  const size = mark.length
  if (has(run(start - 1, -1)) && has(run(end, 1))) {
    return { from: start - size, to: end + size, insert: text.slice(start, end), start: start - size, end: end - size }
  }
  if (end - start > size * 2 && has(run(start, 1)) && has(run(end - 1, -1))) {
    return { from: start, to: end, insert: text.slice(start + size, end - size), start, end: end - size * 2 }
  }
  return { from: start, to: end, insert: mark + text.slice(start, end) + mark, start: start + size, end: end + size }
}

const HEADING = /^#{1,3} /

/** Starts every selected line with a prefix such as "> ", or takes it off when all of them have it. */
export function prefix(text: string, start: number, end: number, mark: string): Edit {
  const from = text.lastIndexOf('\n', start - 1) + 1
  const next = text.indexOf('\n', end)
  const to = next < 0 ? text.length : next
  const lines = text.slice(from, to).split('\n')
  const off = lines.every((l) => l.startsWith(mark))
  const insert = lines.map((l) => (off ? l.slice(mark.length) : mark + (HEADING.test(mark) ? l.replace(HEADING, '') : l))).join('\n')
  const caret = from + insert.length
  return { from, to, insert, start: start === end ? caret : from, end: caret }
}

export function fence(text: string, start: number, end: number): Edit {
  const body = text.slice(start, end)
  const before = start > 0 && text[start - 1] !== '\n' ? '\n' : ''
  const at = start + before.length + 4
  return { from: start, to: end, insert: `${before}\`\`\`\n${body}\n\`\`\``, start: at, end: at + body.length }
}

/** Selects the part that is still missing: the address, or the text when an address was selected. */
export function link(text: string, start: number, end: number): Edit {
  const body = text.slice(start, end)
  if (/^https:\/\/\S+$/.test(body)) return { from: start, to: end, insert: `[text](${body})`, start: start + 1, end: start + 5 }
  const label = body || 'text'
  const at = start + label.length + 3
  return { from: start, to: end, insert: `[${label}](https://)`, start: at, end: at + 8 }
}
