<script lang="ts">
  import { chooseGuild, guildList } from './bot.svelte'
  import Icon from './Icon.svelte'
  import { saved } from './saved.svelte'
  import ServerIcon from './ServerIcon.svelte'
  let { onpick }: { onpick?: () => void } = $props()
  const pick = (id: string) => { onpick?.(); void chooseGuild(id) }
</script>

<ul>
  {#each guildList() as g (g.id)}
    <li>
      <button aria-pressed={g.id === saved.guild} class:on={g.id === saved.guild} onclick={() => pick(g.id)}>
        <ServerIcon server={g} size={28} /><span>{g.name}</span>{#if g.id === saved.guild}<Icon name="check" size={16} />{/if}
      </button>
    </li>
  {/each}
</ul>

<style>
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 2px; text-align: left; }
  button { display: flex; align-items: center; gap: 10px; width: 100%; min-height: 42px; padding: 6px 10px; border: 0; background: transparent; color: var(--text); font-size: 14px; text-align: left; border-radius: var(--radius); transition: background var(--ease); }
  button:hover, button.on { background: var(--surface-2); }
  button :global(svg) { color: var(--accent); }
  span { flex: 1; overflow-wrap: anywhere; }
</style>
