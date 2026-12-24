<script lang="ts">
  import { onMount } from 'svelte'
  import { bot, guild, guildList, keys, listenBot, loadKeys, turnOn } from './lib/bot.svelte'
  import BotGate from './lib/BotGate.svelte'
  import Confirm from './lib/Confirm.svelte'
  import Icon, { type IconName } from './lib/Icon.svelte'
  import Messages from './lib/Messages.svelte'
  import MixerTab from './lib/MixerTab.svelte'
  import { startMixer } from './lib/mixer.svelte'
  import { saved } from './lib/saved.svelte'
  import { connect, listenSession } from './lib/session.svelte'
  import Settings from './lib/Settings.svelte'
  import Setup from './lib/Setup.svelte'
  import Soundboard from './lib/Soundboard.svelte'
  import Streams from './lib/Streams.svelte'
  import { attempt, dismiss, ui, type Tab } from './lib/ui.svelte'
  import { installUpdate, startUpdates, update } from './lib/update.svelte'
  import Voice from './lib/Voice.svelte'

  const TABS: { id: Tab; label: string; icon: IconName }[] = [
    { id: 'voice', label: 'Voice', icon: 'voice' },
    { id: 'messages', label: 'Messages', icon: 'messages' },
    { id: 'sounds', label: 'Sounds', icon: 'sounds' },
    { id: 'streams', label: 'Streams', icon: 'streams' },
    { id: 'mixer', label: 'Mixer', icon: 'mixer' },
    { id: 'settings', label: 'Settings', icon: 'settings' },
  ]
  const STATE = { off: 'Bot off', connecting: 'Connecting…', online: 'Online', error: 'Bot stopped' }
  const botTab = $derived(ui.tab !== 'mixer' && ui.tab !== 'settings')

  onMount(() => {
    const stops = [listenBot(), listenSession(), startMixer()]
    void begin()
    return () => stops.forEach((stop) => stop())
  })

  async function begin() {
    await attempt('Reading your keys', loadKeys)
    if (keys.ready && !keys.has_bot && !saved.setupDone) ui.setup = true
    if (keys.has_bot && saved.on) void turnOn()
    // with Discord closed this fails, and only the Mixer tab says so
    if (keys.signed_in) void connect()
    await attempt('Checking for updates', startUpdates)
  }
</script>

