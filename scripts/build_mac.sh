#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT_DIR"

cargo build --release

APP_DIR="/Applications/Meja Digital.app"
[ -w "/Applications" ] || APP_DIR="$HOME/Applications/Meja Digital.app"

mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources"
cp "target/release/meja-digital" "$APP_DIR/Contents/MacOS/MejaDigital"
cp "scripts/Info.plist" "$APP_DIR/Contents/Info.plist"

codesign --force --sign - "$APP_DIR"
xattr -dr com.apple.quarantine "$APP_DIR" || true

pkill -x MejaDigital || true
open "$APP_DIR"
sleep 1
pgrep -x MejaDigital
