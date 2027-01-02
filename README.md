# Kate

Kate is a personal Android music player forked from [Mochy Music](https://github.com/realidkroo/mochy-music) by realidkroo. Open supported music links in Kate or browse and play audio stored on your device.

## Install

Sign in to GitHub and open the latest successful [Android build](https://github.com/huyho255/Kate-Music/actions/workflows/build.yml). Under **Artifacts**, download `app-universal-foss-debug`, extract the ZIP, and install the APK. Debug builds are available for seven days.

## Screenshots

![Home feed and artist page](docs/assets/mochy/home.png)

![Now playing, style selection and player editor](docs/assets/mochy/player.png)

<details>
<summary>Explore the library, player styles, audio effects and more</summary>

![Monthly recap, library imports and playlists](docs/assets/mochy/library.png)

![Alternative player layouts](docs/assets/mochy/styles.png)

![Profile, Audio Lab and equalizer](docs/assets/mochy/audio.png)

![Song provider, audio format and track details](docs/assets/mochy/song.png)

![Modules, integrations and customization](docs/assets/mochy/modules.png)

</details>

## Build

Use JDK 21, Android SDK 37.0, NDK 27.0.12077973, and CMake 3.22.1.
Install stable Rust with rustup for the audio libraries. Run `rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android` before building. The original Compose app uses `app/src/main/cpp/rust`. The separate `rust/` preview is not part of this APK.

```sh
./gradlew :app:assembleArm64FossDebug --no-configuration-cache
```

## Credits

- Built on top of [Mochy Music](https://github.com/realidkroo/mochy-music) by realidkroo (GPL-3.0).
- Continuing the open-source lineage of [Vivi Music](https://github.com/vivizzz007/vivi-music) and [Metrolist](https://github.com/MetrolistGroup/Metrolist).
- Full third-party notices and lyrics APIs are listed in [NOTICE.md](NOTICE.md).

<details>
<summary>Mochy Music community statistics</summary>

![Mochy Music community milestones](docs/assets/mochy/community.png)

</details>

[License](LICENSE) · [Notices](NOTICE.md)
