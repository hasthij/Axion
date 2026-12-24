<script lang="ts">
  import { onMount } from 'svelte'
  import { SvelteSet } from 'svelte/reactivity'
  import type { Action, Channel, Person } from './api'
  import { act, askReconnect, bot, channelName, guild, people } from './bot.svelte'
  import Icon from './Icon.svelte'
  import Pick from './Pick.svelte'
  import { names, timedOut } from './rules'
  import { saved } from './saved.svelte'
  import { confirm } from './ui.svelte'

  const TIMEOUTS = [
    { value: '60', label: '1 minute' },
    { value: '300', label: '5 minutes' },
    { value: '600', label: '10 minutes' },
    { value: '3600', label: '1 hour' },
    { value: '86400', label: '1 day' },
    { value: '604800', label: '1 week' },
  ]
  const TICK_MS = 15_000

  const picked = new SvelteSet<string>()
  let showEmpty = $state(false)
  let now = $state(Date.now())

  const g = $derived(guild()!)
  const all = $derived(people())
  const voice = $derived(g.channels.filter((c) => c.voice))
  const shown = $derived(voice.filter((c) => showEmpty || all.some((p) => p.channel === c.id)))
  // people who leave voice drop out of the selection by themselves
  const chosen = $derived(all.filter((p) => picked.has(p.id)))
  const left = $derived(bot.left.filter((p) => p.guild === g.id))
  // people in voice have this in their Timeout menu
  const away = $derived(saved.timeouts.filter((t) => t.guild === g.id && t.until > now && !all.some((p) => p.id === t.id)))

  const inside = (c: Channel) => all.filter((p) => p.channel === c.id)
  const lacks = (name: string) => g.missing.includes(name)
  const why = (label: string, permission: string) => (lacks(permission) ? `The bot needs the ${permission} permission` : label)
  const targets = (except?: string) => voice.filter((c) => c.id !== except).map((c) => ({ value: c.id, label: c.name }))

  onMount(() => {
    const t = setInterval(() => (now = Date.now()), TICK_MS)
    return () => clearInterval(t)
  })

  function pickAll(c: Channel, on: boolean) {
    for (const p of inside(c)) on ? picked.add(p.id) : picked.delete(p.id)
  }

  const count = (n: number) => (n === 1 ? '1 person' : `${n} people`)
  async function group(who: Person[], action: Action, title: string, yes: string) {
    const list = names(who.map((p) => p.name), 6)
    if (!who.length || !(await confirm({ title, body: `${list}. This happens in ${g.name}.`, yes, danger: action.do === 'disconnect' }))) return
    await act(who, action)
    picked.clear()
  }
  const moveAll = (who: Person[], channel: string) =>
    group(who.filter((p) => p.channel !== channel), { do: 'move', channel }, `Move ${count(who.filter((p) => p.channel !== channel).length)} to ${channelName(channel)}?`, 'Move')
  const cutAll = (who: Person[]) => group(who, { do: 'disconnect' }, `Disconnect ${count(who.length)} from voice?`, 'Disconnect')
  const muteAll = (who: Person[], on: boolean) => {
    const them = who.filter((p) => !p.bot && p.mute !== on)
    return group(them, { do: 'mute', on }, `Server ${on ? 'mute' : 'unmute'} ${count(them.length)}?`, on ? 'Mute' : 'Unmute')
  }

  const until = (at: string | number) => new Date(at).toLocaleString([], { dateStyle: 'medium', timeStyle: 'short' })
</script>

