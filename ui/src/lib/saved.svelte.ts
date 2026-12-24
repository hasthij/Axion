// Bot dashboard choices and the action log, kept on this PC. Never holds keys.
import type { Timeout } from './rules'

const KEY = 'axion.bot.v1'
const LOG_KEY = 'axion.log.v1'
const MAX_LOG = 200

const defaults = {
  on: true, // start the bot with the app
  setupDone: false,
  guild: '',
  guildName: '', // shown while the bot isn't in it
  textChannel: {} as Record<string, string>, // last opened, per server
  reconnectText: 'Hey {user}, your voice looks stuck. Please leave and rejoin the voice channel.',
  reconnectChannel: {} as Record<string, string>, // empty = chat of the voice channel they were in
  templates: [] as string[],
  favourites: [] as string[], // sound keys
  volume: 100,
  timeouts: [] as Timeout[], // given from here, so they can be ended after the person leaves voice
}
export type LogEntry = { at: number; text: string; ok: boolean }

function read<T>(key: string, fallback: T): T {
  try {
    return JSON.parse(localStorage.getItem(key) ?? '') ?? fallback
  } catch {
    return fallback // nothing saved yet, or unreadable: start fresh
  }
}

export const saved = $state({ ...defaults, ...read<Partial<typeof defaults>>(KEY, {}) })
export const log = $state<{ entries: LogEntry[] }>({ entries: read<LogEntry[]>(LOG_KEY, []) })

export function record(text: string, ok = true) {
  log.entries = [{ at: Date.now(), text, ok }, ...log.entries].slice(0, MAX_LOG)
}

$effect.root(() => {
  $effect(() => localStorage.setItem(KEY, JSON.stringify(saved)))
  $effect(() => localStorage.setItem(LOG_KEY, JSON.stringify(log.entries)))
})
