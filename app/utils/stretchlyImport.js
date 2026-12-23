import { cpSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'

function findStretchlyConfig ({ appData, localAppData }) {
  const candidates = [join(appData, 'Stretchly', 'config.json')]
  if (localAppData) {
    candidates.push(join(localAppData, 'Packages', '33881JanHovancik.stretchly_24fg4m0zq65je',
      'LocalCache', 'Roaming', 'Stretchly', 'config.json'))
  }
  return candidates.find(path => existsSync(path)) ?? null
}

// Both apps can stay installed, so Breaksmith must not inherit autostart from Stretchly.
// `__internal__` is kept: it tells electron-store which preference migrations are still needed.
function convertSettings (stretchlySettings) {
  const { disableAppUpdateFeatures, hideSyncPreferences, ...settings } = stretchlySettings
  return { ...settings, isFirstRun: false, openAtLogin: false, _migratedOpenAtLogin: true }
}

function importStretchlyConfig (configPath, userData) {
  const settings = convertSettings(JSON.parse(readFileSync(configPath, 'utf8')))
  mkdirSync(userData, { recursive: true })
  for (const folder of ['images', 'audio']) {
    const source = join(dirname(configPath), folder)
    if (existsSync(source)) cpSync(source, join(userData, folder), { recursive: true })
  }
  writeFileSync(join(userData, 'config.json'), JSON.stringify(settings, null, '\t'))
}

export { findStretchlyConfig, convertSettings, importStretchlyConfig }
