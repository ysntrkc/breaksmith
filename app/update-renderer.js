import HtmlTranslate from './utils/htmlTranslate.js'

const query = new URLSearchParams(window.location.search)

const later = ['update.later', () => window.stretchly.closeWindow()]
const states = {
  available: ['update.details', [['update.install', () => window.stretchly.installUpdate()], later]],
  download: ['update.details', [['main.downloadLatestVersion', () => window.stretchly.installUpdate()], later]],
  installing: ['update.installing', []],
  failed: ['update.failed', [['main.downloadLatestVersion', () => {
    window.electronApi.openExternal('https://github.com/ysntrkc/breaksmith/releases/latest')
    window.stretchly.closeWindow()
  }], later]]
}

window.onload = async () => {
  await new HtmlTranslate(document).translate()
  const [text, actions] = states[query.get('state')]
  document.querySelector('h1').textContent =
    await window.i18next.t('update.available', { version: query.get('version') })
  document.querySelector('p').textContent = await window.i18next.t(text)
  document.querySelector('.actions').append(...await Promise.all(actions.map(async ([name, act]) => {
    const button = document.createElement('button')
    button.textContent = await window.i18next.t(name)
    button.onclick = act
    return button
  })))
}
