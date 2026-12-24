<script lang="ts">
  // A small picture of a file waiting to be sent.
  import { onMount } from 'svelte'
  import { invoke } from './api'
  let { id }: { id: number } = $props()
  let src = $state('')
  onMount(() => {
    let gone = false
    invoke<ArrayBuffer>('files_read', { id })
      .then((data) => { if (!gone) src = URL.createObjectURL(new Blob([data])) })
      .catch(() => {}) // no preview; sending reports what is wrong with the file
    return () => { gone = true; if (src) URL.revokeObjectURL(src) }
  })
</script>

{#if src}<img {src} alt="" onerror={() => (src = '')} />{/if}

<style>
  img { width: 44px; height: 44px; object-fit: cover; flex: none; background: var(--bg); }
</style>
