// The mixer's link to the Discord desktop app.
import { listen } from '@tauri-apps/api/event'
import { invoke } from './api'
import { keys, loadKeys } from './bot.svelte'
import { prefs, type BuildPref } from './prefs.svelte'

export type Step = 'connecting' | 'handshaking' | 'authorizing' | 'authenticating' | 'ready'
type User = { id: string; username: string; name: string; avatar_url: string | null }

export const session = $state({
  user: null as User | null,
  step: null as Step | null,
  busy: false,
  error: '',
  build: null as BuildPref | null, // client we are actually attached to
})

export function listenSession(): () => void {
  const a = listen<{ step: Step }>('status', (e) => (session.step = e.payload.step))
  const b = listen<BuildPref>('build', (e) => (session.build = e.payload))
  return () => { a.then((f) => f()); b.then((f) => f()) }
}

export async function connect() {
  session.busy = true
  session.error = ''
  session.step = 'connecting'
  try {
    session.user = await invoke<User>('connect', { build: prefs.build === 'auto' ? null : prefs.build })
    keys.signed_in = true
  } catch (e) {
    session.error = String(e)
    session.user = null
    session.step = null
  } finally {
    session.busy = false
  }
}

async function end(command: 'disconnect' | 'sign_out') {
  session.error = ''
  try {
    await invoke(command)
  } catch (e) {
    session.error = String(e)
  }
  session.user = null
  session.step = null
  session.build = null
  await loadKeys()
}
export const disconnect = () => end('disconnect')
export const signOut = () => end('sign_out')
