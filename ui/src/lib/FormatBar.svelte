<script lang="ts" module>
  import { fence, link, prefix, wrap, type Edit } from './markdown'
  import type { IconName } from './Icon.svelte'

  type Tool = { label: string; icon: IconName; keys?: string; run: (text: string, start: number, end: number) => Edit }
  const mark = (m: string): Tool['run'] => (t, s, e) => wrap(t, s, e, m)
  const line = (m: string): Tool['run'] => (t, s, e) => prefix(t, s, e, m)
  const TOOLS: Tool[] = [
    { label: 'Bold', icon: 'bold', keys: 'Ctrl+B', run: mark('**') },
    { label: 'Italic', icon: 'italic', keys: 'Ctrl+I', run: mark('*') },
    { label: 'Underline', icon: 'underline', keys: 'Ctrl+U', run: mark('__') },
    { label: 'Strikethrough', icon: 'strike', keys: 'Ctrl+Shift+X', run: mark('~~') },
    { label: 'Heading', icon: 'heading', run: line('# ') },
    { label: 'Quote', icon: 'quote', run: line('> ') },
    { label: 'Bulleted list', icon: 'list', run: line('- ') },
    { label: 'Link', icon: 'chain', keys: 'Ctrl+K', run: link },
    { label: 'Code', icon: 'code', keys: 'Ctrl+E', run: mark('`') },
    { label: 'Code block', icon: 'codeBlock', run: fence },
    { label: 'Spoiler', icon: 'hide', run: mark('||') },
  ]

  function apply(box: HTMLTextAreaElement, tool: Tool) {
    const e = tool.run(box.value, box.selectionStart, box.selectionEnd)
    box.focus()
    box.setSelectionRange(e.from, e.to)
    // the one way to change a text box that Ctrl+Z can take back
    if (!document.execCommand('insertText', false, e.insert)) {
      box.setRangeText(e.insert)
      box.dispatchEvent(new Event('input', { bubbles: true }))
    }
    box.setSelectionRange(e.start, e.end)
  }

  /** Runs the shortcut that was pressed, if it is one. */
  export function formatKey(e: KeyboardEvent & { currentTarget: HTMLTextAreaElement }): boolean {
    if (!e.ctrlKey || e.altKey || e.key.length !== 1) return false
    const pressed = `Ctrl+${e.shiftKey ? 'Shift+' : ''}${e.key.toUpperCase()}`
    const tool = TOOLS.find((t) => t.keys === pressed)
    if (!tool) return false
    e.preventDefault()
    apply(e.currentTarget, tool)
    return true
  }
</script>

<script lang="ts">
  import Icon from './Icon.svelte'
  /** The text box the buttons work on. */
  let { box, disabled = false }: { box: HTMLTextAreaElement | undefined; disabled?: boolean } = $props()
</script>

<div class="bar" role="toolbar" aria-label="Text formatting">
  {#each TOOLS as t (t.label)}
    <!-- mousedown would take the focus and the selection off the text box -->
    <button type="button" aria-label={t.label} title={t.keys ? `${t.label} (${t.keys})` : t.label} {disabled} onmousedown={(e) => e.preventDefault()} onclick={() => box && apply(box, t)}>
      <Icon name={t.icon} size={15} />
    </button>
  {/each}
</div>

<style>
  .bar { display: flex; flex-wrap: wrap; gap: 2px; }
  button { display: grid; place-items: center; width: 30px; height: 28px; padding: 0; border: 0; background: transparent; color: var(--muted); border-radius: var(--radius); transition: color var(--ease), background var(--ease); }
  button:hover:not(:disabled) { color: var(--text); background: var(--surface-2); }
  button:active:not(:disabled) { color: var(--accent); }
  button:disabled { opacity: 0.45; }
</style>
