import { formatClock } from './rhythm.js'
import { toDay, toDate, weekStart, summarize, dayRange } from './statistics.js'

const names = {
  mini: 'preferences.schedule.miniBreaks',
  long: 'preferences.schedule.longBreaks',
  ...Object.fromEntries(['taken', 'rate', 'time', 'skipped', 'postponed', 'away']
    .map(name => [name, `preferences.statistics.${name}`]))
}

function element (name, className, ...content) {
  const result = document.createElement(name)
  result.className = className
  result.append(...content)
  return result
}

// The page with the breaks of a week and of one of its days.
function createStatistics (page, getLanguage) {
  const find = selector => page.querySelector(selector)
  let firstDay = null
  let selectedDay = null
  let latest = 0

  async function render () {
    const turn = ++latest
    const locale = getLanguage()
    const today = toDay(new Date())
    const thisWeek = weekStart(today, locale)
    const week = firstDay === null ? thisWeek : weekStart(firstDay, locale)
    const [answer, ...translations] = await Promise.all([
      window.stretchly.getStatistics([week, week + 6]),
      ...Object.values(names).map(key => window.i18next.t(key))
    ])
    if (turn !== latest) return
    const texts = Object.fromEntries(Object.keys(names).map((name, index) =>
      [name, translations[index].replace(/\s*[:：।]\s*$/, '')]))
    const isEmpty = answer.firstDay === null
    find('.empty').classList.toggle('hidden', !isEmpty)
    page.querySelectorAll('.group, .week').forEach(part => part.classList.toggle('hidden', isEmpty))
    if (isEmpty) return

    const days = Array.from({ length: 7 }, (_, index) => week + index)
    const recordsOf = day => answer.records.filter(record => record.day === day)
    if (!days.includes(selectedDay)) {
      selectedDay = days.includes(today) ? today : days.findLast(day => recordsOf(day).length) ?? week
    }

    const format = (options, day) =>
      new Intl.DateTimeFormat([locale, 'en'], { timeZone: 'UTC', ...options }).format(toDate(day))
    const duration = time => window.utils.formatDuration(
      time < 60000 ? time : Math.round(time / 60000) * 60000, locale)
    const number = value => new Intl.NumberFormat([locale, 'en']).format(value)
    const context = { texts, locale, format, duration, number }

    find('.week output').textContent = new Intl.DateTimeFormat([locale, 'en'],
      { timeZone: 'UTC', day: 'numeric', month: 'short', year: 'numeric' }).formatRange(toDate(week), toDate(week + 6))
    const relative = new Intl.RelativeTimeFormat([locale, 'en'], { numeric: 'auto' })
    const steps = [['.previous', -7, week <= answer.firstDay], ['.next', 7, week >= thisWeek]]
    steps.forEach(([selector, step, isDisabled]) => {
      const button = find(selector)
      button.disabled = isDisabled
      button.setAttribute('aria-label', relative.format(Math.sign(step), 'week'))
      button.onclick = () => {
        firstDay = week + step >= thisWeek ? null : week + step
        selectedDay = null
        render()
      }
    })

    renderSummary(find('.of-week'), summarize(answer.records), context)
    renderWeek(days, recordsOf, context)
    find('.of-day h2').textContent = format({ weekday: 'long', day: 'numeric', month: 'long' }, selectedDay)
    renderSummary(find('.of-day'), summarize(recordsOf(selectedDay)), context)
    renderDay(recordsOf(selectedDay), context)
  }

  function renderSummary (group, summary, { texts, locale, duration, number }) {
    const percent = new Intl.NumberFormat([locale, 'en'], { style: 'percent' })
    const tiles = [
      ['taken', number(summary.taken)],
      ['rate', summary.rate === null ? '–' : percent.format(summary.rate)],
      ['time', summary.time ? duration(summary.time) : '–']
    ]
    group.querySelector('.tiles').replaceChildren(...tiles.map(([name, value]) =>
      element('div', 'tile', element('dt', '', texts[name]), element('dd', '', value))))
    const counts = [
      ['mini', number(summary.mini)],
      ['long', number(summary.long)],
      ['skipped', number(summary.skipped)],
      ['postponed', number(summary.postponed)],
      ['away', number(summary.away) + (summary.away ? ` (${duration(summary.awayTime)})` : '')]
    ]
    group.querySelector('.counts').replaceChildren(...counts.map(([name, value]) =>
      element('div', name, element('dt', '', texts[name]), element('dd', '', value))))
  }

  function renderWeek (days, recordsOf, { texts, format, number }) {
    const summaries = days.map(day => summarize(recordsOf(day)))
    const highest = Math.max(4, ...summaries.map(({ taken, skipped }) => taken + skipped))
    find('.days').replaceChildren(...days.map((day, index) => {
      const summary = summaries[index]
      const parts = ['skipped', 'long', 'mini'].filter(name => summary[name])
      const stack = element('span', 'stack', ...parts.map(name => {
        const part = element('span', name)
        part.style.height = `${summary[name] / highest * 100}%`
        return part
      }))
      const column = element('button', 'day',
        element('span', 'amount', summary.taken + summary.skipped ? number(summary.taken) : ''),
        stack,
        element('span', 'weekday', format({ weekday: 'short' }, day)))
      column.type = 'button'
      column.title = [
        format({ weekday: 'long', day: 'numeric', month: 'long' }, day),
        ...parts.reverse().map(name => `${texts[name]}: ${number(summary[name])}`)
      ].join('\n')
      column.setAttribute('aria-label', column.title)
      column.setAttribute('aria-pressed', day === selectedDay)
      column.onclick = () => {
        selectedDay = day
        render().then(() => find('.day[aria-pressed="true"]')?.focus())
      }
      return column
    }))
  }

  function renderDay (records, { texts, locale, duration }) {
    // What was only put off has not happened yet.
    const shown = records.filter(({ outcome }) => outcome !== 'postponed')
    find('.timeline').classList.toggle('hidden', !shown.length)
    if (!shown.length) return
    const [from, to] = dayRange(shown)
    const clock = time => formatClock(time, locale, { timeZone: 'UTC' })
    find('.timeline .bars').replaceChildren(...shown.map(({ kind, outcome, time, length }) => {
      const bar = element('div', `bar ${kind} ${outcome}`)
      bar.style.insetInlineStart = `${(time - from) / (to - from) * 100}%`
      if (kind === 'away') bar.style.width = `${length / (to - from) * 100}%`
      const state = outcome === 'skipped' ? ` – ${texts.skipped}` : ''
      bar.title = `${clock(time)} ${texts[kind]}${state}\n${duration(length)}`
      return bar
    }))
    find('.timeline .hours').replaceChildren(...[from, (from + to) / 2, to].map(time =>
      element('span', '', clock(time))))
  }

  return render
}

export default createStatistics
