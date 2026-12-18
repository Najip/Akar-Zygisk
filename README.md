# Akar Zygisk

A standalone implementation of **Zygisk** for KernelSU and Magisk, with a status WebUI.

Zygisk is the layer that lets Zygisk modules run their own code inside zygote, system_server
and every app process. Magisk ships its own; KernelSU and APatch need a standalone one. Akar
Zygisk provides that, and reports its state in a small WebUI so you can see at a glance whether
injection is working.

## Features

- Works with current KernelSU (the driver/ioctl interface) as well as older builds, and with
  Magisk.
- Loads standard Zygisk modules (API v5) and detects Zygisk Next API modules.
- Android 17 and newer Zygote signatures, so injection keeps working on newer ROM ports.
- A status WebUI: Active / Error at a glance, the loaded modules, device and root info, a
  redacted log export, theme and language.
- **Mirage** — optional anonymous module memory.
- Module unmount that stands aside when SUSFS or KernelSU already handle it.

## WebUI

Open the module in your root manager (KernelSU, APatch or a WebUI host such as MMRL). The
Status tab shows whether Zygisk is working and, if not, why; Modules lists what is loaded;
Settings holds the options above. English, Chinese and Indonesian, with light, dark and AMOLED
themes.

## Building

Needs the Android SDK with NDK r27c, and Rust with the Android targets.

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi \
    x86_64-linux-android i686-linux-android
cargo install cargo-ndk

./gradlew zipRelease      # module/build/outputs/release/Akar-Zygisk-*-release.zip
```

## Layout

```
loader/     C++ injected into zygote (Zygisk lifecycle, hooks, unmount, Mirage) + ptrace monitor
zygiskd/    Rust root daemon (root detection, module loading, settings, logging, status)
module/     flashable module: scripts, sepolicy, WebUI (webroot/), akar.sh helper
```

## Credits and license

Akar Zygisk is licensed under **GPL-3.0**. It builds on the open-source (pre-v4-0.9.2) Zygisk
Next source, itself based on topjohnwu's Zygisk, both under GPL-3.0 — with thanks to their
authors and to the wider KernelSU, LSPosed and SUSFS communities. See `LICENSE`, and the
copyright headers in the source files, for the full terms.
