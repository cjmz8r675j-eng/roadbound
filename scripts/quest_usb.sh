#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
URL="http://127.0.0.1:8765/"
PORT=tcp:8765

if ! command -v adb >/dev/null 2>&1; then
    printf '%s\n' 'Install Google Android Platform-Tools first (Homebrew: brew install --cask android-platform-tools).' >&2
    exit 1
fi

if ! adb -d get-state >/dev/null 2>&1; then
    adb devices -l
    printf '%s\n' 'Connect the Quest by USB. Enable Quest Developer Mode and accept the USB debugging prompt inside the headset.' >&2
    exit 1
fi

quest="$(adb -d shell getprop ro.product.model | tr -d '\r')"
case "$quest" in
    *Quest*|*quest*) ;;
    *) printf 'The attached USB device does not identify itself as a Quest (%s).\n' "$quest" >&2; exit 1 ;;
esac

bridge_ready() {
    curl -fs --max-time 1 "$URL" | grep 'Roadbound Ultra VR' >/dev/null
}

if ! bridge_ready; then
    if pgrep -f 'Roadbound Ultra\.app/Contents/MacOS/Roadbound Ultra' >/dev/null; then
        printf '%s\n' 'In Roadbound press G and click the Quest USB bridge row, then run this script again.' >&2
        exit 1
    fi
    app="$ROOT/outputs/Roadbound Ultra.app"
    if [[ ! -d "$app" ]]; then
        app="$ROOT/dist/Roadbound Ultra.app"
    fi
    if [[ ! -d "$app" ]]; then
        printf '%s\n' 'Build Roadbound Ultra with scripts/package_macos.sh first.' >&2
        exit 1
    fi
    open "$app" --args --vr
    for _ in {1..30}; do
        if bridge_ready; then
            break
        fi
        sleep 0.5
    done
    if ! bridge_ready; then
        printf '%s\n' 'Roadbound did not start its VR bridge. Press G and click the Quest USB bridge row, then try again.' >&2
        exit 1
    fi
fi

adb -d reverse "$PORT" "$PORT"
if ! adb -d shell am start -a android.intent.action.VIEW -d "$URL" -p com.oculus.browser; then
    printf 'Open %s manually in Meta Quest Browser.\n' "$URL"
fi
printf 'Quest USB bridge ready. In Quest Browser, open %s and choose Enter VR.\n' "$URL"
