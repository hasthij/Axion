<script lang="ts">
  import { invoke, type OwnSound, type Sound } from './api'
  import { bot, botPlace, channelName, guild, people, setVolume } from './bot.svelte'
  import Icon from './Icon.svelte'
  import { record, saved } from './saved.svelte'
  import { attempt, confirm } from './ui.svelte'

  type Tile = { key: string; name: string; emoji: string | null; own: boolean; gain: number; available: boolean }

  let server = $state<Sound[]>([])
  let defaults = $state<Sound[]>([])
  let own = $state<OwnSound[]>([])
  let problem = $state('')
  let find = $state('')
  let target = $state('')
  let starting = $state('')

  const g = $derived(guild()!)
  const id = $derived(g.id)
  const voice = $derived(g.channels.filter((c) => c.voice && !c.stage))
  const place = $derived(botPlace())
  // where the bot already is, else what was picked, else the busiest channel
  const channel = $derived.by(() => {
    if (target && voice.some((c) => c.id === target)) return target
    if (place?.guild === g.id) return place.bot_channel!
    const count = (c: string) => people().filter((p) => p.channel === c && !p.bot).length
    return voice.toSorted((a, b) => count(b.id) - count(a.id))[0]?.id ?? ''
  })
  const lacks = $derived(voice.find((c) => c.id === channel)?.missing.filter((m) => m === 'Connect' || m === 'Speak') ?? [])

  const fromDiscord = (s: Sound): Tile => ({ key: s.sound_id, name: s.name, emoji: s.emoji_name, own: false, gain: s.volume, available: s.available })
  const sections = $derived.by(() => {
    const mine = own.map((s): Tile => ({ key: s.id, name: s.name, emoji: null, own: true, gain: 1, available: true }))
    const theirs = server.map(fromDiscord)
    const stock = defaults.map(fromDiscord)
    const q = find.trim().toLowerCase()
    const hit = (t: Tile) => t.name.toLowerCase().includes(q)
    return [
      { name: 'Favourites', tiles: [...mine, ...theirs, ...stock].filter((t) => saved.favourites.includes(t.key)) },
      { name: 'My sounds', tiles: mine },
      { name: g.name, tiles: theirs },
      { name: 'Discord', tiles: stock },
    ].map((s) => ({ ...s, tiles: s.tiles.filter(hit) })).filter((s) => s.tiles.length)
  })

  $effect(() => { void load(id) })
  async function load(server_: string) {
    problem = ''
    target = ''
    server = []
    try {
      own = await invoke<OwnSound[]>('sounds_list')
      const all = await invoke<{ server: Sound[]; default: Sound[] }>('bot_sounds', { guild: server_ })
      if (server_ !== id) return
      server = all.server
      defaults = all.default
    } catch (e) {
      if (server_ === id) problem = String(e)
    }
  }

  async function play(t: Tile) {
    starting = t.key
    const base = { guild: g.id, channel, name: t.name }
    const ok = await attempt(`Playing ${t.name}`, () =>
      t.own ? invoke('play_own', { ...base, id: t.key }) : invoke('play_discord', { ...base, sound: t.key, gain: t.gain }),
    )
    if (ok) record(`Played ${t.name} in ${channelName(channel)}, ${g.name}`)
    starting = ''
  }
  function star(key: string) {
    const at = saved.favourites.indexOf(key)
    if (at >= 0) saved.favourites.splice(at, 1)
    else saved.favourites.push(key)
  }
  const add = () => attempt('Adding sounds', async () => (own = await invoke<OwnSound[]>('sounds_add')))
  async function remove(t: Tile) {
    if (!(await confirm({ title: `Remove ${t.name}?`, body: 'This deletes the copy inside Axion. Your original file stays where it is.', yes: 'Remove', danger: true }))) return
    await attempt('Removing the sound', async () => {
      own = await invoke<OwnSound[]>('sounds_remove', { id: t.key })
      saved.favourites = saved.favourites.filter((k) => k !== t.key)
    })
  }
  const join = () => attempt('Joining', () => invoke('bot_join', { guild: g.id, channel }))
  const leave = () => attempt('Leaving', () => invoke('bot_leave'))
  const stop = () => attempt('Stopping', () => invoke('sounds_stop'))
</script>

