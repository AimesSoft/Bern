#!/bin/bash
# Build one framework's Hello World in release, as its own tools package
# it, and pack it for measuring:
#
#   benchmarks/build.sh <framework> <out>
#
# Frameworks: bern gpui dioxus tauri electron flutter react-native avalonia qt nsh exact
#
# Writes <out>/<framework>.tar.gz, the package with its symbolic links and
# modes, and <out>/<framework>.build.json: the framework's version, the
# package size and the program inside the package to start. Toolchains a
# runner lacks are installed into a temporary folder; nothing here touches
# the system beyond what Homebrew installs for Qt.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/.." && pwd)"
framework="$1"
mkdir -p "$2"
out="$(cd "$2" && pwd)"
work="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/bern-benchmarks/$framework"
rm -rf "$work"
mkdir -p "$work"

# What each case sets: the package whose size counts, the program to
# start, and the framework's version.
package=""
executable=""
version=""

rust_app() {
    cp -R "$here/apps/$1" "$work/app"
    if [ -d "$work/icons" ]; then cp -R "$work/icons" "$work/app/icons"; fi
    (cd "$work/app" && cargo build --release --quiet)
    package="$work/app/target/release/hello-$1"
    executable="$package"
}

case "$framework" in
bern)
    (cd "$root" && cargo run --quiet --release -p bern-cli -- build --manifest examples/hello/Bern.toml --target macos --release)
    package="$root/target/bern/macos/Hello.app"
    executable="$package/Contents/MacOS/Hello"
    version="$(cd "$root" && git describe --always --dirty)"
    ;;
gpui)
    rust_app gpui
    version="$(cd "$work/app" && cargo pkgid gpui | sed 's/.*[@#]//')"
    ;;
dioxus)
    rust_app dioxus
    version="$(cd "$work/app" && cargo pkgid dioxus | sed 's/.*[@#]//')"
    ;;
tauri)
    # Tauri embeds a window icon; any PNG does.
    mkdir -p "$work/icons"
    cp "$root/crates/bern-target-api/assets/icon/round-512.png" "$work/icons/icon.png"
    rust_app tauri
    version="$(cd "$work/app" && cargo pkgid tauri | sed 's/.*[@#]//')"
    ;;
electron)
    cp -R "$here/apps/electron" "$work/app"
    (cd "$work/app" && npm install --no-audit --no-fund --silent \
        && npx --no-install electron-packager . Hello --platform=darwin --arch="$(uname -m | sed 's/x86_64/x64/')" --out=out --overwrite --quiet)
    package="$(echo "$work"/app/out/Hello-darwin-*/Hello.app)"
    executable="$package/Contents/MacOS/Hello"
    version="$(node -p "require('$work/app/node_modules/electron/package.json').version")"
    ;;
flutter)
    if ! command -v flutter >/dev/null; then
        git clone --quiet --depth 1 --branch stable https://github.com/flutter/flutter.git "$work/sdk"
        export PATH="$work/sdk/bin:$PATH"
    fi
    flutter config --no-analytics --enable-macos-desktop >/dev/null
    (cd "$work" && flutter create --platforms=macos --project-name hello app >/dev/null)
    cp "$here/apps/flutter/main.dart" "$work/app/lib/main.dart"
    (cd "$work/app" && flutter build macos --release >/dev/null)
    package="$work/app/build/macos/Build/Products/Release/hello.app"
    executable="$package/Contents/MacOS/hello"
    version="$(flutter --version --machine | python3 -c 'import json,sys; print(json.load(sys.stdin)["frameworkVersion"])')"
    ;;
react-native)
    # React Native for macOS follows a React Native release line.
    rn=0.83.10
    rn_macos=0.83.0
    (cd "$work" && npx --yes @react-native-community/cli@latest init Hello --version "$rn" --skip-install --skip-git-init --install-pods false >/dev/null)
    cp "$here/apps/react-native/App.tsx" "$work/Hello/App.tsx"
    # App.tsx uses react-native's own SafeAreaView; the template's unused
    # react-native-safe-area-context fails to compile under react-native-macos 0.83 Fabric.
    node -e 'const fs=require("fs"),p=process.argv[1],j=JSON.parse(fs.readFileSync(p,"utf8")); delete j.dependencies["react-native-safe-area-context"]; fs.writeFileSync(p,JSON.stringify(j,null,2)+"\n")' "$work/Hello/package.json"
    (cd "$work/Hello" && npm install --no-audit --no-fund --silent \
        && npx --yes react-native-macos-init --version "$rn_macos" >/dev/null)
    # The 0.83.0 template sets its `let` properties after super.init(),
    # which Swift rejects; set them first.
    perl -0pi -e 's/(override init\(\) \{\n)\s*super\.init\(\)\n/$1/; s/(reactNativeFactory = factory\n)/$1    super.init()\n/' \
        "$work/Hello/macos/Hello-macOS/AppDelegate.swift"
    (cd "$work/Hello/macos" && pod install --silent \
        && xcodebuild -quiet -workspace Hello.xcworkspace -scheme Hello-macOS -configuration Release \
            -derivedDataPath build CODE_SIGNING_ALLOWED=NO)
    package="$work/Hello/macos/build/Build/Products/Release/Hello.app"
    executable="$package/Contents/MacOS/Hello"
    version="$(node -p "require('$work/Hello/node_modules/react-native-macos/package.json').version")"
    ;;
