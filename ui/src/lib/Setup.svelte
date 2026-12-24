<script lang="ts">
  // First-run guide: everyone makes their own Discord application, bot and keys.
  import { openUrl } from './api'
  import AppKeys from './AppKeys.svelte'
  import { bot, guildList, keys } from './bot.svelte'
  import BotKey from './BotKey.svelte'
  import Icon from './Icon.svelte'
  import { saved } from './saved.svelte'
  import { attempt, toast, ui } from './ui.svelte'

  const PORTAL = 'https://discord.com/developers/applications'
  const REDIRECT = 'http://localhost:47831'

  const secured = $derived(!!bot.profile && !bot.profile.public && bot.profile.can_read)
  const added = $derived(bot.state === 'online' && guildList().length > 0)
  const finish = () => { saved.setupDone = true; ui.setup = false }
  const go = (url: string) => attempt('Opening the page', () => openUrl(url))
  const copy = () => attempt('Copying', async () => { await navigator.clipboard.writeText(REDIRECT); toast('Copied') })
</script>

<div class="guide">
  <header>
    <img src="/favicon.svg" alt="" width="48" height="48" />
    <div>
      <h1>Set up Axion</h1>
      <p>Axion runs on your own Discord bot. Only you hold its keys, and they never leave this PC except to sign in to Discord.</p>
    </div>
  </header>

  <ol>
    <li class="card" class:done={keys.has_bot}>
      <h2>Create the application {#if keys.has_bot}<span class="ok"><Icon name="check" size={16} /> Done</span>{/if}</h2>
      <p>Open the Developer Portal, sign in, press <b>New Application</b> and name it.</p>
      <button class="btn" onclick={() => go(PORTAL)}><Icon name="link" size={15} /> Open the Developer Portal</button>
    </li>
    <li class="card" class:done={secured}>
      <h2>Keep the bot private {#if secured}<span class="ok"><Icon name="check" size={16} /> Done</span>{/if}</h2>
      <p>On <b>Installation</b>, set the install link to <b>None</b> and save. Then on <b>Bot</b>, turn <b>Public Bot</b> off, so nobody else can add your bot.</p>
      <p>On the same page, turn <b>Message Content Intent</b> on, so Axion can show chats. Save.</p>
    </li>
    <li class="card" class:done={keys.has_bot}>
      <h2>Copy the bot token {#if keys.has_bot}<span class="ok"><Icon name="check" size={16} /> Saved</span>{/if}</h2>
      {#if keys.has_bot}<p>The token is already on this PC. You only need a new one if you reset it on Discord.</p>
      {:else}<p>On <b>Bot</b>, press <b>Reset Token</b> and paste the token here. It gives full control of the bot, so never share it.</p>{/if}
      <BotKey />
    </li>
    <li class="card" class:done={added}>
      <h2>Add the bot to your server {#if added}<span class="ok"><Icon name="check" size={16} /> Added</span>{/if}</h2>
      <p>Pick a server you manage and accept the permissions. To time out or move someone, the bot's role has to be above theirs in <b>Server Settings, Roles</b>.</p>
      <button class="btn" disabled={!bot.profile} onclick={() => go(bot.profile!.invite)}><Icon name="link" size={15} /> Add to a server</button>
    </li>
    <li class="card" class:done={!!keys.client_id}>
      <h2>Mixer, optional {#if keys.client_id}<span class="ok"><Icon name="check" size={16} /> Saved</span>{/if}</h2>
      <p>The Mixer sets your own volume for each person through the Discord app. On <b>OAuth2</b>, add this redirect and save:</p>
      <div class="row url"><code>{REDIRECT}</code><button class="btn" onclick={copy}><Icon name="copy" size={15} /> Copy</button></div>
      {#if keys.client_id}<p>The client ID and secret are already on this PC.</p>
      {:else}<p>Then copy the <b>Client ID</b>, press <b>Reset Secret</b>, and paste both here.</p>{/if}
      <AppKeys />
    </li>
  </ol>

  <footer>
    <button class="btn" onclick={finish}>{keys.has_bot ? 'Close' : 'Skip for now'}</button>
    {#if keys.has_bot}<button class="btn primary" onclick={finish}>Open the dashboard</button>{/if}
  </footer>
</div>

<style>
  .guide { max-width: 720px; margin: 0 auto; padding: 24px 16px 32px; display: grid; gap: 16px; }
  header { display: flex; gap: 16px; align-items: center; }
  h1 { font-size: 24px; }
  header p { margin: 4px 0 0; color: var(--muted); font-size: 14px; }
  ol { list-style: none; counter-reset: s; margin: 0; padding: 0; display: grid; gap: 10px; }
  li { counter-increment: s; position: relative; padding-left: 52px; display: grid; gap: 10px; justify-items: start; }
  li::before { content: counter(s); position: absolute; left: 16px; top: 12px; font: 700 20px var(--font-head); color: var(--accent); }
  li.done { border-color: var(--ok); }
  li :global(form) { width: 100%; }
  h2 { display: flex; flex-wrap: wrap; gap: 10px; font-size: 16px; }
  li p { margin: 0; font-size: 14px; color: var(--muted); }
  li p b { color: var(--text); font-weight: 600; }
  .ok { display: inline-flex; align-items: center; gap: 4px; color: var(--ok); font-size: 13px; }
  .url { width: 100%; }
  code { flex: 1; min-width: 0; padding: 7px 10px; background: var(--bg); border: 1px solid var(--surface-2); font-size: 13px; user-select: all; overflow-wrap: anywhere; }
  footer { display: flex; justify-content: flex-end; gap: 8px; }
</style>
