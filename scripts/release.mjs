// Builds the signed installer and the update manifest.
//   node scripts/release.mjs [--notes "What changed"] [--publish]
// The signing key stays outside the repository: AXION_SIGNING_KEY, or ~/.tauri/axion.key.
import { spawnSync } from 'node:child_process'
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { join, resolve } from 'node:path'

const root = resolve(import.meta.dirname, '..')
const args = process.argv.slice(2)
const notesAt = args.indexOf('--notes')
const notes = notesAt >= 0 ? (args[notesAt + 1] ?? '') : ''

function fail(message) {
  console.error(message)
  process.exit(1)
}

function run(command, commandArgs, env = {}) {
  const done = spawnSync(command, commandArgs, { cwd: root, stdio: 'inherit', env: { ...process.env, ...env } })
  if (done.error) fail(`${command}: ${done.error.message}`)
  if (done.status !== 0) fail(`${command} failed with code ${done.status}`)
}

const cargo = readFileSync(join(root, 'Cargo.toml'), 'utf8')
const version = cargo.match(/\[workspace\.package\][^[]*?version = "([^"]+)"/)?.[1] ?? fail('No version in Cargo.toml')
const repository = cargo.match(/repository = "([^"]+)"/)?.[1] ?? fail('No repository in Cargo.toml')

const key = process.env.AXION_SIGNING_KEY ?? join(homedir(), '.tauri', 'axion.key')
if (!existsSync(key)) fail(`Signing key not found: ${key}`)

run(process.execPath, [join(root, 'ui/node_modules/@tauri-apps/cli/tauri.js'), 'build', '--ci'], {
  TAURI_SIGNING_PRIVATE_KEY: key,
  TAURI_SIGNING_PRIVATE_KEY_PASSWORD: process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ?? '',
})

const name = `Axion_${version}_x64-setup.exe`
const built = join(root, 'target/release/bundle/nsis', name)
const out = join(root, 'target/release-files')
mkdirSync(out, { recursive: true })
copyFileSync(built, join(out, name))
const manifest = {
  version,
  notes,
  pub_date: new Date().toISOString(),
  platforms: {
    'windows-x86_64': {
      signature: readFileSync(`${built}.sig`, 'utf8').trim(),
      url: `${repository}/releases/download/v${version}/${name}`,
    },
  },
}
writeFileSync(join(out, 'latest.json'), `${JSON.stringify(manifest, null, 2)}\n`)
run(process.execPath, [
  join(root, 'scripts/check-keys.mjs'),
  '--rev',
  'HEAD',
  join(root, 'target/release/axion-app.exe'),
  join(out, name),
  join(out, 'latest.json'),
])
console.log(`Ready in ${out}`)

if (args.includes('--publish')) {
  const repo = new URL(repository).pathname.slice(1)
  run('gh', ['release', 'create', `v${version}`, join(out, name), join(out, 'latest.json'), '--repo', repo, '--title', `Axion ${version}`, '--notes', notes])
}
