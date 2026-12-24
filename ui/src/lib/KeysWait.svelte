<script lang="ts">
  // Stands in for the key fields until the saved keys are read, so they never look empty by mistake.
  import { keys, loadKeys } from './bot.svelte'
  import { attempt } from './ui.svelte'
</script>

{#if keys.failed}
  <div class="wait"><p class="err" role="alert">Couldn't read your saved keys.</p><button class="btn" onclick={() => attempt('Reading your keys', loadKeys)}>Try again</button></div>
{:else}
  <p class="note" role="status">Reading your saved keys…</p>
{/if}

<style>
  .wait { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; }
</style>
