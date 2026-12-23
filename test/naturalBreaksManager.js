import 'chai/register-should'
import { join } from 'path'
import NaturalBreaksManager from '../app/utils/naturalBreaksManager'
import Store from 'electron-store'
import defaultSettings from '../app/utils/defaultSettings'
import { rm } from 'node:fs/promises'
import { vi } from 'vitest'

describe('naturalBreaksManager', function () {
  let settings = null
  let naturalBreaksManager = null

  beforeEach(() => {
    settings = new Store({
      cwd: join(__dirname),
      name: 'test-settings-naturalBreaksManager',
      defaults: defaultSettings
    })
    naturalBreaksManager = new NaturalBreaksManager(settings)
  })

  it('should be running with default settings', () => {
    naturalBreaksManager.isOnNaturalBreak.should.be.equal(false)
    naturalBreaksManager.isSchedulerCleared.should.be.equal(false)
    naturalBreaksManager.usingNaturalBreaks.should.be.equal(true)
  })

  it('should not be running with naturalBreaks: false', () => {
    settings.set('naturalBreaks', false)
    naturalBreaksManager.stop()
    naturalBreaksManager = null
    naturalBreaksManager = new NaturalBreaksManager(settings)
    naturalBreaksManager.isOnNaturalBreak.should.be.equal(false)
    naturalBreaksManager.isSchedulerCleared.should.be.equal(false)
    naturalBreaksManager.usingNaturalBreaks.should.be.equal(false)
  })

  it('should be running with naturalBreaks: true', () => {
    settings.set('naturalBreaks', true)
    naturalBreaksManager.stop()
    naturalBreaksManager = null
    naturalBreaksManager = new NaturalBreaksManager(settings)
    naturalBreaksManager.isOnNaturalBreak.should.be.equal(false)
    naturalBreaksManager.isSchedulerCleared.should.be.equal(false)
    naturalBreaksManager.usingNaturalBreaks.should.be.equal(true)
  })

  it('should start when start()', () => {
    naturalBreaksManager.stop()
    naturalBreaksManager.start()
    naturalBreaksManager.isOnNaturalBreak.should.be.equal(false)
    naturalBreaksManager.isSchedulerCleared.should.be.equal(false)
    naturalBreaksManager.usingNaturalBreaks.should.be.equal(true)
  })

  it('should stop when stop()', () => {
    naturalBreaksManager.stop()
    naturalBreaksManager.usingNaturalBreaks.should.be.equal(false)
    naturalBreaksManager.isSchedulerCleared.should.be.equal(false)
    naturalBreaksManager.isOnNaturalBreak.should.be.equal(false)
    naturalBreaksManager.idleTime.should.be.equal(0)
  })

  it('does not create a second timer when start() is called twice', () => {
    naturalBreaksManager.stop()
    naturalBreaksManager.start()
    const timer = naturalBreaksManager.timer
    naturalBreaksManager.start()
    naturalBreaksManager.timer.should.be.equal(timer)
  })

  it('uses fallback while powerMonitor has only reported 0', () => {
    naturalBreaksManager._idleSeconds(0, () => 400).should.be.equal(400)
    naturalBreaksManager.powerMonitorWorks.should.be.equal(false)
  })

  it('stops using fallback once powerMonitor reports idle time', () => {
    naturalBreaksManager._idleSeconds(0, () => 400).should.be.equal(400)
    naturalBreaksManager._idleSeconds(3, () => 400).should.be.equal(3)
    naturalBreaksManager.powerMonitorWorks.should.be.equal(true)
    naturalBreaksManager._idleSeconds(0, () => 400).should.be.equal(0)
  })

  describe('when the user stops using the computer', () => {
    const minute = 60000
    let idleTime, isDisplayInUse, isLocked, isCounting, events

    const pass = (milliseconds, isIdle = true) => {
      const end = Date.now() + milliseconds
      while (Date.now() < end) {
        vi.setSystemTime(Date.now() + 500)
        idleTime = isIdle ? idleTime + 500 : 0
        naturalBreaksManager._check()
      }
    }

    beforeEach(() => {
      vi.useFakeTimers({ toFake: ['Date'] })
      naturalBreaksManager.stop()
      idleTime = 0
      isDisplayInUse = false
      isLocked = false
      isCounting = true
      events = []
      naturalBreaksManager = new NaturalBreaksManager(settings, () => isCounting)
      Object.defineProperty(naturalBreaksManager, 'idleTime', { get: () => idleTime })
      naturalBreaksManager._isDisplayInUse = () => isDisplayInUse
      naturalBreaksManager._isLocked = () => isLocked
      for (const name of ['askingStarted', 'askingFinished', 'naturalBreakFinished']) {
        naturalBreaksManager.on(name, () => events.push(name))
      }
      naturalBreaksManager.on('clearBreakScheduler', justLeft => justLeft && events.push('left'))
    })

    afterEach(() => {
      vi.useRealTimers()
    })

    it('asks after 5 minutes and keeps counting when there is input', () => {
      pass(5 * minute)
      events.should.deep.equal([])
      pass(10000)
      events.should.deep.equal(['askingStarted'])
      pass(500, false)
      events.should.deep.equal(['askingStarted', 'askingFinished'])
      naturalBreaksManager.isOnNaturalBreak.should.equal(false)
    })

    it('counts a break when nobody answers, until the next input', () => {
      let awayTime
      naturalBreaksManager.on('naturalBreakFinished', time => { awayTime = time })
      pass(5 * minute + 19000)
      naturalBreaksManager.isSchedulerCleared.should.equal(false)
      pass(5 * minute)
      naturalBreaksManager.isSchedulerCleared.should.equal(true)
      pass(500, false)
      events.should.deep.equal(['askingStarted', 'askingFinished', 'left', 'naturalBreakFinished'])
      awayTime.should.equal(10 * minute + 19500)
    })

    it('does not ask during a video, and waits 5 minutes after it', () => {
      isDisplayInUse = true
      pass(60 * minute)
      isDisplayInUse = false
      pass(4 * minute)
      events.should.deep.equal([])
      pass(minute + 1000)
      events.should.deep.equal(['askingStarted'])
    })

    it('does not ask while no break is being counted down', () => {
      isCounting = false
      pass(10 * minute)
      events.should.deep.equal([])
    })

    it('asks after a break when the user has been idle since before it', () => {
      pass(4 * minute)
      isCounting = false
      pass(2 * minute)
      events.should.deep.equal([])
      isCounting = true
      pass(500)
      events.should.deep.equal(['askingStarted'])
    })

    it('stops asking when the countdown stops', () => {
      pass(5 * minute + 5000)
      isCounting = false
      pass(minute)
      events.should.deep.equal(['askingStarted', 'askingFinished'])
    })

    it('does not ask on the lock screen', () => {
      isLocked = true
      pass(5 * minute + 1000)
      events.should.deep.equal(['left'])
    })

    it('does not ask when asking is turned off', () => {
      settings.set('naturalBreaksAsk', false)
      pass(5 * minute + 1000)
      events.should.deep.equal(['left'])
    })

    it('stops asking when monitoring stops', () => {
      pass(5 * minute + 5000)
      naturalBreaksManager.stop()
      events.should.deep.equal(['askingStarted', 'askingFinished'])
    })
  })

  afterEach(async () => {
    naturalBreaksManager.stop()
    naturalBreaksManager = null

    if (settings) {
      await rm(join(__dirname, '/test-settings-naturalBreaksManager.json'), { force: true })
      settings = null
    }
  })
})
