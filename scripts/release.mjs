// Release helper for Foxtrot.
//
// Builds the NSIS installer, signs it for the Tauri updater, and writes the
// files to attach to a GitHub release into release/ (gitignored):
//   release/Foxtrot_<version>_x64-setup.exe
//   release/Foxtrot_<version>_x64-setup.exe.sig
//   release/latest.json
//   release/release-notes-<version>.md
//
// It does NOT publish anything. The script prints the gh command to run.
//
// Usage:
//   node scripts/release.mjs              build, sign, stage
//   node scripts/release.mjs --skip-build reuse the existing bundle output
//   node scripts/release.mjs --dry-run    print version and notes, then exit

import { spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const REPO_SLUG = 'loveycookiez/foxtrot';
const PLATFORM = 'windows-x86_64';
const KEY_PATH = path.join(process.env.USERPROFILE || os.homedir(), '.tauri', 'foxtrot-updater.key');

class ReleaseError extends Error {}

function fail(message) {
  throw new ReleaseError(message);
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

function runBuild(version) {
  const env = { ...process.env };
  if (!env.TAURI_SIGNING_PRIVATE_KEY) {
    env.TAURI_SIGNING_PRIVATE_KEY = loadSigningKey();
  }
  if (env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD === undefined) {
    env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD = '';
  }

  console.log(`Building Foxtrot ${version} (nsis)...`);
  const result = spawnSync('npx tauri build --bundles nsis', {
    cwd: ROOT,
    stdio: 'inherit',
    shell: true,
    env,
  });
  if (result.error) fail(`Could not start the build: ${result.error.message}`);
  if (result.status !== 0) fail(`Build failed (exit code ${result.status ?? 'signal ' + result.signal}).`);
}

function findArtifacts(version) {
  const base = `Foxtrot_${version}_x64-setup.exe`;
  const dir = path.join(ROOT, 'src-tauri', 'target', 'release', 'bundle', 'nsis');
  const exe = path.join(dir, base);
  const sig = path.join(dir, `${base}.sig`);
  if (!existsSync(exe)) {
    fail(`Installer not found: ${exe}\nRun without --skip-build, or check that the NSIS build succeeded.`);
  }
  if (!existsSync(sig)) {
    fail(`Signature not found: ${sig}\nThe build did not produce a signed updater artifact. Check TAURI_SIGNING_PRIVATE_KEY and createUpdaterArtifacts.`);
  }
  return { exe, sig, exeName: base };
}

function stage(version, notes, exe, sig, exeName) {
  const releaseDir = path.join(ROOT, 'release');
  mkdirSync(releaseDir, { recursive: true });

  const exeOut = path.join(releaseDir, exeName);
  const sigOut = path.join(releaseDir, `${exeName}.sig`);
  copyFileSync(exe, exeOut);
  copyFileSync(sig, sigOut);

  const signature = readFileSync(sigOut, 'utf8').trim();
  const latest = {
    version,
    notes,
    pub_date: new Date().toISOString(),
    platforms: {
      [PLATFORM]: {
        signature,
        url: `https://github.com/${REPO_SLUG}/releases/download/v${version}/${exeName}`,
      },
    },
  };
  const latestPath = path.join(releaseDir, 'latest.json');
  writeFileSync(latestPath, JSON.stringify(latest, null, 2) + '\n', 'utf8');

  const notesPath = path.join(releaseDir, `release-notes-${version}.md`);
  writeFileSync(notesPath, notes + '\n', 'utf8');

  return { releaseDir, exeOut, sigOut, latestPath, notesPath };
}

function printSummary(version, notes, out) {
  const rel = (p) => path.relative(ROOT, p).replace(/\\/g, '/');
  console.log('');
  console.log(`Foxtrot ${version} is staged in ${rel(out.releaseDir)}/`);
  console.log(`  installer:   ${rel(out.exeOut)}`);
  console.log(`  signature:   ${rel(out.sigOut)}`);
  console.log(`  latest.json: ${rel(out.latestPath)}`);
  console.log(`  notes:       ${rel(out.notesPath)} (${notes.split('\n').length} lines)`);
  console.log('');
  console.log('Nothing has been published. To publish, run this yourself:');
  console.log('');
  console.log(
    `  gh release create v${version} ${rel(out.exeOut)} ${rel(out.sigOut)} ${rel(out.latestPath)} ` +
      `--title "Foxtrot ${version}" --notes-file ${rel(out.notesPath)}`,
  );
  console.log('');
  console.log(
    'Note: latest.json must be attached to the newest release; the app reads releases/latest/download/latest.json.',
  );
}

function main() {
  const args = new Set(process.argv.slice(2));
  const unknown = [...args].filter((a) => !['--skip-build', '--dry-run'].includes(a));
  if (unknown.length) fail(`Unknown option(s): ${unknown.join(', ')}. Use --skip-build or --dry-run.`);

  const version = readVersions();
  const notes = extractChangelogSection(version);

  if (args.has('--dry-run')) {
    console.log(`Version: ${version}`);
    console.log('Notes:');
    console.log(notes);
    return;
  }

  if (!args.has('--skip-build')) {
    runBuild(version);
  } else {
    console.log('Skipping build (--skip-build).');
  }

  const { exe, sig, exeName } = findArtifacts(version);
  const out = stage(version, notes, exe, sig, exeName);
  printSummary(version, notes, out);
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
