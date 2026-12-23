# Contributing

Breaksmith is a fork of Stretchly (https://github.com/hovancik/stretchly). Read [README.md](README.md) first.

- Use JavaScript ESM and StandardJS (two spaces, no semicolons). Prefer small changes that reuse existing code.
- Keep upstream merges easy: leave internal names such as `window.stretchly`, `exposeStretchly` and the `Stretchly:` log prefix as they are. Anything a user sees says Breaksmith.
- Windows is the main target. Do not break macOS or Linux on purpose.
- For scheduling or settings changes, trace timing, captured settings, cancellation and reinitialization first.
- New interface texts go into every selectable language in `app/locales`; `test/translations.js` checks this.
- Run `npm run lint` and `npm test`. Add user-facing changes to `CHANGELOG.md`.
- Keep `LICENSE-STRETCHLY` and the credits in `THIRD-PARTY-NOTICES.md`.
