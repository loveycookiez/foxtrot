<script lang="ts">
  /** Gallery card: a live miniature of the app drawn with the theme's own tokens. */
  import type { ThemePreset } from '../../themes/types'
  import { themeScopeStyle, loadThemeFonts } from '../../themes/preview'
  import { Check, Sun, Moon } from '@lucide/svelte'

  let { theme, active = false, paired = false, onpick, onhover }:
    { theme: ThemePreset; active?: boolean; paired?: boolean; onpick: () => void; onhover?: (on: boolean) => void } = $props()

  const style = $derived(themeScopeStyle(theme))
  $effect(() => loadThemeFonts(theme))
</script>

<button class="tc" class:active onclick={onpick} onmouseenter={() => onhover?.(true)} onmouseleave={() => onhover?.(false)} onfocus={() => onhover?.(true)} onblur={() => onhover?.(false)} aria-pressed={active} aria-label="{theme.name} theme">
  <div class="theme-scope mock" {style} data-mode={theme.mode} aria-hidden="true">
    <div class="m-tb"><i></i><i></i><i></i><span class="m-srch"></span></div>
    <div class="m-mid">
      <div class="m-sb"><span class="on"></span><span></span><span></span><span></span></div>
      <div class="m-main">
        <div class="m-h">Aa</div>
        <div class="m-cards"><b></b><b></b><b></b></div>
        <div class="m-row"><span class="m-btn">Play</span><span class="m-chip"></span></div>
      </div>
    </div>
    <div class="m-pb"><span class="m-cv"></span><span class="m-seek"><i></i></span><span class="m-pp"></span></div>
  </div>
  <div class="meta">
    <div class="nm">
      <span class="sw" style:background={theme.preview.accent}></span>
      <span class="ellip">{theme.name}</span>
      {#if theme.mode === 'dark'}<Moon size={12} class="dim" />{:else}<Sun size={12} class="dim" />{/if}
      {#if active}<span class="chk"><Check size={12} /></span>{:else if paired}<span class="chip">Paired</span>{/if}
    </div>
    <div class="ds dim">{theme.description}</div>
  </div>
</button>

<style>
  .tc { display: flex; flex-direction: column; gap: 8px; text-align: left; padding: 8px; border-radius: var(--radius-lg); border: var(--border-w) solid var(--border); background: var(--card-bg); transition: border-color var(--t), transform var(--t), box-shadow var(--t); min-width: 0; }
  .tc:hover { transform: translateY(-2px); box-shadow: var(--shadow-sm); }
  .tc.active { border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent); }
  .mock { position: relative; height: 118px; border-radius: var(--radius); overflow: hidden; display: flex; flex-direction: column; background: var(--app-bg); color: var(--text); font-family: var(--font-ui); font-size: 10px; border: var(--border-w) solid var(--border); pointer-events: none; }
  .m-tb { height: 12px; display: flex; align-items: center; gap: 3px; padding: 0 6px; background: var(--titlebar-bg); border-bottom: var(--border-w) solid var(--titlebar-border); }
  .m-tb i { width: 4px; height: 4px; border-radius: 50%; background: var(--text-3); }
  .m-srch { margin: 0 auto; width: 40%; height: 6px; border-radius: var(--radius-pill); background: var(--input-bg); border: 1px solid var(--border); }
  .m-mid { flex: 1; display: flex; min-height: 0; }
  .m-sb { width: 26%; padding: 5px 4px; display: flex; flex-direction: column; gap: 3px; background: var(--sidebar-bg); border-right: var(--border-w) solid var(--sidebar-border); }
  .m-sb span { height: 7px; border-radius: var(--radius-xs); background: var(--surface-2); }
  .m-sb span.on { background: var(--sidebar-active-bg); box-shadow: inset 2px 0 0 var(--sidebar-active-fg); }
  .m-main { flex: 1; padding: 5px 7px; display: flex; flex-direction: column; gap: 5px; min-width: 0; }
  .m-h { font-family: var(--font-display); font-weight: var(--display-weight); font-size: 13px; line-height: 1; letter-spacing: var(--display-tracking); }
  .m-cards { display: grid; grid-template-columns: repeat(3, 1fr); gap: 4px; }
  .m-cards b { aspect-ratio: 1.3; border-radius: var(--radius-sm); background: linear-gradient(135deg, var(--accent), var(--accent-2)); opacity: 0.85; }
  .m-cards b:nth-child(2) { background: var(--surface-3); }
  .m-cards b:nth-child(3) { background: var(--card-bg); border: 1px solid var(--card-border); }
  .m-row { display: flex; gap: 4px; align-items: center; }
  .m-btn { padding: 1px 6px; border-radius: var(--radius-btn); background: var(--accent); color: var(--on-accent); font-size: 8px; font-weight: 700; line-height: 1.4; }
  .m-chip { width: 22px; height: 7px; border-radius: var(--radius-pill); background: var(--accent-soft); }
  .m-pb { height: 18px; display: flex; align-items: center; gap: 5px; padding: 0 6px; background: var(--playerbar-bg); border-top: var(--border-w) solid var(--playerbar-border); }
  .m-cv { width: 11px; height: 11px; border-radius: 3px; background: var(--surface-3); }
  .m-seek { flex: 1; height: 3px; border-radius: 2px; background: var(--slider-track); overflow: hidden; }
  .m-seek i { display: block; width: 40%; height: 100%; background: var(--accent); }
  .m-pp { width: 11px; height: 11px; border-radius: 50%; background: var(--play-bg); }
  .meta { padding: 0 4px 2px; min-width: 0; }
  .nm { display: flex; align-items: center; gap: 6px; font-weight: 650; font-size: 13px; min-width: 0; }
  .sw { width: 10px; height: 10px; border-radius: 50%; flex: none; }
  .chk { margin-left: auto; width: 18px; height: 18px; border-radius: 50%; display: grid; place-items: center; background: var(--accent); color: var(--on-accent); flex: none; }
  .nm .chip { margin-left: auto; }
  .ds { font-size: 11.5px; line-height: 1.35; margin-top: 2px; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
</style>