{#if ui.setup}
  <main class="full"><Setup /></main>
{:else}
  <div class="shell">
    <nav aria-label="Main">
      <img class="mark" src="/favicon.svg" alt="Axion" width="36" height="36" />
      {#each TABS as t (t.id)}
        <button class="tab" class:on={ui.tab === t.id} aria-current={ui.tab === t.id ? 'page' : undefined} title={t.label} onclick={() => (ui.tab = t.id)}>
          <Icon name={t.icon} size={20} /><span>{t.label}</span>
        </button>
      {/each}
    </nav>
    <div class="page">
      <header>
        <h1>{TABS.find((t) => t.id === ui.tab)?.label}</h1>
        {#if botTab && bot.state === 'online' && guild()}
          <select class="field" aria-label="Server" value={guild()!.id} onchange={(e) => (saved.guild = e.currentTarget.value)}>
            {#each guildList() as g (g.id)}<option value={g.id}>{g.name}</option>{/each}
          </select>
        {/if}
        <button class="state {bot.state}" title="Bot settings" onclick={() => (ui.tab = 'settings')}><i></i>{STATE[bot.state]}</button>
      </header>
      {#if update.next}
        <div class="up" role="status">
          <span>Axion {update.next.version} is available.</span>
          <button class="btn" disabled={update.state === 'installing'} onclick={installUpdate}>{update.state === 'installing' ? `${update.percent}%` : 'Install and restart'}</button>
        </div>
      {/if}
      <main class:fixed={ui.tab === 'messages'}>
        {#if ui.tab === 'mixer'}<MixerTab />
        {:else if ui.tab === 'settings'}<Settings />
        {:else}
          <BotGate>
            {#if ui.tab === 'voice'}<Voice />
            {:else if ui.tab === 'messages'}<Messages />
            {:else if ui.tab === 'sounds'}<Soundboard />
            {:else}<Streams />{/if}
          </BotGate>
        {/if}
      </main>
    </div>
  </div>
{/if}

<div class="toasts" aria-live="polite">
  {#each ui.toasts as t (t.id)}
    <div class="toast" class:bad={!t.ok} role={t.ok ? 'status' : 'alert'}><span>{t.text}</span><button aria-label="Dismiss" onclick={() => dismiss(t.id)}><Icon name="close" size={14} /></button></div>
  {/each}
</div>
<Confirm />

<style>
  .full { height: 100%; overflow-y: auto; }
  .shell { height: 100%; display: grid; grid-template-columns: 84px minmax(0, 1fr); }
  nav { display: flex; flex-direction: column; gap: 4px; padding: 14px 8px; background: var(--surface); border-right: 1px solid var(--surface-2); }
  .mark { margin: 0 auto 12px; }
  .tab { display: grid; justify-items: center; gap: 4px; padding: 9px 2px; border: 0; background: transparent; color: var(--muted); font-size: 11px; border-radius: var(--radius); position: relative; transition: color var(--ease), background var(--ease); }
  .tab:hover { color: var(--text); background: color-mix(in srgb, var(--surface-2) 55%, transparent); }
  .tab.on { color: var(--accent); background: var(--surface-2); }
  .tab:last-child { margin-top: auto; }
  .page { display: flex; flex-direction: column; min-width: 0; min-height: 0; }
  header { display: flex; align-items: center; gap: 12px; padding: 12px 16px; border-bottom: 1px solid var(--surface-2); }
  h1 { font-size: 20px; margin-right: auto; }
  header select { width: auto; min-width: 0; max-width: 240px; min-height: 34px; padding: 4px 10px; }
  .state { display: inline-flex; align-items: center; gap: 8px; min-height: 34px; padding: 4px 8px; border: 0; background: transparent; color: var(--muted); font-size: 13px; white-space: nowrap; }
  .state:hover { color: var(--text); }
  .state i { width: 8px; height: 8px; border-radius: 50%; background: var(--muted); }
  .state.online i { background: var(--ok); }
  .state.connecting i { background: var(--accent); }
  .state.error i { background: var(--err); }
  .up { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 8px 16px; font-size: 13px; border-bottom: 1px solid var(--accent); }
  .page main { flex: 1; min-height: 0; overflow-y: auto; padding: 14px 16px 20px; display: flex; flex-direction: column; gap: 10px; }
  .page main.fixed { overflow: hidden; padding-bottom: 14px; }
  .page main > :global(*) { flex-shrink: 0; }
  .page main.fixed > :global(*) { flex-shrink: 1; }
  .toasts { position: fixed; right: 16px; top: 68px; z-index: 5; display: grid; gap: 8px; width: min(360px, calc(100vw - 32px)); }
  .toast { display: flex; align-items: flex-start; gap: 10px; padding: 10px 12px; font-size: 13px; background: var(--surface); border: 1px solid var(--ok); border-radius: var(--radius); box-shadow: 0 6px 20px rgb(0 0 0 / 0.35); }
  .toast.bad { border-color: var(--err); }
  .toast span { flex: 1; overflow-wrap: anywhere; user-select: text; }
  .toast button { padding: 3px; border: 0; background: none; color: var(--muted); }
  .toast button:hover { color: var(--text); }
  @media (max-width: 600px) {
    .shell { grid-template-columns: minmax(0, 1fr); grid-template-rows: minmax(0, 1fr) auto; }
    nav { grid-row: 2; flex-direction: row; padding: 4px; border-right: 0; border-top: 1px solid var(--surface-2); }
    .mark { display: none; }
    .tab { flex: 1; min-width: 0; padding: 8px 0; }
    .tab span { font-size: 10px; }
  }
</style>
