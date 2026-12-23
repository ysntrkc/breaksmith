import 'chai/register-should'
import { expect } from 'chai'
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { findStretchlyConfig, importStretchlyConfig } from '../app/utils/stretchlyImport.js'

describe('stretchlyImport', () => {
  let root, stretchly, userData

  beforeEach(() => {
    root = mkdtempSync(join(tmpdir(), 'breaksmith-import-'))
    stretchly = join(root, 'Stretchly')
    userData = join(root, 'Breaksmith')
    mkdirSync(join(stretchly, 'audio'), { recursive: true })
  })

  afterEach(() => rmSync(root, { recursive: true, force: true }))

  it('finds no config when Stretchly was never used', () => {
    expect(findStretchlyConfig({ appData: root })).to.equal(null)
  })

  it('imports settings and sounds without autostart and leaves Stretchly untouched', () => {
    const original = JSON.stringify({
      microbreakDuration: 30000,
      openAtLogin: true,
      isFirstRun: true,
      hideSyncPreferences: true,
      __internal__: { migrations: { version: '1.22.1' } }
    })
    writeFileSync(join(stretchly, 'config.json'), original)
    writeFileSync(join(stretchly, 'audio', 'mine.wav'), 'sound')

    importStretchlyConfig(findStretchlyConfig({ appData: root }), userData)

    JSON.parse(readFileSync(join(userData, 'config.json'), 'utf8')).should.deep.equal({
      microbreakDuration: 30000,
      openAtLogin: false,
      isFirstRun: false,
      _migratedOpenAtLogin: true,
      __internal__: { migrations: { version: '1.22.1' } }
    })
    readFileSync(join(userData, 'audio', 'mine.wav'), 'utf8').should.equal('sound')
    readFileSync(join(stretchly, 'config.json'), 'utf8').should.equal(original)
  })
})
