<script lang="ts">
  // The server every bot tab works on, and the way to change it.
  import { guild } from './bot.svelte'
  import Icon from './Icon.svelte'
  import ServerIcon from './ServerIcon.svelte'
  import ServerList from './ServerList.svelte'
  let open = $state(false)
  let root = $state<HTMLElement>()
  let button = $state<HTMLButtonElement>()
  const g = $derived(guild())
  const outside = (e: Event) => { if (open && !root?.contains(e.target as Node)) open = false }
  const shut = () => { open = false; button?.focus() }
</script>

<svelte:window onpointerdown={outside} onfocusin={outside} />

<div class="root" bind:this={root}>
  <button class="cur" bind:this={button} aria-expanded={open} aria-label="Server: {g?.name ?? 'none picked'}. Change server" onclick={() => (open = !open)}>
    {#if g}<ServerIcon server={g} /><b>{g.name}</b>{:else}<b>Pick a server</b>{/if}<Icon name="down" size={16} />
  </button>
  {#if open}
    <div class="menu"><ServerList onpick={shut} /></div>
  {/if}
</div>

<svelte:document onkeydown={(e) => { if (open && e.key === 'Escape') shut() }} />

<style>
  .root { position: relative; min-width: 0; }
  .cur { display: flex; align-items: center; gap: 8px; max-width: 280px; min-height: 38px; padding: 5px 10px 5px 6px; color: var(--text); background: var(--surface); border: 1px solid var(--surface-2); border-radius: var(--radius); transition: border-color var(--ease); }
  .cur:hover, .cur[aria-expanded='true'] { border-color: var(--accent); }
  b { min-width: 0; padding-left: 4px; font-size: 14px; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .cur > :global(svg) { color: var(--muted); }
  .menu { position: absolute; z-index: 4; top: calc(100% + 6px); left: 0; width: 280px; max-width: calc(100vw - 32px); max-height: 60vh; overflow-y: auto; padding: 6px; background: var(--surface); border: 1px solid var(--surface-2); border-radius: var(--radius); box-shadow: 0 10px 30px rgb(0 0 0 / 0.45); }
</style>
