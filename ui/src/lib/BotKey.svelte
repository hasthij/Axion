<script lang="ts">
  // The bot token: shown as saved, or a field to paste it. It goes straight to Windows Credential Manager and is never shown again.
  import { invoke, type Profile } from './api'
  import { bot, keys, loadKeys, turnOn } from './bot.svelte'
  import KeysWait from './KeysWait.svelte'
  import SavedKey from './SavedKey.svelte'
  import { report } from './ui.svelte'

  let token = $state('')
  let replacing = $state(false)
  let busy = $state(false)
  let error = $state('')

  async function save(e: SubmitEvent) {
    e.preventDefault()
    busy = true
    error = ''
    try {
      bot.profile = await invoke<Profile>('bot_token_set', { token })
      token = ''
      report(`Saved the token for ${bot.profile.name}`)
      replacing = false
      await loadKeys()
      await turnOn()
    } catch (e) {
      error = String(e)
    } finally {
      busy = false
    }
  }
  const cancel = () => { replacing = false; token = ''; error = '' }
</script>

{#if !keys.ready}
  <KeysWait />
{:else if keys.has_bot && !replacing}
  <div class="saved"><SavedKey label="Bot token" /><button class="btn" onclick={() => (replacing = true)}>Replace</button></div>
{:else}
  <form onsubmit={save}>
    <label for="token">{keys.has_bot ? 'New bot token' : 'Bot token'}</label>
    <div class="row">
      <input id="token" class="field" type="password" autocomplete="off" spellcheck="false" placeholder="Paste it here" aria-describedby="token-note" bind:value={token} />
      <button class="btn primary" disabled={busy || !token.trim()}>{busy ? 'Checking…' : 'Save'}</button>
      {#if keys.has_bot}<button class="btn" type="button" disabled={busy} onclick={cancel}>Cancel</button>{/if}
    </div>
    <p id="token-note" class="note">Checked with Discord, then kept in Windows Credential Manager on this PC.</p>
    {#if error}<p class="err" role="alert">{error}</p>{/if}
  </form>
{/if}

<style>
  form { display: grid; gap: 6px; }
  label { font-size: 13px; }
  .btn { min-height: 38px; }
  .saved { display: grid; grid-template-columns: 1fr auto; gap: 8px; width: 100%; }
</style>
