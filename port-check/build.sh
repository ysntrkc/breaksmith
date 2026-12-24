#!/bin/bash
# Builds 2.0.0 and 2.0.1 that take updates from this machine, signed with a key made just now.
set -e
bundles=$1
npx tauri signer generate -w "$RUNNER_TEMP/key" -p test --ci >/dev/null
export TAURI_SIGNING_PRIVATE_KEY=$(cat "$RUNNER_TEMP/key") TAURI_SIGNING_PRIVATE_KEY_PASSWORD=test
node -e '
  const fs = require("fs")
  const pubkey = fs.readFileSync(process.argv[1] + ".pub", "utf8").trim()
  fs.writeFileSync("check.conf.json", JSON.stringify({
    bundle: { createUpdaterArtifacts: true },
    plugins: { updater: { pubkey, endpoints: ["http://127.0.0.1:8123/latest.json"], dangerousInsecureTransportProtocol: true } }
  }))' "$RUNNER_TEMP/key"
mkdir -p old new
collect() {
  cp src-tauri/target/release/bundle/nsis/*-setup.exe* "$1/" 2>/dev/null || true
  cp src-tauri/target/release/bundle/dmg/*.dmg "$1/" 2>/dev/null || true
  cp src-tauri/target/release/bundle/macos/*.app.tar.gz* "$1/" 2>/dev/null || true
  rm -rf src-tauri/target/release/bundle
}
npx tauri build --bundles $bundles --config check.conf.json
collect old
sed -i.bak 's/^version = "2.0.0"/version = "2.0.1"/' src-tauri/Cargo.toml
npx tauri build --bundles $bundles --config check.conf.json
collect new
ls -l old new
