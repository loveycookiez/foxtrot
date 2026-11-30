<script lang="ts">
  /** Drawn filter/rules mark (three rules with slider stops) for smart playlists. */
  let { size = 14 }: { size?: number } = $props()
</script>

<svg width={size} height={size} viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="square" aria-hidden="true" focusable="false">
  <path d="M1.5 3.5h13M1.5 8h13M1.5 12.5h13" />
  <rect x="9.5" y="1.5" width="2.6" height="4" fill="var(--sidebar-bg, var(--bg))" />
  <rect x="3.5" y="6" width="2.6" height="4" fill="var(--sidebar-bg, var(--bg))" />
  <rect x="10" y="10.5" width="2.6" height="4" fill="var(--sidebar-bg, var(--bg))" />
</svg>
