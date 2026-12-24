<script lang="ts">
  import { onMount } from 'svelte'
  import { invoke, openUrl } from './api'
  import AppKeys from './AppKeys.svelte'
  import { bot, guild, keys, loadKeys, turnOff, turnOn } from './bot.svelte'
  import BotKey from './BotKey.svelte'
  import DesignLab from './DesignLab.svelte'
  import { BUILDS, prefs } from './prefs.svelte'
  import { log, saved } from './saved.svelte'
  import { connect, disconnect, session, signOut } from './session.svelte'
  import Switch from './Switch.svelte'
  import { attempt, confirm, ui } from './ui.svelte'
  import { checkUpdate, installUpdate, update } from './update.svelte'

  const STATE = { off: 'Off', connecting: 'Connecting…', online: 'Online', error: 'Stopped' }
  let startup = $state(false)
  const g = $derived(guild())

  onMount(() => { void attempt('Reading the startup setting', async () => (startup = await invoke<boolean>('autostart_get'))) })
  const setStartup = () => attempt('Changing the startup setting', async () => { await invoke('autostart_set', { on: !startup }); startup = !startup })

  async function forgetBot() {
    if (!(await confirm({ title: 'Remove the bot token?', body: 'The bot goes offline and its token is deleted from this PC. The bot itself stays in your servers.', yes: 'Remove', danger: true }))) return
    if (await attempt('Removing the token', () => invoke('bot_token_forget'))) bot.profile = null
    await loadKeys()
  }
  async function forgetApp() {
    if (!(await confirm({ title: 'Remove the Mixer keys?', body: 'This deletes the client ID and secret from this PC and signs the Mixer out.', yes: 'Remove', danger: true }))) return
    await signOut()
    await attempt('Removing the keys', () => invoke('app_keys_forget'))
    await loadKeys()
  }
</script>

