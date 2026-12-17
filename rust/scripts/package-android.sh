#!/usr/bin/env bash
# Package the Rust Android client into a signed debug APK.
#
# Port of the packaging half of `androidApk` in build.zig: aapt2 compile/link,
# d8 on SDL's classes.jar, zip, zipalign, apksigner. The native library is
# expected from cargo-ndk, for example:
#
#   cargo ndk -t arm64-v8a -o android/lib build --release -p rosebed-client
#
# Usage (from anywhere in the repo):
#
#   rust/scripts/package-android.sh
#
# Environment overrides:
#   ABI                  target ABI (default: arm64-v8a)
#   ANDROID_API          minimum API level (default: 21)
#   ANDROID_TARGET_API   target API level (default: 35)
#   ANDROID_HOME         Android SDK root (falls back to ANDROID_SDK_ROOT)
#   ANDROID_BUILD_TOOLS  build-tools version (default: newest installed)
#   ANDROID_PLATFORM     platform directory (default: newest installed)
#   SDL_ROOT             fetched SDL3 Android tree (default: android/sdl)
#   NATIVE_LIB_DIR       cargo-ndk output root (default: android/lib)
#   CLIENT_LIB           client .so path (default: autodetect under
#                        $NATIVE_LIB_DIR/$ABI)
#   APK_NAME             output file name (default: rosebed-rust-$ABI.apk)
#   DIST_DIR             output directory (default: dist)
#   KEYSTORE             debug keystore (default: $DIST_DIR/debug.keystore)

set -euo pipefail

script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
repo_root=$(cd "$script_dir/../.." && pwd)
cd "$repo_root"

abi=${ABI:-arm64-v8a}
android_api=${ANDROID_API:-21}
android_target_api=${ANDROID_TARGET_API:-35}
sdl_root=${SDL_ROOT:-android/sdl}
native_lib_dir=${NATIVE_LIB_DIR:-android/lib}
dist_dir=${DIST_DIR:-dist}
apk_name=${APK_NAME:-rosebed-rust-$abi.apk}
keystore=${KEYSTORE:-$dist_dir/debug.keystore}

sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}
if [ -z "$sdk" ] || [ ! -d "$sdk" ]; then
    echo "error: Android SDK not found; set ANDROID_HOME (or ANDROID_SDK_ROOT)" >&2
    exit 1
fi

if [ ! -d "$sdk/build-tools" ] || [ ! -d "$sdk/platforms" ]; then
    echo "error: $sdk does not look like an Android SDK (build-tools/platforms missing)" >&2
    exit 1
fi

build_tools_version=${ANDROID_BUILD_TOOLS:-$(ls "$sdk/build-tools" | sort -V | tail -n 1)}
platform=${ANDROID_PLATFORM:-$(ls "$sdk/platforms" | sort -V | tail -n 1)}
build_tools="$sdk/build-tools/$build_tools_version"
android_jar="$sdk/platforms/$platform/android.jar"

aapt2="$build_tools/aapt2"
d8="$build_tools/d8"
zipalign="$build_tools/zipalign"
apksigner="$build_tools/apksigner"

for tool in "$aapt2" "$d8" "$zipalign" "$apksigner" "$android_jar"; do
    if [ ! -e "$tool" ]; then
        echo "error: missing Android SDK component: $tool" >&2
        echo "       (build-tools: $build_tools_version, platform: $platform)" >&2
        exit 1
    fi
done

if ! command -v zip >/dev/null 2>&1; then
    echo "error: 'zip' is required to assemble the APK" >&2
    exit 1
fi

if [ ! -f "$sdl_root/classes.jar" ] || [ ! -f "$sdl_root/lib/$abi/libSDL3.so" ]; then
    echo "error: SDL3 Android artifacts for $abi not found under $sdl_root" >&2
    echo "       run: zig build fetch-android-sdl" >&2
    exit 1
fi

