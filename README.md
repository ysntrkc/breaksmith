# Breaksmith

<img src="graphics/app-icon.svg" align="right" width="128" alt="Breaksmith logo">

Breaksmith is a break reminder for your computer, based on [Stretchly](https://github.com/hovancik/stretchly) by Jan Hovancik. It adds finer control over break lengths and over which monitor shows the breaks.

- **Break interval:** 5-180 minutes, in steps of 5 minutes
- **Short breaks:** 5-600 seconds, in steps of 5 seconds
- **Long breaks:** 10 seconds to 1 hour, in steps of 10 seconds, or turned off
- **Monitors:** all, primary only, secondary only, or the one with the cursor. If the chosen monitor is unplugged, breaks move to the primary one until it is back.

Breaksmith can be installed next to Stretchly. It has its own settings folder, and the Welcome window can import your Stretchly settings. Quit one of the two apps, or both will remind you.

## Install on Windows

Download `Breaksmith-Setup-*.exe` from [Releases](https://github.com/ysntrkc/breaksmith/releases). The installer is not signed, so Windows SmartScreen may ask you to confirm it.

Test builds of `main` and of pull requests are attached to each [Windows build](https://github.com/ysntrkc/breaksmith/actions/workflows/windows-build.yml) run.

## Settings

Right-click the tray icon to open Preferences. More options are described in [docs/configuration.md](docs/configuration.md). Run `breaksmith help` in a terminal for the command line options.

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

Pushing a `v*` tag builds the Windows installer and attaches it to a draft release.

To take in newer Stretchly versions, merge its `trunk` branch. Internal names such as `window.stretchly` and the `Stretchly:` log prefix are kept in the code to make those merges easier.

## License

[AGPL-3.0-only](LICENSE). Parts from Stretchly are Copyright (c) 2016-, Jan Hovancik, under the [BSD 2-Clause license](LICENSE-STRETCHLY). Sounds, fonts and other components are listed in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
