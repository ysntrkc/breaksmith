import EventEmitter from 'events'
import log from 'electron-log/main.js'
import { desktopIdle } from 'node-desktop-idle-v2'
import { powerMonitor } from 'electron'
import isDisplayInUse from './displayInUse.js'

const ASKING_CHECK_INTERVAL = 500

class NaturalBreaksManager extends EventEmitter {
  constructor (settings, isCounting = () => true) {
    super()
    this.settings = settings
    this.isCounting = isCounting
    this.usingNaturalBreaks = settings.get('naturalBreaks')
    this.naturalBreaksCheckInterval = settings.get('naturalBreaksCheckInterval')
    this.timer = null
    this.state = 'present'
    // Once powerMonitor reports a non-zero idle time we know it works on this
    // platform. From then on a 0 means "user is active", not "unsupported".
    this.powerMonitorWorks = false
    if (this.usingNaturalBreaks) {
      this.start()
    }
  }

  start () {
    if (this.timer) return
    this.usingNaturalBreaks = true
    this.lastPresentAt = Date.now()
    this.lastIdleTime = 0
    desktopIdle.startMonitoring()
    this._checkEvery(this.naturalBreaksCheckInterval)
    log.info('Stretchly: starting Idle time monitoring')
  }

  stop () {
    if (!this.timer) return
    this._stopAsking()
    this.usingNaturalBreaks = false
    this.state = 'present'
    clearInterval(this.timer)
    this.timer = null
    desktopIdle.stopMonitoring()
    log.info('Stretchly: stopping Idle time monitoring')
  }

  get isOnNaturalBreak () {
    return this.state !== 'present'
  }

  get isSchedulerCleared () {
    return this.state === 'away'
  }

  get idleTime () {
    if (this.usingNaturalBreaks) {
      return this._idleSeconds(powerMonitor.getSystemIdleTime(), () => desktopIdle.getIdleTime()) * 1000
    } else {
      return 0
    }
  }

  _idleSeconds (powerMonitorSeconds, getFallbackSeconds) {
    if (powerMonitorSeconds > 0) {
      if (!this.powerMonitorWorks) {
        this.powerMonitorWorks = true
        log.info('Stretchly: powerMonitor idle time works, not using desktopIdle fallback')
      }
      return powerMonitorSeconds
    }
    return this.powerMonitorWorks ? 0 : getFallbackSeconds()
  }

  _isLocked () {
    return powerMonitor.getSystemIdleState(1) === 'locked'
  }

  _isDisplayInUse () {
    return isDisplayInUse()
  }

  _checkEvery (interval) {
    clearInterval(this.timer)
    this.timer = setInterval(() => this._check(), interval)
  }

  _check () {
    const now = Date.now()
    const idleTime = this.idleTime
    const hadInput = idleTime < this.lastIdleTime
    this.lastIdleTime = idleTime

    if (this.state === 'away') {
      if (hadInput) {
        const awayTime = now - this.lastPresentAt
        this._setPresent(now)
        this.emit('naturalBreakFinished', awayTime)
      } else {
        this.emit('clearBreakScheduler')
      }
      return
    }

    if (this._isDisplayInUse()) {
      this._stopAsking()
      this._setPresent(now)
      return
    }

    // A running break hides the question, but says nothing about the user being here.
    if (!this.isCounting()) {
      this._stopAsking()
      return
    }

    if (this.state === 'asking') {
      if (hadInput) {
        log.info('Stretchly: user is still here')
        this._stopAsking()
        this._setPresent(now)
      } else if (this._isLocked() || now - this.askedAt >= this.settings.get('naturalBreaksAnswerTime')) {
        this._leave()
      }
      return
    }

    this.lastPresentAt = Math.max(this.lastPresentAt, now - idleTime)
    if (now - this.lastPresentAt > this.settings.get('naturalBreaksInactivityResetTime')) {
      if (this.settings.get('naturalBreaksAsk') && !this._isLocked()) {
        this._ask(now)
      } else {
        this._leave()
      }
    }
  }

  _setPresent (now) {
    this.state = 'present'
    this.lastPresentAt = now
  }

  _ask (now) {
    this.state = 'asking'
    this.askedAt = now
    this._checkEvery(ASKING_CHECK_INTERVAL)
    log.info('Stretchly: asking if the user is still here')
    this.emit('askingStarted')
  }

  _stopAsking () {
    if (this.state !== 'asking') return
    this.state = 'present'
    this._checkEvery(this.naturalBreaksCheckInterval)
    this.emit('askingFinished')
  }

  _leave () {
    this._stopAsking()
    this.state = 'away'
    this.emit('clearBreakScheduler', true)
  }
}

export default NaturalBreaksManager
