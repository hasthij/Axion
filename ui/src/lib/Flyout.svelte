<script lang="ts">
  // Mixer: one tall pill slider per person (0-200%), avatar rides the fill, mute below.
  import { prefs } from './prefs.svelte'
  import { mx, setVolume, toggleMute, hold } from './mixer.svelte'
  const others = $derived(mx.members.filter((m) => !m.is_self))
  const initial = (n: string) => (n.trim()[0] ?? '?').toUpperCase()
</script>

{#if others.length === 0}
  <p class="msg">Nobody else in the channel.</p>
{:else}
  <div class="row">
    {#each others as m (m.id)}
      {@const fill = (Math.min(m.volume, 200) / 200) * 100}
      <div class="col {prefs.pillStyle}" class:speaking={mx.speaking[m.id]} class:muted={m.muted}>
        <div class="pill" style="--fill:{fill}%">
          <div class="fill"></div>
          <div class="av">
            {#if m.avatar_url}<img src={m.avatar_url} alt="" />{:else}<span>{initial(m.name)}</span>{/if}
          </div>
          <input
            type="range" min="0" max="200" step="1" value={m.volume}
            aria-label="Volume for {m.name}" aria-valuetext="{Math.round(m.volume)}%"
            disabled={mx.auto || m.muted}
            onpointerdown={() => hold(m.id)}
            onpointerup={() => hold(null)}
            onpointercancel={() => hold(null)}
            onblur={() => hold(null)}
            oninput={(e) => setVolume(m, +e.currentTarget.value)}
            ondblclick={() => setVolume(m, 100)}
          />
        </div>
        <button class="mute" aria-label={m.muted ? 'Unmute ' + m.name : 'Mute ' + m.name} aria-pressed={m.muted} onclick={() => toggleMute(m)}>
          <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M11 5 6 9H3v6h3l5 4z" />
            {#if m.muted}<path d="m22 9-6 6M16 9l6 6" />{:else}<path d="M16 9a5 5 0 0 1 0 6M19 6a9 9 0 0 1 0 12" />{/if}
          </svg>
        </button>
        <span class="nm" title={m.name}>{m.name}</span>
        {#if prefs.showPct}<span class="pct">{Math.round(m.volume)}%</span>{/if}
        {#if mx.auto}<span class="pct">{mx.learned[m.id] !== undefined ? 'learned' : 'listening…'}</span>{/if}
      </div>
    {/each}
  </div>
{/if}

<style>
  .msg { color: var(--muted); margin: 8px 4px; }
  .row { display: flex; gap: var(--gap); overflow-x: auto; padding: 4px 4px 8px; justify-content: safe center; }
  .col { flex: 0 0 calc(var(--pill-w) + 12px); display: grid; justify-items: center; gap: 8px; }
  .pill { position: relative; width: var(--pill-w); height: var(--pill-h); border-radius: calc(var(--pill-w) / 2); background: color-mix(in srgb, var(--surface-2) 80%, transparent); overflow: hidden; border: 2px solid transparent; transition: border-color var(--ease); }
  .speaking .pill { border-color: var(--ok); }
  .fill { position: absolute; left: 0; right: 0; bottom: 0; height: var(--fill); background: var(--text); opacity: 0.92; }
  .accent .fill { background: var(--accent); }
  .glow .fill { background: var(--accent); box-shadow: 0 0 18px var(--accent); }
  .gradient .fill { background: linear-gradient(to top, var(--accent), var(--text)); }
  .muted .fill { opacity: 0.25; }
  .av { position: absolute; left: 50%; bottom: clamp(2px, calc(var(--fill) - 22px), calc(100% - 46px)); transform: translateX(-50%); width: 44px; height: 44px; border-radius: 50%; background: var(--surface); display: grid; place-items: center; overflow: hidden; pointer-events: none; min-height: 0; box-shadow: 0 2px 8px #0006; }
  .pill:has(input:focus-visible) { outline: 2px solid var(--accent); outline-offset: 2px; }
  .av img { width: 100%; height: 100%; object-fit: cover; }
  .av span { font-weight: 600; color: var(--text); }
  input { position: absolute; inset: 0; width: 100%; height: 100%; margin: 0; opacity: 0; cursor: pointer; writing-mode: vertical-lr; direction: rtl; }
  input:disabled { cursor: default; }
  .mute { display: grid; place-items: center; width: 44px; height: 44px; border-radius: 50%; border: 0; background: var(--surface); color: var(--muted); cursor: pointer; transition: color var(--ease), background var(--ease); }
  .mute:hover { color: var(--text); }
  .mute[aria-pressed='true'] { background: var(--err); color: #1a0505; }
  .mute:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  .nm { max-width: calc(var(--pill-w) + 12px); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 12px; }
  .pct { font-size: 11px; color: var(--muted); font-variant-numeric: tabular-nums; margin-top: -4px; }
  @media (prefers-reduced-motion: reduce) { .fill, .pill, .mute { transition: none; } }
</style>
