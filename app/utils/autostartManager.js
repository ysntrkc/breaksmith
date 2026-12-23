import log from 'electron-log/main.js'
import AutoLaunch from 'auto-launch'
import FlatpakPortalManager from './flatpakPortalManager.js'
import { insideFlatpak } from './utils.js'

class AutostartManager {
  constructor ({
    app,
    settings
  }) {
    this.app = app

    this.isFlatpak = insideFlatpak()

    if (this.isFlatpak) {
      this.flatpakPortalManager = new FlatpakPortalManager(settings)
    } else if (process.platform === 'linux') {
      this.nativeAutoLauncher = new AutoLaunch({ name: 'breaksmith' })
    }
  }

  async setAutostartEnabled (value) {
    log.info(`Stretchly: setting autostart to ${value} on ${process.platform}${this.isFlatpak ? ' (Flatpak)' : ''}`)

    if (this.isFlatpak) {
      await (value ? this.flatpakPortalManager.enableAutostart() : this.flatpakPortalManager.disableAutostart())
    } else if (process.platform === 'linux') {
      await (value ? this.nativeAutoLauncher.enable() : this.nativeAutoLauncher.disable())
    } else {
      this.app.setLoginItemSettings({ openAtLogin: value })
    }
  }

  async autoLaunchStatus () {
    if (this.isFlatpak) {
      return await this.flatpakPortalManager.isAutostartEnabled()
    } else if (process.platform === 'linux') {
      return await this.nativeAutoLauncher.isEnabled()
    } else {
      return this.app.getLoginItemSettings().openAtLogin
    }
  }

  disconnect () {
    if (this.flatpakPortalManager) {
      this.flatpakPortalManager.disconnect()
    }
  }
}

export default AutostartManager
