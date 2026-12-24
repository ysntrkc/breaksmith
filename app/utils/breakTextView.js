// The text of breaks: the texts of the app, none, or one that the user writes. `ideas` turns any text
// on or off, as in older versions, so computers that still run one can share these settings.
export const breakTextChoice = ({ ideas, useFixedText }) =>
  !ideas ? 'off' : useFixedText ? 'fixed' : 'on'

const savingDelay = 500

const createBreakTextView = page => {
  const radios = [...page.querySelectorAll('input[name="breakText"]')]
  const field = page.querySelector('#fixedText')
  let waiting = null

  const save = () => {
    if (waiting === null) return
    clearTimeout(waiting)
    waiting = null
    window.settings.saveSetting('fixedText', field.value)
  }
  field.oninput = () => {
    clearTimeout(waiting)
    waiting = setTimeout(save, savingDelay)
  }
  field.onchange = save
  window.addEventListener('blur', save)
  window.addEventListener('pagehide', save)

  const show = choice => {
    radios.forEach(radio => { radio.checked = radio.value === choice })
    field.classList.toggle('hidden', choice !== 'fixed')
  }
  radios.forEach(radio => {
    radio.onchange = () => {
      show(radio.value)
      if (radio.value !== 'off') window.settings.saveSetting('useFixedText', radio.value === 'fixed')
      window.settings.saveSetting('ideas', radio.value !== 'off')
    }
  })

  return async settings => {
    show(breakTextChoice(settings))
    // What is being written right now is newer than what arrived.
    if (waiting === null && field.value !== settings.fixedText) field.value = settings.fixedText
    field.placeholder = await window.i18next.t('preferences.settings.breakTextInfo')
  }
}

export default createBreakTextView