# Locate the cdylib produced by cargo-ndk.
client_lib=${CLIENT_LIB:-}
if [ -z "$client_lib" ] && [ -f "$native_lib_dir/$abi/librosebed_client.so" ]; then
    client_lib="$native_lib_dir/$abi/librosebed_client.so"
fi
if [ -z "$client_lib" ]; then
    for candidate in "$native_lib_dir/$abi"/*.so; do
        [ -f "$candidate" ] || continue
        case "$(basename "$candidate")" in
            libSDL3*) continue ;;
        esac
        client_lib=$candidate
        break
    done
fi
if [ -z "$client_lib" ] || [ ! -f "$client_lib" ]; then
    echo "error: no Rust client library found under $native_lib_dir/$abi" >&2
    echo "       build one first, e.g.:" >&2
    echo "       cargo ndk -t $abi -o $native_lib_dir build --release -p rosebed-client" >&2
    exit 1
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# Resources: the manifest references @mipmap/icon.
mkdir -p "$work/res/mipmap"
cp web/favicon-96x96.png "$work/res/mipmap/icon.png"

mkdir -p "$work/resources" "$work/dex"

"$aapt2" compile --dir "$work/res" -o "$work/resources.zip"
"$aapt2" link \
    --manifest android/AndroidManifest.xml \
    -I "$android_jar" \
    --min-sdk-version "$android_api" \
    --target-sdk-version "$android_target_api" \
    --output-to-dir -o "$work/resources" \
    "$work/resources.zip"

"$d8" --min-api "$android_api" --lib "$android_jar" --output "$work/dex" "$sdl_root/classes.jar"

apk_dir="$work/apk"
mkdir -p "$apk_dir/lib/$abi"
cp -R "$work/resources/." "$apk_dir/"
cp "$work/dex/classes.dex" "$apk_dir/classes.dex"
cp "$sdl_root/lib/$abi/libSDL3.so" "$apk_dir/lib/$abi/libSDL3.so"
# SDLActivity loads the game library as libmain.so (build.zig installs the Zig
# client under that name too).
cp "$client_lib" "$apk_dir/lib/$abi/libmain.so"

# SDL3_mixer is not part of the fetched SDL archive; include it when a build
# has produced one next to libSDL3.so or in the cargo-ndk output.
mixer_lib=""
for candidate in "$sdl_root/lib/$abi/libSDL3_mixer.so" "$native_lib_dir/$abi/libSDL3_mixer.so"; do
    if [ -f "$candidate" ]; then
        mixer_lib=$candidate
        break
    fi
done
if [ -n "$mixer_lib" ]; then
    cp "$mixer_lib" "$apk_dir/lib/$abi/libSDL3_mixer.so"
fi

(
    cd "$apk_dir"
    zip -q -X -r -n .arsc "$work/unsigned.apk" .
)

"$zipalign" -p -f 4 "$work/unsigned.apk" "$work/aligned.apk"

if [ ! -f "$keystore" ]; then
    if ! command -v keytool >/dev/null 2>&1; then
        echo "error: keytool not found; install a JDK to generate $keystore" >&2
        exit 1
    fi
    mkdir -p "$(dirname "$keystore")"
    keytool -genkeypair -keyalg RSA -keysize 2048 -validity 10000 \
        -alias rosebed -dname "CN=rosebed" \
        -storepass android -keypass android \
        -keystore "$keystore"
fi

mkdir -p "$dist_dir"
rm -f "$dist_dir/$apk_name"
"$apksigner" sign \
    --ks "$keystore" \
    --ks-pass pass:android \
    --key-pass pass:android \
    --out "$dist_dir/$apk_name" \
    "$work/aligned.apk"

echo "packaged $dist_dir/$apk_name"
echo "  abi:      $abi"
echo "  client:   $client_lib"
echo "  sdk:      build-tools $build_tools_version, $platform"
echo "  keystore: $keystore"
