# Contributing

Breaksmith is a fork of Stretchly (https://github.com/hovancik/stretchly). Read [README.md](README.md) first.

- The app is Rust (`src-tauri`), its windows are JavaScript ESM in StandardJS style (`app`, two spaces, no semicolons). `ui/bridge.js` connects the two. Prefer small changes that reuse existing code.
- Anything a user sees says Breaksmith.
- Windows, macOS and Linux are supported. On Linux, try window changes on GNOME with Wayland.
- For scheduling or settings changes, trace timing, captured settings, cancellation and reinitialization first.
- New interface texts go into every selectable language in `app/locales`; `test/translations.js` checks this.
- Run `npm run lint`, `npm test` and `npm run test:rust`. Add user-facing changes to `CHANGELOG.md`.
- Keep `LICENSE-STRETCHLY` and the credits in `THIRD-PARTY-NOTICES.md`.
