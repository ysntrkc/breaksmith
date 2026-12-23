import { createRequire } from 'node:module'
import log from 'electron-log/main.js'

const SYSTEM_EXECUTION_STATE = 16
const ES_DISPLAY_REQUIRED = 0x2

let readExecutionState

function loadExecutionState () {
  if (process.platform !== 'win32') return () => 0
  try {
    const koffi = createRequire(import.meta.url)('koffi')
    const callNtPowerInformation = koffi.load('powrprof.dll')
      .func('int32 __stdcall CallNtPowerInformation(int, void *, uint32, _Out_ uint32 *, uint32)')
    return () => {
      const state = [0]
      return callNtPowerInformation(SYSTEM_EXECUTION_STATE, null, 0, state, 4) === 0 ? state[0] : 0
    }
  } catch (error) {
    log.error('Stretchly: cannot detect playing videos', error)
    return () => 0
  }
}

// Video players and calls ask Windows to keep the display on while they play.
function isDisplayInUse () {
  readExecutionState ??= loadExecutionState()
  return (readExecutionState() & ES_DISPLAY_REQUIRED) !== 0
}

export default isDisplayInUse
