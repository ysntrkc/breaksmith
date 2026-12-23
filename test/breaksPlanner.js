import 'chai/register-should'
import { join } from 'path'
import { rm } from 'node:fs/promises'
import { vi } from 'vitest'
import Store from 'electron-store'
import BreaksPlanner from '../app/breaksPlanner'
import defaultSettings from '../app/utils/defaultSettings'

describe('BreaksPlanner', () => {
  let planner

  beforeEach(() => {
    const settings = new Store({
      cwd: join(__dirname),
      name: 'test-settings-breaksPlanner',
      defaults: { ...defaultSettings, naturalBreaks: false, monitorDnd: false, longBreakInterval: 3 }
    })
    planner = new BreaksPlanner(settings)
    planner.nextBreak()
  })

  afterEach(async () => {
    planner.clear()
    await rm(join(__dirname, 'test-settings-breaksPlanner.json'), { force: true })
  })

  it('makes every 4th break a Long break when 3 Mini breaks are saved between them', () => {
    const types = []
    for (let i = 0; i < 8; i++) {
      types.push(planner.scheduledBreakType)
      planner.nextBreak()
    }
    const cycle = ['miniBreak', 'miniBreak', 'miniBreak', 'longBreak']
    types.should.deep.equal([...cycle, ...cycle])
  })

  it('is stopped only when no break is scheduled', () => {
    planner.isStopped.should.equal(false)
    planner.pause(1)
    planner.isStopped.should.equal(true)
    planner.resume()
    planner.isStopped.should.equal(false)
  })

  it('is not stopped after a reset in Do Not Disturb', () => {
    planner.dndManager.isOnDnd = true
    planner.dndManager.emit('dndStarted')
    planner.isPausedOrBlocked.should.equal(true)
    planner.reset()
    planner.isStopped.should.equal(false)
    planner.isPausedOrBlocked.should.equal(false)
  })

  describe('when the user leaves the desk', () => {
    const minute = 60000
    let manager

    beforeEach(() => {
      vi.useFakeTimers()
      planner.nextBreak()
      planner.nextBreak()
      manager = planner.naturalBreaksManager
    })

    afterEach(() => {
      vi.useRealTimers()
    })

    const leaveAndReturn = awayTime => {
      manager.emit('clearBreakScheduler', true)
      vi.advanceTimersByTime(awayTime)
      manager.emit('naturalBreakFinished', awayTime)
    }

    it('starts over on return', () => {
      vi.advanceTimersByTime(6 * minute)
      leaveAndReturn(3 * minute)
      planner.breakNumber.should.equal(1)
      planner.timeToNextBreak.should.equal(10 * minute)
    })

    it('continues as if never stopped when the user was at the desk', () => {
      vi.advanceTimersByTime(6 * minute)
      leaveAndReturn(3 * minute)
      vi.advanceTimersByTime(5000)
      planner.restoreInterruptedCounter()
      planner.breakNumber.should.equal(3)
      planner.timeToNextBreak.should.equal(minute - 5000)
      planner.progressPercentage.should.equal(91)
    })

    it('starts the break that was missed meanwhile', () => {
      let notified = false
      planner.on('startMiniBreakNotification', () => { notified = true })
      leaveAndReturn(30 * minute)
      planner.restoreInterruptedCounter()
      vi.advanceTimersByTime(1)
      notified.should.equal(true)
    })

    it('holds a break that comes due while asking', () => {
      let notified = false
      planner.on('startMiniBreakNotification', () => { notified = true })
      vi.advanceTimersByTime(9 * minute + 45000)
      manager.emit('askingStarted')
      vi.advanceTimersByTime(15000)
      notified.should.equal(false)
      manager.emit('askingFinished')
      vi.advanceTimersByTime(1)
      notified.should.equal(true)
    })

    it('does not restore a counter after breaks are paused', () => {
      leaveAndReturn(minute)
      planner.pause(1)
      planner.resume()
      planner.restoreInterruptedCounter()
      planner.breakNumber.should.equal(1)
    })
  })
})
