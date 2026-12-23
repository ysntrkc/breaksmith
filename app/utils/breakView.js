import { formatClock } from './rhythm.js'

const MAX_LABELLED_SEGMENTS = 8

async function renderBreakSegments (segments, locale) {
  const track = document.querySelector('.segments')
  const progress = document.querySelector('#progress')
  const names = {
    mini: await window.i18next.t('main.toMiniBreak'),
    long: await window.i18next.t('main.toLongBreak')
  }
  const labelEvery = segments.length <= MAX_LABELLED_SEGMENTS

  track.replaceChildren(...segments.map(({ state, type, time }) => {
    const segment = document.createElement('div')
    segment.className = `segment ${state} ${type}`
    const block = document.createElement('div')
    block.className = 'block'
    if (state === 'now') block.append(progress)
    const label = document.createElement('span')
    const clock = time === null ? '' : formatClock(time, locale)
    if (state === 'now') {
      label.textContent = names[type]
    } else if (type === 'long') {
      label.textContent = `${names.long} ${clock}`
    } else if (labelEvery) {
      label.textContent = clock
    }
    segment.append(block, label)
    return segment
  }))
}

function formatCountdown (milliseconds) {
  const seconds = Math.ceil(milliseconds / 1000)
  const twoDigits = number => String(number).padStart(2, '0')
  const minutes = Math.floor(seconds / 60)
  const rest = twoDigits(seconds % 60)
  return minutes < 60
    ? `${minutes}:${rest}`
    : `${Math.floor(minutes / 60)}:${twoDigits(minutes % 60)}:${rest}`
}

export { renderBreakSegments, formatCountdown }
