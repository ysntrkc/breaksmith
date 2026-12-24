const HOUR = 3600000
const DAY = 24 * HOUR

// Days are counted from 1970-01-01, the way the app sends them.
const toDay = date => Math.round(Date.UTC(date.getFullYear(), date.getMonth(), date.getDate()) / DAY)
const toDate = day => new Date(day * DAY)

function weekStart (day, locale) {
  let firstDay = 1
  try {
    const language = new Intl.Locale(locale)
    firstDay = (language.getWeekInfo?.() ?? language.weekInfo)?.firstDay ?? 1
  } catch {}
  const weekday = toDate(day).getUTCDay()
  return day - (weekday - firstDay + 7) % 7
}

function summarize (records) {
  const breaks = records.filter(({ kind }) => kind !== 'away')
  const absences = records.filter(({ kind }) => kind === 'away')
  const count = (outcome, kind) =>
    breaks.filter(record => record.outcome === outcome && (!kind || record.kind === kind)).length
  const total = list => list.reduce((sum, { length }) => sum + length, 0)
  const taken = count('completed')
  const skipped = count('skipped')
  return {
    taken,
    mini: count('completed', 'mini'),
    long: count('completed', 'long'),
    skipped,
    // 100% is only for days without a skipped break.
    rate: taken + skipped ? Math.floor(taken / (taken + skipped) * 100) / 100 : null,
    postponed: breaks.filter(({ postponed }) => postponed).length,
    // Someone who skips a break in the middle has rested until then. A postponed break is still to come.
    time: total(breaks.filter(({ outcome }) => outcome !== 'postponed')),
    away: absences.length,
    awayTime: total(absences)
  }
}

// The whole hours around everything that happened on a day.
function dayRange (records) {
  const start = Math.min(...records.map(({ time }) => time))
  const end = Math.max(...records.map(({ time, length }) => time + length))
  const from = Math.floor(start / HOUR) * HOUR
  return [from, Math.max(from + 2 * HOUR, Math.ceil(end / HOUR) * HOUR)]
}

export { toDay, toDate, weekStart, summarize, dayRange }
