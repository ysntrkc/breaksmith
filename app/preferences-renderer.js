import VersionChecker from './utils/versionChecker.js'
import HtmlTranslate from './utils/htmlTranslate.js'

import { durationSettings, clamp, snapToStep, nextStep, toShown, toSaved } from './utils/durationSettings.js'
import { planBreaks, timelineLength, formatClock } from './utils/rhythm.js'

import './platform.js'

const versionChecker = new VersionChecker()

window.onload = async (e) => {
  let versionCheckStarted = false
  if (window.matchMedia('(prefers-color-scheme: dark)').matches) {
    const imagesWithDarkVersion = document.querySelectorAll('[data-has-dark-version]')
    imagesWithDarkVersion.forEach(image => {
      // replace last occurance https://github.com/electron-userland/electron-builder/issues/5152
      const newSource = image.src.replace(/.([^.]*)$/, '-dark.' + '$1')
      image.src = newSource
    })
  }

  window.matchMedia('(prefers-color-scheme: dark)').addEventListener('change', (event) => {
    const imagesWithDarkVersion = document.querySelectorAll('[data-has-dark-version]')
    if (event.matches) {
      imagesWithDarkVersion.forEach(image => {
        const newSource = image.src.replace(/.([^.]*)$/, '-dark.' + '$1')
        image.src = newSource
      })
    } else {
      imagesWithDarkVersion.forEach(image => {
        const newSource = image.src.replace('-dark.', '.')
        image.src = newSource
      })
    }
  })

  document.ondragover = event =>
    event.preventDefault()

  document.ondrop = event =>
    event.preventDefault()

  document.onkeydown = async event => {
    if (event.key === 'd' && (event.ctrlKey || event.metaKey)) {
      const [
        reference, timeleft, breaknumber,
        postponesnumber, settingsfile, logsfile, doNotDisturb, imagesfolder, audiofolder
      ] = await window.stretchly.showDebug()
      const debugInfo = document.querySelector('.debug > :first-child')
      if (!debugInfo.classList.contains('hidden')) {
        debugInfo.classList.add('hidden')
      } else {
        debugInfo.classList.remove('hidden')
        document.querySelector('#reference').innerHTML = reference
        document.querySelector('#timeleft').innerHTML = timeleft
        document.querySelector('#breakNumber').innerHTML = breaknumber
        document.querySelector('#postponesNumber').innerHTML = postponesnumber
        document.querySelector('#settingsfile').textContent = settingsfile
        document.querySelector('#logsfile').textContent = logsfile
        document.querySelector('#imagesfolder').textContent = imagesfolder
        document.querySelector('#audiofolder').textContent = audiofolder
        document.querySelector('#donotdisturb').innerHTML = doNotDisturb
        document.querySelector('#node').innerHTML = await window.runtime.node()
        document.querySelector('#chrome').innerHTML = await window.runtime.chrome()
        document.querySelector('#electron').innerHTML = await window.runtime.electron()
        document.querySelector('#platform').innerHTML = await window.runtime.platform()
        document.querySelector('#windowsStore').innerHTML = await window.runtime.windowsStore() || false
        document.querySelector('#windowsPortable').innerHTML = await window.runtime.windowsPortable() || false
      }
    }
  }

  window.stretchly.onTranslate(async () => {
    renderSettings(await window.settings.currentSettings())
  })

  document.querySelector('.debug button').onclick = async (event) => {
    event.preventDefault()
    const toCopy = document.querySelector('#to-copy')
    await navigator.clipboard.writeText(toCopy.textContent)
    const copiedEl = document.createElement('span')
    copiedEl.innerHTML = ' copied!'
    event.target.parentNode.appendChild(copiedEl)
    setTimeout(() => copiedEl.remove(), 1275)
  }

  function showSection (name) {
    document.querySelectorAll('.navigation button').forEach(button => {
      if (button.dataset.section === name) {
        button.setAttribute('aria-current', 'page')
      } else {
        button.removeAttribute('aria-current')
      }
    })
    document.querySelectorAll('main > section').forEach(section => {
      section.classList.toggle('hidden', !section.classList.contains(name))
    })
    document.querySelector('main').scrollTop = 0
  }

  document.querySelectorAll('.navigation button').forEach(button => {
    button.onclick = () => showSection(button.dataset.section)
  })
  window.stretchly.onShowSection(showSection)
  showSection(window.location.hash.slice(1) || 'schedule')

  async function renderMonitorChoice (settings) {
    const select = document.querySelector('#breakMonitor')
    const choice = settings.allScreens ? 'all' : String(settings.screen)
    const unplugged = await window.i18next.t('preferences.settings.monitorUnplugged')
    select.querySelectorAll('[data-display]').forEach(option => option.remove())

    const addOption = (value, text) => {
      const option = document.createElement('option')
      option.value = value
      option.textContent = text
      option.dataset.display = ''
      select.add(option)
    }
    if (displays.length > 2) {
      displays.filter(({ primary }) => !primary).forEach(({ key, label, width, height }) =>
        addOption(key, `${label} (${width}×${height})`))
    }
    if (![...select.options].some(({ value }) => value === choice)) {
      const display = displays.find(({ key }) => key === choice)
      if (display) {
        addOption(choice, `${display.label} (${display.width}×${display.height})`)
      } else {
        addOption(choice, choice.startsWith('id:') ? `${choice.slice(3)} (${unplugged})` : `#${Number(choice) + 1}`)
      }
    }
    select.value = choice
  }

  function renderDuration (stepper, settings) {
    const name = stepper.dataset.duration
    const setting = durationSettings[name]
    const input = stepper.querySelector('input')
    const row = stepper.closest('.duration')
    const unitName = setting.unit && formatUnit(setting.unit, settings.language)
    let savedValue = toShown(name, settings[name])

    const show = value => {
      shownDurations[name] = value
      if (unitName) {
        row.querySelector('.unit').textContent = unitName
        row.querySelector('.total').textContent = value >= 60
          ? window.utils.formatDuration(value * setting.milliseconds, settings.language)
          : ''
      }
      showLongBreakInterval()
      renderRhythm()
    }
    const save = value => {
      input.value = value
      show(value)
      if (value !== savedValue) {
        savedValue = value
        window.settings.saveSetting(name, toSaved(name, value))
      }
    }

    Object.assign(input, { min: setting.min, max: setting.max, step: setting.step, value: savedValue })
    show(savedValue)
    input.oninput = () => show(clamp(setting, input.valueAsNumber || savedValue))
    input.onchange = () => save(Number.isNaN(input.valueAsNumber) ? savedValue : snapToStep(setting, input.valueAsNumber))
    stepper.querySelectorAll('button').forEach(button => {
      button.onclick = () => save(nextStep(setting, savedValue, Number(button.dataset.direction)))
    })
  }

  function formatUnit (unit, locale) {
    return new Intl.NumberFormat([locale, 'en'], { style: 'unit', unit, unitDisplay: 'long' })
      .formatToParts(5).find(({ type }) => type === 'unit').value
  }

  function renderSettings (settings, attachEvents = false) {
    shownSettings = settings
    document.querySelector('#checkNewVersion').closest('div').classList.toggle('hidden', settings.disableAppUpdateFeatures)
    if (!settings.disableAppUpdateFeatures && !versionCheckStarted) {
      versionCheckStarted = true
      const label = document.querySelector('.latest-version')
      versionChecker.latest()
        .then(version => { label.textContent = version.replace('v', '') })
        .catch(exception => {
          console.error(exception)
          label.textContent = 'N/A'
        })
    }
    document.querySelectorAll('[data-strict-mode]').forEach(element => {
      element.classList.toggle('hidden', settings.hideStrictModePreferences)
    })
    document.querySelectorAll('[data-preferences-file]').forEach(element => {
      element.classList.toggle('hidden', settings.hidePreferencesFileLocation)
    })
    const message = document.querySelector('.custom-message')
    message.textContent = settings.customPreferencesMessage
    message.classList.toggle('hidden', !settings.customPreferencesMessage)

    document.querySelectorAll('input[type="checkbox"]').forEach(checkbox => {
      const isNegative = checkbox.classList.contains('negative')
      checkbox.checked = isNegative ? !settings[checkbox.value] : settings[checkbox.value]
      if (attachEvents) {
        checkbox.onchange = (event) => {
          window.settings.saveSetting(checkbox.value,
            isNegative ? !checkbox.checked : checkbox.checked)
          showLongBreakInterval()
          renderRhythm()
        }
      }
    })

    document.querySelectorAll('input[type="radio"]').forEach(radio => {
      let value
      switch (radio.value) {
        case 'true':
          value = true
          break
        case 'false':
          value = false
          break
        default:
          value = radio.value
      }
      const savedValue = settings[radio.name]
      radio.checked = radio.name === 'longBreakColor'
        ? savedValue.toUpperCase() === value
        : savedValue === value
      if (attachEvents) {
        radio.onchange = (event) => {
          window.settings.saveSetting(radio.name, value)
        }
      }
    })

    document.querySelectorAll('select[name]').forEach(select => {
      select.value = settings[select.name]
      if (attachEvents) {
        select.onchange = () => window.settings.saveSetting(select.name, select.value)
      }
    })

    document.querySelectorAll('input[type="range"]').forEach(range => {
      const { divisor } = range.dataset
      const output = range.closest('.range').querySelector('output')
      const showValue = async () => {
        output.textContent = await window.i18next.t(`utils.${output.dataset.unit}`, { count: parseInt(range.value) })
      }
      range.value = Math.round(settings[range.name] / divisor)
      showValue()
      if (attachEvents) {
        range.oninput = showValue
        range.onchange = () => window.settings.saveSetting(range.name, range.value * divisor)
      }
    })

    renderMonitorChoice(settings)

    Object.keys(durationSettings).forEach(name => { shownDurations[name] = toShown(name, settings[name]) })
    document.querySelectorAll('[data-duration]').forEach(stepper => renderDuration(stepper, settings))

    renderRhythm()
    new HtmlTranslate(document).translate()
  }

  document.querySelectorAll('.preview').forEach(preview => {
    preview.onclick = () =>
      window.stretchly.playSound(preview.closest('.sound').querySelector('input').value)
  })

  document.querySelectorAll('.enabletype').forEach((element) => {
    element.onclick = async (event) => {
      const enabletypeChecked = document.querySelectorAll('.enabletype:checked')
      if (enabletypeChecked.length === 0) {
        element.checked = true
        window.settings.saveSetting(element.value, element.checked)
        renderRhythm()
        window.alert(await window.i18next.t('preferences.schedule.cantDisableBoth'))
      }
    }
  })

  document.querySelector('#restoreDefaults').onclick = (event) => {
    window.stretchly.restoreDefaults()
  }

  document.querySelectorAll('.about a').forEach((item) => {
    item.onclick = (event) => {
      event.preventDefault()
      if (event.target.classList.contains('file')) {
        window.electronApi.openPath(event.target.textContent)
      } else {
        window.electronApi.openExternal(event.target.href)
      }
    }
  })

  let displays = await window.stretchly.getDisplays()
  let shownSettings = null
  const shownDurations = {}
  window.stretchly.onDisplaysChanged(newDisplays => {
    displays = newDisplays
    renderMonitorChoice(shownSettings)
  })
  document.querySelector('#breakMonitor').onchange = (event) => {
    const choice = event.target.value
    shownSettings.allScreens = choice === 'all'
    window.settings.saveSetting('allScreens', shownSettings.allScreens)
    if (choice !== 'all') {
      shownSettings.screen = choice
      window.settings.saveSetting('screen', choice)
    }
  }

  const initialSettings = await window.settings.currentSettings()
  renderSettings(initialSettings, true)
  window.settings.onRenderSettings(renderSettings)

  document.querySelector('.version').innerHTML = await window.stretchly.getVersion()

  function renderRhythm () {
    const rhythm = {
      miniBreak: document.querySelector('#enableMiniBreaks').checked,
      longBreak: document.querySelector('#enableLongBreaks').checked,
      miniBreakInterval: toMilliseconds('miniBreakInterval'),
      miniBreakDuration: toMilliseconds('miniBreakDuration'),
      longBreakDuration: toMilliseconds('longBreakDuration'),
      every: shownDurations.longBreakInterval
    }
    document.querySelector('#enableMiniBreaks').closest('.group').classList.toggle('off', !rhythm.miniBreak)
    document.querySelector('#enableLongBreaks').closest('.group').classList.toggle('off', !rhythm.longBreak)
    renderTimeline(rhythm)
    renderDaySummary(rhythm)
    renderSlots(rhythm.every)
  }

  function toMilliseconds (name) {
    return shownDurations[name] * durationSettings[name].milliseconds
  }

  function renderTimeline (rhythm) {
    const length = timelineLength(rhythm)
    const clock = elapsed => formatClock(new Date(2000, 0, 1, 9).getTime() + elapsed, shownSettings.language)
    let lastLabelled = -Infinity
    document.querySelector('.bars').replaceChildren(...planBreaks(rhythm, length).map(({ type, at }) => {
      const bar = document.createElement('div')
      const position = at / length * 100
      bar.className = `bar ${type}`
      bar.style.insetInlineStart = `${position}%`
      if (type === 'long' && position - lastLabelled > 11 && position < 96) {
        lastLabelled = position
        const label = document.createElement('span')
        label.textContent = clock(at)
        bar.append(label)
      }
      return bar
    }))
    document.querySelector('.hours').replaceChildren(...[0, length / 2, length].map(elapsed => {
      const hour = document.createElement('span')
      hour.textContent = clock(elapsed)
      return hour
    }))
  }

  function renderDaySummary (rhythm) {
    const format = milliseconds => window.utils.formatDuration(milliseconds, shownSettings.language)
    const workday = 8 * 60 * 60000
    const breaks = planBreaks(rhythm, workday)
    const longBreaks = breaks.filter(({ type }) => type === 'long').length
    const miniBreaks = breaks.length - longBreaks
    const total = longBreaks * rhythm.longBreakDuration + miniBreaks * rhythm.miniBreakDuration
    const parts = [
      ['', `${format(workday)}:`],
      ['mini', miniBreaks],
      ['long', longBreaks],
      ['', `(${format(Math.max(1, Math.round(total / 60000)) * 60000)})`]
    ].filter(([, text]) => text !== 0).map(([type, text]) => {
      const part = document.createElement('span')
      part.className = type
      part.textContent = text
      return part
    })
    document.querySelector('#daySummary').replaceChildren(...parts)
  }

  function renderSlots (every) {
    const { min } = durationSettings.longBreakInterval
    const last = Math.max(10, every)
    const stepper = document.querySelector('[data-duration="longBreakInterval"] input')
    document.querySelector('.slots').replaceChildren(...Array.from({ length: last }, (_, index) => {
      const number = index + 1
      const slot = document.createElement('span')
      slot.className = number === every ? 'long' : number < every ? 'mini' : ''
      slot.onclick = () => {
        stepper.value = Math.max(min, number)
        stepper.onchange()
      }
      return slot
    }))
  }

  async function showLongBreakInterval () {
    const { miniBreakInterval, longBreakInterval } = shownDurations
    const format = minutes => window.utils.formatDuration(minutes * 60000, shownSettings.language)
    const total = format(miniBreakInterval * longBreakInterval)
    const unit = await window.i18next.t('preferences.schedule.breaksApart', { count: longBreakInterval })
    if (longBreakInterval !== shownDurations.longBreakInterval) return
    const miniBreaksEnabled = document.querySelector('#enableMiniBreaks').checked
    const row = document.querySelector('[data-duration="longBreakInterval"]').closest('.duration')
    row.querySelector('.unit').textContent = miniBreaksEnabled ? unit : `× ${format(miniBreakInterval)}`
    row.querySelector('.total').textContent = total
  }
}
