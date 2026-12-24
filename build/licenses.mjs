// Collects the licenses of the libraries that are in the app.
import { execFileSync } from 'node:child_process'
import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'

const root = join(import.meta.dirname, '..')
const { packages, resolve } = JSON.parse(execFileSync('cargo',
  ['metadata', '--format-version', '1', '--locked', '--manifest-path', join(root, 'src-tauri/Cargo.toml')],
  { encoding: 'utf8', maxBuffer: 1 << 28 }))

// Follow only what ends up in the app, not what builds it.
const nodes = new Map(resolve.nodes.map(node => [node.id, node]))
const used = new Set()
const follow = id => {
  if (used.has(id)) return
  used.add(id)
  nodes.get(id).deps
    .filter(({ dep_kinds: kinds }) => kinds.some(({ kind }) => kind === null))
    .forEach(({ pkg }) => follow(pkg))
}
follow(resolve.root)
used.delete(resolve.root)

const libraries = packages.filter(({ id }) => used.has(id)).map(library => ({
  ...library, folder: dirname(library.manifest_path)
}))
for (const name of ['dompurify', 'humanize-duration', 'i18next', 'luxon']) {
  const folder = join(root, 'node_modules', name)
  const { version, license } = JSON.parse(readFileSync(join(folder, 'package.json'), 'utf8'))
  libraries.push({ name, version, license, folder })
}

const byText = new Map()
for (const { name, version, license, folder } of libraries.sort((a, b) => a.name < b.name ? -1 : 1)) {
  const files = existsSync(folder)
    ? readdirSync(folder, { withFileTypes: true })
      .filter(file => file.isFile() && /^(licen[sc]e|copying|copyright|notice|unlicense)/i.test(file.name))
    : []
  const texts = files.map(file => readFileSync(join(folder, file.name), 'utf8').replace(/\s+$/gm, '').trim())
  for (const text of texts.length ? texts : ['The package has no license file of its own.']) {
    byText.set(text, [...(byText.get(text) ?? []), `${name} ${version} (${license})`])
  }
}
writeFileSync(join(root, 'src-tauri/generated/LICENSES.txt'), [...byText]
  .map(([text, names]) => `${names.join('\n')}\n\n${text}\n`).join(`\n${'='.repeat(80)}\n\n`))
