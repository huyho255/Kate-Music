# the native halves of audio: pass (the direct usb driver, through usbdevfs or libusb, the aaudio exclusive output and the libflac decoder), 3d sims (the room) and the mixer (with jamesdsp's eel2 for liveprog)
cmake_minimum_required(VERSION 3.22.1)
project(mochypass LANGUAGES C CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

# libusb (third_party/libusb, LGPL-2.1) is the second way to the dac, picked in audio pass's settings; only its linux backend, without device discovery
add_library(usb1 STATIC
    third_party/libusb/libusb/core.c third_party/libusb/libusb/descriptor.c third_party/libusb/libusb/hotplug.c
    third_party/libusb/libusb/io.c third_party/libusb/libusb/sync.c third_party/libusb/libusb/strerror.c
    third_party/libusb/libusb/os/linux_usbfs.c third_party/libusb/libusb/os/linux_netlink.c
    third_party/libusb/libusb/os/events_posix.c third_party/libusb/libusb/os/threads_posix.c)
target_include_directories(usb1 PUBLIC third_party/libusb/libusb PRIVATE third_party/libusb/android third_party/libusb/libusb/os)
target_compile_options(usb1 PRIVATE -std=gnu11 -O2 -w -fPIC)

add_library(mochypass SHARED usb_pass.cpp usb_io_usbfs.cpp usb_io_libusb.cpp exclusive_pass.cpp store_guard.cpp)
if(DEFINED STORE_GUARD_DIR)
    target_include_directories(mochypass PRIVATE "${STORE_GUARD_DIR}")
    target_compile_definitions(mochypass PRIVATE HAS_STORE_GUARD_DATA=1)
endif()
# set by the release build type only, the one build signed with the release key
if(STORE_GUARD_SIGNED)
    target_compile_definitions(mochypass PRIVATE STORE_GUARD_SIGNED=1)
endif()
target_compile_options(mochypass PRIVATE -O2 -Wall -fvisibility=hidden)
# aaudio is opened at runtime, so only the log and the loader are linked; that keeps the library loadable on android 7
target_link_libraries(mochypass usb1 log dl)
# 16 kb pages on android 15 phones need the segments aligned to them
target_link_options(mochypass PRIVATE "-Wl,-z,max-page-size=16384")

# libflac's decoder (third_party/flac, BSD-3-Clause) behind mochy's own frame decoder, for audio pass's native mode (docs/notes/audio-output.md)
file(GLOB FLAC_SOURCES CONFIGURE_DEPENDS third_party/flac/src/libFLAC/*.c)
add_library(flac_decoder STATIC ${FLAC_SOURCES})
target_include_directories(flac_decoder PUBLIC third_party/flac/include PRIVATE third_party/flac/src/libFLAC/include third_party/flac/android)
target_compile_definitions(flac_decoder PUBLIC FLAC__NO_DLL PRIVATE HAVE_CONFIG_H FLAC__NO_ASM)
target_compile_options(flac_decoder PRIVATE -std=gnu11 -O2 -w -fPIC -fvisibility=hidden)

add_library(mochyflac SHARED flac/flac_frames.cpp flac/flac_jni.cpp)
target_compile_options(mochyflac PRIVATE -O2 -Wall -fvisibility=hidden)
target_link_libraries(mochyflac flac_decoder)
target_link_options(mochyflac PRIVATE "-Wl,-z,max-page-size=16384")

add_library(mochystage SHARED stage/splitter.cpp stage/hrtf.cpp stage/tail.cpp stage/engine.cpp stage/stage_jni.cpp)
# o3 lets the compiler vectorise the ear filters, the biggest cost of the room
target_compile_options(mochystage PRIVATE -O3 -ffp-contract=fast -Wall -fvisibility=hidden)
target_link_options(mochystage PRIVATE "-Wl,-z,max-page-size=16384")

# the mixer: buses, effects, loudness and liveprog, built as libmochyfx (docs/notes/mixer.md)
file(GLOB_RECURSE EEL2_SOURCES CONFIGURE_DEPENDS third_party/jamesdsp_eel2/*.c)
add_library(jamesdsp_eel2 STATIC ${EEL2_SOURCES})
target_include_directories(jamesdsp_eel2 PUBLIC third_party/jamesdsp_eel2)
# the sandbox leaves out eel's file, folder, thread and sleep builtins, so a downloaded script can only work on audio
target_compile_definitions(jamesdsp_eel2 PUBLIC CUSTOM_CMD MOCHY_EEL_SANDBOX)
# it's jamesdsp's c as it ships, old enough that clang's newer errors need turning back into warnings
target_compile_options(jamesdsp_eel2 PRIVATE -std=gnu11 -O2 -w -fPIC -fvisibility=hidden
    -Wno-error=implicit-function-declaration -Wno-error=int-conversion -Wno-error=incompatible-pointer-types -Wno-error=implicit-int)

add_library(mochyfx SHARED
    fx/engine.cpp fx/engine_build.cpp fx/model.cpp fx/liveprog.cpp fx/native_plugin.cpp fx/tail.cpp fx/fx_jni.cpp
    fx/plugins/builtin.cpp fx/reverb/progenitor.cpp)
# the header a module's own native processor is built against lives with the module api
target_include_directories(mochyfx PRIVATE fx ../../../../modules/api/native)
target_compile_options(mochyfx PRIVATE -O3 -ffp-contract=fast -Wall -fvisibility=hidden)
target_link_libraries(mochyfx jamesdsp_eel2 log dl)
target_link_options(mochyfx PRIVATE "-Wl,-z,max-page-size=16384")

# Compile one dependency-free Rust archive per Android ABI. The existing JNI
# libraries retain their names and own the lifetime of the DSP state.
set(rust_arm64-v8a aarch64-linux-android)
set(rust_armeabi-v7a armv7-linux-androideabi)
set(rust_x86 i686-linux-android)
set(rust_x86_64 x86_64-linux-android)
set(rust_target "${rust_${ANDROID_ABI}}")
find_program(RUSTC rustc HINTS "$ENV{HOME}/.cargo/bin" NO_CMAKE_FIND_ROOT_PATH REQUIRED)
# GitHub-hosted runners provide rustup but only the host standard library.
# Serialize installation across Gradle's independent per-ABI CMake invocations.
if(DEFINED ENV{GITHUB_ACTIONS})
    find_program(RUSTUP rustup HINTS "$ENV{HOME}/.cargo/bin" NO_CMAKE_FIND_ROOT_PATH REQUIRED)
    file(LOCK "${CMAKE_CURRENT_SOURCE_DIR}/../../../.cxx/kate-rust.lock" GUARD FILE TIMEOUT 300)
    execute_process(COMMAND "${RUSTUP}" target add "${rust_target}" COMMAND_ERROR_IS_FATAL ANY)
endif()
set(audio_archive "${CMAKE_CURRENT_BINARY_DIR}/libkate_audio.a")
add_custom_command(OUTPUT "${audio_archive}"
    COMMAND "${RUSTC}" --edition=2021 --crate-name kate_audio --crate-type staticlib
            --target "${rust_target}" -C opt-level=3 -C panic=abort -C relocation-model=pic
            "${CMAKE_CURRENT_SOURCE_DIR}/rust/lib.rs" -o "${audio_archive}"
    DEPENDS rust/lib.rs rust/split.rs rust/tail.rs rust/visual.rs
    VERBATIM)
add_custom_target(kate_audio DEPENDS "${audio_archive}")
add_library(katevisual SHARED visual_jni.cpp)
target_link_options(katevisual PRIVATE "-Wl,-z,max-page-size=16384")
foreach(component mochystage mochyfx mochyflac katevisual)
    add_dependencies(${component} kate_audio)
    target_link_libraries(${component} "${audio_archive}" log dl m)
    target_link_options(${component} PRIVATE "-Wl,--exclude-libs,libkate_audio.a")
endforeach()
