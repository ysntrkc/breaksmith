# Breaksmith

<img src="graphics/app-icon.svg" align="right" width="128" alt="Breaksmith logo">

Breaksmith is a break reminder for your computer, based on [Stretchly](https://github.com/hovancik/stretchly) by Jan Hovancik. It adds finer control over when breaks come, how long they last and which monitor shows them.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="graphics/screenshots/preferences-dark.png">
  <img src="graphics/screenshots/preferences-light.png" width="720" alt="Schedule page of Preferences with a timeline of short and long breaks">
</picture>

<img src="graphics/screenshots/break.png" width="720" alt="Short break with an idea, a countdown and the times of the next breaks">

- **Break interval:** 5-180 minutes, in steps of 5 minutes
- **Short breaks:** 5-600 seconds, in steps of 5 seconds
- **Long breaks:** 10 seconds to 1 hour, in steps of 10 seconds, as every 2nd to 31st break, or turned off
- **Monitors:** all, primary only, secondary only, or the one with the cursor. If the chosen monitor is unplugged, breaks move to the primary one until it is back.
- **Languages:** 51, including the texts added by Breaksmith

Breaksmith can be installed next to Stretchly. It has its own settings folder, and the Welcome window can import your Stretchly settings. Quit one of the two apps, or both will remind you.

## Install on Windows

Download `Breaksmith-Setup-*.exe` from [Releases](https://github.com/ysntrkc/breaksmith/releases). It is about 7 MB. Breaksmith needs Microsoft Edge WebView2, which is part of Windows 11 and current Windows 10; the installer downloads it if it is missing. The installer is not signed, so Windows SmartScreen may ask you to confirm it.

To try the latest changes, open a [Windows build](https://github.com/ysntrkc/breaksmith/actions/workflows/windows-build.yml) run and download `breaksmith-setup`, or `breaksmith-portable` to run it without installing. This needs a GitHub account.

## Install on a Mac

1. Download `Breaksmith-*-mac-arm64.dmg` for Apple Silicon (M1 and later) or `Breaksmith-*-mac-x64.dmg` for Intel from [Releases](https://github.com/ysntrkc/breaksmith/releases). To try the latest changes, open a [Mac build](https://github.com/ysntrkc/breaksmith/actions/workflows/mac-build.yml) run and download `breaksmith-mac-apple-silicon` or `breaksmith-mac-intel`.
2. Open the file and drag Breaksmith to Applications.
3. Open Breaksmith. The app is not notarized by Apple, so macOS blocks it the first time. Close the message, go to System Settings → Privacy & Security, scroll down and click **Open Anyway** next to Breaksmith.

Breaksmith lives in the menu bar and has no Dock icon.

## Install on Linux

Download the package for your system from [Releases](https://github.com/ysntrkc/breaksmith/releases). Each is about 9 MB and for 64-bit Intel and AMD computers.

- **Ubuntu 22.04, Debian 12, Linux Mint 21 and later:** `Breaksmith-*-linux-x64.deb`. Open it with the software app, or run `sudo apt install ./Breaksmith-*-linux-x64.deb` in its folder.
- **Fedora:** `Breaksmith-*-linux-x64.rpm`. Run `sudo dnf install ./Breaksmith-*-linux-x64.rpm`.

To try the latest changes, open a [Linux build](https://github.com/ysntrkc/breaksmith/actions/workflows/linux-build.yml) run and download `breaksmith-linux`.

What is different on Linux:

- GNOME shows tray icons only with the [AppIndicator extension](https://extensions.gnome.org/extension/615/appindicator-support/), which Ubuntu already has. Without it, open Breaksmith again from the app list to get to Preferences.
- Shortcuts that should work in every app do not on Wayland; they only work while the active window uses X11. Use the tray menu instead.
- On Wayland, the monitor "with the cursor" can be the wrong one, because apps are not told where the cursor is. Choose the primary or another monitor instead.

## Updates

When a new version is out, Breaksmith asks whether to install it, marks its icon with a dot and adds an item to its menu. One click downloads the update, checks its signature, installs it and restarts Breaksmith. Linux asks for your password first. The portable version opens the download page instead.

## Settings

Click the tray icon (right-click on Windows) and choose Preferences. More options are described in [docs/configuration.md](docs/configuration.md). Run `breaksmith help` in a terminal for the command line options.

A changed duration applies from the next scheduled break.

The Statistics page shows the breaks of each week and day. They are kept only on your computers.

## Development

The app is written in Rust with [Tauri](https://tauri.app) (`src-tauri`); its windows are HTML pages (`app`, `ui`). Use the Node.js version in `.nvmrc`, a stable [Rust](https://rustup.rs) and the [system libraries Tauri needs](https://tauri.app/start/prerequisites/). On Linux, also install `libasound2-dev`.

```sh
npm install
npm start           # run the app
npm test            # test the pages and translations
npm run test:rust   # test the app
npm run lint        # check the code style
npm run build       # build installers into src-tauri/target/release/bundle/
```

### Releases

1. Set the same version in `package.json` and `src-tauri/Cargo.toml`, and push a `v*` tag. This builds the Windows, Mac and Linux versions and attaches them to a draft release.
2. Try the draft, then publish it. Installed apps are offered the update from then on.

Updates are signed. The private key is only in the repository secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` and with the maintainer; the public key is in `src-tauri/tauri.conf.json`. Installed apps accept no update signed with another key, so keep a backup of it.

See [CONTRIBUTING.md](CONTRIBUTING.md) before sending a change.

## Contact

Breaksmith is made by [ysntrkc](https://github.com/ysntrkc). Write to [yasintarakci42@gmail.com](mailto:yasintarakci42@gmail.com), or open an [issue](https://github.com/ysntrkc/breaksmith/issues) for bugs and ideas.

## License

[AGPL-3.0-only](LICENSE). Parts from Stretchly are Copyright (c) 2016-, Jan Hovancik, under the [BSD 2-Clause license](LICENSE-STRETCHLY). Sounds, fonts and other components are listed in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
