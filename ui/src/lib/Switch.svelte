<script lang="ts">
  let { on, label, onclick, disabled = false, id }: { on: boolean; label: string; onclick: () => void; disabled?: boolean; id?: string } = $props()
</script>

<button {id} type="button" role="switch" aria-checked={on} aria-label={label} class="sw" class:on {disabled} {onclick}><i></i></button>
