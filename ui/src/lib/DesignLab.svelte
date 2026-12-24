<script lang="ts">
  import { prefs, resetPrefs, applyPreset, PRESETS, FONTS, THEMES, ACCENTS, type FontId, type PillStyle, type ThemeId } from './prefs.svelte'
  const pillStyles: { id: PillStyle; label: string }[] = [{ id: 'solid', label: 'Solid' }, { id: 'accent', label: 'Accent' }, { id: 'glow', label: 'Glow' }, { id: 'gradient', label: 'Gradient' }]
  const demo = [{ n: 'Nyx', v: 100, s: true }, { n: 'KD', v: 160 }, { n: 'Lincc', v: 40 }, { n: 'Dmx', v: 0, m: true }]
  const pick = (k: 'cBg' | 'cSurface' | 'cText', v: string) => { prefs.custom = true; prefs[k] = v }
  // Lucide-style 24x24 stroke icons.
  const themeIcon: Record<ThemeId, string[]> = {
    indigo: ['M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z'],
    midnight: ['M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9zM19 16l.7 1.8L21.5 18.5l-1.8.7L19 21l-.7-1.8-1.8-.7 1.8-.7z'],
    graphite: ['M12 2 2 7l10 5 10-5zM2 17l10 5 10-5M2 12l10 5 10-5'],
    light: ['M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4'],
  }
  const secIcon = {
    layout: ['M3 3h18v18H3zM3 9h18M9 21V9'],
    theme: ['M12 3a9 9 0 1 0 0 18c1.1 0 2-.9 2-2 0-.5-.2-1-.5-1.3-.3-.3-.5-.8-.5-1.2 0-1.1.9-2 2-2h2.3a3.7 3.7 0 0 0 3.7-3.7C21 7.1 17 3 12 3z'],
    shape: ['M4 21v-7M4 10V3M12 21v-9M12 8V3M20 21v-5M20 12V3M1 14h6M9 8h6M17 16h6'],
    reset: ['M3 12a9 9 0 1 0 3-6.7L3 8M3 3v5h5'],
  }
</script>

