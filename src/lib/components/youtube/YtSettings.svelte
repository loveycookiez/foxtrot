<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import SettingRow from '../SettingRow.svelte'
  import Cover from '../Cover.svelte'
  import { yt } from '../../stores/youtube.svelte'
  import { settings } from '../../stores/settings.svelte'
  import { openExternal } from '../../util/win'
  import { filterByTitle } from '../../util/youtube'
  import { ExternalLink, Loader, Search } from '@lucide/svelte'

  const s = $derived(settings.value)
  let q = $state('')
  let clientInput = $state<HTMLInputElement>()
  const st = $derived(yt.status)
  const channels = $derived(yt.channels ?? [])
  const shown = $derived(filterByTitle(channels, q))

  onMount(() => { void yt.ensureStatus() })
  // depends on being signed in only: reacting to the list itself would retry a failure forever
  $effect(() => { if (yt.signedIn) untrack(() => { if (!yt.channels) void yt.loadChannels() }) })
</script>

<h3>YouTube</h3>
<div class="card sec">
  <p class="dim help">Shows new music from your own YouTube account on the Discover page. It is read-only and uses YouTube's official API. Foxtrot never posts, likes or changes anything on your account.</p>
  <SettingRow label="Account" desc={st && !st.signedIn && !st.hasClient ? 'Signing in needs a Google client ID first. Add yours below and this button unlocks.' : ''}>
    {#if !st}
      <span class="dim">Loading…</span>
    {:else if st.signingIn}
      <span class="dim wait"><Loader size={14} class="spin" /> Waiting for your browser…</span>
      <button class="btn sm" onclick={() => void yt.cancelSignIn()}>Cancel</button>
    {:else if st.signedIn}
      <span class="who"><Cover path={st.channelThumb} title={st.channelTitle ?? 'YouTube'} size={28} radius={14} round /><span class="ellip">{st.channelTitle ?? 'Signed in'}</span></span>
      <button class="btn sm" onclick={() => void yt.signOut()}>Sign out</button>
    {:else}
      {#if !st.hasClient}<button class="btn sm" onclick={() => { clientInput?.scrollIntoView({ block: 'center' }); clientInput?.focus() }}>Add client ID</button>{/if}
      <button class="btn sm primary" onclick={() => void yt.signIn()} disabled={!st.hasClient} title={st.hasClient ? undefined : 'Add a Google client ID first'}>Sign in with Google</button>
    {/if}
  </SettingRow>

  <p class="dim help">Your own Google client{st?.hasClient && !st.usingOwnClient ? ' (optional)' : ' (needed to sign in)'}</p>
  <p class="dim help sub">Create a project in the <button class="link" onclick={() => openExternal('https://console.cloud.google.com/apis/credentials')}>Google Cloud Console <ExternalLink size={11} /></button>, enable "YouTube Data API v3", and create an OAuth client of type "Desktop app". Add yourself as a test user, then paste the client ID and secret here.</p>
  <SettingRow label="YouTube client ID"><input class="input" bind:this={clientInput} placeholder="1234567890-abc.apps.googleusercontent.com" value={s.youtubeClientId} onchange={(e) => void yt.saveClient({ youtubeClientId: e.currentTarget.value.trim() })} autocomplete="off" /></SettingRow>
  <SettingRow label="YouTube client secret"><input class="input" type="password" placeholder="GOCSPX-…" value={s.youtubeClientSecret} onchange={(e) => void yt.saveClient({ youtubeClientSecret: e.currentTarget.value.trim() })} autocomplete="off" /></SettingRow>
</div>

{#if st?.signedIn}
  <h3>Channels in your feed</h3>
  <div class="card sec">
    <p class="dim help">Music channels are picked automatically. Switch any channel on or off to change what shows up on Discover.</p>
    {#if yt.channelsLoading && !yt.channels}
      <p class="dim help">Loading your subscriptions…</p>
    {:else if yt.channelsError}
      <div class="err"><p class="dim help">{yt.channelsError}</p><button class="btn sm" onclick={() => void yt.loadChannels()}>Try again</button></div>
    {:else if channels.length === 0}
      <p class="dim help">No subscriptions found.</p>
    {:else}
      {#if channels.length > 8}
        <div class="filter"><Search size={14} /><input class="input" placeholder="Filter channels" bind:value={q} aria-label="Filter channels" /></div>
      {/if}
      <ul class="chs">
        {#each shown as c (c.id)}
          <li>
            <Cover path={c.thumbnail} title={c.title} size={32} radius={16} round />
            <span class="nm ellip" title={c.title}>{c.title}</span>
            {#if c.musicGuess}<span class="chip">Music</span>{/if}
            <label class="switch"><input type="checkbox" checked={c.included} onchange={(e) => void yt.setIncluded(c.id, e.currentTarget.checked)} aria-label="Include {c.title}" /><span></span></label>
          </li>
        {:else}
          <li class="dim">No channels match.</li>
        {/each}
      </ul>
    {/if}
  </div>
{/if}

<style>
  h3 { font-size: 14px; margin: 24px 0 10px; color: var(--text-2); text-transform: var(--label-transform); letter-spacing: 0.06em; }
  .sec { padding: 4px 22px; }
  .help { font-size: 12.5px; padding: 14px 0 4px; max-width: 700px; margin: 0; }
  .err { display: flex; align-items: center; justify-content: space-between; gap: 16px; padding-bottom: 14px; }
  .err .btn { flex: none; }
  .help.sub { padding-top: 0; }
  .help :global(.link) { color: var(--accent); display: inline-flex; gap: 3px; align-items: center; }
  .wait { display: inline-flex; align-items: center; gap: 8px; }
  .wait :global(.spin) { animation: ys-spin 1s linear infinite; }
  @keyframes ys-spin { to { transform: rotate(360deg); } }
  .who { display: inline-flex; align-items: center; gap: 8px; min-width: 0; font-weight: 600; font-size: 13.5px; }
  .filter { display: flex; align-items: center; gap: 8px; padding: 10px 0; }
  .filter :global(.input) { flex: 1; min-width: 0; }
  .chs { list-style: none; margin: 0; padding: 0 0 8px; max-height: 360px; overflow-y: auto; }
  .chs li { display: flex; align-items: center; gap: 12px; padding: 7px 0; min-width: 0; }
  .nm { flex: 1; min-width: 0; font-size: 13.5px; }
</style>
