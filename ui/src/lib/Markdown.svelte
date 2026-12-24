<script lang="ts">
  // Message text with Discord's formatting. Builds elements, never HTML from the text.
  import { openUrl } from './api'
  import { parse, type Block, type Inline } from './markdown'
  import Spoiler from './Spoiler.svelte'
  import { attempt } from './ui.svelte'
  let { text }: { text: string } = $props()
  const blocks = $derived(parse(text))
  const open = (url: string) => attempt('Opening the link', () => openUrl(url))
</script>

{#snippet run(parts: Inline[])}
  {#each parts as p}{#if p.t === 'text'}{p.text}{:else if p.t === 'code'}<code>{p.text}</code>{:else if p.t === 'link'}<button class="lnk" title={p.url} onclick={() => open(p.url)}>{p.text}</button>{:else if p.t === 'bold'}<strong>{@render run(p.kids)}</strong>{:else if p.t === 'italic'}<em>{@render run(p.kids)}</em>{:else if p.t === 'under'}<u>{@render run(p.kids)}</u>{:else if p.t === 'strike'}<s>{@render run(p.kids)}</s>{:else}<Spoiler>{@render run(p.kids)}</Spoiler>{/if}{/each}
{/snippet}

{#snippet stack(parts: Block[])}
  {#each parts as b}
    {#if b.t === 'fence'}<pre>{b.text}</pre>
    {:else if b.t === 'spoiler'}<Spoiler block>{@render stack(b.kids)}</Spoiler>
    {:else if b.t === 'li'}<p class="li">{@render run(b.kids)}</p>
    {:else}<p class={b.t}>{@render run(b.kids)}</p>{/if}
  {/each}
{/snippet}

<div class="md">{@render stack(blocks)}</div>

<style>
  .md { display: grid; gap: 2px; min-width: 0; max-width: 100%; font-size: 14px; }
  p { margin: 0; min-height: 1.5em; white-space: pre-wrap; overflow-wrap: anywhere; user-select: text; }
  .h1, .h2, .h3 { font-weight: 700; line-height: 1.3; min-height: 0; margin: 4px 0 2px; }
  .h1 { font-size: 21px; }
  .h2 { font-size: 18px; }
  .h3 { font-size: 15px; }
  .small { font-size: 12px; color: var(--muted); }
  .quote { padding-left: 10px; border-left: 3px solid var(--surface-2); }
  .li { position: relative; padding-left: 18px; }
  .li::before { content: ''; position: absolute; left: 5px; top: 0.65em; width: 5px; height: 5px; border-radius: 50%; background: var(--muted); }
  code, pre { font-family: ui-monospace, 'Cascadia Mono', Consolas, monospace; font-size: 13px; background: var(--bg); border: 1px solid var(--surface-2); }
  code { padding: 1px 4px; }
  pre { margin: 2px 0; padding: 8px 10px; white-space: pre-wrap; overflow-wrap: anywhere; user-select: text; }
  .lnk { display: inline; padding: 0; border: 0; background: none; color: var(--accent); text-align: left; overflow-wrap: anywhere; }
  .lnk:hover { text-decoration: underline; }
</style>