{#snippet ico(paths: string[], size = 20)}
  <svg viewBox="0 0 24 24" width={size} height={size} fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    {#each paths as d}<path {d} />{/each}
  </svg>
{/snippet}

<div class="lab">
  <section class="prev" aria-label="Live preview">
    <div class="demo">
      {#each demo as d}
        <div class="col {prefs.pillStyle}" class:speaking={d.s} class:muted={d.m}>
          <div class="pill" style="--fill:{Math.min(d.v, 200) / 2}%"><div class="fill"></div><div class="av"><span>{d.n[0]}</span></div></div>
          <span class="nm">{d.n}</span>
          {#if prefs.showPct}<span class="pc">{d.v}%</span>{/if}
        </div>
      {/each}
    </div>
  </section>

  <section>
    <h3>{@render ico(secIcon.theme, 16)} Presets</h3>
    <div class="seg" role="group" aria-label="Presets">
      {#each PRESETS as p, i}<button onclick={() => applyPreset(i)}>{p.name}</button>{/each}
    </div>
  </section>

  <section>
    <h3>{@render ico(secIcon.layout, 16)} Mixer</h3>
    <div class="seg" role="group" aria-label="Slider style">
      {#each pillStyles as p}<button class:on={prefs.pillStyle === p.id} aria-pressed={prefs.pillStyle === p.id} onclick={() => (prefs.pillStyle = p.id)}>{p.label}</button>{/each}
    </div>
    <label class="rng">Slider width <input type="range" min="36" max="76" bind:value={prefs.pillW} /><output>{prefs.pillW}px</output></label>
    <label class="rng">Slider height <input type="range" min="25" max="70" bind:value={prefs.pillH} /><output>{prefs.pillH}%</output></label>
    <label class="rng">Spacing <input type="range" min="4" max="32" bind:value={prefs.gap} /><output>{prefs.gap}px</output></label>
    <label class="chk"><input type="checkbox" bind:checked={prefs.showPct} /> Show percentages</label>
  </section>

  <section>
    <h3>{@render ico(secIcon.theme, 16)} Font</h3>
    <div class="seg" role="group" aria-label="Font">
      {#each Object.entries(FONTS) as [id, f]}<button class:on={prefs.font === id} aria-pressed={prefs.font === id} style="font-family:{f.head}" onclick={() => (prefs.font = id as FontId)}>{f.name}</button>{/each}
    </div>
  </section>

  <section>
    <h3>{@render ico(secIcon.theme, 16)} Theme</h3>
    <div class="seg" role="group" aria-label="Theme">
      {#each Object.entries(THEMES) as [id, t]}
        <button class:on={!prefs.custom && prefs.theme === id} aria-pressed={!prefs.custom && prefs.theme === id} onclick={() => { prefs.custom = false; prefs.theme = id as ThemeId }}>
          {@render ico(themeIcon[id as ThemeId])}{t.name}
        </button>
      {/each}
    </div>
    <div class="acc" role="group" aria-label="Accent colour">
      {#each ACCENTS as c}
        <button class="dot" class:on={prefs.accent === c} aria-label="Accent {c}" aria-pressed={prefs.accent === c} style="background:{c}" onclick={() => (prefs.accent = c)}></button>
      {/each}
      <input type="color" aria-label="Custom accent" bind:value={prefs.accent} />
    </div>
    <div class="cols">
      <label>Background <input type="color" value={prefs.cBg} oninput={(e) => pick('cBg', e.currentTarget.value)} /></label>
      <label>Panels <input type="color" value={prefs.cSurface} oninput={(e) => pick('cSurface', e.currentTarget.value)} /></label>
      <label>Text <input type="color" value={prefs.cText} oninput={(e) => pick('cText', e.currentTarget.value)} /></label>
      {#if prefs.custom}<button class="ghost" onclick={() => (prefs.custom = false)}>Use built-in theme</button>{/if}
    </div>
  </section>

  <section>
    <h3>{@render ico(secIcon.shape, 16)} Shape &amp; size</h3>
    <label class="rng">Corners <input type="range" min="0" max="24" bind:value={prefs.radius} /><output>{prefs.radius}px</output></label>
    <label class="rng">UI size <input type="range" min="0.8" max="1.3" step="0.05" bind:value={prefs.scale} /><output>{Math.round(prefs.scale * 100)}%</output></label>
  </section>

  <button class="reset" onclick={resetPrefs}>{@render ico(secIcon.reset, 16)} Reset to defaults</button>
</div>

<style>
  .lab { display: grid; gap: 14px; }
  section { background: var(--surface); border-radius: var(--radius); padding: 12px; display: grid; gap: 10px; }
  h3 { margin: 0; display: flex; align-items: center; gap: 8px; font: 600 12px 'Chakra Petch', sans-serif; text-transform: uppercase; letter-spacing: 0.08em; color: var(--muted); }
  .seg { display: grid; grid-template-columns: repeat(auto-fit, minmax(84px, 1fr)); gap: 6px; }
  .seg button { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 4px; min-height: 44px; padding: 8px 6px; border-radius: var(--radius); border: 1px solid var(--surface-2); background: transparent; color: var(--muted); font-size: 12px; cursor: pointer; transition: color var(--ease), border-color var(--ease), background var(--ease); }
  .seg button:hover { color: var(--text); }
  .seg button.on { color: var(--text); border-color: var(--accent); background: color-mix(in srgb, var(--accent) 14%, transparent); }
  .seg button.on svg { color: var(--accent); }
  .acc { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .dot { width: 28px; height: 28px; border-radius: 50%; border: 2px solid transparent; outline-offset: 2px; cursor: pointer; }
  .dot.on { border-color: var(--text); }
  .acc input[type=color] { width: 32px; height: 28px; padding: 0; border: 1px solid var(--surface-2); border-radius: 8px; background: none; cursor: pointer; }
  .rng { display: grid; grid-template-columns: 110px 1fr 48px; align-items: center; gap: 8px; font-size: 13px; color: var(--muted); }
  .rng input { accent-color: var(--accent); }
  output { text-align: right; font-size: 12px; font-variant-numeric: tabular-nums; }
  .chk { display: flex; align-items: center; gap: 8px; font-size: 13px; color: var(--muted); }
  .chk input { accent-color: var(--accent); width: 16px; height: 16px; }
  .prev { padding: 16px 8px; }
  .demo { display: flex; justify-content: center; gap: var(--gap); }
  .demo .col { display: grid; justify-items: center; gap: 6px; flex: 0 0 calc(var(--pill-w) + 12px); }
  .demo .pill { position: relative; width: var(--pill-w); height: 150px; border-radius: calc(var(--pill-w) / 2); background: color-mix(in srgb, var(--surface-2) 80%, transparent); overflow: hidden; border: 2px solid transparent; }
  .demo .speaking .pill { border-color: var(--ok); }
  .demo .fill { position: absolute; inset: auto 0 0 0; height: var(--fill); background: var(--text); opacity: 0.92; }
  .demo .accent .fill { background: var(--accent); opacity: 1; }
  .demo .glow .fill { background: var(--accent); opacity: 1; box-shadow: 0 0 18px var(--accent); }
  .demo .gradient .fill { background: linear-gradient(to top, var(--accent), var(--text)); opacity: 1; }
  .demo .muted .fill { opacity: 0.25; }
  .demo .av { position: absolute; left: 50%; bottom: clamp(2px, calc(var(--fill) - 18px), calc(100% - 38px)); transform: translateX(-50%); width: 36px; height: 36px; border-radius: 50%; background: var(--surface); display: grid; place-items: center; font-size: 13px; font-weight: 600; }
  .demo .nm { font-size: 12px; } .demo .pc { font-size: 11px; color: var(--muted); }
  .cols { display: flex; flex-wrap: wrap; gap: 12px; align-items: center; font-size: 13px; color: var(--muted); }
  .cols label { display: flex; align-items: center; gap: 6px; }
  .cols input[type=color] { width: 32px; height: 28px; padding: 0; border: 1px solid var(--surface-2); border-radius: 8px; background: none; cursor: pointer; }
  .ghost { border: 1px solid var(--surface-2); background: transparent; color: var(--muted); border-radius: 8px; padding: 4px 10px; min-height: 32px; cursor: pointer; }
  .reset { display: flex; align-items: center; justify-content: center; gap: 8px; min-height: 44px; border-radius: 10px; border: 1px solid var(--surface-2); background: transparent; color: var(--muted); cursor: pointer; }
  .reset:hover { color: var(--text); border-color: var(--muted); }
</style>
