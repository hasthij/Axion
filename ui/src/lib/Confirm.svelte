<script lang="ts">
  import { ui, settle } from './ui.svelte'
  let box = $state<HTMLDialogElement>()
  $effect(() => {
    if (ui.question) box?.showModal()
    else box?.close()
  })
</script>

<dialog bind:this={box} aria-labelledby="q-title" onclose={() => ui.question && settle(false)}>
  {#if ui.question}
    <h2 id="q-title">{ui.question.title}</h2>
    <p>{ui.question.body}</p>
    <div class="act">
      <button class="btn" onclick={() => settle(false)}>Cancel</button>
      <button class="btn {ui.question.danger ? 'danger' : 'primary'}" onclick={() => settle(true)}>{ui.question.yes}</button>
    </div>
  {/if}
</dialog>

<style>
  dialog { width: min(420px, calc(100vw - 32px)); padding: 20px; border: 1px solid var(--surface-2); border-radius: var(--radius); background: var(--surface); color: var(--text); }
  dialog::backdrop { background: rgb(0 0 0 / 0.6); }
  h2 { font-size: 17px; }
  p { margin: 8px 0 20px; color: var(--muted); font-size: 14px; }
  .act { display: flex; justify-content: flex-end; gap: 8px; }
</style>
