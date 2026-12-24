<script lang="ts">
  import type { Guild } from './api'
  import { initials } from './rules'
  let { server, size = 24 }: { server: Pick<Guild, 'name' | 'icon'>; size?: number } = $props()
</script>

{#if server.icon}
  <img src={server.icon} alt="" width={size} height={size} />
{:else}
  <span aria-hidden="true" style="width:{size}px;height:{size}px;font-size:{Math.round(size * 0.42)}px">{initials(server.name)}</span>
{/if}

<style>
  img, span { flex: none; border-radius: var(--radius); object-fit: cover; background: var(--surface-2); }
  span { display: grid; place-items: center; font-weight: 600; color: var(--text); }
</style>
