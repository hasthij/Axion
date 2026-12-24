<script lang="ts">
  // A key that is already on this PC. Secrets are never read back, so they show as dots.
  import Icon from './Icon.svelte'
  let { label, value = '' }: { label: string; value?: string } = $props()
</script>

<div class="key">
  <span class="label">{label}</span>
  {#if value}<code>{value}</code>{:else}<span class="dots" aria-label="Hidden">••••••••••••</span>{/if}
  <span class="ok"><Icon name="check" size={15} /> Saved</span>
</div>

<style>
  .key { display: grid; grid-template-columns: 104px 1fr auto; align-items: center; gap: 10px; min-height: 38px; padding: 6px 10px; font-size: 13px; background: var(--bg); border: 1px solid var(--surface-2); border-radius: var(--radius); }
  .label { color: var(--muted); }
  code { font-size: 13px; user-select: text; overflow-wrap: anywhere; }
  .dots { color: var(--muted); letter-spacing: 0.1em; overflow: hidden; }
  .ok { display: inline-flex; align-items: center; gap: 4px; color: var(--ok); }
</style>