avalonia)
    cp -R "$here/apps/avalonia" "$work/app"
    rid="osx-$(uname -m | sed 's/x86_64/x64/')"
    (cd "$work/app" && dotnet publish -c Release -r "$rid" --self-contained true -o out --nologo -v quiet)
    package="$work/app/out"
    executable="$package/Hello"
    version="$(sed -n 's/.*Include="Avalonia" Version="\([^"]*\)".*/\1/p' "$work/app/Hello.csproj")"
    ;;
qt)
    brew list qt >/dev/null 2>&1 || brew install --quiet qt
    qt="$(brew --prefix qt)"
    cp -R "$here/apps/qt" "$work/app"
    (cd "$work/app" && cmake -S . -B build -DCMAKE_BUILD_TYPE=Release -DCMAKE_PREFIX_PATH="$qt" >/dev/null \
        && cmake --build build --parallel >/dev/null \
        && "$qt/bin/macdeployqt" build/hello.app)
    package="$work/app/build/hello.app"
    executable="$package/Contents/MacOS/hello"
    version="$("$qt/bin/qmake" -query QT_VERSION)"
    ;;
nsh)
    cp -R "$here/apps/nsh" "$work/app"
    curl -fsSL "https://github.com/longbridge/nsh/releases/latest/download/nsh-macos-$(uname -m).tar.gz" \
        | tar -xz -C "$work"
    "$work/nsh/bin/nsh" package "$work/app" --target macos -o "$work/out"
    package="$work/out/Hello.app"
    executable="$package/Contents/MacOS/Hello"
    version="$("$work/nsh/bin/nsh" --version | awk '{print $2}')"
    ;;
exact)
    exact_sha="48b1b10db514173ceaee71a364d1889ca4ccd97e"
    swift_ge_6_4() {
        local ver
        ver="$(xcrun swift --version 2>/dev/null | sed -n 's/.*Swift version \([0-9]*\.[0-9]*\).*/\1/p' | head -n 1)"
        [ -n "$ver" ] && python3 -c 'import sys; sys.exit(0 if tuple(map(int, sys.argv[1].split("."))) >= (6, 4) else 1)' "$ver"
    }
    if ! swift_ge_6_4; then
        for dev in /Applications/Xcode*.app/Contents/Developer; do
            [ -d "$dev" ] || continue
            if DEVELOPER_DIR="$dev" swift_ge_6_4; then
                export DEVELOPER_DIR="$dev"
                break
            fi
        done
    fi
    if ! swift_ge_6_4; then
        echo "exact requires Swift >= 6.4 (current: $(xcrun swift --version 2>&1 | head -n 1))" >&2
        exit 1
    fi
    git init -q "$work/exact"
    git -C "$work/exact" remote add origin https://github.com/expo/exact.git
    git -C "$work/exact" fetch --quiet --depth 1 origin "$exact_sha"
    git -C "$work/exact" checkout -q FETCH_HEAD
    bun_arch="$(uname -m | sed 's/arm64/aarch64/; s/x86_64/x64/')"
    mkdir -p "$work/bun"
    curl -fsSL "https://github.com/oven-sh/bun/releases/download/bun-v1.4.2/bun-darwin-$bun_arch.zip" -o "$work/bun.zip"
    unzip -q "$work/bun.zip" -d "$work/bun"
    export PATH="$work/bun/bun-darwin-$bun_arch:$PATH"
    cp -R "$here/apps/exact" "$work/app"
    (cd "$work/exact" \
        && rustup show active-toolchain >/dev/null \
        && bun install --frozen-lockfile --silent \
        && cargo fetch --locked --quiet)
    exact_out="$(cd "$work/exact" && EXACT_APP_DIR="$work/app" EXACT_IDENTITY=- bun host/apple/build.mjs --release --json)"
    package="$(printf '%s\n' "$exact_out" | tail -n 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["path"])')"
    executable="$package/Contents/MacOS/Hello"
    version="$(git -C "$work/exact" rev-parse --short=8 HEAD)"
    ;;
*)
    echo "unknown framework: $framework" >&2
    exit 2
    ;;
esac

size_kb="$(du -sk "$package" | cut -f1)"
parent="$(dirname "$package")"
tar -czf "$out/$framework.tar.gz" -C "$parent" "$(basename "$package")"
python3 - "$framework" "$version" "$size_kb" "${executable#"$parent"/}" >"$out/$framework.build.json" <<'PY'
import json, sys

framework, version, size_kb, executable = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4]
print(json.dumps({
    "framework": framework,
    "version": version,
    "package_bytes": size_kb * 1024,
    "executable": executable,
}, indent=2))
PY
cat "$out/$framework.build.json"