{#snippet groupActions(who: Person[], except?: string)}
  {@const humans = who.filter((p) => !p.bot)}
  {@const muted = humans.length > 0 && humans.every((p) => p.mute)}
  <Pick label="Move to…" title={why('Move all to another channel', 'Move Members')} options={targets(except)} disabled={lacks('Move Members')} onpick={(c) => moveAll(who, c)} />
  <button class="btn" title={why('', 'Mute Members')} disabled={lacks('Mute Members') || !humans.length} onclick={() => muteAll(who, !muted)}>{muted ? 'Unmute' : 'Mute'}</button>
  <button class="btn danger" title={why('', 'Move Members')} disabled={lacks('Move Members')} onclick={() => cutAll(who)}>Disconnect</button>
{/snippet}

<div class="top">
  <p class="muted">{all.length ? `${count(all.length)} in voice` : 'Nobody is in voice'}</p>
  <label class="chk"><input type="checkbox" bind:checked={showEmpty} /> Show empty channels</label>
</div>

{#if chosen.length}
  <div class="card sel" role="region" aria-label="Selected people">
    <b>{chosen.length} selected</b>
    <div class="acts">
      {@render groupActions(chosen)}
      <button class="btn square" aria-label="Clear selection" title="Clear selection" onclick={() => picked.clear()}><Icon name="close" size={16} /></button>
    </div>
  </div>
{/if}

{#each shown as c (c.id)}
  {@const here = inside(c)}
  <section class="card chan" aria-label={c.name}>
    <header>
      <input type="checkbox" aria-label="Select everyone in {c.name}" disabled={!here.length} checked={here.length > 0 && here.every((p) => picked.has(p.id))} onchange={(e) => pickAll(c, e.currentTarget.checked)} />
      <h2>{c.name}</h2>
      <span class="muted n">{here.length}{c.user_limit ? ` / ${c.user_limit}` : ''}</span>
      {#if here.length}<div class="acts">{@render groupActions(here, c.id)}</div>{/if}
    </header>
    {#if here.length}
      <ul>
        {#each here as p (p.id)}
          {@const out = timedOut(p, now)}
          <li>
            <input type="checkbox" aria-label="Select {p.name}" checked={picked.has(p.id)} onchange={(e) => (e.currentTarget.checked ? picked.add(p.id) : picked.delete(p.id))} />
            <img class="face" src={p.avatar} alt="" loading="lazy" />
            <div class="who">
              <b>{p.name}</b>
              <span class="tags">
                {#if p.bot}<i>Bot</i>{/if}
                {#if p.self_deaf}<i>Deafened</i>{:else if p.self_mute}<i>Muted</i>{/if}
                {#if p.stream}<i class="live">Live</i>{/if}
                {#if p.video}<i>Camera</i>{/if}
                {#if out}<i class="bad" title="Until {until(p.timeout_until!)}">Timed out</i>{/if}
              </span>
            </div>
            <div class="acts">
              <button class="btn square" class:on={p.mute} aria-pressed={p.mute} aria-label="Server mute {p.name}" title={why(p.mute ? 'Server unmute' : 'Server mute', 'Mute Members')} disabled={lacks('Mute Members')} onclick={() => act([p], { do: 'mute', on: !p.mute })}><Icon name={p.mute ? 'voiceOff' : 'voice'} size={16} /></button>
              <button class="btn square" class:on={p.deaf} aria-pressed={p.deaf} aria-label="Server deafen {p.name}" title={why(p.deaf ? 'Server undeafen' : 'Server deafen', 'Deafen Members')} disabled={lacks('Deafen Members')} onclick={() => act([p], { do: 'deafen', on: !p.deaf })}><Icon name={p.deaf ? 'deafenOff' : 'deafen'} size={16} /></button>
              <button class="btn square" aria-label="Ask {p.name} to reconnect" title="Tag them and ask them to reconnect" disabled={p.bot} onclick={() => askReconnect(p)}><Icon name="bell" size={16} /></button>
              <Pick label="Move" title={why(`Move ${p.name}`, 'Move Members')} options={targets(c.id)} disabled={lacks('Move Members')} onpick={(channel) => act([p], { do: 'move', channel })} />
              <Pick label="Timeout" title={why(`Time out ${p.name}`, 'Timeout Members')} options={out ? [{ value: '0', label: 'End timeout' }, ...TIMEOUTS] : TIMEOUTS} disabled={p.bot || lacks('Timeout Members')} onpick={(s) => act([p], { do: 'timeout', seconds: Number(s) })} />
              <button class="btn square danger" aria-label="Disconnect {p.name}" title={why('Disconnect from voice', 'Move Members')} disabled={lacks('Move Members')} onclick={() => act([p], { do: 'disconnect' })}><Icon name="leave" size={16} /></button>
            </div>
          </li>
        {/each}
      </ul>
    {/if}
  </section>
{:else}
  <section class="blank">
    <h2>It's quiet</h2>
    <p>When someone joins a voice channel in {g.name}, they show up here.</p>
  </section>
{/each}

{#if away.length}
  <section class="card">
    <h2>Timed out</h2>
    <ul>
      {#each away as p (p.id)}
        <li>
          <img class="face" src={p.avatar} alt="" loading="lazy" />
          <div class="who"><b>{p.name}</b><span class="muted">Until {until(p.until)}</span></div>
          <button class="btn" title={why('', 'Timeout Members')} disabled={lacks('Timeout Members')} onclick={() => act([p], { do: 'timeout', seconds: 0 })}>End timeout</button>
        </li>
      {/each}
    </ul>
  </section>
{/if}

{#if left.length}
  <section class="card">
    <h2>Just left</h2>
    <ul>
      {#each left as p (p.id)}
        <li>
          <img class="face" src={p.avatar} alt="" loading="lazy" />
          <div class="who"><b>{p.name}</b><span class="muted">{channelName(p.channel)}, {new Date(p.at).toLocaleTimeString([], { timeStyle: 'short' })}</span></div>
          <button class="btn" onclick={() => askReconnect(p)}><Icon name="bell" size={16} /> Ask to reconnect</button>
        </li>
      {/each}
    </ul>
  </section>
{/if}

<style>
  .top { display: flex; justify-content: space-between; align-items: center; gap: 12px; }
  .top p { margin: 0; font-size: 13px; }
  .chk { display: flex; align-items: center; gap: 8px; font-size: 13px; color: var(--muted); cursor: pointer; }
  .sel { position: sticky; top: 0; z-index: 2; display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px; border-color: var(--accent); }
  .acts { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; }
  header { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; }
  header .acts { margin-left: auto; }
  h2 { font-size: 15px; }
  .n { font-size: 12px; font-variant-numeric: tabular-nums; }
  ul { list-style: none; margin: 10px 0 0; padding: 0; }
  li { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; padding: 8px 0; border-top: 1px solid var(--surface-2); }
  .who { flex: 1 1 130px; min-width: 0; display: grid; }
  .who b { font-weight: 500; font-size: 14px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .who .muted { font-size: 12px; }
  .tags { display: flex; flex-wrap: wrap; gap: 8px; }
  .tags i { font-style: normal; font-size: 12px; color: var(--muted); }
  .tags .live { color: var(--accent); }
  .tags .bad { color: var(--err); }
</style>
