// The pages talk to the app only through the functions here. The app puts `window.__APP__`, with the
// platform, the preferences and the texts, in front of this script, so pages have them right away.
import i18next from 'i18next'
import humanizeDuration from 'humanize-duration'
import * as utils from '../app/utils/utils.js'
import sanitizeIdea from '../app/utils/sanitizeIdea.js'

const { platform, version, system, portable } = window.__APP__
let settings = window.__APP__.settings

const invoke = window.__TAURI_INTERNALS__.invoke
const listen = (event, handler) => window.__TAURI__.event.listen(event, ({ payload }) => handler(payload))
const question = name => value => invoke('page_question', { question: name, value: value ?? null })
const act = action => value => invoke('page_action', { action, value: value ?? null })

function useTexts ({ language, texts, english }) {
  i18next.init({
    lng: language,
    fallbackLng: 'en',
    initAsync: false,
    resources: { en: { translation: english }, [language]: { translation: texts } }
  })
}
useTexts(window.__APP__)
delete window.__APP__

const i18n = { t: async (key, options) => i18next.t(key, options) }

listen('settings', changed => { settings = changed })

window.i18next = { ...i18n, dir: async () => i18next.dir() }

window.electronApi = {
  openExternal: url => invoke('open_link', { url }),
  openPath: path => invoke('open_file', { path }),
  resolveLocalImage: question('local-image')
}

window.runtime = {
  platform: () => platform,
  system: () => system,
  windowsPortable: () => portable
}

window.settings = {
  get: async key => settings[key],
  currentSettings: async () => settings,
  saveSetting: async (key, value) => {
    settings = { ...settings, [key]: value }
    await invoke('save_setting', { key, value })
  },
  onRenderSettings: callback => listen('render-settings', changed => {
    settings = changed
    callback(changed)
  })
}

window.breaks = {
  getBreakData: question('break'),
  finishBreak: (manualAwaiting, source) => act('finish-break')({ manualAwaiting: !!manualAwaiting, source }),
  postponeBreak: source => act('postpone-break')({ source }),
  onPostponeRequest: callback => listen('request-postpone-break', callback),
  onSkipRequest: callback => listen('request-skip-break', callback),
  onFinishRequest: callback => listen('request-finish-break', callback),
  onEnterManualAwait: callback => listen('enter-manual-await', callback),
  setClickable: act('clickable'),
  signalLoaded: act('loaded'),
  sanitizeIdea
}

window.stretchly = {
  onTranslate: callback => listen('translate', texts => {
    useTexts(texts)
    callback()
  }),
  onShowSection: callback => listen('show-section', callback),
  onDisplaysChanged: callback => listen('displays-changed', callback),
  getVersion: async () => version,
  getDisplays: question('displays'),
  getStatistics: question('statistics'),
  onStatisticsChanged: callback => listen('statistics-changed', callback),
  playSound: act('play-sound'),
  closeWindow: act('close-window'),
  wasAtDesk: act('was-at-desk'),
  getLatestVersion: question('latest-version'),
  installUpdate: act('install-update'),
  openPreferences: act('open-preferences'),
  restoreDefaults: act('restore-defaults'),
  canImportStretchly: question('can-import'),
  importStretchly: question('import'),
  showDebug: question('debug')
}

window.sync = {
  get: question('sync'),
  onChanged: callback => listen('sync-changed', callback),
  start: () => act('start-sync')(),
  join: act('join-sync'),
  stop: () => act('stop-sync')(),
  replaceCode: () => act('replace-sync-code')()
}

window.utils = {
  formatKeyboardShortcut: utils.formatKeyboardShortcut,
  formatCurrentTime: utils.formatCurrentTime,
  formatTimeRemaining: async (time, locale) => utils.formatTimeRemaining(time, locale, i18n, humanizeDuration),
  formatElapsedDuration: async (time, locale) => utils.formatElapsedDuration(time, locale, i18n, humanizeDuration),
  formatDuration: (time, locale) => utils.formatDuration(time, locale, humanizeDuration),
  canPostpone: utils.canPostpone,
  canSkip: utils.canSkip
}

const write = level => message => invoke('write_log', { level, message: String(message) })
window.__electronLog = { info: write('info'), warn: write('warn'), error: write('error') }

// Web views do not all show the browser's own dialog.
window.alert = message => invoke('show_message', { message: String(message) })

const isBreak = /\/(mini|long)Break\.html$/.test(window.location.pathname)
window.addEventListener('contextmenu', event => event.preventDefault())
window.addEventListener('load', () => {
  // Break windows tell themselves when they have everything they show.
  if (!isBreak) setTimeout(act('loaded'), 50)
})
