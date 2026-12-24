import { beforeEach, expect, vi } from 'vitest'
import { JSDOM } from 'jsdom'
import { applyBreakShape, createClickableSpots } from '../app/utils/breakShape.js'
import createBreakPlaceView, { breakPlace } from '../app/utils/breakPlaceView.js'

const open = (query, body = '') => {
  const { window } = new JSDOM(`<body>${body}</body>`, { url: `http://localhost/miniBreak.html${query}` })
  vi.stubGlobal('window', window)
  vi.stubGlobal('document', window.document)
  window.breaks = { setClickable: vi.fn() }
  window.settings = { saveSetting: vi.fn() }
}
afterEach(() => vi.unstubAllGlobals())

describe('Shape of a break', () => {
  it('comes from the address of the page', () => {
    open('')
    applyBreakShape()
    expect(document.documentElement.className).toBe('')
    open('?corner=1&rounded=1')
    applyBreakShape()
    expect([...document.documentElement.classList]).toEqual(['in-corner', 'rounded'])
  })
})

describe('Clickable spots', () => {
  const page = `
    <div class="ideas">Move <a id="link"></a></div>
    <div class="actions"><a id="postpone"></a><a id="close" class="hidden"></a></div>`
  const layOut = () => {
    document.querySelector('#postpone').getClientRects = () => [{ x: 10, y: 20, width: 30, height: 40 }]
    document.querySelector('#close').getClientRects = () => [{ x: 50, y: 20, width: 30, height: 40 }]
    document.querySelector('#link').getClientRects = () => [{ x: 5, y: 5, width: 20, height: 99 }]
    document.querySelector('.ideas').getClientRects = () => [{ x: 0, y: 0, width: 90, height: 15 }]
  }

  it('are the visible buttons and links, and told once for each change', () => {
    open('?corner=1', page)
    layOut()
    const report = createClickableSpots()
    report()
    report()
    expect(window.breaks.setClickable.mock.calls).toEqual([[[[10, 20, 30, 40], [5, 5, 20, 99]]]])
    document.querySelector('#close').classList.remove('hidden')
    report()
    expect(window.breaks.setClickable).toHaveBeenLastCalledWith([[10, 20, 30, 40], [50, 20, 30, 40], [5, 5, 20, 99]])
  })

  it('include a text that has to be scrolled instead of its links', () => {
    open('?corner=1', page)
    layOut()
    Object.defineProperty(document.querySelector('.ideas'), 'scrollHeight', { value: 100 })
    createClickableSpots()()
    expect(window.breaks.setClickable).toHaveBeenCalledWith([[10, 20, 30, 40], [0, 0, 90, 15]])
  })

  it('do not matter for other breaks', () => {
    open('', page)
    createClickableSpots()()
    expect(window.breaks.setClickable).not.toHaveBeenCalled()
  })
})

describe('Place of breaks', () => {
  beforeEach(() => open('', `
    <input type="radio" name="breakPlace" value="window">
    <input type="radio" name="breakPlace" value="fullscreen">
    <input type="radio" name="breakPlace" value="corner">
    <div class="corner-choice"></div>`))
  const choose = value => document.querySelector(`[value="${value}"]`).onchange()

  it('is read from settings that older versions share', () => {
    expect(breakPlace({ fullscreen: false })).toBe('window')
    expect(breakPlace({ fullscreen: true })).toBe('fullscreen')
    expect(breakPlace({ fullscreen: true, breakInCorner: true })).toBe('corner')
  })

  it('shows the corners only when they matter', () => {
    const corners = document.querySelector('.corner-choice')
    const show = createBreakPlaceView(document)
    show({ fullscreen: true })
    expect(corners.classList.contains('hidden')).toBe(true)
    choose('corner')
    expect(corners.classList.contains('hidden')).toBe(false)
  })

  it('leaves the shared setting alone for a corner', () => {
    createBreakPlaceView(document)
    choose('corner')
    expect(window.settings.saveSetting.mock.calls).toEqual([['breakInCorner', true]])
    choose('fullscreen')
    expect(window.settings.saveSetting.mock.calls.slice(1)).toEqual([['breakInCorner', false], ['fullscreen', true]])
  })
})
