<script lang="ts">
  // Client ID and secret for the Mixer's sign-in: shown as saved, or two fields to paste them.
  import { invoke } from './api'
  import { keys, loadKeys } from './bot.svelte'
  import KeysWait from './KeysWait.svelte'
  import SavedKey from './SavedKey.svelte'
  import { report } from './ui.svelte'

  let clientId = $state('')
  let clientSecret = $state('')
  let error = $state('')
  let replacing = $state(false)
  $effect(() => { clientId = keys.client_id ?? '' })

  async function save(e: SubmitEvent) {
    e.preventDefault()
    error = ''
    try {
      await invoke('app_keys_set', { clientId, clientSecret })
      clientSecret = ''
      report('Saved the client ID and secret')
      replacing = false
      await loadKeys()
    } catch (e) {
      error = String(e)
    }
  }
  const cancel = () => { replacing = false; clientId = keys.client_id ?? ''; clientSecret = ''; error = '' }
</script>

{#if !keys.ready}
  <KeysWait />
{:else if keys.client_id && !replacing}
  <div class="saved">
    <SavedKey label="Client ID" value={keys.client_id} />
    <SavedKey label="Client secret" />
    <button class="btn" onclick={() => (replacing = true)}>Replace</button>
  </div>
{:else}
  <form onsubmit={save}>
    <label>Client ID<input class="field" inputmode="numeric" autocomplete="off" spellcheck="false" bind:value={clientId} /></label>
    <label>Client secret<input class="field" type="password" autocomplete="off" spellcheck="false" bind:value={clientSecret} /></label>
    <div class="acts">
      <button class="btn primary" disabled={!clientId.trim() || !clientSecret.trim()}>Save</button>
      {#if keys.client_id}<button class="btn" type="button" onclick={cancel}>Cancel</button>{/if}
    </div>
    {#if error}<p class="err" role="alert">{error}</p>{/if}
  </form>
{/if}

<style>
  form { display: grid; gap: 10px; justify-items: start; }
  label { display: grid; gap: 4px; width: 100%; font-size: 13px; }
  .acts { display: flex; gap: 8px; }
  .saved { display: grid; gap: 8px; justify-items: start; width: 100%; }
  .saved :global(.key) { width: 100%; }
</style>
