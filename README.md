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

Download `Breaksmith-Setup-*.exe` from [Releases](https://github.com/ysntrkc/breaksmith/releases). It is about 105 MB, most of which is Electron. The installer is not signed, so Windows SmartScreen may ask you to confirm it.

Until the first release is out, or to try the latest changes, open a [Windows build](https://github.com/ysntrkc/breaksmith/actions/workflows/windows-build.yml) run and download `breaksmith-setup`, or `breaksmith-portable` to run it without installing. This needs a GitHub account.

## Install on a Mac

1. Download `Breaksmith-*-mac-arm64.dmg` for Apple Silicon (M1 and later) or `Breaksmith-*-mac-x64.dmg` for Intel from [Releases](https://github.com/ysntrkc/breaksmith/releases). Until the first release is out, open a [Mac build](https://github.com/ysntrkc/breaksmith/actions/workflows/mac-build.yml) run and download `breaksmith-mac-apple-silicon` or `breaksmith-mac-intel`.
2. Open the file and drag Breaksmith to Applications.
3. Open Breaksmith. The app is not notarized by Apple, so macOS blocks it the first time. Close the message, go to System Settings → Privacy & Security, scroll down and click **Open Anyway** next to Breaksmith.

Breaksmith lives in the menu bar and has no Dock icon. Breaks do not detect a playing video on a Mac yet, so the "Are you at your desk?" question can appear while you watch one.

## Settings

Click the tray icon (right-click on Windows) to open Preferences. More options are described in [docs/configuration.md](docs/configuration.md). Run `breaksmith help` in a terminal for the command line options.

A changed duration applies from the next scheduled break.

## Development

Use the Node.js version in `.nvmrc`.

```sh
npm install
npm start      # run the app
npm test       # run the tests
npm run lint   # check the code style
npm run dist   # build installers into dist/
```

Pushing a `v*` tag builds the Windows and Mac installers and attaches them to a draft release.

See [CONTRIBUTING.md](CONTRIBUTING.md) before sending a change.

To take in newer Stretchly versions, merge its `trunk` branch. Internal names such as `window.stretchly` and the `Stretchly:` log prefix are kept in the code to make those merges easier.

## Contact

Breaksmith is made by [ysntrkc](https://github.com/ysntrkc). Write to [yasintarakci42@gmail.com](mailto:yasintarakci42@gmail.com), or open an [issue](https://github.com/ysntrkc/breaksmith/issues) for bugs and ideas.

## License

[AGPL-3.0-only](LICENSE). Parts from Stretchly are Copyright (c) 2016-, Jan Hovancik, under the [BSD 2-Clause license](LICENSE-STRETCHLY). Sounds, fonts and other components are listed in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
