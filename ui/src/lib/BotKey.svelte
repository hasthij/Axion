<script lang="ts">
  // Bot token entry. The token goes straight to Windows Credential Manager and is never shown again.
  import { invoke, type Profile } from './api'
  import { bot, keys, loadKeys, turnOn } from './bot.svelte'
  import { report } from './ui.svelte'

  let token = $state('')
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
      await loadKeys()
      await turnOn()
    } catch (e) {
      error = String(e)
    } finally {
      busy = false
    }
  }
</script>

<form onsubmit={save}>
  <label for="token">{keys.has_bot ? 'Replace the bot token' : 'Bot token'}</label>
  <div class="row">
    <input id="token" class="field" type="password" autocomplete="off" spellcheck="false" placeholder="Paste it here" aria-describedby="token-note" bind:value={token} />
    <button class="btn primary" disabled={busy || !token.trim()}>{busy ? 'Checking…' : 'Save'}</button>
  </div>
  <p id="token-note" class="note">Checked with Discord, then kept in Windows Credential Manager on this PC.</p>
  {#if error}<p class="err" role="alert">{error}</p>{/if}
</form>

<style>
  form { display: grid; gap: 6px; }
  label { font-size: 13px; }
  .btn { min-height: 38px; }
</style>
