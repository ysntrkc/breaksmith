import 'chai/register-should'
import { toDay, weekStart, summarize, dayRange } from '../app/utils/statistics.js'

const MINUTE = 60000
const HOUR = 60 * MINUTE

const taken = { kind: 'mini', outcome: 'completed', length: MINUTE, postponed: false }
const long = { ...taken, kind: 'long', length: 5 * MINUTE, postponed: true }
const skipped = { ...taken, outcome: 'skipped', length: 10000 }
const putOff = { ...taken, outcome: 'postponed', length: 5000, postponed: true }
const away = { kind: 'away', outcome: 'away', length: 45 * MINUTE, postponed: false }

describe('statistics', () => {
  it('counts taken, skipped and postponed breaks', () => {
    summarize([taken, long, skipped, putOff]).should.deep.include({
      taken: 2, mini: 1, long: 1, skipped: 1, postponed: 2, rate: 0.66, time: 6 * MINUTE + 10000
    })
  })

  it('keeps time away out of the breaks', () => {
    const { away: count, awayTime, ...breaks } = summarize([taken, away, away])
    const { away: none, awayTime: noTime, ...without } = summarize([taken])
    breaks.should.deep.equal(without)
    ;[count, awayTime, none, noTime].should.deep.equal([2, 90 * MINUTE, 0, 0])
  })

  it('has no rate without breaks and 100% only without skipped ones', () => {
    ;(summarize([away, putOff]).rate === null).should.equal(true)
    summarize([...Array(999).fill(taken), skipped]).rate.should.equal(0.99)
    summarize([taken]).rate.should.equal(1)
  })

  it('knows the week of a day', () => {
    const day = toDay(new Date(2026, 11, 27, 23, 59)) // a Sunday
    day.should.equal(Date.UTC(2026, 11, 27) / (24 * HOUR))
    weekStart(day, 'tr').should.equal(day - 6)
    weekStart(day - 6, 'tr').should.equal(day - 6)
    weekStart(day, 'not a language').should.equal(day - 6)
  })

  it('shows the whole hours of a day, at least two', () => {
    dayRange([{ time: 9.5 * HOUR, length: MINUTE }]).should.deep.equal([9 * HOUR, 11 * HOUR])
    dayRange([{ time: 9 * HOUR, length: MINUTE }, { time: 17.8 * HOUR, length: HOUR / 2 }])
      .should.deep.equal([9 * HOUR, 19 * HOUR])
  })
})
