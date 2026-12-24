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

function formatClock (time, locale, options = {}) {
  return new Intl.DateTimeFormat([locale, 'en'], { hour: '2-digit', minute: '2-digit', ...options }).format(time)
}

export { planBreaks, timelineLength, formatClock }