<section class="card deck">
  <label class="to">Plays in
    <select class="field" value={channel} onchange={(e) => (target = e.currentTarget.value)}>
      {#each voice as c (c.id)}<option value={c.id}>{c.name}</option>{/each}
    </select>
  </label>
  <label class="vol">Volume <output>{saved.volume}%</output>
    <input type="range" min="0" max="200" step="5" bind:value={saved.volume} onchange={setVolume} />
  </label>
  <div class="acts">
    <button class="btn" disabled={!bot.playing.length} onclick={stop}><Icon name="stop" size={14} /> Stop all</button>
    {#if place}
      <button class="btn danger" onclick={leave}><Icon name="leave" size={14} /> Leave</button>
    {:else}
      <button class="btn" disabled={!channel || lacks.length > 0} onclick={join}>Join</button>
    {/if}
  </div>
  <p class="note" role="status">
    {#if lacks.length}The bot needs the {lacks.join(' and ')} permission in {channelName(channel)}.
    {:else if place && place.guild !== g.id}In {channelName(place.bot_channel!)} on {bot.guilds[place.guild]?.name ?? 'another server'}. Playing here moves it.
    {:else if place}In {channelName(place.bot_channel!)}. It leaves when the channel is empty or Axion closes.
    {:else}The bot joins when you click a sound.{/if}
  </p>
</section>

<div class="bar">
  <label class="find"><Icon name="search" size={16} /><input class="field" type="search" placeholder="Find a sound" aria-label="Find a sound" bind:value={find} /></label>
  <button class="btn" onclick={add}><Icon name="plus" size={16} /> Add sounds</button>
</div>

{#if problem}<p class="err" role="alert">{problem}</p>{/if}

{#each sections as s (s.name)}
  <section>
    <h2>{s.name}</h2>
    <div class="grid">
      {#each s.tiles as t (t.key)}
        {@const on = bot.playing.some((p) => p.key === t.key)}
        {@const fav = saved.favourites.includes(t.key)}
        <div class="tile" class:on>
          <button class="go" disabled={!t.available || !channel || lacks.length > 0} aria-busy={starting === t.key} title={t.available ? t.name : 'This sound needs more server boosts'} onclick={() => play(t)}>
            <span aria-hidden="true">{#if t.emoji}{t.emoji}{:else}<Icon name={on ? 'sounds' : 'play'} size={14} />{/if}</span>{t.name}
          </button>
          <button class="mini" class:fav aria-pressed={fav} aria-label="Favourite {t.name}" title="Favourite" onclick={() => star(t.key)}><Icon name="star" size={14} filled={fav} /></button>
          {#if t.own}<button class="mini" aria-label="Remove {t.name}" title="Remove" onclick={() => remove(t)}><Icon name="trash" size={14} /></button>{/if}
        </div>
      {/each}
    </div>
  </section>
{:else}
  {#if !problem}
    <section class="blank">
      <h2>{find ? 'No matching sounds' : 'No sounds yet'}</h2>
      <p>{find ? 'Try another name.' : 'Add MP3, OGG, WAV, FLAC, M4A or Opus files from this PC.'}</p>
    </section>
  {/if}
{/each}

<style>
  .deck { display: grid; grid-template-columns: minmax(160px, 1fr) minmax(160px, 1fr) auto; gap: 8px 16px; align-items: end; }
  .deck label { display: grid; grid-template-columns: 1fr auto; gap: 4px; font-size: 12px; color: var(--muted); }
  .deck select, .deck input { grid-column: 1 / -1; width: 100%; }
  .vol input { height: 38px; margin: 0; }
  .acts { display: flex; gap: 8px; }
  .acts .btn { min-height: 38px; }
  .note { grid-column: 1 / -1; }
  .bar { display: flex; gap: 8px; }
  .bar .btn { min-height: 38px; }
  .find { flex: 1; position: relative; color: var(--muted); }
  .find :global(svg) { position: absolute; left: 10px; top: 11px; }
  .find input { padding-left: 34px; }
  h2 { font-size: 14px; margin: 6px 0 8px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); gap: 8px; }
  .tile { display: flex; align-items: stretch; background: var(--surface); border: 1px solid var(--surface-2); border-radius: var(--radius); transition: border-color var(--ease); }
  .tile:hover { border-color: var(--muted); }
  .tile.on { border-color: var(--accent); }
  .go { flex: 1; min-width: 0; display: flex; align-items: center; gap: 8px; min-height: 48px; padding: 6px 10px; border: 0; background: transparent; color: var(--text); font-size: 13px; text-align: left; overflow-wrap: anywhere; }
  .go span { width: 18px; flex: none; }
  .go:active:not(:disabled) { background: var(--surface-2); }
  .go:disabled { opacity: 0.45; }
  .go[aria-busy='true'] { color: var(--accent); }
  .on .go { color: var(--accent); }
  .mini { width: 32px; display: grid; place-items: center; border: 0; background: transparent; color: var(--muted); transition: color var(--ease); }
  .mini:hover { color: var(--text); }
  .mini.fav { color: var(--accent); }
  @media (max-width: 760px) { .deck { grid-template-columns: 1fr; } }
</style>
