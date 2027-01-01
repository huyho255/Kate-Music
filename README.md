# Kate

Kate is a personal Android music player forked from [Mochy Music](https://github.com/realidkroo/mochy-music) by realidkroo. Open supported music links in Kate or browse and play audio stored on your device.

## Install

Sign in to GitHub and open the latest successful [Android build](https://github.com/huyho255/Kate-Music/actions/workflows/build.yml). Under **Artifacts**, download `app-universal-foss-debug`, extract the ZIP, and install the APK. Debug builds are available for seven days.

## Build

Use JDK 21, Android SDK 37.0, NDK 27.0.12077973, and CMake 3.22.1.

```sh
./gradlew :app:assembleArm64FossDebug --no-configuration-cache
```

## Credits

- Built on top of [Mochy Music](https://github.com/realidkroo/mochy-music) by realidkroo (GPL-3.0).
- Continuing the open-source lineage of [Vivi Music](https://github.com/vivizzz007/vivi-music) and [Metrolist](https://github.com/MetrolistGroup/Metrolist).
- Full third-party notices and lyrics APIs are listed in [NOTICE.md](NOTICE.md).

[License](LICENSE) · [Notices](NOTICE.md)
