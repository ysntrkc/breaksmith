import HtmlTranslate from './utils/htmlTranslate.js'

const query = new URLSearchParams(window.location.search)
const duration = Number(query.get('duration'))

window.onload = async () => {
  await new HtmlTranslate(document).translate()
  if (query.has('awayTime')) {
    const minutes = Math.max(1, Math.round(query.get('awayTime') / 60000))
    document.querySelector('.away-time').textContent =
      window.utils.formatDuration(minutes * 60000, await window.settings.get('language'))
  }
  document.querySelector(`.${query.get('state')}`).classList.remove('hidden')
  document.querySelector('.time-left div').animate(
    [{ transform: 'scaleX(1)' }, { transform: 'scaleX(0)' }], { duration, fill: 'forwards' })
  document.querySelector('button').onclick = () => window.stretchly.wasAtDesk()
}
