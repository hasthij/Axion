// Short notices and the confirmation dialog.
import { record } from './saved.svelte'

const SHOWN_MS = 4000
const ERROR_MS = 8000

export type Tab = 'mixer' | 'voice' | 'messages' | 'sounds' | 'streams' | 'settings'
export type Toast = { id: number; text: string; ok: boolean }
export type Question = { title: string; body: string; yes: string; danger?: boolean }

export const ui = $state({
  tab: 'voice' as Tab,
  setup: false,
  toasts: [] as Toast[],
  question: null as Question | null,
})

let next = 0
let answer: ((yes: boolean) => void) | null = null

export function dismiss(id: number) {
  ui.toasts = ui.toasts.filter((t) => t.id !== id)
}
export function toast(text: string, ok = true) {
  const id = next++
  ui.toasts = [...ui.toasts, { id, text, ok }].slice(-3)
  setTimeout(() => dismiss(id), ok ? SHOWN_MS : ERROR_MS)
}

/** Shows a notice and writes it to the action log. */
export function report(text: string, ok = true) {
  record(text, ok)
  toast(text, ok)
}

/** Runs something and shows what went wrong. True when it worked. */
export async function attempt(what: string, run: () => Promise<unknown>): Promise<boolean> {
  try {
    await run()
    return true
  } catch (e) {
    report(`${what} failed: ${e}`, false)
    return false
  }
}

export function confirm(q: Question): Promise<boolean> {
  answer?.(false)
  ui.question = q
  return new Promise((done) => (answer = done))
}
export function settle(yes: boolean) {
  ui.question = null
  answer?.(yes)
  answer = null
}
