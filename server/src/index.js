/* global WebSocket, WebSocketPair, WebSocketRequestResponsePair */
// Passes encrypted items between the computers that share a sync code.
//
// Every code has its own room, a Durable Object with its own SQLite database. The apps make the name of
// the room, its password and the encryption key from the code, so the server never sees the code, what
// the items are about or what they say. The protocol is described in README.md.
import { DurableObject } from 'cloudflare:workers'

const DAY = 86400000
const UNUSED_DAYS = 180
const MAX_COMPUTERS = 10
const MAX_ITEM = 256 * 1024
const MAX_PAGE = 512 * 1024
const MAX_ROOM = 50 * 1024 * 1024
const REPLACED = 4410

const isName = text => /^[0-9a-f]{32}$/.test(text)

export default {
  async fetch (request, env) {
    const { pathname, searchParams } = new URL(request.url)
    const [, room] = pathname.match(/^\/v1\/([0-9a-f]{32})$/) ?? []
    if (!room) return new Response('Breaksmith sync\n', { status: pathname === '/' ? 200 : 404 })
    if (searchParams.has('create')) {
      const address = request.headers.get('CF-Connecting-IP') ?? ''
      const { success } = await env.NEW_ROOMS.limit({ key: address })
      if (!success) return new Response('Too many new codes', { status: 429 })
    }
    return env.ROOMS.getByName(room).fetch(request)
  }
}

async function hash (text) {
  const bytes = new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(text)))
  return Array.from(bytes, byte => byte.toString(16).padStart(2, '0')).join('')
}

export class Room extends DurableObject {
  constructor (ctx, env) {
    super(ctx, env)
    this.sql = ctx.storage.sql
    // Answered without waking the room up.
    ctx.setWebSocketAutoResponse(new WebSocketRequestResponsePair('ping', 'pong'))
  }

  async fetch (request) {
    const { searchParams } = new URL(request.url)
    const password = await hash(request.headers.get('Authorization') ?? '')
    const device = searchParams.get('device')
    if (request.headers.get('Upgrade') !== 'websocket' || !isName(device)) {
      return new Response('Expected a WebSocket', { status: 426 })
    }

    // Rooms that do not exist must not leave anything behind.
    let room = this.read()
    if (!room) {
      if (!searchParams.has('create')) return new Response('Unknown code', { status: 404 })
      this.create(password)
      room = this.read()
    }
    if (room.password !== password) return new Response('Wrong password', { status: 403 })
    if (room.replaced) return new Response('The code was replaced', { status: 410 })
    return this.connect(room, device)
  }

  read () {
    const isThere = this.sql.exec("SELECT 1 FROM sqlite_master WHERE name = 'room'").toArray().length > 0
    return isThere ? this.sql.exec('SELECT password, epoch, replaced, used FROM room').toArray()[0] : undefined
  }

  create (password) {
    this.ctx.storage.transactionSync(() => {
      this.sql.exec(`
        CREATE TABLE room (password TEXT NOT NULL, epoch TEXT NOT NULL, replaced INTEGER NOT NULL, used INTEGER NOT NULL);
        CREATE TABLE items (seq INTEGER PRIMARY KEY, key TEXT NOT NULL UNIQUE, data TEXT NOT NULL);
      `)
      this.sql.exec('INSERT INTO room VALUES (?, ?, 0, 0)', password, crypto.randomUUID())
    })
  }

  /** Forgets everything except that this code must no longer be used. */
  replace () {
    this.sql.exec('DELETE FROM items')
    this.sql.exec('UPDATE room SET replaced = 1')
    this.ctx.getWebSockets().forEach(socket => socket.close(REPLACED, 'The code was replaced'))
  }

