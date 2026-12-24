// Stops private keys from leaving this computer.
//   node scripts/check-keys.mjs [--rev <commit>]... [file]...
// --rev checks everything reachable from a commit, deleted files included.
// Finds are named, never printed. With no arguments it reads git's pre-push input.
import { spawnSync } from 'node:child_process'
import { existsSync, readFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'

const root = resolve(import.meta.dirname, '..')
const MIN_SECRET = 8
const MAX_OUTPUT = 1024 ** 3
const NO_COMMIT = /^0+$/

const PATTERNS = [
  ['Discord bot token', /[MNO][\w-]{23,27}\.[\w-]{6}\.[\w-]{27,}/],
  ['GitHub token', /gh[pousr]_[A-Za-z0-9]{36}|github_pat_\w{40}/],
  ['private key', /-----BEGIN [A-Z ]*PRIVATE KEY-----\s+[A-Za-z0-9+/=]{16}/],
  // base64 of "untrusted comment: rsign", the start of an update signing key; [d] keeps this line from matching
  ['update signing key', /dW50cnVzdGVkIGNvbW1lbnQ6IHJzaW[d]u/],
]

/** Secret values in a .env file, as [name, value]. */
export function envSecrets(text) {
  return [...text.matchAll(/^\s*(\w*(?:SECRET|TOKEN|PASSWORD|KEY)\w*)\s*=\s*["']?([^\s"']+)/gim)]
    .map((m) => [`${m[1]} from .env`, m[2]])
    .filter(([, value]) => value.length >= MIN_SECRET)
}

/** Names of the keys found in some bytes, stored as plain or as Windows (UTF-16) text. */
export function findKeys(bytes, secrets = []) {
  const texts = [bytes.toString('latin1'), bytes.toString('utf16le'), bytes.subarray(1).toString('utf16le')]
  const seen = (test) => texts.some(test)
  return [
    ...PATTERNS.filter(([, pattern]) => seen((t) => pattern.test(t))),
    ...secrets.filter(([, value]) => seen((t) => t.includes(value))),
  ].map(([name]) => name)
}

function git(args, input) {
  const done = spawnSync('git', args, { cwd: root, input, maxBuffer: MAX_OUTPUT })
  if (done.error) throw done.error
  if (done.status !== 0) throw new Error(`git ${args[0]}: ${done.stderr}`)
  return done.stdout
}

/** Every commit, folder and file reachable from a commit. */
function history(rev) {
  const ids = git(['rev-list', '--objects', '--no-object-names', rev, '--'])
  return git(['cat-file', '--batch'], ids)
}

/** The keys kept on this computer, so exact copies are caught whatever their shape. */
function ownSecrets() {
  const env = join(root, '.env')
  const key = process.env.AXION_SIGNING_KEY ?? join(homedir(), '.tauri', 'axion.key')
  return [
    ...(existsSync(env) ? envSecrets(readFileSync(env, 'utf8')) : []),
    ...(existsSync(key) ? [['your update signing key', readFileSync(key, 'utf8').trim()]] : []),
  ]
}

/** Commits git is about to push: "<ref> <commit> <remote ref> <remote commit>" lines. */
function pushed() {
  const lines = readFileSync(0, 'utf8').split('\n').filter(Boolean)
  return lines.map((line) => line.split(' ')[1]).filter((id) => !NO_COMMIT.test(id))
}

function main(args) {
  const targets = []
  for (let i = 0; i < args.length; i++) {
    if (args[i] === '--rev') targets.push([`history of ${args[++i]}`, history(args[i])])
    else targets.push([args[i], readFileSync(args[i])])
  }
  if (!args.length) for (const id of pushed()) targets.push([`history of ${id}`, history(id)])

  const secrets = ownSecrets()
  const found = targets.flatMap(([where, bytes]) => findKeys(bytes, secrets).map((name) => `${name} in ${where}`))
  for (const line of found) console.error(`Stopped: ${line}`)
  if (found.length) process.exit(1)
  for (const [where, bytes] of targets) console.log(`No keys in ${where} (${bytes.length} bytes, ${secrets.length} own keys compared)`)
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) main(process.argv.slice(2))
