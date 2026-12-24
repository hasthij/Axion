// Pure helpers, kept apart from state so they can be tested.
import type { Channel, Message, Person } from './api'

export const MAX_MESSAGES = 50
const MAX_LEFT = 8

export type Left = { id: string; name: string; avatar: string; channel: string; guild: string; at: number }

/** Adds or replaces a message, keeping the newest 50. */
export function withMessage(list: Message[], m: Message): Message[] {
  const at = list.findIndex((x) => x.id === m.id)
  if (at >= 0) return list.with(at, m)
  // an edit of a message older than the ones shown
  if (list.length && BigInt(m.id) < BigInt(list[0].id)) return list
  return [...list, m].slice(-MAX_MESSAGES)
}

/** People who were in voice and no longer are, newest first. Anyone back in voice is dropped. */
export function recentlyLeft(left: Left[], guild: string, before: Person[], now: Person[], at: number): Left[] {
  const here = new Set(now.map((p) => p.id))
  const gone = before
    .filter((p) => !p.bot && !here.has(p.id))
    .map((p) => ({ id: p.id, name: p.name, avatar: p.avatar, channel: p.channel, guild, at }))
  const ids = new Set(gone.map((p) => p.id))
  const kept = left.filter((p) => p.guild !== guild || (!here.has(p.id) && !ids.has(p.id)))
  return [...gone, ...kept].slice(0, MAX_LEFT)
}

export type Timeout = { id: string; name: string; avatar: string; guild: string; until: number }

/** Records new timeouts, or their end when `until` is null. Drops the ones that have run out. */
export function withTimeouts(list: Timeout[], guild: string, who: Pick<Person, 'id' | 'name' | 'avatar'>[], until: number | null, now: number): Timeout[] {
  const ids = new Set(who.map((p) => p.id))
  const kept = list.filter((t) => t.until > now && !(t.guild === guild && ids.has(t.id)))
  const added = until === null ? [] : who.map((p) => ({ id: p.id, name: p.name, avatar: p.avatar, guild, until }))
  return [...added, ...kept]
}

export function fileSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`
}

/** Channels under their categories, in Discord's order. */
export function byCategory(channels: Channel[]): { name: string; channels: Channel[] }[] {
  const groups = new Map<string, Channel[]>()
  for (const c of channels) {
    const key = c.category ?? ''
    groups.set(key, [...(groups.get(key) ?? []), c])
  }
  return [...groups].map(([name, list]) => ({ name, channels: list }))
}

export const names = (list: string[], max = 3) =>
  list.length <= max ? list.join(', ') : `${list.slice(0, max).join(', ')} and ${list.length - max} more`

export const timedOut = (p: Person, now: number) => p.timeout_until !== null && Date.parse(p.timeout_until) > now

/** Up to two letters for a server without a picture. */
export const initials = (name: string) => name.split(/\s+/).filter(Boolean).slice(0, 2).map((w) => [...w][0]).join('').toUpperCase()

/** Whether a file name looks like a picture the window can show. */
export const isPicture = (name: string) => /\.(png|jpe?g|gif|webp|bmp|avif)$/i.test(name)
