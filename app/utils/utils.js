import { DateTime } from 'luxon'

function formatTimeRemaining (milliseconds, locale, i18next, humanizeDuration) {
  if (locale === 'pt-BR') {
    locale = 'pt'
  }
  return i18next.t('utils.remaining', {
    count: humanizeDuration(milliseconds,
      { round: true, delimiter: ' ', language: locale.replace('-', '_'), fallbacks: ['en'] })
  })
}

function formatDuration (milliseconds, locale, humanizeDuration) {
  if (locale === 'pt-BR') {
    locale = 'pt'
  }
  return humanizeDuration(milliseconds,
    { round: true, delimiter: ' ', language: locale.replace('-', '_'), fallbacks: ['en'], units: ['h', 'm', 's'] })
}

function formatElapsedDuration (milliseconds, locale, i18next, humanizeDuration) {
  if (locale === 'pt-BR') {
    locale = 'pt'
  }
  return i18next.t('utils.elapsed', {
    count: humanizeDuration(milliseconds,
      { round: true, delimiter: ' ', language: locale.replace('-', '_'), fallbacks: ['en'] })
  })
}

// does not consider `postponesLimit`
function canPostpone (postpone, passedPercent, postponePercent) {
  return postpone && passedPercent <= postponePercent
}

// does not consider `postponesLimit`
function canSkip (strictMode, postpone, passedPercent, postponePercent) {
  return !((postpone && passedPercent <= postponePercent) || strictMode)
}

function formatKeyboardShortcut (keyboardShortcut) {
  return keyboardShortcut.replace('Or', '/').replace('+', ' + ')
}

function formatCurrentTime (format, dateTime = DateTime.local()) {
  return dateTime.toFormat(format, { locale: dateTime.locale })
}

export {
  formatTimeRemaining,
  formatDuration,
  formatElapsedDuration,
  canPostpone,
  canSkip,
  formatKeyboardShortcut,
  formatCurrentTime
}
