// Release helper for Foxtrot.
//
// Builds the updater bundle for the platform it runs on, signs it for the Tauri
// updater, and writes the files to attach to a GitHub release into release/
// (gitignored):
//   Windows: release/Foxtrot_<version>_x64-setup.exe (+ .sig)   -> "windows-x86_64"
//   Linux:   release/Foxtrot_<version>_amd64.AppImage (+ .sig)  -> "linux-x86_64"
//   release/latest.json
//   release/release-notes-<version>.md
//
// Windows and Linux are built on different machines but share ONE latest.json per
// release. Before writing it, the script downloads the latest.json already attached
// to release v<version> (read-only, with `gh release download`) and merges its own
// platform into it, keeping the other platform's entry. So: build and publish on one
// machine, then build on the other and upload with the `gh release upload ... --clobber`
// command it prints.
//
// It does NOT publish anything. The script prints the gh command to run.
//
// Usage:
//   node scripts/release.mjs                build, sign, stage
//   node scripts/release.mjs --skip-build   reuse the existing bundle output
//   node scripts/release.mjs --dry-run      print version and notes, then exit
//   node scripts/release.mjs --merge <file> merge into this latest.json instead of the
//                                           one attached to the GitHub release
//   node scripts/release.mjs --no-merge     write a latest.json with only this platform

import { spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { mergeLatest } from './release-lib.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const REPO_SLUG = 'loveycookiez/foxtrot';
const KEY_PATH = path.join(process.env.USERPROFILE || os.homedir(), '.tauri', 'foxtrot-updater.key');

class ReleaseError extends Error {}

function fail(message) {
  throw new ReleaseError(message);
}

// What this machine builds. `platform` is the updater key in latest.json.
function currentTarget() {
  if (process.platform === 'win32') {
    return {
      platform: 'windows-x86_64',
      bundle: 'nsis',
      label: 'installer',
      artifact: (version) => `Foxtrot_${version}_x64-setup.exe`,
    };
  }
  if (process.platform === 'linux') {
    // Only the AppImage can update itself; .deb installs don't use the updater.
    const arch = { x64: ['x86_64', 'amd64'], arm64: ['aarch64', 'aarch64'] }[process.arch];
    if (!arch) fail(`Unsupported Linux architecture: ${process.arch}`);
    return {
      platform: `linux-${arch[0]}`,
      bundle: 'appimage',
      label: 'AppImage',
      artifact: (version) => `Foxtrot_${version}_${arch[1]}.AppImage`,
    };
  }
  fail(`Releases are built on Windows or Linux, not ${process.platform}.`);
}

function readText(relPath) {
  const abs = path.join(ROOT, relPath);
  if (!existsSync(abs)) fail(`Missing file: ${relPath}`);
  return readFileSync(abs, 'utf8');
}

function readVersions() {
  const tauriConf = JSON.parse(readText('src-tauri/tauri.conf.json'));
  const version = tauriConf.version;
  if (!version || typeof version !== 'string') {
    fail('src-tauri/tauri.conf.json has no "version" field.');
  }

  const pkg = JSON.parse(readText('package.json'));
  if (pkg.version !== version) {
    fail(
      `Version mismatch: src-tauri/tauri.conf.json is ${version} but package.json is ${pkg.version}. ` +
        'Make them match before releasing.',
    );
  }

  // Cargo.toml: take the version line inside the [package] table only.
  const cargo = readText('src-tauri/Cargo.toml').split(/\r?\n/);
  let inPackage = false;
  let cargoVersion = null;
  for (const line of cargo) {
    const header = line.match(/^\s*\[([^\]]+)\]\s*$/);
    if (header) {
      inPackage = header[1].trim() === 'package';
      continue;
    }
    if (inPackage) {
      const m = line.match(/^\s*version\s*=\s*"([^"]+)"/);
      if (m) {
        cargoVersion = m[1];
        break;
      }
    }
  }
  if (cargoVersion === null) fail('src-tauri/Cargo.toml has no version in its [package] table.');
  if (cargoVersion !== version) {
    fail(
      `Version mismatch: src-tauri/tauri.conf.json is ${version} but src-tauri/Cargo.toml is ${cargoVersion}. ` +
        'Make them match before releasing.',
    );
  }

  return version;
}

