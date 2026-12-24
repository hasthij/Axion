<script lang="ts">
  // Theme, colours, font and sizes. Every change shows at once.
  import Icon from './Icon.svelte'
  import { copyTheme, FONTS, prefs, resetLook, useTheme, type FontId, type PillStyle } from './prefs.svelte'
  import { ACCENTS, contrast, READABLE, THEMES, type ThemeId } from './themes'
  import { confirm } from './ui.svelte'

  type Own = 'cBg' | 'cSurface' | 'cText'
  const THEME_IDS = Object.keys(THEMES) as ThemeId[]
  const OWN: { key: Own; label: string }[] = [{ key: 'cBg', label: 'Background' }, { key: 'cSurface', label: 'Panels' }, { key: 'cText', label: 'Text' }]
  const PILLS: { id: PillStyle; label: string }[] = [{ id: 'solid', label: 'Solid' }, { id: 'accent', label: 'Accent' }, { id: 'glow', label: 'Glow' }, { id: 'gradient', label: 'Gradient' }]
  const CORNERS = [{ px: 0, label: 'Square' }, { px: 8, label: 'Soft' }, { px: 16, label: 'Round' }]
  const DEMO = [{ n: 'Nyx', v: 100, s: true }, { n: 'KD', v: 160 }, { n: 'Lincc', v: 40 }, { n: 'Dmx', v: 0, m: true }]

  const theme = $derived(THEMES[prefs.theme] ?? THEMES.midnight)
  const listed = $derived(ACCENTS.some((a) => a.hex === prefs.accent))
  const hard = $derived(prefs.custom && Math.min(contrast(prefs.cText, prefs.cBg), contrast(prefs.cText, prefs.cSurface)) < READABLE)

  async function reset() {
    if (await confirm({ title: 'Reset the look?', body: 'Theme, colours, font and sizes go back to how Axion came. Your own colours are lost.', yes: 'Reset', danger: true })) resetLook()
  }
</script>

