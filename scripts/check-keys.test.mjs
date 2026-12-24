// node --test scripts/
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { envSecrets, findKeys } from './check-keys.mjs'

// Built from parts, so this file does not trip the check itself.
const token = ['M' + 'a'.repeat(25), 'b'.repeat(6), 'c'.repeat(38)].join('.')

test('finds a bot token in text and in a Windows binary', () => {
  assert.deepEqual(findKeys(Buffer.from(`let t = "${token}"`)), ['Discord bot token'])
  assert.deepEqual(findKeys(Buffer.from(token, 'utf16le')), ['Discord bot token'])
  assert.deepEqual(findKeys(Buffer.concat([Buffer.from([1]), Buffer.from(token, 'utf16le')])), ['Discord bot token'])
})

test('finds an exact copy of an own secret and does not reveal it', () => {
  const secrets = envSecrets('CLIENT_ID=123456789012\nCLIENT_SECRET="hunter2hunter2"\r\nBOT_TOKEN=\n')
  assert.deepEqual(secrets, [['CLIENT_SECRET from .env', 'hunter2hunter2']])
  assert.deepEqual(findKeys(Buffer.from('x hunter2hunter2 y'), secrets), ['CLIENT_SECRET from .env'])
})

test('finds signing and private keys', () => {
  assert.deepEqual(findKeys(Buffer.from(Buffer.from('untrusted comment: rsign encrypted secret key').toString('base64'))), ['update signing key'])
  assert.deepEqual(findKeys(Buffer.from(['-----BEGIN', 'PRIVATE KEY-----'].join(' ') + '\n' + 'A'.repeat(64))), ['private key'])
})

test('lets public keys, signatures and ordinary text through', () => {
  const signature = Buffer.from('untrusted comment: signature from tauri secret key').toString('base64')
  assert.deepEqual(findKeys(Buffer.from(`${signature} version 0.4.0 a.b.c`)), [])
  assert.deepEqual(findKeys(Buffer.alloc(0)), [])
})
