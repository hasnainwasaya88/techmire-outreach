#!/usr/bin/env bash
# Builds the latest main and swaps it in. Run as root on the VPS.
set -euo pipefail
source "$HOME/.cargo/env" 2>/dev/null || true
base=/opt/techmire
cd "$base/src"
git fetch --quiet origin main
git reset --quiet --hard origin/main
sha=$(git rev-parse --short HEAD)
npm ci --silent
npm run build
cargo build --release
release="$base/releases/$sha"
mkdir -p "$release"
cp target/release/techmire-outreach "$release/"
cp -r public database "$release/"
ln -sfn "$base/shared/storage" "$release/storage"
ln -sfn "$base/shared/.env" "$release/.env"
(cd "$release" && ./techmire-outreach migrate --force)
ln -sfn "$release" "$base/current"
systemctl restart techmire-web techmire-worker
ls -1dt "$base"/releases/* | tail -n +6 | xargs -r rm -rf
echo "Deployed $sha"
