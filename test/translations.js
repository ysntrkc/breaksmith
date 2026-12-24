import { existsSync, readFileSync, readdirSync } from 'node:fs'
import { join } from 'path'
import { expect } from 'vitest'

const jsonDirectory = join(__dirname, '../app/locales')

function getJsonFiles (dir) {
  return readdirSync(dir).filter(file => file.endsWith('.json'))
}

const sounds = ['harp', 'koto', 'bell', 'cloud', 'temple', 'calm', 'sparkle', 'sonar', 'doorbell', 'flute']

describe('Translations files', () => {
  const jsonFiles = getJsonFiles(jsonDirectory)

  jsonFiles.forEach(file => {
    it(`${file} is valid`, () => {
      const filePath = join(jsonDirectory, file)
      const data = readFileSync(filePath, 'utf8')

      expect(() => {
        JSON.parse(data)
      }).not.toThrow()
    })
  })

  const translation = language => JSON.parse(readFileSync(join(jsonDirectory, `${language}.json`), 'utf8'))
  const preferencesHtml = readFileSync(join(__dirname, '../app/preferences.html'), 'utf8')

  it('every sound in Preferences has a file', () => {
    const values = [...preferencesHtml.matchAll(/name="longBreakEndSound"/g)].length
    const files = [...preferencesHtml.matchAll(/value="([^"]+)" name="longBreakEndSound"/g)].map(([, sound]) => sound)
    expect(files).toHaveLength(values)
    files.forEach(sound => expect(existsSync(join(__dirname, `../app/audio/${sound}.wav`)), sound).toBe(true))
  })

  const languages = preferencesHtml.match(/<select name="language"[^]*?<\/select>/)[0]
    .matchAll(/<option value="([^"]+)"/g)

  for (const [, language] of languages) {
    it(`${language} has the texts added by Breaksmith`, () => {
      const { preferences, advancedPreferences, welcome, presence } = translation(language)
      const { allMonitors, secondaryMonitor, monitorUnplugged } = preferences.settings
      const { license, basedOn, supportOriginal, uiDesignBy } = preferences.about
      const texts = [
        allMonitors, secondaryMonitor, monitorUnplugged, license, basedOn, supportOriginal, uiDesignBy,
        advancedPreferences.primary, advancedPreferences.cursor, welcome.importStretchly, welcome.importFailed,
        presence.question, presence.howToAnswer, presence.counted, presence.restarted, presence.wasAtDesk,
        presence.askFirst, ...sounds.map(sound => preferences.theme[sound])
      ]
      texts.forEach(text => expect(text).toBeTruthy())

      const plurals = new Intl.PluralRules(language)
      for (let count = 2; count <= 31; count++) {
        expect(preferences.schedule[`breaksApart_${plurals.select(count)}`]).toBeTruthy()
      }
    })
  }
})
