# Akar Zygisk

Open-source rebuild of **Zygisk Next** — the standalone implementation of Zygisk for rooted Android.

Akar Zygisk restores the original GPL-3.0 source of Zygisk Next (the legacy branch of
[Dr-TSNG/ZygiskNext](https://github.com/Dr-TSNG/ZygiskNext)) and adds the public
Zygisk Next API (`zygisk_next_api.h`) on top, so both standard Zygisk modules and
Zygisk Next API modules work.

## What it is

Zygisk is the code-injection layer that lets Zygisk modules run custom code inside
zygote, system_server and every app process. Magisk ships its own Zygisk; KernelSU
and APatch need a standalone implementation. Zygisk Next provided that, and became
closed source at version v4-0.9.2. Akar Zygisk is the open-source rebuild:

- **`zygiskd`** — a Rust root daemon. Loads each module's `zygisk/<abi>.so` into a
  sealed memfd, listens on a unix socket, passes file descriptors to zygote, and
  spawns companions.
- **`loader`** — a C++ library injected into zygote. PLT-hooks `libandroid_runtime.so`
  (via lsplt) to implement the Zygisk fork/specialize lifecycle, FD sanitization,
  denylist unmount, JNI hooking and self-unload.
- **`module`** — the flashable module (customize.sh, post-fs-data.sh, service.sh,
  sepolicy.rule, zygisk-ctl.sh, mazoku, ptracer).
- **`zygisk_next_api.h`** — the public Zygisk Next API header (v4), implemented by
  the loader so modules can use `ZygiskNextAPI`, `ZygiskNextModule`,
  `ZygiskNextCompanionModule` and the HyperOS runtime.

## Origin

| | |
|---|---|
| Source | [Dr-TSNG/ZygiskNext](https://github.com/Dr-TSNG/ZygiskNext), `legacy` branch |
| License (source) | GPL-3.0, as published by the original authors |
| License change | Closed at v4-0.9.2; pre-v4-0.9.2 history stays GPL-3.0 |
| API | `zygisk_next_api.h`, `ZYGISK_NEXT_API_VERSION 4` |
| Rebuild | Akar Zygisk (this repo) |

## Status

Under construction — importing and renaming the legacy source, then adding the
Zygisk Next API layer.

## Building

Requires the Android NDK (C++ cross-compile for the loader) and Rust with the
Android targets (for `zygiskd`), plus Gradle/JDK to assemble the module zip.

```sh
# Rust targets (once)
rustup target add aarch64-linux-android armv7-linux-androideabi \
    x86_64-linux-android i686-linux-android

# Build (see build scripts once present)
```

## Layout

```
akar-zygisk/
├── loader/            C++ loader injected into zygote
│   └── src/
│       ├── injector/  hook.cpp, entry.cpp, module.hpp (Zygisk lifecycle)
│       ├── ptracer/   zygisk-ptrace monitor
│       ├── common/    daemon, dl, files, logging, socket_utils
│       ├── include/   api.hpp (standard Zygisk API), daemon.h, ...
│       └── external/  lsplt (PLT hook library, submodule)
├── zygiskd/           Rust root daemon
│   └── src/           zygiskd.rs, companion.rs, root_impl/{kernelsu,magisk}.rs
├── module/            flashable module scripts
│   └── src/           customize.sh, post-fs-data.sh, service.sh, sepolicy.rule, ...
├── zygisk_next_api.h  public Zygisk Next API header (v4)
└── README.md
```

## License

GPL-3.0, inherited from the original Zygisk Next source. See `LICENSE`.