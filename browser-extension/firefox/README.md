# Foxtrot Firefox add-on

Adds the current YouTube or YouTube Music song to Foxtrot in one click. Requires Firefox 128 or newer and the Foxtrot desktop app running.

## One-click surfaces

- **In-page button** ("Add to Foxtrot") next to Like/Share on YouTube watch pages, and in the YouTube Music player bar. It shows Adding, Downloading N%, In Foxtrot, Already in library or Needs review.
- **Toolbar button:** click it on a YouTube tab; the badge shows progress, a tick or `!`.
- **Right-click** a YouTube link or page: Add to Foxtrot, Add to Foxtrot playlist, Add whole playlist.

## Pair with Foxtrot

1. In Foxtrot open Settings, Integrations, Browser extension and copy the token.
2. Open the add-on options (about:addons, Foxtrot, Preferences), paste the token, keep the port at 47823 unless you changed it, and press Test connection.

## Load temporarily (development)

about:debugging, This Firefox, Load Temporary Add-on, pick `manifest.json` in this folder. It is removed when Firefox restarts.

## Install permanently

Release Firefox only runs signed add-ons. Options:

- **Free self-distribution:** create AMO API keys at addons.mozilla.org (Developer Hub, API keys), then
  `npx web-ext sign --channel=unlisted --api-key=... --api-secret=...` in this folder. Open the signed `.xpi` in Firefox to install.
- **Firefox Developer Edition or Nightly:** set `xpinstall.signatures.required` to `false` in about:config, then install `web-ext-artifacts/*.zip` via about:addons, Install Add-on From File.

## Develop

- Lint: `npx web-ext lint`. Build: `npx web-ext build --overwrite-dest` (output in `web-ext-artifacts/`).
- Tests: `node --test --test-force-exit dev/` (URL helpers and background logic against `dev/mock-server.mjs`).
- Manual try-out without the app: `node dev/mock-server.mjs` (token `test-token`).

Lint warnings: `data_collection_permissions` is only understood by Firefox 140+, older versions ignore it; it declares that no data is collected.
