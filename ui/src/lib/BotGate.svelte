<script lang="ts">
  // Shows a bot tab, or what is stopping it from working.
  import type { Snippet } from 'svelte'
  import { openUrl } from './api'
  import { bot, guild, guildList, keys, turnOn } from './bot.svelte'
  import { saved } from './saved.svelte'
  import ServerList from './ServerList.svelte'
  import { attempt, ui } from './ui.svelte'
  let { children }: { children: Snippet } = $props()
</script>

{#if !keys.ready}
  <p class="blank" role="status">Loading…</p>
{:else if !keys.has_bot}
  <section class="blank">
    <h2>Add your bot</h2>
    <p>This tab works through a Discord bot that you own. The guide takes about five minutes.</p>
    <button class="btn primary" onclick={() => (ui.setup = true)}>Open the setup guide</button>
  </section>
{:else if bot.state === 'connecting' && !guild()}
  <p class="blank" role="status">Connecting to Discord…</p>
{:else if bot.state === 'error'}
  <section class="blank">
    <h2>The bot stopped</h2>
    <p class="err" role="alert">{bot.error || 'It lost its connection.'}</p>
    <div class="act">
      <button class="btn primary" onclick={turnOn}>Try again</button>
      <button class="btn" onclick={() => (ui.tab = 'settings')}>Settings</button>
    </div>
  </section>
{:else if bot.state === 'off'}
  <section class="blank">
    <h2>The bot is off</h2>
    <p>It runs inside Axion, and only while Axion is open.</p>
    <button class="btn primary" onclick={turnOn}>Turn it on</button>
  </section>
{:else if !guildList().length}
  <section class="blank">
    <h2>The bot isn't in a server</h2>
    <p>Add it to a server you manage. It shows up here by itself.</p>
    <button class="btn primary" onclick={() => bot.profile && attempt('Opening the invite', () => openUrl(bot.profile!.invite))}>Add to a server</button>
  </section>
{:else if !guild()}
  <section class="blank">
    {#if saved.guild}
      <h2>Waiting for {saved.guildName || 'your server'}</h2>
      <p>If it doesn't show up, the bot isn't in it any more. You can pick another server.</p>
    {:else}
      <h2>Pick a server</h2>
      <p>Everything you do in Axion happens in this server only, until you switch at the top.</p>
    {/if}
    <div class="list"><ServerList /></div>
  </section>
{:else}
  <!-- a fresh tab per server: selections, drafts and replies never carry over -->
  {#key saved.guild}{@render children()}{/key}
{/if}

<style>
  .act { display: flex; gap: 8px; justify-content: center; margin-top: 16px; }
  .err { margin: 0; }
  .list { padding: 6px; border: 1px solid var(--surface-2); background: var(--surface); }
</style>