function extractChangelogSection(version) {
  const lines = readText('CHANGELOG.md').split(/\r?\n/);
  const escaped = version.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const headingRe = new RegExp(`^##\\s+${escaped}(\\s+-\\s+.*)?\\s*$`);

  const start = lines.findIndex((line) => headingRe.test(line));
  if (start === -1) {
    fail(`No changelog section for ${version}. Add a '## ${version} - <date>' section to CHANGELOG.md first.`);
  }

  const body = [];
  for (let i = start + 1; i < lines.length; i++) {
    if (/^## /.test(lines[i])) break;
    body.push(lines[i]);
  }

  const notes = body.join('\n').trim();
  if (!notes) {
    fail(`The changelog section for ${version} in CHANGELOG.md is empty. Add the release notes first.`);
  }
  return notes;
}

function loadSigningKey() {
  if (!existsSync(KEY_PATH)) {
    fail(
      `Updater signing key not found at ${KEY_PATH}.\n` +
        'Restore it from backup. Without this key, releases cannot be signed, and existing installs ' +
        "can't verify updates from the new version.",
    );
  }
  return readFileSync(KEY_PATH, 'utf8');
}

function runBuild(version, target) {
  const env = { ...process.env };
  if (!env.TAURI_SIGNING_PRIVATE_KEY) {
    env.TAURI_SIGNING_PRIVATE_KEY = loadSigningKey();
  }
  if (env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD === undefined) {
    env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD = '';
  }

  console.log(`Building Foxtrot ${version} (${target.bundle})...`);
  const result = spawnSync(`npx tauri build --bundles ${target.bundle}`, {
    cwd: ROOT,
    stdio: 'inherit',
    shell: true,
    env,
  });
  if (result.error) fail(`Could not start the build: ${result.error.message}`);
  if (result.status !== 0) fail(`Build failed (exit code ${result.status ?? 'signal ' + result.signal}).`);
}

function findArtifacts(version, target) {
  const base = target.artifact(version);
  const dir = path.join(ROOT, 'src-tauri', 'target', 'release', 'bundle', target.bundle);
  const exe = path.join(dir, base);
  const sig = path.join(dir, `${base}.sig`);
  if (!existsSync(exe)) {
    fail(`${target.label} not found: ${exe}\nRun without --skip-build, or check that the ${target.bundle} build succeeded.`);
  }
  if (!existsSync(sig)) {
    fail(`Signature not found: ${sig}\nThe build did not produce a signed updater artifact. Check TAURI_SIGNING_PRIVATE_KEY and createUpdaterArtifacts.`);
  }
  return { exe, sig, exeName: base };
}

// The latest.json already attached to release v<version>, or null if there is no such
// release yet. Read-only. Fails rather than guessing when the answer is unclear, because
// a latest.json without the other platform's entry would hide the update from its users.
function fetchPublishedLatest(version) {
  const tag = `v${version}`;
  const view = spawnSync('gh', ['release', 'view', tag, '--repo', REPO_SLUG, '--json', 'tagName,assets'], {
    cwd: ROOT,
    encoding: 'utf8',
  });
  if (view.error) {
    fail(
      `Could not run gh (${view.error.message}). It is needed to merge with the latest.json of a release ` +
        'built on the other platform. Install and log in to gh, or pass --merge <file> or --no-merge.',
    );
  }
  if (view.status !== 0) {
    if (/release not found/i.test(view.stderr)) return null;
    fail(`gh release view ${tag} failed:\n${view.stderr.trim()}\nPass --merge <file> or --no-merge to continue without it.`);
  }
  const assets = JSON.parse(view.stdout).assets || [];
  if (!assets.some((a) => a.name === 'latest.json')) return { tag, latest: null };

  const dir = mkdtempSync(path.join(os.tmpdir(), 'foxtrot-release-'));
  try {
    const dl = spawnSync(
      'gh',
      ['release', 'download', tag, '--repo', REPO_SLUG, '--pattern', 'latest.json', '--dir', dir],
      { cwd: ROOT, encoding: 'utf8' },
    );
    if (dl.status !== 0) fail(`Could not download latest.json from ${tag}:\n${(dl.stderr || '').trim()}`);
    return { tag, latest: JSON.parse(readFileSync(path.join(dir, 'latest.json'), 'utf8')) };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

function stage(version, notes, exe, sig, exeName, target, existing) {
  const releaseDir = path.join(ROOT, 'release');
  mkdirSync(releaseDir, { recursive: true });

  const exeOut = path.join(releaseDir, exeName);
  const sigOut = path.join(releaseDir, `${exeName}.sig`);
  copyFileSync(exe, exeOut);
  copyFileSync(sig, sigOut);

  const signature = readFileSync(sigOut, 'utf8').trim();
  let latest;
  try {
    latest = mergeLatest(existing, {
    version,
    notes,
    pubDate: new Date().toISOString(),
    platform: target.platform,
      entry: {
        signature,
        url: `https://github.com/${REPO_SLUG}/releases/download/v${version}/${exeName}`,
      },
    });
  } catch (e) {
    fail(e.message);
  }
  const latestPath = path.join(releaseDir, 'latest.json');
  writeFileSync(latestPath, JSON.stringify(latest, null, 2) + '\n', 'utf8');

  const notesPath = path.join(releaseDir, `release-notes-${version}.md`);
  writeFileSync(notesPath, notes + '\n', 'utf8');

  return { releaseDir, exeOut, sigOut, latestPath, notesPath, platforms: Object.keys(latest.platforms) };
}

function printSummary(version, notes, out, target, releaseExists) {
  const rel = (p) => path.relative(ROOT, p).replace(/\\/g, '/');
  console.log('');
  console.log(`Foxtrot ${version} is staged in ${rel(out.releaseDir)}/`);
  console.log(`  ${(target.label + ':').padEnd(12)} ${rel(out.exeOut)}`);
  console.log(`  signature:   ${rel(out.sigOut)}`);
  console.log(`  latest.json: ${rel(out.latestPath)} (platforms: ${out.platforms.join(', ')})`);
  console.log(`  notes:       ${rel(out.notesPath)} (${notes.split('\n').length} lines)`);
  console.log('');
  console.log('Nothing has been published. To publish, run this yourself:');
  console.log('');
  if (releaseExists) {
    // The other platform published v<version> already: add our files, replace latest.json.
    console.log(
      `  gh release upload v${version} ${rel(out.exeOut)} ${rel(out.sigOut)} ${rel(out.latestPath)} ` +
        `--repo ${REPO_SLUG} --clobber`,
    );
  } else {
    console.log(
      `  gh release create v${version} ${rel(out.exeOut)} ${rel(out.sigOut)} ${rel(out.latestPath)} ` +
        `--title "Foxtrot ${version}" --notes-file ${rel(out.notesPath)}`,
    );
    console.log('');
    console.log('Then build on the other platform; it merges its entry into this latest.json.');
  }
  console.log('');
  console.log(
    'Note: latest.json must be attached to the newest release; the app reads releases/latest/download/latest.json.',
  );
}

function parseArgs(argv) {
  const opts = { skipBuild: false, dryRun: false, noMerge: false, mergeFile: null };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === '--skip-build') opts.skipBuild = true;
    else if (a === '--dry-run') opts.dryRun = true;
    else if (a === '--no-merge') opts.noMerge = true;
    else if (a === '--merge') {
      opts.mergeFile = argv[++i];
      if (!opts.mergeFile) fail('--merge needs a path to a latest.json.');
    } else fail(`Unknown option: ${a}. Use --skip-build, --dry-run, --merge <file> or --no-merge.`);
  }
  if (opts.noMerge && opts.mergeFile) fail('Use either --merge <file> or --no-merge, not both.');
  return opts;
}

function main() {
  const args = parseArgs(process.argv.slice(2));

  const version = readVersions();
  const notes = extractChangelogSection(version);

  if (args.dryRun) {
    console.log(`Version: ${version}`);
    console.log('Notes:');
    console.log(notes);
    return;
  }

  const target = currentTarget();

  // Look up the release first, so a gh problem shows up before a long build.
  let existing = null;
  let releaseExists = false;
  if (args.mergeFile) {
    existing = JSON.parse(readFileSync(path.resolve(args.mergeFile), 'utf8'));
    console.log(`Merging into ${args.mergeFile} (platforms: ${Object.keys(existing.platforms || {}).join(', ') || 'none'}).`);
  } else if (!args.noMerge) {
    const found = fetchPublishedLatest(version);
    if (found) {
      releaseExists = true;
      existing = found.latest;
      const names = existing ? Object.keys(existing.platforms || {}).join(', ') || 'none' : 'no latest.json';
      console.log(`Release ${found.tag} exists (${names}); merging ${target.platform} into it.`);
    }
  }

  if (!args.skipBuild) {
    runBuild(version, target);
  } else {
    console.log('Skipping build (--skip-build).');
  }

  const { exe, sig, exeName } = findArtifacts(version, target);
  const out = stage(version, notes, exe, sig, exeName, target, existing);
  printSummary(version, notes, out, target, releaseExists);
}

try {
  main();
} catch (err) {
  if (err instanceof ReleaseError) {
    console.error(`release: ${err.message}`);
  } else {
    console.error(err);
  }
  process.exit(1);
}
