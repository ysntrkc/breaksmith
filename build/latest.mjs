// Writes the file that installed apps read to find out about a new version.
import { readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const [folder, tag] = process.argv.slice(2)
const { version } = JSON.parse(readFileSync(join(import.meta.dirname, '../package.json'), 'utf8'))
if (tag !== `v${version}`) throw new Error(`The tag is ${tag}, but package.json says ${version}`)
const { plugins } = JSON.parse(readFileSync(join(import.meta.dirname, '../src-tauri/tauri.conf.json'), 'utf8'))
if (!plugins.updater.pubkey) throw new Error('Without pubkey in tauri.conf.json, this version could never be updated')

const endings = {
  'windows-x86_64': '.exe.sig',
  'darwin-aarch64': 'arm64.app.tar.gz.sig',
  'darwin-x86_64': 'x64.app.tar.gz.sig',
  'linux-x86_64-deb': '.deb.sig',
  'linux-x86_64-rpm': '.rpm.sig'
}
const platforms = Object.fromEntries(Object.entries(endings).map(([platform, ending]) => {
  const signature = readdirSync(folder).find(file => file.endsWith(ending))
  if (!signature) throw new Error(`No signed update for ${platform}`)
  return [platform, {
    signature: readFileSync(join(folder, signature), 'utf8'),
    url: `https://github.com/ysntrkc/breaksmith/releases/download/${tag}/${signature.replace('.sig', '')}`
  }]
}))
writeFileSync(join(folder, 'latest.json'),
  JSON.stringify({ version, pub_date: new Date().toISOString(), platforms }, null, 2))
