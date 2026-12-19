# ZN API + HyperOS (HYOS) runtime — port plan

Base: `main` at the build-34 fix (no `-flto` in release, release logging silenced,
ptrace scrub reverted). All ZN / HYOS / LKM work branches from here.

Source: **NyaZygisk** ("Zygisk Next Next", GPL-3.0). AkarZygisk's `zygisk_next_api.h`
is byte-identical to NyaZygisk's, and the file layout matches, so this is a faithful
port, not a rewrite. Credit NyaZygisk in the source (understated, like the ZN credit).
AkarZygisk is GPL-3.0 too, so the reuse is clean.

Status: `elf_util` (ELF symbol resolver) is ported on branch `zn-api`
(`loader/src/common/elf_util.cpp` + `include/elf_util.h`); its `.gnu_debugdata` (XZ)
path is gated off until an XZ decoder is vendored (dynsym/symtab still resolve).

## The vtable (NyaZygisk `zn_api.cpp`)

`getApiForVersion(v)` returns one of three `ZygiskNextAPI` tables (v>=4 full+HYOS,
v>=2 full, else no-symbol-resolver). Function backing:

- `pltHook` → `zn::hook::pltHook` → lsplt (Akar already vendors lsplt)
- `inlineHook` / `inlineUnhook` → `zn::hook::inlineHook` → **Dobby** (not yet vendored)
- symbol resolver (`newSymbolResolver`/`symbolLookup`/`forEachSymbols`/`getBaseAddress`/
  `free`) → `elf_util` `ElfImage` (ported)
- `connectCompanion` → daemon companion protocol (not yet in Akar's zygiskd)
- `getRuntime` → the HYOS runtime (below)

## Dependencies to vendor (from `nyazygisk/loader/src/external/`)

- **dobby** — inline hook engine. Required for `inlineHook` and the HYOS fallback
  inline hooks. The big new dependency.
- **bhook** (bytehook) + **yukiplt** — NyaZygisk's other two PLT engines. Optional:
  `zn_hook` can be trimmed to the lsplt engine only (Akar has lsplt), dropping these.
  Simplest first cut: trim to lsplt + Dobby.
- **lzma** (xz_embedded) — only to re-enable `elf_util`'s `.gnu_debugdata`. Optional.
- lsplt — already in Akar.

## Helper-layer mapping (NyaZygisk → Akar)

The ZN files call NyaZygisk helpers that Akar implements differently:

| NyaZygisk | Akar equivalent |
|---|---|
| `modloader::Dlopen(fd, …)` (by fd) | `akar_cso_load(path)` (by path) — daemon sends the lib path, not an fd |
| `modloader::Dlsym` / `Dlclose` | `akar_cso_sym` / `akar_cso_unload` |
| `modloader::WithImagesLocked` | wrap Akar's own module list, or no-op for Z1 |
| `spoof_virtual_maps` / `spoof_module_maps` / `spoof_fd_maps` | Akar `anon_mem`: `register_module_range` + `anonymize_module_mappings` (map/extend) |
| `is_anonymous_memory_enabled` | read Akar's settings (`get_zygisk_settings`) |
| `solist` / `Linker` trace cleanup | check Akar; may be unneeded with akar_cso |
| `zygiskd::GetZnPlan` / `ReportZnModule` / `ConnectZnCompanion` / `RegisterZnCompanionBroker` | **add** to Akar zygiskd (Rust) + `common/daemon.cpp` (C++) |

## Daemon (zygiskd, Rust)

`zn.rs` already scans `zn_modules.txt`; `zygiskd.rs:72` only logs "runtime not in this
build yet". Replace that gate with a real request: given a process name/path, return
the matching ZN modules' lib paths (+ companion flag). Add the companion socket
endpoints for `connectCompanion`. This is the C++↔Rust protocol the loader calls.

## Injector wiring (`entry.cpp` / `hook.cpp`)

Akar's `entry()` is zygote-only (no TraceMode). 
- **Z1 (zygote):** call `zn::loadAllModules()` in the zygote specialize path
  (`hook.cpp` ~L598, where standard modules load), alongside the normal modules.
- **Z3 (name=/path= targets like artd, installd)** and **Z4 (hyos_spawner):** add
  NyaZygisk's mode handling to `entry` (`TraceMode::ZN_OTHER`, `isHyosSpawner()` →
  `initHyosRuntime()`), which needs the monitor/ptracer to inject non-zygote targets.

## HYOS runtime (the LSPosed-on-HyperOS endpoint)

In `zn_api.cpp`: `initHyosRuntime()` marks the process; `getRuntime` returns
`kHyosRuntime`; `registerModule` stores `ZygiskNextHyosModule`s and installs hooks on
`hyos_spawner` — PLT-hook `selinux_android_setcontext` + `pthread_setname_np` (inline
fallback via Dobby), then `onAppSpecialized` fires after specialization with
process/package/se_info. This is what the LSPosed ZN build on HyperOS uses.

## Milestones

1. **Z1** — load `zn_module` libs targeting zygote, back the vtable (pltHook via lsplt,
   symbols via elf_util); daemon returns the plan. inline/companion/HYOS stubbed.
2. **Dobby + inline** — vendor Dobby, port `zn_hook` (lsplt + Dobby), real
   `inlineHook`/`inlineUnhook`.
3. **Z2 companion** — `connectCompanion` + companion module callbacks + daemon broker.
4. **Z3 targets** — non-zygote `name=`/`path=` injection.
5. **Z4 HYOS** — hyos_spawner runtime + `onAppSpecialized`.

LKM (TapAkar) is the separate track; see `docs/dev/handoff.md` on branch `handoff`.

## Build / test

CI builds on PR to main or `gh workflow run build.yml --ref <branch> -R Najip/AkarZygisk`.
Flash-test each milestone on-device (14T Pro, HyperOS 3). Keep `main` on the working
ptrace path; land ZN behind the detection/plan so a ZN failure can't break normal apps.
