import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import createBreakProgress from '../app/utils/breakProgress.js'

let animation
let element
let frames

const check = progress => {
  progress.sync()
  frames.pop()()
}

beforeEach(() => {
  vi.useFakeTimers()
  animation = { currentTime: 0, finish: vi.fn() }
  element = { animate: vi.fn(() => animation) }
  frames = []
  vi.stubGlobal('window', {
    matchMedia: () => ({ matches: false }),
    requestAnimationFrame: callback => frames.push(callback)
  })
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.useRealTimers()
})

describe('break progress', () => {
  it('fills evenly over the whole break, from the time that already passed', () => {
    createBreakProgress(element, Date.now() - 3000, 20000)
    expect(element.animate.mock.calls[0][1]).toEqual({ duration: 20000, fill: 'both', easing: 'linear' })
    expect(animation.currentTime).toBe(3000)
  })

  it('moves once a second with reduced motion', () => {
    window.matchMedia = () => ({ matches: true })
    createBreakProgress(element, Date.now(), 20000)
    expect(element.animate.mock.calls[0][1].easing).toBe('steps(20)')
  })

  it('leaves small differences alone and catches up after a sleep', () => {
    const progress = createBreakProgress(element, Date.now(), 20000)
    vi.advanceTimersByTime(80)
    check(progress)
    check(progress)
    expect(animation.currentTime).toBe(0)
    vi.advanceTimersByTime(12000)
    check(progress)
    check(progress)
    expect(animation.currentTime).toBe(12080)
  })

  it('does not jump when only one frame tells an old time', () => {
    const progress = createBreakProgress(element, Date.now(), 20000)
    vi.advanceTimersByTime(700)
    check(progress)
    animation.currentTime = 750
    check(progress)
    expect(animation.currentTime).toBe(750)
  })

  it('waits for a frame while the window is hidden, and never goes past the end', () => {
    const progress = createBreakProgress(element, Date.now(), 20000)
    progress.sync()
    progress.sync()
    expect(frames).toHaveLength(1)
    vi.advanceTimersByTime(60000)
    frames.pop()()
    check(progress)
    expect(animation.currentTime).toBe(20000)
  })

  it('stays full once the break is finished', () => {
    const progress = createBreakProgress(element, Date.now(), 20000)
    progress.sync()
    progress.finish()
    animation.currentTime = 20000
    frames.pop()()
    check(progress)
    expect(animation.finish).toHaveBeenCalledOnce()
    expect(animation.currentTime).toBe(20000)
  })
})
