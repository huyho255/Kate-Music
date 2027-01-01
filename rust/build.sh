#!/usr/bin/env bash
set -eu
cd "$(dirname "$0")"
bt="${BUILD_TOOLS:-$ANDROID_HOME/build-tools/35.0.0}"
ndk="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
out="$PWD/target/apk"
mkdir -p "$out/res/drawable"
cp -r res/. "$out/res/"
mkdir -p "$out/res/drawable-xxhdpi"
cp ../app/src/main/res/drawable-xxhdpi/ic_splash_mark.png "$out/res/drawable-xxhdpi/mark.png"
cp ../app/src/main/res/drawable-nodpi/kate_portrait.png "$out/res/drawable/kate.png"
"$bt/aapt2" compile --dir "$out/res" -o "$out/resources.zip"
"$bt/aapt2" link -I "$ANDROID_HOME/platforms/android-35/android.jar" --manifest AndroidManifest.xml -o "$out/raw.apk" "$out/resources.zip"
for spec in arm64-v8a:aarch64-linux-android armeabi-v7a:armv7-linux-androideabi x86:i686-linux-android x86_64:x86_64-linux-android; do
    abi=${spec%:*}
    triple=${spec#*:}
    clang=${triple/armv7-/armv7a-}
    var=${triple^^}
    env CC="$ndk/${clang}24-clang" AR="$ndk/llvm-ar" "CARGO_TARGET_${var//-/_}_LINKER=$ndk/${clang}24-clang" RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384" cargo build --locked --release --target "$triple"
    mkdir -p "$out/lib/$abi"
    "$ndk/llvm-strip" -o "$out/lib/$abi/libkate.so" "target/$triple/release/libkate.so"
    "$ndk/llvm-readelf" -Ws "$out/lib/$abi/libkate.so" | grep -q ANativeActivity_onCreate
    (cd "$out" && zip -q raw.apk "lib/$abi/libkate.so")
done
cd "$out"
"$bt/zipalign" -f -P 16 4 raw.apk aligned.apk
if [[ ! -f debug.jks ]]; then
    keytool -genkeypair -keystore debug.jks -storepass android -keypass android -alias androiddebugkey -keyalg RSA -validity 3650 -dname "CN=Android Debug"
fi
"$bt/apksigner" sign --ks debug.jks --ks-pass pass:android --out Kate-Rust.apk aligned.apk
"$bt/apksigner" verify --verbose Kate-Rust.apk
