import { replaceRemovedSounds } from '../app/utils/removedSounds'
import { afterEach, beforeEach, expect } from 'vitest'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

describe('replaceRemovedSounds', () => {
  let userData

  beforeEach(() => { userData = mkdtempSync(join(tmpdir(), 'breaksmith-sounds-')) })
  afterEach(() => rmSync(userData, { recursive: true, force: true }))

  const settingsWith = sounds => new Map(Object.entries(sounds))

  it('gives settings with a removed sound the default one and keeps the rest', () => {
    const settings = settingsWith({
      miniBreakStartSound: 'silence',
      miniBreakEndSound: 'wind-chime',
      longBreakStartSound: 'my-sound',
      longBreakEndSound: 'reverie'
    })
    replaceRemovedSounds(settings, userData)
    expect(Object.fromEntries(settings)).toEqual({
      miniBreakStartSound: 'silence',
      miniBreakEndSound: 'wind-chime',
      longBreakStartSound: 'my-sound',
      longBreakEndSound: 'crystal-glass'
    })
  })

  it('keeps the setting when the user has their own file with that name', () => {
    mkdirSync(join(userData, 'audio'))
    writeFileSync(join(userData, 'audio', 'reverie.wav'), '')
    const settings = settingsWith({ longBreakEndSound: 'reverie' })
    replaceRemovedSounds(settings, userData)
    expect(settings.get('longBreakEndSound')).toBe('reverie')
  })
})
