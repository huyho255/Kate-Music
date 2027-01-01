# Kate Rust for Android

Experimental native player based on [Kate Music](https://github.com/huyho255/Kate-Music), a fork of [Mochy Music by realidkroo](https://github.com/realidkroo/mochy-music). See the root LICENSE and NOTICE.md. The app uses Kate’s existing icon and Inter typeface.

The APK starts in Rust via Android NativeActivity. Rust draws the UI, reads touch events, manages the queue and calls Android MediaStore and MediaPlayer through JNI. It includes no Kotlin or Java application code. Its independent package name allows testing beside Kate without accessing Kate's private data.

Grant music access, tap Scan, then select a local track. Tap the progress bar to seek. Prev and Next move through the queue. Shuffle randomizes the next song and Repeat loops the current one. The player can also receive an audio content URI from a file manager.

This is a partial port. Online providers, account sync, playlists, lyrics, downloads, effects, USB output, Android Auto, background service, audio focus handling and accessibility support are missing. The original app remains in its existing directories. The native app has not been tested on a device.

## Build a test APK on Linux x86_64

Install Rust stable, JDK 21, zip, Android SDK platform 35, build tools 35.0.0 and NDK r27. Set ANDROID_HOME and ANDROID_NDK_HOME. From this directory run

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
cargo test --locked
./build.sh
```

The optimized APK at `target/apk/Kate-Rust.apk` uses a local debug certificate. Keep it out of production. To compare the duration formatter with Kotlin, install kotlinc and Rust Anything and run `./compare-time.sh`. This comparison covers only the formatter.

Before publishing, test cold start, permission denial and recovery, empty and large libraries, shared audio, playback controls, screen rotation, lifecycle changes and audio interruptions on Android devices.
