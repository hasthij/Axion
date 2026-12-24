// Shapes sent by the Rust side (crates/axion-bot, src-tauri/src/bot.rs).
import { invoke } from '@tauri-apps/api/core'

export type Profile = { id: string; name: string; avatar: string | null; invite: string; can_read: boolean; public: boolean }
export type BotState = 'off' | 'connecting' | 'online' | 'error'
export type Channel = { id: string; name: string; category: string | null; voice: boolean; stage: boolean; user_limit: number; missing: string[] }
export type Guild = { id: string; name: string; icon: string | null; missing: string[]; channels: Channel[] }
export type Person = {
  id: string; channel: string; name: string; avatar: string; bot: boolean
  mute: boolean; deaf: boolean; self_mute: boolean; self_deaf: boolean
  stream: boolean; video: boolean; timeout_until: string | null
}
export type VoiceView = { guild: string; people: Person[]; bot_channel: string | null }
export type Message = {
  id: string; channel: string; author: string; avatar: string; bot: boolean; mine: boolean
  raw: string; text: string; time: string; edited: boolean
  reply: { author: string; text: string } | null
  files: { name: string; url: string; size: number; image: boolean }[]
  embeds: { title: string | null; description: string | null; color: number | null; url: string | null; image: string | null; footer: string | null }[]
}
export type NowPlaying = { id: number; key: string; name: string }
export type Sound = { sound_id: string; name: string; volume: number; emoji_name: string | null; available: boolean }
export type OwnSound = { id: string; name: string }
export type Picked = { name: string; size: number }
export type Embed = { title: string; description: string; url: string; image: string; footer: string; color: number | null }
export type Action =
  | { do: 'disconnect' }
  | { do: 'move'; channel: string }
  | { do: 'mute' | 'deafen'; on: boolean }
  | { do: 'timeout'; seconds: number }
export type Outcome = { done: string[]; failed: { id: string; error: string }[] }
export type StreamCheck = 'allowed' | 'refused' | 'silent'
export type Keys = { client_id: string | null; has_bot: boolean; signed_in: boolean }

export type BotEvent =
  | { type: 'status'; state: BotState; error: string | null; profile: Profile | null }
  | ({ type: 'guild' } & Guild)
  | { type: 'gone'; guild: string }
  | ({ type: 'voice' } & VoiceView)
  | { type: 'message'; message: Message }
  | { type: 'deleted'; channel: string; ids: string[] }
  | { type: 'player'; playing: NowPlaying[]; error: string | null }

export const openUrl = (url: string) => invoke<void>('open_url', { url })
export { invoke }
