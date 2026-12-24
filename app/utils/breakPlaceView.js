// Where breaks are shown. `fullscreen` keeps the meaning it has in older versions, so computers that
// still run one can share it; a break in a corner belongs to this computer only.
export const breakPlace = ({ breakInCorner, fullscreen }) =>
  breakInCorner ? 'corner' : fullscreen ? 'fullscreen' : 'window'

const createBreakPlaceView = page => {
  const radios = [...page.querySelectorAll('input[name="breakPlace"]')]

  const show = place => {
    radios.forEach(radio => { radio.checked = radio.value === place })
    page.querySelector('.corner-choice').classList.toggle('hidden', place !== 'corner')
  }
  radios.forEach(radio => {
    radio.onchange = () => {
      show(radio.value)
      window.settings.saveSetting('breakInCorner', radio.value === 'corner')
      if (radio.value !== 'corner') window.settings.saveSetting('fullscreen', radio.value === 'fullscreen')
    }
  })

  return settings => show(breakPlace(settings))
}

export default createBreakPlaceView
