import 'chai/register-should'
import { durationSettings, snapToStep, nextStep, toShown, toSaved } from '../app/utils/durationSettings.js'

const { miniBreakInterval, miniBreakDuration, longBreakDuration } = durationSettings

describe('durationSettings', () => {
  it('rounds typed values to the nearest step', () => {
    snapToStep(miniBreakInterval, 23).should.equal(25)
    snapToStep(miniBreakInterval, 22).should.equal(20)
    snapToStep(miniBreakDuration, 12).should.equal(10)
    snapToStep(longBreakDuration, 94).should.equal(90)
  })

  it('keeps typed values inside the range', () => {
    snapToStep(miniBreakInterval, 0).should.equal(5)
    snapToStep(miniBreakInterval, 999).should.equal(180)
    snapToStep(miniBreakDuration, -5).should.equal(5)
    snapToStep(longBreakDuration, 4000).should.equal(3600)
  })

  it('moves one step and stops at the limits', () => {
    nextStep(miniBreakDuration, 20, 1).should.equal(25)
    nextStep(miniBreakDuration, 20, -1).should.equal(15)
    nextStep(miniBreakDuration, 5, -1).should.equal(5)
    nextStep(miniBreakInterval, 180, 1).should.equal(180)
  })

  it('moves a hand-edited value to the neighbouring step', () => {
    nextStep(longBreakDuration, 25, 1).should.equal(30)
    nextStep(longBreakDuration, 25, -1).should.equal(20)
  })

  it('shows the Long break interval as every nth break', () => {
    toShown('longBreakInterval', 3).should.equal(4)
    toSaved('longBreakInterval', 4).should.equal(3)
    toShown('miniBreakInterval', 600000).should.equal(10)
    toSaved('miniBreakInterval', 10).should.equal(600000)
  })
})
