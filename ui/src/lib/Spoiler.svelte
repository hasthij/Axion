<script lang="ts">
  import type { Snippet } from 'svelte'
  let { block = false, children }: { block?: boolean; children: Snippet } = $props()
  let shown = $state(false)
</script>

{#if shown}<svelte:element this={block ? 'div' : 'span'} class="shown">{@render children()}</svelte:element>{:else}<button type="button" onclick={() => (shown = true)}>Spoiler</button>{/if}

<style>
  .shown { background: var(--surface-2); padding: 0 3px; }
  button { justify-self: start; padding: 0 8px; border: 0; background: var(--surface-2); color: var(--muted); font-size: 0.85em; }
  button:hover { color: var(--text); }
</style>
