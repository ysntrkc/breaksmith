import { screen } from 'electron'
import log from 'electron-log/main.js'

class DisplayManager {
  constructor (settings) {
    this.settings = settings
  }

  getDisplayCount () {
    return screen.getAllDisplays().length
  }

  getSecondaryDisplay () {
    const primaryId = screen.getPrimaryDisplay().id
    return screen.getAllDisplays().find(display => display.id !== primaryId)
  }

  getDisplayByKey (key) {
    return screen.getAllDisplays().find(display => `id:${display.id}` === key)
  }

  listDisplays () {
    const primaryId = screen.getPrimaryDisplay().id
    return screen.getAllDisplays().map(({ id, label, bounds }) => ({
      key: `id:${id}`,
      label,
      width: bounds.width,
      height: bounds.height,
      primary: id === primaryId
    }))
  }

  getTargetDisplay (displayID = -1) {
    let targetScreen

    // If not using all screens, check screen preference
    if (!this.settings.get('allScreens')) {
      const screenSetting = this.settings.get('screen')
      if (screenSetting === 'primary') {
        targetScreen = screen.getPrimaryDisplay()
      } else if (screenSetting === 'cursor') {
        targetScreen = screen.getDisplayNearestPoint(screen.getCursorScreenPoint())
      } else if (screenSetting === 'secondary') {
        targetScreen = this.getSecondaryDisplay() ?? screen.getPrimaryDisplay()
      } else if (String(screenSetting).startsWith('id:')) {
        targetScreen = this.getDisplayByKey(screenSetting) ?? screen.getPrimaryDisplay()
      } else {
        displayID = parseInt(screenSetting)
      }
    }

    // If we already have a target screen from settings, return it
    if (targetScreen) {
      return targetScreen
    }

    // Handle displayID-based selection
    if (displayID === -1) {
      targetScreen = screen.getDisplayNearestPoint(screen.getCursorScreenPoint())
    } else if (displayID >= this.getDisplayCount() || displayID < 0) {
      log.warn(`Stretchly: invalid displayID ${displayID}, falling back to cursor display`)
      targetScreen = screen.getDisplayNearestPoint(screen.getCursorScreenPoint())
    } else {
      const screens = screen.getAllDisplays()
      targetScreen = screens[displayID]
    }

    return targetScreen
  }

  getDisplayBounds (displayID = -1) {
    return this.getTargetDisplay(displayID).bounds
  }

  getDisplayX (displayID = -1, width = 800, fullscreen = false) {
    const bounds = this.getDisplayBounds(displayID)
    if (fullscreen) {
      return Math.floor(bounds.x)
    } else {
      return Math.floor(bounds.x + ((bounds.width - width) / 2))
    }
  }

  getDisplayY (displayID = -1, height = 600, fullscreen = false) {
    const bounds = this.getDisplayBounds(displayID)
    if (fullscreen) {
      return Math.floor(bounds.y)
    } else {
      return Math.floor(bounds.y + ((bounds.height - height) / 2))
    }
  }

  getDisplayWidth (displayID = -1) {
    const bounds = this.getDisplayBounds(displayID)
    return Math.floor(bounds.width)
  }

  getDisplayHeight (displayID = -1) {
    const bounds = this.getDisplayBounds(displayID)
    return Math.floor(bounds.height)
  }

  getWindowPosition (displayID = -1, { width = 800, height = 600, fullscreen = false } = {}) {
    return {
      x: this.getDisplayX(displayID, width, fullscreen),
      y: this.getDisplayY(displayID, height, fullscreen),
      width: fullscreen ? this.getDisplayWidth(displayID) : width,
      height: fullscreen ? this.getDisplayHeight(displayID) : height
    }
  }

  getContentDisplayId () {
    const setting = this.settings.get('breakContentScreen')
    if (setting === 'all') return -1

    let target
    if (setting === 'primary') {
      target = screen.getPrimaryDisplay()
    } else if (setting === 'cursor') {
      target = screen.getDisplayNearestPoint(screen.getCursorScreenPoint())
    }

    const index = target
      ? screen.getAllDisplays().findIndex(d => d.id === target.id)
      : parseInt(setting)

    if (!Number.isInteger(index) || index < 0 || index >= this.getDisplayCount()) {
      log.warn(`Stretchly: invalid breakContentScreen "${setting}", showing break content on all screens`)
      return -1
    }

    return index
  }
}

export default DisplayManager