  connect (room, device) {
    // A computer that lost its connection may be back before the server noticed.
    this.ctx.getWebSockets(device).forEach(socket => socket.close(4409, 'Connected again'))
    const others = this.others(device)
    if (others.length >= MAX_COMPUTERS) return new Response('Too many computers', { status: 429 })
    if (Date.now() - room.used > DAY) {
      this.sql.exec('UPDATE room SET used = ?', Date.now())
      this.ctx.storage.setAlarm(Date.now() + UNUSED_DAYS * DAY)
    }

    const [client, server] = Object.values(new WebSocketPair())
    this.ctx.acceptWebSocket(server, [device])
    server.serializeAttachment(device)
    const devices = others.map(socket => socket.deserializeAttachment())
    this.send(server, { type: 'hello', epoch: room.epoch, devices })
    others.forEach(socket => this.send(socket, { type: 'joined', device }))
    return new Response(null, { status: 101, webSocket: client })
  }

  others (device) {
    return this.ctx.getWebSockets().filter(socket =>
      socket.readyState === WebSocket.OPEN && socket.deserializeAttachment() !== device)
  }

  send (socket, message) {
    try {
      socket.send(typeof message === 'string' ? message : JSON.stringify(message))
    } catch {
      // It just closed. The computer asks for what it missed when it is back.
    }
  }

  webSocketMessage (socket, text) {
    let message
    try {
      message = JSON.parse(text)
    } catch {
      return socket.close(1003, 'Expected JSON')
    }
    const device = socket.deserializeAttachment()
    switch (message?.type) {
      case 'pull': return this.pull(socket, Number(message.since) || 0)
      case 'put': return this.put(socket, device, message)
      case 'tell': return this.tell(device, message.data)
      case 'replace': return this.replace()
    }
  }

  webSocketClose (socket, code, reason) {
    this.leave(socket)
  }

  webSocketError (socket) {
    this.leave(socket)
  }

  leave (socket) {
    const device = socket.deserializeAttachment()
    const isBack = this.ctx.getWebSockets(device).some(other =>
      other !== socket && other.readyState === WebSocket.OPEN)
    if (!isBack) this.others(device).forEach(other => this.send(other, { type: 'left', device }))
  }

  /** Everything that changed since the client last asked, oldest first. */
  pull (socket, since) {
    const items = []
    let size = 0
    let more = false
    for (const item of this.sql.exec('SELECT seq, key, data FROM items WHERE seq > ? ORDER BY seq LIMIT 501', since)) {
      if (items.length === 500 || (items.length && size + item.data.length > MAX_PAGE)) {
        more = true
        break
      }
      size += item.data.length
      items.push(item)
    }
    this.send(socket, { type: 'items', items, more, time: Date.now() })
  }

  /** Changes an item only if the client knew its latest version, so no change gets lost. */
  put (socket, device, { id, key, base, data }) {
    const isValid = isName(key) && typeof data === 'string' && data.length <= MAX_ITEM
    if (!isValid || this.sql.databaseSize > MAX_ROOM) return this.send(socket, { type: 'refused', id })
    const current = this.sql.exec('SELECT seq, key, data FROM items WHERE key = ?', key).toArray()[0]
    if ((current?.seq ?? 0) !== base) return this.send(socket, { type: 'conflict', id, item: current ?? null })
    const seq = this.sql.exec('SELECT coalesce(max(seq), 0) + 1 AS seq FROM items').one().seq
    this.sql.exec('INSERT OR REPLACE INTO items (seq, key, data) VALUES (?, ?, ?)', seq, key, data)
    this.send(socket, { type: 'done', id, seq })
    const news = JSON.stringify({ type: 'items', items: [{ seq, key, data }], more: false })
    this.others(device).forEach(other => this.send(other, news))
  }

  /** Something that only matters right now, such as whether somebody uses that computer. */
  tell (device, data) {
    if (typeof data !== 'string' || data.length > 4096) return
    const news = JSON.stringify({ type: 'told', device, data })
    this.others(device).forEach(other => this.send(other, news))
  }

  async alarm () {
    if (this.ctx.getWebSockets().length) {
      this.ctx.storage.setAlarm(Date.now() + UNUSED_DAYS * DAY)
    } else {
      await this.ctx.storage.deleteAll()
    }
  }
}
