# Kate

Kate is an Android music player. Open supported music links in Kate or browse and play audio stored on your device.

## Install

Sign in to GitHub and open the latest successful [Android build](https://github.com/huyho255/Kate-Music/actions/workflows/build.yml). Under **Artifacts**, download `app-universal-foss-debug`, extract the ZIP, and install the APK. Debug builds are available for seven days.

## Build

Use JDK 21, Android SDK 37.0, NDK 27.0.12077973, and CMake 3.22.1.

```sh
./gradlew :app:assembleArm64FossDebug --no-configuration-cache
```

[License](LICENSE) · [Notices](NOTICE.md)
