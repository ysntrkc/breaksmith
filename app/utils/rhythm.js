const MINUTE = 60000

function planBreaks ({ miniBreak, longBreak, miniBreakInterval, miniBreakDuration, longBreakDuration, every }, horizon) {
  const breaks = []
  if (!(miniBreakInterval > 0)) return breaks
  let elapsed = 0
  for (let number = 1; ; number++) {
    elapsed += miniBreakInterval
    if (elapsed > horizon) return breaks
    const type = longBreak && number % every === 0 ? 'long' : 'mini'
    if (type === 'mini' && !miniBreak) continue
    breaks.push({ type, at: elapsed })
    elapsed += type === 'long' ? longBreakDuration : miniBreakDuration
  }
}

function timelineLength ({ miniBreakInterval, every }) {
  return Math.max(120, Math.ceil(miniBreakInterval * every * 1.15 / MINUTE)) * MINUTE
}

function breakSegments ({ type, breakNumber, starts, now, settings }) {
  const { miniBreak, longBreak, miniBreakInterval, miniBreakDuration, longBreakDuration } = settings
  const every = settings.longBreakInterval + 1
  const position = (breakNumber - 1) % every + 1
  const segments = []
  let next = now + (type === 'long' ? longBreakDuration : miniBreakDuration)
  const addNext = (nextType, interval) => {
    next += interval
    segments.push({ state: 'next', type: nextType, time: next })
    next += nextType === 'long' ? longBreakDuration : miniBreakDuration
  }

  const followsRhythm = miniBreak && longBreak && breakNumber > 0 && (type === 'long') === (position === every)
  if (!followsRhythm) {
    segments.push({ state: 'now', type, time: now })
    if (miniBreak !== longBreak) addNext(longBreak ? 'long' : 'mini', miniBreakInterval * (longBreak ? every : 1))
    return segments
  }

  for (let past = 1; past < position; past++) {
    segments.push({ state: 'past', type: 'mini', time: starts[past] ?? null })
  }
  segments.push({ state: 'now', type, time: now })
  if (type === 'long') addNext('mini', miniBreakInterval)
  for (let coming = position + 1; coming <= every; coming++) {
    addNext(coming === every ? 'long' : 'mini', miniBreakInterval)
  }
  return segments
}

function formatClock (time, locale, options = {}) {
  return new Intl.DateTimeFormat([locale, 'en'], { hour: '2-digit', minute: '2-digit', ...options }).format(time)
}

export { planBreaks, timelineLength, breakSegments, formatClock }
