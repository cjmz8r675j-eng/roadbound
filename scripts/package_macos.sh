#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
STAGE="$(mktemp -d "${TMPDIR:-/tmp}/roadbound-build.XXXXXXXX")"
APP_DIR="$STAGE/Roadbound Ultra.app"
DEST="$ROOT_DIR/dist/Roadbound Ultra.app"
FRAMEWORKS_DIR="$APP_DIR/Contents/Frameworks"
SDL2_LIB="/opt/homebrew/opt/sdl2-compat/lib/libSDL2-2.0.0.dylib"
SDL3_LIB="/opt/homebrew/opt/sdl3/lib/libSDL3.dylib"

export PKG_CONFIG_PATH="${PKG_CONFIG_PATH:-/opt/homebrew/opt/sdl2/lib/pkgconfig}"
export LIBRARY_PATH="${LIBRARY_PATH:-/opt/homebrew/lib}"
cargo build --manifest-path "$ROOT_DIR/Cargo.toml" --release
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources" "$FRAMEWORKS_DIR"
cp "$ROOT_DIR/target/release/roadbound" "$APP_DIR/Contents/MacOS/Roadbound Ultra"
chmod +x "$APP_DIR/Contents/MacOS/Roadbound Ultra"
install -m 755 "$SDL2_LIB" "$FRAMEWORKS_DIR/libSDL2-2.0.0.dylib"
# sdl2-compat opens SDL3 at runtime via @loader_path, outside the static link map.
install -m 755 "$SDL3_LIB" "$FRAMEWORKS_DIR/libSDL3.dylib"
install_name_tool -id "@rpath/libSDL3.dylib" "$FRAMEWORKS_DIR/libSDL3.dylib"
install_name_tool -id "@rpath/libSDL2-2.0.0.dylib" "$FRAMEWORKS_DIR/libSDL2-2.0.0.dylib"
install_name_tool -change "$SDL2_LIB" "@rpath/libSDL2-2.0.0.dylib" "$APP_DIR/Contents/MacOS/Roadbound Ultra"
install_name_tool -add_rpath "@loader_path/../Frameworks" "$APP_DIR/Contents/MacOS/Roadbound Ultra"

cp "$ROOT_DIR/scripts/Info.plist" "$APP_DIR/Contents/Info.plist"
cp /opt/homebrew/opt/sdl2-compat/LICENSE.txt "$APP_DIR/Contents/Resources/SDL2-compat.txt"
cp /opt/homebrew/opt/sdl3/LICENSE.txt "$APP_DIR/Contents/Resources/SDL3.txt"

xattr -d com.apple.FinderInfo "$APP_DIR" 2>/dev/null || true
codesign --force --sign - "$FRAMEWORKS_DIR/libSDL3.dylib"
codesign --force --sign - "$FRAMEWORKS_DIR/libSDL2-2.0.0.dylib"
codesign --force --deep --sign - "$APP_DIR" >/dev/null
codesign --verify --deep --strict "$APP_DIR"

mkdir -p "$ROOT_DIR/dist"
ditto --norsrc "$APP_DIR" "$DEST"
codesign --verify --deep "$DEST"
echo "Created $DEST"
