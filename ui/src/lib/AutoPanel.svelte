<script lang="ts">
  import { mx, pushAuto, hint } from './mixer.svelte'
  import { prefs, loudnessPct } from './prefs.svelte'
  const meter = (db: number) => Math.max(0, Math.min(100, ((db + 60) / 60) * 100))
</script>

<section class="auto" class:on={mx.auto}>
  <div class="row">
    <label for="automix"><b>Auto Mix</b><span>Keeps everyone at the same loudness. The mark on the bar is your loudness.</span></label>
    <button id="automix" role="switch" aria-checked={mx.auto} aria-label="Auto Mix" class="sw" class:on={mx.auto} onclick={() => { mx.auto = !mx.auto; pushAuto(mx.auto) }}><i></i></button>
  </div>
  <div class="row">
    <label for="tgt" class="lbl">Loudness</label>
    <input id="tgt" type="range" min="-40" max="-10" step="1" bind:value={prefs.target} onchange={() => mx.auto && pushAuto(true)} />
    <output class="db">{loudnessPct(prefs.target)}%</output>
  </div>
  <div class="row">
    <label for="smo" class="lbl">Smoothness</label>
    <input id="smo" type="range" min="0" max="1" step="0.05" bind:value={prefs.smooth} onchange={() => mx.auto && pushAuto(true)} />
    <output class="db">{prefs.smooth < 0.34 ? 'Quick' : prefs.smooth > 0.66 ? 'Smooth' : 'Medium'}</output>
  </div>
  <div class="meter" role="img" aria-label="Discord output level">
    <div class="bar-rms" style="transform:scaleX({meter(mx.rms) / 100})"></div>
    <div class="bar-peak" style="transform:translateX({meter(mx.peak) - 100}%)"></div>
    <div class="tick" style="left:{meter(prefs.target)}%"></div>
  </div>
  <p class="note">{mx.auto ? hint() + ' · ' : ''}Learns each voice while one person speaks alone. Sliders lock while on.</p>
</section>

<style>
  .auto { padding: 12px; background: var(--surface); border-radius: var(--radius); display: grid; gap: 10px; border: 1px solid var(--surface-2); transition: border-color var(--ease); }
  .auto.on { border-color: var(--accent); }
  .row { display: flex; align-items: center; gap: 10px; justify-content: space-between; }
  label b { display: block; font-family: 'Chakra Petch', sans-serif; }
  label span { font-size: 12px; color: var(--muted); }
  .lbl { font-size: 12px; color: var(--muted); }
  input[type=range] { flex: 1; accent-color: var(--accent); cursor: pointer; }
  .db { width: 52px; text-align: right; font-size: 12px; color: var(--muted); font-variant-numeric: tabular-nums; }
  .sw { width: 44px; height: 26px; border-radius: 13px; border: 0; background: var(--surface-2); position: relative; cursor: pointer; flex: none; transition: background var(--ease); }
  .sw i { position: absolute; top: 3px; left: 3px; width: 20px; height: 20px; border-radius: 50%; background: var(--text); transition: transform var(--ease); }
  .sw.on { background: var(--accent); } .sw.on i { transform: translateX(18px); }
  .meter { position: relative; height: 8px; border-radius: 4px; background: var(--surface-2); overflow: hidden; }
  /* transform-only: animates on the compositor, no layout per frame */
  .bar-rms { height: 100%; width: 100%; background: var(--ok); transform-origin: left; transition: transform 100ms linear; }
  .bar-peak { position: absolute; inset: 0; transition: transform 100ms linear; }
  .bar-peak::after { content: ''; position: absolute; top: 0; right: 0; width: 2px; height: 100%; background: var(--text); }
  .tick { position: absolute; top: 0; width: 2px; height: 100%; background: var(--accent); }
  .note { margin: 0; font-size: 11px; color: var(--muted); }
</style>
