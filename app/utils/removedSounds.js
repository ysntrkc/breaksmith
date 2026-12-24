import { join } from 'node:path'
import { resolveLocalAudio } from './audioResolver.js'
import defaultSettings from './defaultSettings.js'

const REMOVED_SOUNDS = ['reverie']
const SOUND_SETTINGS = ['miniBreakStartSound', 'miniBreakEndSound', 'longBreakStartSound', 'longBreakEndSound']

// Older and imported Stretchly settings can name a sound the app no longer ships.
function replaceRemovedSounds (settings, userData) {
  for (const key of SOUND_SETTINGS) {
    const sound = settings.get(key)
    if (REMOVED_SOUNDS.includes(sound) && !resolveLocalAudio(join(userData, 'audio'), `${sound}.wav`)) {
      settings.set(key, defaultSettings.longBreakEndSound)
    }
  }
}

export { replaceRemovedSounds }
