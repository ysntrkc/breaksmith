import 'chai/register-should'
import { join } from 'path'
import { rm } from 'node:fs/promises'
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
})
