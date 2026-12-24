// Live bot state, fed by the backend's "bot" events.
import { listen } from '@tauri-apps/api/event'
import { invoke, type Action, type BotEvent, type BotState, type Guild, type Keys, type Message, type NowPlaying, type Outcome, type Person, type Picked, type Profile, type VoiceView } from './api'
import { names, recentlyLeft, withMessage, withTimeouts, type Left } from './rules'
import { saved } from './saved.svelte'
import { attempt, report, toast } from './ui.svelte'

export const bot = $state({
  state: 'off' as BotState,
  error: '',
  profile: null as Profile | null,
  guilds: {} as Record<string, Guild>,
  voice: {} as Record<string, VoiceView>,
  left: [] as Left[],
  channel: '', // open in Messages
  messages: [] as Message[],
  playing: [] as NowPlaying[],
  files: [] as Picked[], // waiting to go out with the next message
})
export const keys = $state<Keys & { ready: boolean; failed: boolean }>({ client_id: null, has_bot: false, signed_in: false, ready: false, failed: false })

export const guildList = () => Object.values(bot.guilds).sort((a, b) => a.name.localeCompare(b.name))
/** The chosen server. Never another one, so nothing can happen in a server that wasn't picked. */
export const guild = (): Guild | undefined => bot.guilds[saved.guild]
export async function chooseGuild(id: string) {
  if (id === saved.guild) return
  // files picked for one server must not go out in another
  await attempt('Clearing the attached files', () => invoke('files_clear'))
  bot.files = []
  saved.guildName = bot.guilds[id]?.name ?? ''
  saved.guild = id
}
export const people = (): Person[] => bot.voice[guild()?.id ?? '']?.people ?? []
export const channelName = (id: string) => {
  for (const g of Object.values(bot.guilds)) {
    const c = g.channels.find((c) => c.id === id)
    if (c) return c.name
  }
  return 'unknown channel'
}
/** Where the bot is in voice, on any server. */
export const botPlace = () => Object.values(bot.voice).find((v) => v.bot_channel !== null)

function clear() {
  bot.guilds = {}
  bot.voice = {}
  bot.left = []
  bot.messages = []
  bot.playing = []
}

function onEvent(e: BotEvent) {
  switch (e.type) {
    case 'status': {
      const back = bot.state === 'connecting' && e.state === 'online'
      bot.state = e.state
      bot.error = e.error ?? ''
      if (e.profile) bot.profile = e.profile
      if (e.state === 'off' || e.state === 'error') clear()
      if (e.state === 'online') void setVolume()
      if (back && bot.channel) void catchUp(bot.channel)
      break
    }
    case 'guild':
      bot.guilds[e.id] = e
      if (e.id === saved.guild) saved.guildName = e.name
      break
    case 'gone':
      delete bot.guilds[e.guild]
      delete bot.voice[e.guild]
      break
    case 'voice':
      bot.left = recentlyLeft(bot.left, e.guild, bot.voice[e.guild]?.people ?? [], e.people, Date.now())
      bot.voice[e.guild] = e
      break
    case 'message': if (e.message.channel === bot.channel) bot.messages = withMessage(bot.messages, e.message); break
    case 'deleted': if (e.channel === bot.channel) bot.messages = bot.messages.filter((m) => !e.ids.includes(m.id)); break
    case 'player':
      bot.playing = e.playing
      if (e.error) report(`Voice: ${e.error}`, false)
      break
  }
}

/** Messages sent while the connection was down never arrive as events. */
async function catchUp(channel: string) {
  await attempt('Loading messages', async () => {
    const list = await invoke<Message[]>('bot_open', { channel })
    if (bot.channel === channel) bot.messages = list
  })
}

export async function loadKeys() {
  keys.failed = false
  try {
    Object.assign(keys, await invoke<Keys>('keys'), { ready: true })
  } catch (e) {
    keys.failed = true
    throw e
  }
}

export function listenBot(): () => void {
  const un = listen<BotEvent>('bot', (e) => onEvent(e.payload))
  un.then(() => invoke('bot_snapshot')).catch((e) => toast(String(e), false))
  return () => { un.then((stop) => stop()) }
}

export async function turnOn() {
  saved.on = true
  await attempt('Starting the bot', async () => {
    if (bot.state === 'error') await invoke('bot_stop')
    await invoke('bot_start')
  })
}
export async function turnOff() {
  saved.on = false
  await attempt('Stopping the bot', () => invoke('bot_stop'))
}

/** The bot forgets its volume when it goes offline, so this also runs each time it connects. */
export async function setVolume() {
  if (bot.state === 'online') await attempt('Setting the volume', () => invoke('sounds_volume', { volume: saved.volume / 100 }))
}

const DONE: Record<Action['do'], (a: Action) => string> = {
  disconnect: () => 'Disconnected',
  move: (a) => `Moved to ${a.do === 'move' ? channelName(a.channel) : ''}:`,
  mute: (a) => (a.do === 'mute' && a.on ? 'Server muted' : 'Server unmuted'),
  deafen: (a) => (a.do === 'deafen' && a.on ? 'Server deafened' : 'Server undeafened'),
  timeout: (a) => (a.do === 'timeout' && a.seconds ? 'Timed out' : 'Ended the timeout of'),
}

export async function act(who: Pick<Person, 'id' | 'name' | 'avatar'>[], action: Action) {
  const g = guild()
  if (!g || !who.length) return
  const name = (id: string) => who.find((p) => p.id === id)?.name ?? id
  await attempt('That action', async () => {
    const out = await invoke<Outcome>('bot_act', { guild: g.id, users: who.map((p) => p.id), action })
    if (action.do === 'timeout') {
      const until = action.seconds ? Date.now() + action.seconds * 1000 : null
      saved.timeouts = withTimeouts(saved.timeouts, g.id, who.filter((p) => out.done.includes(p.id)), until, Date.now())
    }
    if (out.done.length) report(`${DONE[action.do](action)} ${names(out.done.map(name))} in ${g.name}`)
    for (const f of out.failed.slice(0, 2)) report(`${name(f.id)}: ${f.error}`, false)
    if (out.failed.length > 2) report(`${out.failed.length - 2} more failed the same way`, false)
  })
}

export async function askReconnect(p: { id: string; name: string; channel: string }) {
  const g = guild()
  if (!g) return
  const channel = saved.reconnectChannel[g.id] || p.channel
  const ok = await attempt('Asking to reconnect', () => invoke('bot_ask_reconnect', { channel, user: p.id, template: saved.reconnectText }))
  if (ok) report(`Asked ${p.name} to reconnect in ${channelName(channel)}`)
}
