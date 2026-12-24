import {
  formatTimeRemaining, formatElapsedDuration, canSkip, canPostpone, formatKeyboardShortcut, formatCurrentTime
} from '../app/utils/utils'
import { beforeAll, afterAll, vi } from 'vitest'
import 'chai/register-should'
import i18next from 'i18next'
import humanizeDuration from 'humanize-duration'
import { DateTime, Settings } from 'luxon'
import english from '../app/locales/en.json'

describe('Times formatters', function () {
  beforeAll(async () => {
    await i18next.init({ lng: 'en', resources: { en: { translation: english } } })
  })

  it('formats "remaining" milliseconds into correct format', function () {
    formatTimeRemaining(-800, 'en', i18next, humanizeDuration).should.equal('1 second remaining')
    formatTimeRemaining(800, 'en', i18next, humanizeDuration).should.equal('1 second remaining')
    formatTimeRemaining(1000, 'en', i18next, humanizeDuration).should.equal('1 second remaining')
    formatTimeRemaining(1001, 'en', i18next, humanizeDuration).should.equal('1 second remaining')
    formatTimeRemaining(2000, 'en', i18next, humanizeDuration).should.equal('2 seconds remaining')
    formatTimeRemaining(59001, 'en', i18next, humanizeDuration).should.equal('59 seconds remaining')
    formatTimeRemaining(60001, 'en', i18next, humanizeDuration).should.equal('1 minute remaining')
    formatTimeRemaining(118001, 'en', i18next, humanizeDuration).should.equal('1 minute 58 seconds remaining')
    formatTimeRemaining(119001, 'en', i18next, humanizeDuration).should.equal('1 minute 59 seconds remaining')
    formatTimeRemaining(120000, 'en', i18next, humanizeDuration).should.equal('2 minutes remaining')
    formatTimeRemaining(120001, 'en', i18next, humanizeDuration).should.equal('2 minutes remaining')
    formatTimeRemaining(3480001, 'en', i18next, humanizeDuration).should.equal('58 minutes remaining')
    formatTimeRemaining(3540001, 'en', i18next, humanizeDuration).should.equal('59 minutes remaining')
    formatTimeRemaining(3600000, 'en', i18next, humanizeDuration).should.equal('1 hour remaining')
    formatTimeRemaining(3600001, 'en', i18next, humanizeDuration).should.equal('1 hour remaining')
    formatTimeRemaining(7080001, 'en', i18next, humanizeDuration).should.equal('1 hour 58 minutes remaining')
    formatTimeRemaining(7180001, 'en', i18next, humanizeDuration).should.equal('1 hour 59 minutes 40 seconds remaining')
  })

  it('formats elapsed milliseconds into correct format', function () {
    formatElapsedDuration(-800, 'en', i18next, humanizeDuration).should.equal('1 second elapsed')
    formatElapsedDuration(800, 'en', i18next, humanizeDuration).should.equal('1 second elapsed')
    formatElapsedDuration(1000, 'en', i18next, humanizeDuration).should.equal('1 second elapsed')
    formatElapsedDuration(1001, 'en', i18next, humanizeDuration).should.equal('1 second elapsed')
    formatElapsedDuration(2000, 'en', i18next, humanizeDuration).should.equal('2 seconds elapsed')
    formatElapsedDuration(59001, 'en', i18next, humanizeDuration).should.equal('59 seconds elapsed')
    formatElapsedDuration(60001, 'en', i18next, humanizeDuration).should.equal('1 minute elapsed')
    formatElapsedDuration(118001, 'en', i18next, humanizeDuration).should.equal('1 minute 58 seconds elapsed')
    formatElapsedDuration(119001, 'en', i18next, humanizeDuration).should.equal('1 minute 59 seconds elapsed')
    formatElapsedDuration(120000, 'en', i18next, humanizeDuration).should.equal('2 minutes elapsed')
    formatElapsedDuration(120001, 'en', i18next, humanizeDuration).should.equal('2 minutes elapsed')
    formatElapsedDuration(3600000, 'en', i18next, humanizeDuration).should.equal('1 hour elapsed')
    formatElapsedDuration(3600001, 'en', i18next, humanizeDuration).should.equal('1 hour elapsed')
    formatElapsedDuration(7080001, 'en', i18next, humanizeDuration).should.equal('1 hour 58 minutes elapsed')
    formatElapsedDuration(7180001, 'en', i18next, humanizeDuration).should.equal('1 hour 59 minutes 40 seconds elapsed')
  })
})

describe('Others', () => {
  // stubbing date
  beforeAll(() => {
    vi.setSystemTime(1537347700000)
  })

  afterAll(() => {
    vi.useRealTimers()
  })

  describe('canSkip', () => {
    // strictMode, postpone, passedPercent, postponePercent
    it('is false when in strict mode I', () => {
      canSkip(true, true, 20, 30).should.equal(false)
    })
    it('is false when in strict mode II', () => {
      canSkip(true, true, 40, 30).should.equal(false)
    })
    it('is false when in strict mode III', () => {
      canSkip(true, false, 20, 30).should.equal(false)
    })
    it('is false when in strict mode IV', () => {
      canSkip(true, false, 40, 30).should.equal(false)
    })
    it('is true when not in strict mode and after postpone percent', () => {
      canSkip(false, true, 40, 30).should.equal(true)
    })
    it('is false when not in strict mode and before postpone percent', () => {
      canSkip(false, true, 20, 30).should.equal(false)
    })
    it('is true when not in strict mode I', () => {
      canSkip(false, false, 40, 30).should.equal(true)
    })
    it('is true when not in strict mode II', () => {
      canSkip(false, false, 20, 30).should.equal(true)
    })
  })

  describe('canPostpone', () => {
    // postpone, passedPercent, postponePercent
    it('is true when postpone and before postpone percent', () => {
      canPostpone(true, 20, 30).should.equal(true)
    })
    it('is false when postpone and after postpone percent', () => {
      canPostpone(true, 40, 30).should.equal(false)
    })
    it('is false when not postpone I', () => {
      canPostpone(false, 20, 30).should.equal(false)
    })
    it('is false when not postpone II', () => {
      canPostpone(false, 40, 30).should.equal(false)
    })
  })

  describe('formatKeyboardShortcut', () => {
    it('formats Or to /', () => {
      formatKeyboardShortcut('CmdOrCtrl+X').should.equal('Cmd/Ctrl + X')
    })
    it('formats + to have spaces', () => {
      formatKeyboardShortcut('Command+X').should.equal('Command + X')
    })
  })

  describe('formatCurrentTime', () => {
    const dateTime = DateTime.fromISO('2026-10-23T14:05:09', { locale: 'en-US' })
    it('formats default format like toLocaleTimeString', () => {
      formatCurrentTime('tt', dateTime).should.equal(dateTime.toJSDate().toLocaleTimeString('en-US'))
    })
    it('formats date and weekday', () => {
      formatCurrentTime('cccc, d. L. HH:mm', dateTime).should.equal('Friday, 23. 10. 14:05')
    })
    it('formats weekday in system locale when no locale is specified', () => {
      const { resolvedOptions } = Intl.DateTimeFormat.prototype
      const spy = vi.spyOn(Intl.DateTimeFormat.prototype, 'resolvedOptions').mockImplementation(function () {
        return { ...resolvedOptions.call(this), locale: 'de-DE' }
      })
      Settings.resetCaches()
      const systemDateTime = DateTime.fromISO('2026-10-23T14:05:09')
      spy.mockRestore()
      Settings.resetCaches()
      formatCurrentTime('cccc', systemDateTime).should.equal('Freitag')
    })
  })
})
