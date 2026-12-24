<script lang="ts">
  // A select that runs an action and goes back to its label.
  type Option = { value: string; label: string }
  let { label, title = label, options, onpick, disabled = false }: { label: string; title?: string; options: Option[]; onpick: (value: string) => void; disabled?: boolean } = $props()
</script>

<select
  class="field pick"
  aria-label={title}
  {title}
  value=""
  disabled={disabled || options.length === 0}
  onchange={(e) => { const v = e.currentTarget.value; e.currentTarget.value = ''; if (v) onpick(v) }}
>
  <option value="" hidden>{label}</option>
  {#each options as o (o.value)}<option value={o.value}>{o.label}</option>{/each}
</select>

<style>
  .pick { min-height: 34px; padding: 4px 8px; font-size: 13px; width: 108px; }
</style>