<section class="card">
  <div class="row">
    <div><h2>Bot</h2><p class="note" class:err={bot.state === 'error'}>{bot.profile?.name ?? 'No bot yet'}, {STATE[bot.state].toLowerCase()}{bot.error ? `: ${bot.error}` : ''}</p></div>
    <Switch on={bot.state === 'online' || bot.state === 'connecting'} label="Run the bot" disabled={!keys.has_bot} onclick={() => (bot.state === 'online' || bot.state === 'connecting' ? turnOff() : turnOn())} />
  </div>
  {#if bot.profile?.public}<p class="warn">Anyone can add this bot to their server. Turn <b>Public Bot</b> off in the Developer Portal.</p>{/if}
  {#if bot.profile && !bot.profile.can_read}<p class="warn">Message Content Intent is off, so chats look empty. Turn it on in the Developer Portal, then turn the bot off and on.</p>{/if}
  {#if g?.missing.length}<p class="warn">In {g.name} the bot is missing: {g.missing.join(', ')}. Add it again to grant them.</p>{/if}
  <BotKey />
  <div class="acts">
    <button class="btn" onclick={() => (ui.setup = true)}>Setup guide</button>
    <button class="btn" disabled={!bot.profile} onclick={() => attempt('Opening the invite', () => openUrl(bot.profile!.invite))}>Add to a server</button>
    <button class="btn danger" disabled={!keys.has_bot} onclick={forgetBot}>Remove token</button>
  </div>
</section>

<section class="card">
  <h2>Ask to reconnect</h2>
  <label><span>Message. <code>{'{user}'}</code> becomes the tag.</span><textarea class="field" rows="2" maxlength="1500" bind:value={saved.reconnectText}></textarea></label>
  {#if g}
    <label>Send it in
      <select class="field" value={saved.reconnectChannel[g.id] ?? ''} onchange={(e) => (saved.reconnectChannel[g.id] = e.currentTarget.value)}>
        <option value="">The chat of their voice channel</option>
        {#each g.channels.filter((c) => !c.missing.includes('Send Messages')) as c (c.id)}<option value={c.id}>{c.name}</option>{/each}
      </select>
    </label>
  {/if}
</section>

{#if saved.templates.length}
  <section class="card">
    <h2>Message templates</h2>
    <ul>{#each saved.templates as t, i}<li><span>{t}</span><button class="btn" onclick={() => saved.templates.splice(i, 1)}>Remove</button></li>{/each}</ul>
  </section>
{/if}

<section class="card">
  <div class="row">
    <div><h2>Mixer</h2><p class="note">{session.user ? `Signed in as ${session.user.name}${session.build ? ` on ${BUILDS[session.build]}` : ''}` : 'Not connected to the Discord app'}</p></div>
    <div class="acts">
      {#if session.user}<button class="btn" onclick={disconnect}>Disconnect</button>{:else}<button class="btn" disabled={!keys.client_id || session.busy} onclick={connect}>{session.busy ? 'Connecting…' : 'Connect'}</button>{/if}
      <button class="btn" disabled={!keys.signed_in} onclick={signOut}>Sign out</button>
    </div>
  </div>
  {#if session.error}<p class="err" role="alert">{session.error}</p>{/if}
  <label>Discord client
    <select class="field" bind:value={prefs.build} onchange={() => { if (session.user) void connect() }}>
      {#each Object.entries(BUILDS) as [id, name] (id)}<option value={id}>{name}</option>{/each}
    </select>
  </label>
  <AppKeys />
  {#if keys.client_id}<div class="acts"><button class="btn danger" onclick={forgetApp}>Remove keys</button></div>{/if}
</section>

<section class="card">
  <div class="row">
    <div><h2>Start with Windows</h2><p class="note">Opens hidden in the tray and connects by itself.</p></div>
    <Switch on={startup} label="Start with Windows" onclick={setStartup} />
  </div>
</section>

<section class="card">
  <div class="row">
    <div>
      <h2>Axion {update.current}</h2>
      <p class="note" role="status">
        {#if update.state === 'installing'}Downloading {update.percent}%
        {:else if update.next}Version {update.next.version} is ready to install.
        {:else if update.state === 'latest'}You have the latest version.
        {:else}Updates are signed and come from the project's GitHub page.{/if}
      </p>
    </div>
    {#if update.next}
      <button class="btn primary" disabled={update.state === 'installing'} onclick={installUpdate}>Install and restart</button>
    {:else}
      <button class="btn" disabled={update.state === 'checking'} onclick={checkUpdate}>{update.state === 'checking' ? 'Checking…' : 'Check for updates'}</button>
    {/if}
  </div>
  {#if update.error}<p class="err" role="alert">{update.error}</p>{/if}
</section>

<details class="card"><summary>Look and theme</summary><DesignLab /></details>

<details class="card">
  <summary>Action log ({log.entries.length})</summary>
  {#if log.entries.length}
    <ul class="log">{#each log.entries as e (e)}<li class:bad={!e.ok}><time>{new Date(e.at).toLocaleString([], { dateStyle: 'short', timeStyle: 'medium' })}</time><span>{e.text}</span></li>{/each}</ul>
    <button class="btn" onclick={() => (log.entries = [])}>Clear the log</button>
  {:else}<p class="note">What you do with the bot is listed here, on this PC only.</p>{/if}
</details>

<style>
  .card { display: grid; gap: 12px; }
  details.card { display: block; }
  summary { cursor: pointer; font: 600 15px var(--font-head); }
  details[open] summary { margin-bottom: 12px; }
  h2 { font-size: 15px; }
  label { display: grid; gap: 4px; font-size: 13px; color: var(--muted); }
  .acts { display: flex; flex-wrap: wrap; gap: 8px; }
  .warn { margin: 0; padding: 8px 10px; font-size: 13px; border: 1px solid var(--accent); }
  ul { list-style: none; margin: 0; padding: 0; }
  li { display: flex; justify-content: space-between; align-items: center; gap: 12px; padding: 8px 0; border-top: 1px solid var(--surface-2); font-size: 13px; overflow-wrap: anywhere; }
  .log { max-height: 320px; overflow-y: auto; margin-bottom: 12px; user-select: text; }
  .log li { justify-content: flex-start; align-items: baseline; }
  .log time { flex: none; color: var(--muted); font-size: 12px; }
  .bad span { color: var(--err); }
</style>
