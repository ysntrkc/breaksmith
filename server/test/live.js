// Makes a room on a running server, stores an item, and ends the room again.
import { randomBytes } from 'node:crypto'
import WebSocket from 'ws'

const name = () => randomBytes(16).toString('hex')
const socket = new WebSocket(`${process.argv[2]}/v1/${name()}?device=${name()}&create=1`, {
  headers: { Authorization: name() }
})
const timer = setTimeout(() => fail('no answer'), 20000)

function fail (reason) {
  console.error(reason)
  process.exit(1)
}

socket.on('unexpected-response', (_, response) => fail(`answered with ${response.statusCode}`))
socket.on('error', error => fail(error.message))
socket.on('message', data => {
  const message = JSON.parse(data)
  console.log(message.type)
  if (message.type === 'hello') {
    socket.send(JSON.stringify({ type: 'put', id: 1, key: name(), base: 0, data: 'test' }))
  } else if (message.type === 'done') {
    socket.send(JSON.stringify({ type: 'replace' }))
  } else {
    fail(data.toString())
  }
})
socket.on('close', code => {
  clearTimeout(timer)
  if (code !== 4410) fail(`closed with ${code}`)
  console.log('works')
})
