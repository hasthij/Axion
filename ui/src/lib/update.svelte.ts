// App version and updates.
import { getVersion } from '@tauri-apps/api/app'
import { listen } from '@tauri-apps/api/event'
import { invoke } from './api'

export const update = $state({
  current: '',
  next: null as { version: string; notes: string | null } | null,
  state: 'idle' as 'idle' | 'checking' | 'latest' | 'installing',
  percent: 0,
  error: '',
})

export async function checkUpdate() {
  update.state = 'checking'
  update.error = ''
  try {
    update.next = await invoke('update_check')
    update.state = update.next ? 'idle' : 'latest'
  } catch (e) {
    update.error = String(e)
    update.state = 'idle'
  }
}

export async function installUpdate() {
  update.state = 'installing'
  update.error = ''
  update.percent = 0
  const un = await listen<number>('update', (e) => (update.percent = e.payload))
  try {
    await invoke('update_install')
  } catch (e) {
    update.error = String(e)
  } finally {
    un()
    update.state = 'idle'
  }
}

export async function startUpdates() {
  update.current = await getVersion()
  if (import.meta.env.PROD) await checkUpdate()
}
