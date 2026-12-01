// Pure helpers for scripts/release.mjs (tested by scripts/release.test.mjs: node --test scripts/release.test.mjs).

// Merge one platform's updater entry into the latest.json of the same release.
// Windows and Linux are built on different machines, but the app reads a single
// latest.json per release, so the second build must keep the first one's entry.
// `existing` may be null (first platform of this release).
export function mergeLatest(existing, { version, notes, pubDate, platform, entry }) {
  const merged = { version, notes, pub_date: pubDate, platforms: {} };
  if (existing) {
    if (existing.version !== version) {
      throw new Error(
        `The existing latest.json is for version ${existing.version}, not ${version}. ` +
          'Each release needs its own latest.json; check the version, or pass --no-merge.',
      );
    }
    if (existing.pub_date) merged.pub_date = existing.pub_date;
    Object.assign(merged.platforms, existing.platforms || {});
  }
  merged.platforms[platform] = entry;
  return merged;
}
