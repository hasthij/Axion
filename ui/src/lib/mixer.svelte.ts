// Live mixer state fed by backend "mixer" events; .
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { prefs } from './prefs.svelte'

export type Member = { id: string; name: string; avatar_url: string | null; volume: number; muted: boolean; is_self: boolean }
type Out =
  | { kind: 'roster'; channel: string | null; members: Member[] }
  | { kind: 'speaking'; user_id: string; on: boolean }
  | { kind: 'level'; rms_db: number; peak_db: number; speakers: number }
  | { kind: 'learned'; user_id: string; rms_db: number }
  | { kind: 'auto'; enabled: boolean; error: string | null }
  | { kind: 'closed'; reason: string }

export const mx = $state({
  ready: false, // a roster has arrived, i.e. the mixer is running
  channel: null as string | null,
  members: [] as Member[],
  speaking: {} as Record<string, boolean>,
  auto: false,
  rms: -100,
  peak: -100,
  speakers: 0,
  learned: {} as Record<string, number>,
  error: '',
  closed: false,
  reconnecting: false,
})

let held: string | null = null // slider being dragged: its local value wins over backend echoes
export const hold = (id: string | null) => { held = id }

/** Update in place (no re-render of untouched rows); only rebuild when membership changes. */
function merge(next: Member[]) {
  const cur = mx.members
  if (cur.length !== next.length || cur.some((m, i) => m.id !== next[i].id)) { mx.members = next; return }
  next.forEach((n, i) => {
    const m = cur[i]
    if (m.name !== n.name) m.name = n.name
    if (m.avatar_url !== n.avatar_url) m.avatar_url = n.avatar_url
    if (m.muted !== n.muted) m.muted = n.muted
    if (m.volume !== n.volume && m.id !== held) m.volume = n.volume
  })
}

const fail = (e: unknown) => (mx.error = String(e))

export function startMixer(): () => void {
  const un = listen<Out>('mixer', (e) => {
    const o = e.payload
    switch (o.kind) {
      case 'roster': mx.ready = true; mx.closed = false; mx.reconnecting = false; mx.error = ''; mx.channel = o.channel; merge(o.members); break
      case 'speaking': mx.speaking[o.user_id] = o.on; break
      case 'level': {
        // whole-dB steps: a silent or steady channel causes no state change, so no re-render or repaint
        const rms = Math.round(o.rms_db), peak = Math.round(o.peak_db)
        if (mx.rms !== rms) mx.rms = rms
        if (mx.peak !== peak) mx.peak = peak
        if (mx.speakers !== o.speakers) mx.speakers = o.speakers
        break
      }
      case 'learned': mx.learned[o.user_id] = o.rms_db; break
      case 'auto':
        mx.auto = o.enabled
        if (!o.enabled) { mx.learned = {}; mx.rms = -100; mx.peak = -100 }
        mx.error = o.error ? 'Auto Mix: ' + o.error : ''
        break
      case 'closed':
        mx.ready = false; mx.closed = true; mx.reconnecting = true; mx.members = []; mx.channel = null
        mx.error = ''
        break
    }
  })
  invoke('refresh').catch(() => {})
  return () => { un.then((f) => f()) }
}

export function setVolume(m: Member, volume: number) {
  m.volume = volume
  invoke('set_user', { userId: m.id, volume }).catch(fail)
}
export function toggleMute(m: Member) {
  m.muted = !m.muted
  invoke('set_user', { userId: m.id, muted: m.muted }).catch(fail)
}
export function pushAuto(enabled: boolean) {
  invoke('set_auto', { enabled, targetDb: prefs.target, smooth: prefs.smooth }).catch(fail)
}

export const hint = () =>
  !mx.auto ? '' : mx.rms < -80 ? 'No audio from Discord yet' : mx.speakers === 0 ? 'Waiting for someone to talk' : mx.speakers > 1 ? 'Several people talking: not learning' : 'Learning this voice'
