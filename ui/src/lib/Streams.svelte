<script lang="ts">
  import { invoke, type Person, type StreamCheck } from './api'
  import { channelName, guild, people } from './bot.svelte'
  import Icon from './Icon.svelte'
  import { attempt } from './ui.svelte'

  const ANSWERS: Record<StreamCheck, string> = {
    allowed: 'Discord gave the bot access to this stream. A player can be built for it.',
    refused: 'Discord refused. Bots may not watch this stream.',
    silent: "Discord didn't answer the request. That usually means bots may not watch streams.",
  }
  let checking = $state('')
  let answers = $state<Record<string, StreamCheck>>({})
  const live = $derived(people().filter((p) => p.stream))

  async function check(p: Person) {
    checking = p.id
    await attempt('The stream test', async () => {
      answers[p.id] = await invoke<StreamCheck>('stream_check', { guild: guild()!.id, user: p.id })
    })
    checking = ''
  }
</script>

<section class="card">
  <h2>Can your bot watch streams?</h2>
  <p>Discord doesn't document stream viewing for bots, so Axion has no player yet. Test it on a live stream here. The bot joins the channel for a few seconds and asks for access.</p>
</section>

{#each live as p (p.id)}
  <section class="card one">
    <img class="face" src={p.avatar} alt="" />
    <div class="who">
      <b>{p.name}</b><span class="muted">Live in {channelName(p.channel)}</span>
      {#if answers[p.id]}<p role="status" class:ok={answers[p.id] === 'allowed'}>{ANSWERS[answers[p.id]]}</p>{/if}
    </div>
    <button class="btn" disabled={checking !== ''} onclick={() => check(p)}><Icon name="streams" size={16} /> {checking === p.id ? 'Testing…' : 'Test'}</button>
  </section>
{:else}
  <section class="blank">
    <h2>Nobody is streaming</h2>
    <p>Anyone who goes live in a voice channel of this server shows up here.</p>
  </section>
{/each}

<style>
  h2 { font-size: 15px; margin-bottom: 6px; }
  p { margin: 0; font-size: 13px; color: var(--muted); }
  .one { display: flex; align-items: center; gap: 12px; }
  .who { flex: 1; min-width: 0; display: grid; gap: 2px; font-size: 14px; }
  .who .muted { font-size: 12px; }
  .ok { color: var(--ok); }
</style>
