<script lang="ts">
  /** Gallery card: a small sketch of the sidebar, content and player bar in the appearance's colours. */
  import type { Appearance } from '../../appearances/types'
  import { Check } from '@lucide/svelte'

  let { appearance: a, active = false, onpick }: { appearance: Appearance; active?: boolean; onpick: () => void } = $props()
  const pv = $derived(a.preview)
  const sketch = $derived(pv.sketch ?? 'classic')
</script>

<button class="ac" class:active onclick={onpick} aria-pressed={active} aria-label="{a.name} appearance">
  <div class="mock {sketch}" style:--bg={pv.bg} style:--sf={pv.surface} style:--tx={pv.text} style:--ac={pv.accent} aria-hidden="true">
    <div class="mid">
      <div class="sb"><span class="on"></span><span></span><span></span></div>
      <div class="ct">
        <b></b><b></b><b></b>
        <b></b><b></b><b></b>
      </div>
    </div>
    <div class="pb">
      {#if sketch === 'deck'}
        <span class="lcd"></span><span class="keys"><i></i><i class="p"></i><i></i></span><span class="sk"><i></i></span>
      {:else if sketch === 'capsule'}
        <span class="tr"><i></i><i class="p"></i><i></i></span><span class="cap"><i></i></span><span class="vl"></span>
      {:else}
        <span class="cv"></span><span class="sk"><i></i></span><span class="pp"></span>
      {/if}
    </div>
  </div>
  <div class="meta">
    <div class="nm"><span class="sw" style:background={pv.accent}></span><span class="ellip">{a.name}</span>{#if active}<span class="chk"><Check size={12} /></span>{/if}</div>
    <div class="ds dim">{a.description}</div>
  </div>
</button>

<style>
  .ac { display: flex; flex-direction: column; gap: 8px; text-align: left; padding: 8px; border-radius: var(--radius-lg); border: var(--border-w) solid var(--border); background: var(--card-bg); min-width: 0; transition: border-color var(--t), transform var(--t); }
  .ac:hover { transform: translateY(-2px); }
  .ac.active { border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent); }
  .mock { height: 104px; border-radius: 8px; overflow: hidden; display: flex; flex-direction: column; background: var(--bg); color: var(--tx); border: 1px solid rgb(128 128 128 / 0.25); }
  .mid { flex: 1; display: flex; min-height: 0; }
  .sb { width: 30%; padding: 7px 6px; display: flex; flex-direction: column; gap: 4px; background: var(--sf); }
  .sb span { height: 5px; border-radius: 2px; background: currentColor; opacity: 0.22; }
  .sb span.on { background: var(--ac); opacity: 1; }
  .ct { flex: 1; padding: 8px; display: grid; grid-template-columns: repeat(3, 1fr); gap: 5px; align-content: start; }
  .ct b { height: 18px; border-radius: 3px; background: var(--sf); }
  .pb { height: 26px; display: flex; align-items: center; gap: 8px; padding: 0 8px; background: var(--sf); border-top: 1px solid rgb(128 128 128 / 0.25); }
  .cv { width: 14px; height: 14px; border-radius: 3px; background: var(--ac); }
  .sk, .cap { flex: 1; height: 4px; border-radius: 2px; background: currentColor; opacity: 0.25; position: relative; }
  .sk i, .cap i { position: absolute; left: 0; top: 0; bottom: 0; width: 40%; background: var(--ac); border-radius: inherit; }
  .pp { width: 12px; height: 12px; border-radius: 50%; background: var(--tx); }
  .mock.deck { border-radius: 1px; }
  .mock.deck .sb span, .mock.deck .ct b { border-radius: 0; }
  .lcd { width: 38px; height: 16px; background: #0a1a0f; box-shadow: inset 1px 1px 0 #000; position: relative; }
  .lcd::after { content: ''; position: absolute; left: 3px; top: 3px; width: 16px; height: 4px; background: var(--ac); }
  .keys { display: flex; gap: 2px; }
  .keys i { width: 11px; height: 9px; background: currentColor; opacity: 0.35; border: 1px solid rgb(0 0 0 / 0.5); }
  .keys i.p { width: 15px; background: var(--ac); opacity: 1; }
  .mock.capsule .pb { border-top-width: 0.5px; }
  .tr { display: flex; align-items: center; gap: 3px; }
  .tr i { width: 6px; height: 6px; background: currentColor; opacity: 0.6; border-radius: 1px; }
  .tr i.p { width: 9px; height: 9px; opacity: 1; }
  .cap { height: 14px; border-radius: 4px; opacity: 1; background: rgb(128 128 128 / 0.2); }
  .cap i { top: auto; bottom: 0; height: 2px; width: 40%; border-radius: 0; }
  .vl { width: 22px; height: 3px; border-radius: 2px; background: currentColor; opacity: 0.3; }
  .mock.capsule .sb span { border-radius: 4px; height: 6px; }
  .nm { display: flex; align-items: center; gap: 6px; font-weight: 650; font-size: 13.5px; }
  .sw { width: 10px; height: 10px; border-radius: 50%; flex: none; }
  .chk { margin-left: auto; display: grid; place-items: center; width: 18px; height: 18px; border-radius: 50%; background: var(--accent); color: var(--on-accent); }
  .ds { font-size: 12px; line-height: 1.4; }
</style>
