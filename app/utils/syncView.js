const problems = ['unknown', 'replaced']

/** Shows the state of the sync between computers and lets the user turn it on and off. */
export default function createSyncView (section, button) {
  const { sync, i18next } = window
  const element = selector => section.querySelector(selector)
  const connect = element('form button')
  const copy = element('.copy')
  let resetCopy

  const render = async ({ available, status, code, computers }) => {
    button.classList.toggle('hidden', !available)
    const isOn = !!code
    section.querySelectorAll('[data-sync]').forEach(part => {
      part.classList.toggle('hidden', (part.dataset.sync === 'on') !== isOn)
    })
    connect.disabled = false

    const problem = element('.problem')
    const hasProblem = !isOn && problems.includes(status)
    problem.classList.toggle('hidden', !hasProblem)
    problem.textContent = hasProblem ? await i18next.t(`sync.${status}`) : ''

    element('code').textContent = code
    element('.status').dataset.status = status
    element('.status span').textContent = isOn ? await i18next.t(`sync.${status === 'on' ? 'connected' : status}`) : ''
    element('.status output').textContent = status === 'on'
      ? await i18next.t('sync.online', { number: computers })
      : ''
    if (!resetCopy) copy.textContent = await i18next.t('sync.copy')
  }

  element('.start').onclick = sync.start
  element('.replace').onclick = sync.replaceCode
  element('.stop').onclick = sync.stop
  element('form').onsubmit = event => {
    event.preventDefault()
    connect.disabled = true
    sync.join(element('#syncCode').value)
    element('#syncCode').value = ''
  }
  copy.onclick = async () => {
    await navigator.clipboard.writeText(element('code').textContent)
    copy.textContent = await i18next.t('sync.copied')
    clearTimeout(resetCopy)
    resetCopy = setTimeout(async () => {
      resetCopy = null
      copy.textContent = await i18next.t('sync.copy')
    }, 1500)
  }

  sync.onChanged(render)
  return async () => render(await sync.get())
}
