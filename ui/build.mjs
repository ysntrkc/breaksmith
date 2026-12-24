// Puts the pages into dist/ and makes the texts that the Rust side needs.
import { build } from 'esbuild'
import { cpSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { basename, join } from 'node:path'
import i18next from 'i18next'
import humanizeDuration from 'humanize-duration'

const root = join(import.meta.dirname, '..')
const app = join(root, 'app')
const dist = join(root, 'dist')
const generated = join(root, 'src-tauri/generated')

rmSync(dist, { recursive: true, force: true })
mkdirSync(generated, { recursive: true })

// The Asian fonts are bigger than the rest of the app together, and every system has its own.
const isShipped = source => !/^NotoSansCJK|\.ico$|^trayMac[^@]*\.png$/.test(basename(source))
cpSync(app, dist, { recursive: true, filter: isShipped })

await build({
  entryPoints: [join(root, 'ui/bridge.js')],
  outfile: join(generated, 'bridge.js'),
  bundle: true,
  minify: true,
  format: 'iife'
})

const languages = readdirSync(join(app, 'locales')).map(file => basename(file, '.json'))
const readTexts = language => JSON.parse(readFileSync(join(app, 'locales', `${language}.json`), 'utf8'))
const durationOptions = language => ({
  round: true,
  delimiter: ' ',
  language: (language === 'pt-BR' ? 'pt' : language).replace('-', '_'),
  fallbacks: ['en'],
  units: ['d', 'h', 'm']
})

const units = { d: [31, 86400000], h: [24, 3600000], m: [60, 60000] }
const words = language => Object.fromEntries(Object.entries(units).map(([unit, [length, milliseconds]]) => [unit,
  Array.from({ length }, (_, count) =>
    humanizeDuration(count * milliseconds, { ...durationOptions(language), units: [unit] }))
]))
// From 100 on the endings repeat in every language.
const plurals = language => {
  const rules = new Intl.PluralRules(language)
  return Array.from({ length: 200 }, (_, count) => rules.select(count))
}
writeFileSync(join(generated, 'languages.json'), JSON.stringify(Object.fromEntries(
  languages.map(language => [language, { ...words(language), plurals: plurals(language) }]))))

// What i18next answers, to test the Rust side against.
const answers = {}
for (const language of languages) {
  const i18n = i18next.createInstance()
  await i18n.init({
    lng: language,
    fallbackLng: 'en',
    resources: { en: { translation: readTexts('en') }, [language]: { translation: readTexts(language) } }
  })
  const counts = [0, 1, 2, 3, 4, 5, 6, 10, 11, 12, 20, 21, 22, 25, 30, 31, 90, 100, 101, 1000]
  const plural = ['utils.seconds', 'utils.minutes', 'utils.hours', 'statusMessages.afterMiniBreak']
  const times = [0, 29999, 30000, 60000, 300000, 3570000, 3600000, 5700000, 86400000, 183900000, 2147483647]
  answers[language] = [
    ...plural.flatMap(key => counts.map(count => [key, count, i18n.t(key, { count })])),
    ...['main.miniBreakIn', 'main.longBreakIn'].flatMap(key =>
      counts.map(seconds => [key, seconds, i18n.t(key, { seconds })])),
    ...times.map(time => ['utils.inAbout', time,
      i18n.t('utils.inAbout', { count: humanizeDuration(time, durationOptions(language)) })])
  ]
}
writeFileSync(join(generated, 'texts.json'), JSON.stringify(answers))
