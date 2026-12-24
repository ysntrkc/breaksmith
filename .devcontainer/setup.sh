set -eu

. "$NVM_DIR/nvm.sh" --no-use
nvm install
nvm alias default "$(nvm current)"
npm i -g npm
npm ci
curl --proto '=https' -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
