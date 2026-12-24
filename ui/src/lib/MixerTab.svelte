<script lang="ts">
  import AutoPanel from './AutoPanel.svelte'
  import { keys } from './bot.svelte'
  import Flyout from './Flyout.svelte'
  import { mx } from './mixer.svelte'
  import { connect, session, type Step } from './session.svelte'
  import { ui } from './ui.svelte'

  const STEPS: { id: Step; label: string }[] = [
    { id: 'connecting', label: 'Find Discord' },
    { id: 'handshaking', label: 'Handshake' },
    { id: 'authorizing', label: 'Authorize in Discord' },
    { id: 'authenticating', label: 'Sign in' },
  ]
  const at = $derived(STEPS.findIndex((s) => s.id === session.step))
</script>

{#if session.user}
  {#if mx.reconnecting}<p class="hint" role="status">Reconnecting to Discord…</p>{/if}
  {#if mx.channel === null}
    <section class="blank">
      <h2>Not in a voice channel</h2>
      <p>Join one in Discord. Members will show up here with volume sliders.</p>
    </section>
  {:else}
    <h2 class="chan">{mx.channel}</h2>
    <AutoPanel />
    <Flyout />
  {/if}
  {#if mx.error}<p class="err" role="alert">{mx.error}</p>{/if}
{:else}
  <section class="blank">
    <h2>Your own volume for each person</h2>
    <p>This tab controls the Discord app on this PC, so Discord has to be open and you have to be in a voice channel. The other tabs work without it.</p>
    {#if keys.ready && !keys.client_id}
      <button class="btn primary" onclick={() => (ui.setup = true)}>Set it up</button>
    {:else}
      <button class="btn primary" onclick={connect} disabled={session.busy}>{session.busy ? 'Connecting…' : 'Connect to Discord'}</button>
    {/if}
    {#if session.busy}
      <ol aria-live="polite">
        {#each STEPS as s, i (s.id)}<li class:done={i < at} class:now={i === at}><span class="dot"></span>{s.label}</li>{/each}
      </ol>
      {#if session.step === 'authorizing'}<p class="hint">Click <b>Authorize</b> in the Discord window.</p>{/if}
    {/if}
    {#if session.error}<p class="err" role="alert">{session.error}</p>{/if}
  </section>
{/if}

<style>
  .chan { font-size: 15px; }
  .hint { color: var(--accent); }
  .err { margin-top: 16px; }
  ol { list-style: none; padding: 0; margin: 24px auto 0; width: max-content; text-align: left; display: grid; gap: 10px; font-size: 14px; }
  li { display: flex; align-items: center; gap: 10px; }
  .dot { width: 10px; height: 10px; border-radius: 50%; background: var(--surface-2); transition: background var(--ease); }
  .done, .now { color: var(--text); }
  .done .dot { background: var(--ok); }
  .now .dot { background: var(--accent); animation: pulse 1s ease-in-out infinite; }
  @keyframes pulse { 50% { opacity: 0.3; } }
</style>
