import 'chai/register-should'
import { planBreaks, timelineLength, breakSegments } from '../app/utils/rhythm.js'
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

  describe('breakSegments', () => {
    const now = 1000 * MINUTE
    const settings = { ...plan, longBreakInterval: 2 }
    const segments = (type, breakNumber, changes = {}, starts = {}) =>
      breakSegments({ type, breakNumber, starts, now, settings: { ...settings, ...changes } })

    it('shows past, current and coming breaks up to the long one', () => {
      segments('mini', 2, {}, { 1: 989 * MINUTE }).should.deep.equal([
        { state: 'past', type: 'mini', time: 989 * MINUTE },
        { state: 'now', type: 'mini', time: now },
        { state: 'next', type: 'long', time: 1011 * MINUTE }
      ])
    })

    it('leaves the time of an unknown past break empty', () => {
      (segments('mini', 2)[0].time === null).should.equal(true)
    })

    it('ends a long break with the next mini break', () => {
      segments('long', 3).map(({ state, type }) => `${state} ${type}`)
        .should.deep.equal(['past mini', 'past mini', 'now long', 'next mini'])
      segments('long', 3)[3].time.should.equal(1015 * MINUTE)
    })

    it('starts over after a long break', () => {
      segments('mini', 4).map(({ state }) => state).should.deep.equal(['now', 'next', 'next'])
    })

    it('shows only the next break when one type is off', () => {
      segments('mini', 5, { longBreak: false }).should.deep.equal([
        { state: 'now', type: 'mini', time: now },
        { state: 'next', type: 'mini', time: 1011 * MINUTE }
      ])
      segments('long', 3, { miniBreak: false })[1].should.deep.equal({ state: 'next', type: 'long', time: 1035 * MINUTE })
    })

    it('shows only the current break when it was started out of turn', () => {
      segments('long', 1).should.deep.equal([{ state: 'now', type: 'long', time: now }])
    })
  })

  it('formats the countdown', () => {
    formatCountdown(20000).should.equal('0:20')
    formatCountdown(299500).should.equal('5:00')
    formatCountdown(3600000).should.equal('1:00:00')
    formatCountdown(0).should.equal('0:00')
  })
})
