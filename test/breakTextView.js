import { JSDOM } from 'jsdom'
import { expect, vi } from 'vitest'
import createBreakTextView, { breakTextChoice } from '../app/utils/breakTextView.js'

describe('breakTextChoice', () => {
  it('keeps what older versions had on or off', () => {
    expect(breakTextChoice({ ideas: true, useFixedText: false })).toBe('on')
    expect(breakTextChoice({ ideas: false, useFixedText: false })).toBe('off')
  })

  it('is off for an older version that turned texts off', () => {
    expect(breakTextChoice({ ideas: true, useFixedText: true })).toBe('fixed')
    expect(breakTextChoice({ ideas: false, useFixedText: true })).toBe('off')
  })
})

describe('break text in Preferences', () => {
  let page
  let field
  let settings
  let render

  beforeEach(async () => {
    vi.useFakeTimers()
    const { window } = new JSDOM(`
      ${['on', 'off', 'fixed'].map(value => `<input type="radio" name="breakText" value="${value}">`).join('')}
      <textarea id="fixedText"></textarea>`)
    page = window.document
    field = page.querySelector('textarea')
    settings = { ideas: true, useFixedText: false, fixedText: '' }
    window.settings = { saveSetting: (key, value) => { settings[key] = value } }
    window.i18next = { t: async key => key }
    global.window = window
    render = createBreakTextView(page)
    await render(settings)
  })

  afterEach(() => {
    vi.useRealTimers()
    delete global.window
  })

  const choose = value => page.querySelector(`[value="${value}"]`).click()

  it('saves each choice and shows the field only for the fixed text', () => {
    expect(field.classList.contains('hidden')).toBe(true)
    choose('fixed')
    expect(settings).toMatchObject({ ideas: true, useFixedText: true })
    expect(field.classList.contains('hidden')).toBe(false)
    choose('off')
    expect(settings.ideas).toBe(false)
    expect(field.classList.contains('hidden')).toBe(true)
    choose('on')
    expect(settings).toMatchObject({ ideas: true, useFixedText: false })
  })

  it('saves the text shortly after writing, and right away when the window loses the focus', () => {
    field.value = 'Drink'
    field.oninput()
    expect(settings.fixedText).toBe('')
    vi.advanceTimersByTime(500)
    expect(settings.fixedText).toBe('Drink')
    field.value = 'Drink water'
    field.oninput()
    global.window.dispatchEvent(new global.window.Event('blur'))
    expect(settings.fixedText).toBe('Drink water')
  })

  it('does not replace what is being written', async () => {
    field.value = 'mine'
    field.oninput()
    await render({ ...settings, fixedText: 'theirs' })
    expect(field.value).toBe('mine')
    vi.advanceTimersByTime(500)
    expect(settings.fixedText).toBe('mine')
    await render({ ...settings, fixedText: 'theirs' })
    expect(field.value).toBe('theirs')
  })
})
