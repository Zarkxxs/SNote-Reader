#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
export ANDROID_HOME="${ANDROID_SDK_ROOT:-${ANDROID_HOME:-$HOME/Android/Sdk}}"
gradle="${GRADLE_BIN:-}"
if [[ -z "$gradle" ]]; then
    gradle="$(command -v gradle || true)"
fi
if [[ -z "$gradle" && -d "$HOME/.gradle/wrapper/dists" ]]; then
    gradle="$(find "$HOME/.gradle/wrapper/dists" -path '*/gradle-9.5.0/bin/gradle' -print -quit)"
fi
if [[ -z "$gradle" ]]; then
    echo "Install Gradle 9.5 or set GRADLE_BIN to its executable." >&2
    exit 1
fi
if [[ "${1:-}" == "--check" ]]; then
    "$gradle" --no-daemon compileDebugJavaWithJavac
    exit
fi
mkdir -p build
temp="$(mktemp -d)"
trap 'rm -rf "$temp"' EXIT
mkdir -p "$temp/assets/reader"
cp reader/* "$temp/assets/reader/"
if [[ -n "${SDOCX_WASM_DIR:-}" ]]; then
    wasm="$(realpath "$SDOCX_WASM_DIR")"
else
    npm pack @twango/sdocx@1.2.1 --pack-destination "$temp" --cache "$temp/npm" --fetch-retries=0
    node -e '
      const hash = require("node:crypto").createHash("sha512");
      hash.update(require("node:fs").readFileSync(process.argv[1]));
      if (hash.digest("base64") !== "I6BiXgG+KNQv45giwVA/vrxuju8JYfrJQjwDFRlyx6CZxv0FIhGMrB455orxDw8VSzA6zRsF84CCAOG6/SrtMA==") {
        throw new Error("Unexpected sdocx 1.2.1 package checksum");
      }
    ' "$temp/twango-sdocx-1.2.1.tgz"
    tar -xzf "$temp/twango-sdocx-1.2.1.tgz" -C "$temp" package/sdocx.js package/sdocx_bg.wasm
    wasm="$temp/package"
fi
cp "$wasm/sdocx.js" "$wasm/sdocx_bg.wasm" "$temp/assets/reader/"
if [[ ! -f build/debug.keystore ]]; then
    (umask 077; keytool -genkeypair -keystore build/debug.keystore -storepass android -keypass android \
        -alias androiddebugkey -dname 'CN=Notes Reader local build' -keyalg RSA -keysize 2048 -validity 10000)
fi
mkdir -p "$temp/jni"
if [[ "${SNOTE_CLASSIC_ONLY:-0}" != 1 ]]; then
    ndk="${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/27.2.12479018}"
    case "$(uname -s)" in
        Linux*) host=linux-x86_64; suffix="" ;;
        Darwin*) host=darwin-x86_64; suffix="" ;;
        MINGW*|MSYS*) host=windows-x86_64; suffix=".cmd" ;;
        *) echo "Unsupported NDK host"; exit 1 ;;
    esac
    linker="$ndk/toolchains/llvm/prebuilt/$host/bin/aarch64-linux-android24-clang$suffix"
    [[ -f "$linker" ]] || { echo "Set ANDROID_NDK_HOME or SNOTE_CLASSIC_ONLY=1"; exit 1; }
    export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$linker"
    export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"
    cargo build --release --locked --target aarch64-linux-android --manifest-path native/Cargo.toml --target-dir build/rust
    mkdir -p "$temp/jni/arm64-v8a"
    cp build/rust/aarch64-linux-android/release/libsnote_reader.so "$temp/jni/arm64-v8a/"
fi
"$gradle" --no-daemon -PnotesJni="$temp/jni" -PnotesAssets="$temp/assets" assembleDebug
tools="$(find "$ANDROID_HOME/build-tools" -mindepth 1 -maxdepth 1 -type d | sort -V | tail -1)"
apk="$(find build/outputs/apk/debug -maxdepth 1 -type f -name '*-debug.apk' -print -quit)"
"$tools/apksigner" verify "$apk"
cp "$apk" build/NotesReaderCloud.apk
