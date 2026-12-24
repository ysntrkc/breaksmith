import 'chai/register-should'
import { planBreaks, timelineLength } from '../app/utils/rhythm.js'
import { formatCountdown } from '../app/utils/breakView.js'

const MINUTE = 60000

describe('rhythm', () => {
  const plan = {
    miniBreak: true,
    longBreak: true,
    miniBreakInterval: 10 * MINUTE,
    miniBreakDuration: MINUTE,
    longBreakDuration: 5 * MINUTE,
    every: 3
  }

  describe('planBreaks', () => {
    it('makes every Nth break a long one and counts break time', () => {
      planBreaks(plan, 60 * MINUTE).should.deep.equal([
        { type: 'mini', at: 10 * MINUTE },
        { type: 'mini', at: 21 * MINUTE },
        { type: 'long', at: 32 * MINUTE },
        { type: 'mini', at: 47 * MINUTE },
        { type: 'mini', at: 58 * MINUTE }
      ])
    })

    it('plans nothing without a positive interval', () => {
      planBreaks({ ...plan, miniBreakInterval: 0 }, 60 * MINUTE).should.deep.equal([])
      planBreaks({ ...plan, miniBreakInterval: -5 * MINUTE }, 60 * MINUTE).should.deep.equal([])
    })

    it('plans only the enabled type', () => {
      planBreaks({ ...plan, longBreak: false }, 25 * MINUTE).map(({ type }) => type).should.deep.equal(['mini', 'mini'])
      planBreaks({ ...plan, miniBreak: false }, 70 * MINUTE).should.deep.equal([
        { type: 'long', at: 30 * MINUTE },
        { type: 'long', at: 65 * MINUTE }
      ])
    })
  })

  it('shows at least two hours and always one long break', () => {
    timelineLength(plan).should.equal(120 * MINUTE)
    timelineLength({ miniBreakInterval: 60 * MINUTE, every: 4 }).should.equal(276 * MINUTE)
  })

  it('formats the countdown', () => {
    formatCountdown(20000).should.equal('0:20')
    formatCountdown(299500).should.equal('5:00')
    formatCountdown(3600000).should.equal('1:00:00')
    formatCountdown(0).should.equal('0:00')
  })
})
