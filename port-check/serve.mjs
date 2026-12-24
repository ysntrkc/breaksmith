// Offers what is in new/ as version 2.0.1.
import { createServer } from 'node:http'
import { readFileSync, readdirSync } from 'node:fs'
const file = readdirSync('new').find(name => name.endsWith('.sig'))
const update = { signature: readFileSync(`new/${file}`, 'utf8'), url: 'http://127.0.0.1:8123/update' }
const platforms = { 'windows-x86_64': update, 'darwin-aarch64': update }
createServer((request, response) => {
  console.log(request.url)
  response.end(request.url === '/update'
    ? readFileSync(`new/${file.replace('.sig', '')}`)
    : JSON.stringify({ version: '2.0.1', platforms }))
}).listen(8123)
