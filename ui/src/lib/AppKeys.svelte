<script lang="ts">
  // Client ID and secret for the Mixer's sign-in.
  import { invoke } from './api'
  import { keys, loadKeys } from './bot.svelte'
  import { report } from './ui.svelte'

  let clientId = $state('')
  let clientSecret = $state('')
  let error = $state('')
  $effect(() => { clientId = keys.client_id ?? '' })

  async function save(e: SubmitEvent) {
    e.preventDefault()
    error = ''
    try {
      await invoke('app_keys_set', { clientId, clientSecret })
      clientSecret = ''
      report('Saved the client ID and secret')
      await loadKeys()
    } catch (e) {
      error = String(e)
    }
  }
</script>

<form onsubmit={save}>
  <label>Client ID<input class="field" inputmode="numeric" autocomplete="off" spellcheck="false" bind:value={clientId} /></label>
  <label>Client secret<input class="field" type="password" autocomplete="off" spellcheck="false" placeholder={keys.client_id ? 'Saved. Paste a new one to replace it.' : ''} bind:value={clientSecret} /></label>
  <button class="btn primary" disabled={!clientId.trim() || !clientSecret.trim()}>Save</button>
  {#if error}<p class="err" role="alert">{error}</p>{/if}
</form>

<style>
  form { display: grid; gap: 10px; justify-items: start; }
  label { display: grid; gap: 4px; width: 100%; font-size: 13px; }
</style>
