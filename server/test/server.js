import assert from 'node:assert/strict'
import { randomBytes } from 'node:crypto'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { after, before, test } from 'node:test'
import WebSocket from 'ws'
import { unstable_dev as startServer } from 'wrangler'

const name = () => randomBytes(16).toString('hex')
let server

before(async () => {
  server = await startServer('src/index.js', {
    config: 'wrangler.jsonc',
    persistTo: mkdtempSync(join(tmpdir(), 'breaksmith-sync-')),
    logLevel: 'error',
    experimental: { disableExperimentalWarning: true, testMode: false }
  })
})
after(() => server.stop())

const address = room => `http://${server.address}:${server.port}/v1/${room}`

// Every computer has another address, or all tests together would make too many codes.
let computers = 0
function connect (room, { password = 'secret', device = name(), create = false, ip = `10.0.0.${++computers}` } = {}) {
  const url = `${address(room).replace('http', 'ws')}?device=${device}${create ? '&create=1' : ''}`
  const socket = new WebSocket(url, { headers: { Authorization: password, 'CF-Connecting-IP': ip } })
  const messages = []
  const waiting = []
  socket.on('message', data => {
    const message = data.toString() === 'pong' ? 'pong' : JSON.parse(data)
    waiting.length ? waiting.shift()(message) : messages.push(message)
  })
  const next = () => messages.length
    ? Promise.resolve(messages.shift())
    : new Promise((resolve, reject) => {
      waiting.push(resolve)
      setTimeout(() => reject(new Error('no message came')), 5000).unref()
    })
  const closed = new Promise(resolve => socket.on('close', resolve))
  const send = message => socket.send(typeof message === 'string' ? message : JSON.stringify(message))
  const ask = message => {
    send(message)
    return next()
  }
  return new Promise((resolve, reject) => {
    socket.on('error', reject)
    socket.on('unexpected-response', (_, response) => reject(response.statusCode))
    socket.on('open', () => resolve({ device, next, ask, send, closed, messages, close: () => socket.close() }))
  })
}

const status = promise => promise.then(() => 101, error => error)

test('knows only rooms that were made, and their password', async () => {
  const room = name()
  assert.equal(await status(connect(room)), 404)
  const first = await connect(room, { create: true })
  assert.equal((await first.next()).type, 'hello')
  assert.equal(await status(connect(room, { password: 'guess' })), 403)
  assert.equal(await status(connect(room)), 101)
  assert.equal((await fetch(address(room))).status, 426)
  assert.equal((await fetch(address('short'))).status, 404)
})

test('passes changes on and keeps them for later', async () => {
  const room = name()
  const [a, b] = [await connect(room, { create: true }), await connect(room)]
  const { epoch } = await a.next()
  assert.deepEqual(await b.next(), { type: 'hello', epoch, devices: [a.device] })
  assert.deepEqual(await a.next(), { type: 'joined', device: b.device })

  const [one, two] = [name(), name()]
  assert.deepEqual(await a.ask({ type: 'put', id: 1, key: one, base: 0, data: 'x' }), { type: 'done', id: 1, seq: 1 })
  assert.deepEqual(await b.next(), { type: 'items', items: [{ seq: 1, key: one, data: 'x' }], more: false })
  await a.ask({ type: 'put', id: 2, key: two, base: 0, data: 'y' })
  assert.deepEqual(await a.ask({ type: 'put', id: 3, key: one, base: 1, data: 'z' }), { type: 'done', id: 3, seq: 3 })

  const c = await connect(room)
  await c.next()
  const { time, ...all } = await c.ask({ type: 'pull', since: 0 })
  assert.ok(Math.abs(time - Date.now()) < 5000)
  assert.deepEqual(all, {
    type: 'items', items: [{ seq: 2, key: two, data: 'y' }, { seq: 3, key: one, data: 'z' }], more: false
  })
  assert.deepEqual((await c.ask({ type: 'pull', since: 2 })).items.map(({ data }) => data), ['z'])
})

test('does not let a change replace one the computer has not seen', async () => {
  const room = name()
  const key = name()
  const [a, b] = [await connect(room, { create: true }), await connect(room)]
  await Promise.all([a.next(), b.next()])
  await a.next()
  await a.ask({ type: 'put', id: 1, key, base: 0, data: 'a' })
  await b.next()
  assert.deepEqual(await b.ask({ type: 'put', id: 1, key, base: 0, data: 'b' }),
    { type: 'conflict', id: 1, item: { seq: 1, key, data: 'a' } })
  assert.equal((await b.ask({ type: 'put', id: 2, key, base: 1, data: 'b' })).type, 'done')
  assert.deepEqual(await b.ask({ type: 'put', id: 3, key: name(), base: 7, data: 'b' }),
    { type: 'conflict', id: 3, item: null })
  assert.equal((await b.ask({ type: 'put', id: 4, key: 'volume', base: 0, data: 'b' })).type, 'refused')
  assert.equal((await b.ask({ type: 'put', id: 5, key, base: 2, data: 'b'.repeat(300000) })).type, 'refused')
})

test('gives a long history in parts', async () => {
  const a = await connect(name(), { create: true })
  await a.next()
  for (let id = 0; id < 510; id++) a.send({ type: 'put', id, key: name(), base: 0, data: 'x' })
  for (let id = 0; id < 510; id++) assert.equal((await a.next()).seq, id + 1)
  const first = await a.ask({ type: 'pull', since: 0 })
  assert.deepEqual([first.items.length, first.more], [500, true])
  const rest = await a.ask({ type: 'pull', since: first.items.at(-1).seq })
  assert.deepEqual([rest.items.length, rest.more], [10, false])
})

test('tells who is there and what they say', async () => {
  const room = name()
  const [a, b] = [await connect(room, { create: true }), await connect(room)]
  await Promise.all([a.next(), b.next()])
  await a.next()
  a.send({ type: 'tell', data: 'here' })
  assert.deepEqual(await b.next(), { type: 'told', device: a.device, data: 'here' })
  assert.equal(await a.ask('ping'), 'pong')
  b.close()
  assert.deepEqual(await a.next(), { type: 'left', device: b.device })
})

test('replaces a lost connection of the same computer without saying it left', async () => {
  const room = name()
  const [a, b] = [await connect(room, { create: true }), await connect(room)]
  await a.next()
  await a.next()
  const again = await connect(room, { device: b.device })
  assert.equal(await b.closed, 4409)
  assert.deepEqual((await again.next()).devices, [a.device])
  assert.equal((await a.next()).type, 'joined')
  await new Promise(resolve => setTimeout(resolve, 300))
  assert.deepEqual(a.messages, [])
})

test('forgets everything when the code is replaced', async () => {
  const room = name()
  const a = await connect(room, { create: true })
  await a.next()
  await a.ask({ type: 'put', id: 1, key: name(), base: 0, data: 'x' })
  a.send({ type: 'replace' })
  assert.equal(await a.closed, 4410)
  assert.equal(await status(connect(room)), 410)
  assert.equal(await status(connect(room, { create: true })), 410)
})

test('limits new codes and computers', async () => {
  const ip = '10.1.1.1'
  const results = []
  for (let count = 0; count < 7; count++) results.push(await status(connect(name(), { create: true, ip })))
  assert.ok(results.includes(429), String(results))

  const room = name()
  for (let count = 0; count < 11; count++) assert.equal(await status(connect(room, { create: count === 0 })), count < 10 ? 101 : 429)
})