{#snippet card(name: string, c: { bg: string; surface: string; text: string; accent: string }, on: boolean, use: () => void)}
  <button class="theme" class:on aria-pressed={on} onclick={use} style="--t-bg:{c.bg};--t-surface:{c.surface};--t-text:{c.text};--t-accent:{c.accent}">
    <span class="mini" aria-hidden="true">
      <span class="side"><i></i><i></i><i></i></span>
      <span class="body"><span class="line"></span><span class="panel"><i></i><b></b></span><span class="panel"><i></i><b class="short"></b></span></span>
    </span>
    <span class="name">{name}{#if on}<Icon name="check" size={15} />{/if}</span>
  </button>
{/snippet}

<section class="card">
  <div class="row"><h2>Look</h2><button class="btn" onclick={reset}>Reset the look</button></div>

  <div class="themes" role="group" aria-label="Theme">
    {#each THEME_IDS as id (id)}{@render card(THEMES[id].name, THEMES[id], !prefs.custom && prefs.theme === id, () => useTheme(id))}{/each}
    {@render card('Your own', { bg: prefs.cBg, surface: prefs.cSurface, text: prefs.cText, accent: prefs.accent }, prefs.custom, () => (prefs.custom = true))}
  </div>

  {#if prefs.custom}
    <div class="own">
      {#each OWN as o (o.key)}<label class="pick"><input type="color" bind:value={prefs[o.key]} />{o.label}</label>{/each}
      <button class="btn" onclick={() => copyTheme(prefs.theme)}>Start from {theme.name}</button>
    </div>
    {#if hard}<p class="err" role="status">This text is hard to read on these colours. Make it lighter or darker.</p>{/if}
  {/if}

  <h3 id="look-accent">Accent</h3>
  <div class="dots" role="group" aria-labelledby="look-accent">
    {#each ACCENTS as a (a.hex)}
      <button class="dot" class:on={prefs.accent === a.hex} title={a.name} aria-label={a.name} aria-pressed={prefs.accent === a.hex} style="background:{a.hex}" onclick={() => (prefs.accent = a.hex)}></button>
    {/each}
    <label class="pick any" class:on={!listed}><input type="color" bind:value={prefs.accent} />Any colour</label>
  </div>

  <h3 id="look-font">Font</h3>
  <div class="seg" role="group" aria-labelledby="look-font">
    {#each Object.entries(FONTS) as [id, f] (id)}<button class="btn" class:pressed={prefs.font === id} aria-pressed={prefs.font === id} style="font-family:{f.head}" onclick={() => (prefs.font = id as FontId)}>{f.name}</button>{/each}
  </div>

  <h3 id="look-corners">Corners</h3>
  <div class="seg" role="group" aria-labelledby="look-corners">
    {#each CORNERS as c (c.px)}<button class="btn" class:pressed={prefs.radius === c.px} aria-pressed={prefs.radius === c.px} style="border-radius:{c.px}px" onclick={() => (prefs.radius = c.px)}>{c.label}</button>{/each}
  </div>
  <label class="rng">Exact corners <input type="range" min="0" max="24" bind:value={prefs.radius} /><output>{prefs.radius}px</output></label>
  <label class="rng">App size <input type="range" min="0.8" max="1.3" step="0.05" bind:value={prefs.scale} /><output>{Math.round(prefs.scale * 100)}%</output></label>

  <details>
    <summary>Mixer sliders</summary>
    <div class="mixer">
      <div class="demo" aria-hidden="true">
        {#each DEMO as d (d.n)}
          <div class="col {prefs.pillStyle}" class:speaking={d.s} class:muted={d.m}>
            <div class="pill" style="--fill:{d.v / 2}%"><div class="fill"></div><div class="av">{d.n[0]}</div></div>
            <span class="nm">{d.n}</span>
            {#if prefs.showPct}<span class="pc">{d.v}%</span>{/if}
          </div>
        {/each}
      </div>
      <div class="seg" role="group" aria-label="Slider style">
        {#each PILLS as p (p.id)}<button class="btn" class:pressed={prefs.pillStyle === p.id} aria-pressed={prefs.pillStyle === p.id} onclick={() => (prefs.pillStyle = p.id)}>{p.label}</button>{/each}
      </div>
      <label class="rng">Width <input type="range" min="36" max="76" bind:value={prefs.pillW} /><output>{prefs.pillW}px</output></label>
      <label class="rng">Height <input type="range" min="25" max="70" bind:value={prefs.pillH} /><output>{prefs.pillH}%</output></label>
      <label class="rng">Spacing <input type="range" min="4" max="32" bind:value={prefs.gap} /><output>{prefs.gap}px</output></label>
      <label class="chk"><input type="checkbox" bind:checked={prefs.showPct} /> Show percentages</label>
    </div>
  </details>
</section>

<style>
  .card { display: grid; gap: 12px; }
  h2 { font-size: 15px; }
  h3 { margin-top: 4px; font-size: 13px; }

  .themes { display: grid; grid-template-columns: repeat(auto-fill, minmax(132px, 1fr)); gap: 10px; }
  .theme { display: grid; padding: 0; overflow: hidden; text-align: left; color: var(--text); background: var(--bg); border: 1px solid var(--surface-2); border-radius: var(--radius); transition: border-color var(--ease); }
  .theme:hover { border-color: var(--muted); }
  .theme.on { border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent); }
  .name { display: flex; align-items: center; justify-content: space-between; min-height: 34px; padding: 4px 10px; font-size: 13px; border-top: 1px solid var(--surface-2); }
  .theme.on .name { font-weight: 600; }
  .name :global(svg) { color: var(--accent); }
  .mini { display: grid; grid-template-columns: 18px 1fr; height: 76px; background: var(--t-bg); }
  .mini * { display: block; }
  .side { padding: 8px 5px; background: var(--t-surface); }
  .side i { height: 8px; margin-bottom: 5px; background: var(--t-text); opacity: 0.35; }
  .side i:first-child { background: var(--t-accent); opacity: 1; }
  .body { padding: 8px; }
  .line { width: 45%; height: 5px; margin-bottom: 7px; background: var(--t-text); }
  .panel { display: flex !important; align-items: center; gap: 6px; height: 20px; margin-bottom: 4px; padding: 0 6px; background: var(--t-surface); }
  .panel i { flex: none; width: 9px; height: 9px; border-radius: 50%; background: var(--t-accent); }
  .panel b { width: 60%; height: 4px; background: var(--t-text); opacity: 0.7; }
  .panel b.short { width: 38%; }

  .own, .dots { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; }
  .pick { display: inline-flex; align-items: center; gap: 8px; min-height: 34px; font-size: 13px; color: var(--muted); cursor: pointer; }
  .pick input { width: 34px; height: 28px; padding: 2px; border: 1px solid var(--surface-2); border-radius: var(--radius); background: none; cursor: pointer; }
  .any.on { color: var(--text); }
  .any.on input { border-color: var(--text); }
  .dot { width: 30px; height: 30px; padding: 0; border: 0; border-radius: 50%; transition: box-shadow var(--ease); }
  .dot:hover { box-shadow: 0 0 0 2px var(--surface), 0 0 0 3px var(--muted); }
  .dot.on { box-shadow: 0 0 0 2px var(--surface), 0 0 0 4px var(--text); }

  .seg { display: flex; flex-wrap: wrap; gap: 8px; }
  .seg .btn { flex: 1 1 96px; }
  .pressed { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 14%, transparent); }
  .rng { display: grid; grid-template-columns: 104px 1fr 48px; align-items: center; gap: 10px; font-size: 13px; color: var(--muted); }
  .rng input { min-width: 0; }
  output { text-align: right; font-size: 12px; font-variant-numeric: tabular-nums; }
  .chk { display: flex; align-items: center; gap: 8px; font-size: 13px; color: var(--muted); cursor: pointer; }

  summary { cursor: pointer; font: 600 13px var(--font-head); }
  .mixer { display: grid; gap: 12px; margin-top: 12px; }
  .demo { display: flex; justify-content: center; gap: var(--gap); padding: 16px 8px; background: var(--bg); overflow: hidden; }
  .col { display: grid; justify-items: center; gap: 6px; flex: 0 0 calc(var(--pill-w) + 12px); }
  .pill { position: relative; width: var(--pill-w); height: 150px; border-radius: calc(var(--pill-w) / 2); background: color-mix(in srgb, var(--surface-2) 80%, transparent); overflow: hidden; border: 2px solid transparent; }
  .speaking .pill { border-color: var(--ok); }
  .fill { position: absolute; inset: auto 0 0 0; height: var(--fill); background: var(--text); opacity: 0.92; }
  .accent .fill { background: var(--accent); opacity: 1; }
  .glow .fill { background: var(--accent); opacity: 1; box-shadow: 0 0 18px var(--accent); }
  .gradient .fill { background: linear-gradient(to top, var(--accent), var(--text)); opacity: 1; }
  .muted .fill { opacity: 0.25; }
  .av { position: absolute; left: 50%; bottom: clamp(2px, calc(var(--fill) - 18px), calc(100% - 38px)); transform: translateX(-50%); width: 36px; height: 36px; border-radius: 50%; background: var(--surface); display: grid; place-items: center; font-size: 13px; font-weight: 600; }
  .nm { font-size: 12px; } .pc { font-size: 11px; color: var(--muted); }
</style>
