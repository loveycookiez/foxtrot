<script lang="ts">
  import Modal from './Modal.svelte'
  import Cover from './Cover.svelte'
  import { ui } from '../stores/ui.svelte'
  import { dl } from '../stores/downloads.svelte'
  import { downloads as api } from '../api'
  import { guard } from '../stores/toasts.svelte'
  import { fmtTime } from '../util/format'
  import { ExternalLink } from '@lucide/svelte'

  let url = $state('')
  const job = $derived(dl.jobs.find((j) => j.id === ui.reviewJobId))
  const src = $derived(job?.request.track)

  async function pick(u: string) {
    if (!job) return
    const id = job.id
    ui.reviewJobId = null
    await guard(api.pickCandidate(id, u), 'Download')
  }
  function diff(ms: number | null) {
    if (ms === null || !src?.durationMs) return null
    const d = Math.round((ms - src.durationMs) / 1000)
    return (d >= 0 ? '+' : '') + d + 's'
  }
</script>

<Modal title="Pick the right match" width={680} onclose={() => (ui.reviewJobId = null)}>
  {#if !job || !src}
    <p class="muted">This job is no longer waiting for review.</p>
  {:else}
    <div class="src">
      <Cover path={src.coverUrl} title={src.title} size={52} radius={8} />
      <div class="m"><div class="t ellip">{src.title}</div><div class="dim ellip">{src.artist}{src.album ? ' · ' + src.album : ''} · {fmtTime(src.durationMs)}</div></div>
    </div>
    <p class="dim hint">We were not confident enough about the best match. Choose one of these candidates:</p>
    <div class="cands">
      {#each job.candidates as c}
        <div class="c">
          <Cover path={c.thumbnailUrl} title={c.title} size={56} radius={8} />
          <div class="m">
            <div class="ellip t" title={c.title}>{c.title}</div>
            <div class="dim ellip">{c.channel} · {fmtTime(c.durationMs)} {#if diff(c.durationMs)}<span class="chip" class:warn={Math.abs((c.durationMs ?? 0) - (src.durationMs ?? 0)) > 7000}>{diff(c.durationMs)}</span>{/if}</div>
            <div class="rs">{#each c.reasons as r}<span class="chip" class:err={r.startsWith('penalty')} class:ok={!r.startsWith('penalty')}>{r}</span>{/each}</div>
          </div>
          <div class="sc" class:hi={c.score >= 0.7}>{Math.round(c.score * 100)}%</div>
          <button class="btn sm primary" onclick={() => pick(c.url)}>Use this</button>
        </div>
      {:else}
        <p class="dim">No candidates were found.</p>
      {/each}
    </div>
    <div class="paste">
      <input class="input" placeholder="…or paste a URL instead" bind:value={url} onkeydown={(e) => e.key === 'Enter' && url.trim() && pick(url.trim())} />
      <button class="btn" disabled={!url.trim()} onclick={() => pick(url.trim())}><ExternalLink size={14} /> Use URL</button>
    </div>
  {/if}
</Modal>

<style>
  .src { display: flex; gap: 12px; align-items: center; padding: 10px; background: var(--surface); border-radius: var(--radius); }
  .m { flex: 1; min-width: 0; }
  .t { font-weight: 600; }
  .hint { margin: 12px 0 8px; font-size: 12.5px; }
  .cands { display: flex; flex-direction: column; gap: 8px; }
  .c { display: flex; gap: 12px; align-items: center; padding: 8px; border: var(--border-w) solid var(--border); border-radius: var(--radius); transition: border-color var(--t), background var(--t); }
  .c:hover { border-color: var(--accent); background: var(--surface); }
  .rs { display: flex; gap: 4px; flex-wrap: wrap; margin-top: 4px; }
  .sc { font-size: 18px; font-weight: 700; width: 56px; text-align: center; color: var(--warn); font-variant-numeric: tabular-nums; }
  .sc.hi { color: var(--success); }
  .paste { display: flex; gap: 8px; margin-top: 14px; }
</style>
