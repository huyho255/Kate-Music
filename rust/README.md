# Kate Rust · Android test build

Standalone Rust player based on [Kate Music](https://github.com/huyho255/Kate-Music), a fork of [Mochy Music by realidkroo](https://github.com/realidkroo/mochy-music). See the root LICENSE and NOTICE.md. The app uses Kate’s existing icon and Inter typeface.

The APK starts in Rust via Android NativeActivity. Rust draws the UI, handles touch, manages playlists and playback, fetches search results and lyrics, and calls Android MediaStore, MediaPlayer and Equalizer through JNI. The APK includes no Kotlin or Java application code. Its separate package (`com.huyho255.kate.rust`) can be installed beside Kate. The separate Gradle build still uses Compose and has more features.

## Navigation

Home, Search, Library and Settings follow the four tabs in the Compose app. Tap the mini player or swipe it upwards for the full player. Swipe down or tap its back arrow to collapse it. The player and Settings both link to Lyrics and Equalizer. The VIP badge is cosmetic. Home shows the first two local tracks as quick picks, without personal recommendations.

The renderer reuses the original vector icons, fonts, Kate mark and launcher portrait. A slide transition draws from two cached pages. Scanning MediaStore and retrieving local artwork run off the rendering thread. On Android 10 and later the player requests the system thumbnail for a local track. A missing cover uses the Kate portrait.

## Try the features

- **On device** — Allow music access, then tap Scan. The player can also receive an audio content URI from a file manager.
- **Search** — Tap Search, type a song or artist, then tap Search again. The built-in keyboard supports Latin letters without accents, digits and spaces. Tap a result to stream it. Audius provides the catalog and playback URLs. Gated tracks are skipped. Availability depends on the service.
- **Library** — Tap + New and enter a name. Tap the playlist name to cycle between playlists. Use + or − beside a track in Local or Online to edit the selected playlist. Tap Delete twice to remove a custom list. Favorites is permanent. Lists live in private app storage and are removed on uninstall. Playback uses a snapshot of the list from when you selected the track.
- **Lyrics** — Choose a track and tap Find lyrics. The app sends its title and artist to LRCLIB only on request. Tap a timed line to seek. Back and More let you browse, and Sync resumes tracking. Results can differ from the recording. Plain lyrics lack timing.
- **EQ** — Start a song, then tap anywhere on a band to change its gain. The effect uses the current Android audio session. Supported bands and gain limits vary by device. Reset flattens the curve. Settings last for the current app session.

Tap the progress bar to seek. Prev and Next move through the queue. Shuffle randomizes the next song and Repeat loops the current one.

This is a test build with a debug certificate. It has not been verified on a physical phone. It does not port all Kate providers, account sync, downloads, USB output, Android Auto, background service, audio focus handling or accessibility. It does not import the original app's data.

## Build on Linux x86_64

Install ImageMagick (convert), librsvg (rsvg-convert), Rust stable, JDK 21, zip, Android SDK platform 35, build tools 35.0.0 and NDK r27. Set ANDROID_HOME and ANDROID_NDK_HOME. From this directory run

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
cargo test --locked
./build.sh
```

The optimized APK at `target/apk/Kate-Rust.apk` uses a local debug certificate. Keep it out of production. To compare the duration formatter with Kotlin, install kotlinc and Rust Anything and run `./compare-time.sh`. This comparison covers only the formatter.

The optional service test parses live response samples. Results depend on the providers.

```sh
curl -fsSL 'https://api.audius.co/v1/tracks/search?query=lofi&limit=48&app_name=KateMusic' -o target/catalog.json
curl -fsSL 'https://lrclib.net/api/search?q=Imagine%20John%20Lennon' -o target/lyrics.json
AUDIUS_SAMPLE=target/catalog.json LYRICS_SAMPLE=target/lyrics.json cargo test --locked service_samples -- --ignored --nocapture
```
