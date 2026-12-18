# AkarZygisk — developer handoff & Taproot (LKM) plan

Repo: `Najip/AkarZygisk` · this doc lives on branch `handoff` at `docs/dev/handoff.md`.
Last updated: 2026-12-19. Current `main`: build 31 (`3ec8128`), version `v0.1.0`.
Module id stays `akar-zygisk` (data paths `/data/adb/akar-zygisk`, module dir
`/data/adb/modules/akar-zygisk`); only the display name and repo were renamed to
AkarZygisk.

Two tracks are documented here:
1. **Open problem** — a ptrace-based detector that still flags the module, and the
   build-31 attempt that did not fix it. See if it can be solved.
2. **Taproot** — the kernel-level (LKM) injection that retires the whole ptrace
   detection class. This is the main build. Start at **M0**.

## Conventions (follow these)

- Commits are authored as Najip and GPG-signed (openpgp). Subject line 50–72 chars,
  detail in the body (a few lines); longer rationale goes in code comments, not the
  commit. No assistant/tooling attribution anywhere in the tree or in commits/PRs.
- Builds: GitHub `ubuntu-latest`, `.github/workflows/build.yml`. Push to `main` →
  rolling `canary` prerelease (deletes + recreates the `canary` tag). After any push
  to `main` or PR, watch the CI run to completion and fix failures. Zip name:
  `AkarZygisk-v0.1.0-<commitcount>-<sha>-<variant>.zip`.
- Device under test: Xiaomi 14T Pro, HyperOS 3, SoC mt6989, kernel `6.1.176`,
  KMI `android14-6.1`, GKI, arm64-v8a, **stock official KernelSU (driver mode) +
  SUSFS v2.4.0**. **No TWRP** — recovery is KSU safe mode or a PC reflash. Never
  blind-flash anything that touches boot; stage it and rely on the persistent boot
  trace at `/data/adb/akar-zygisk/boot-trace.log` (file-based, present in release).

## Current state

Standalone Zygisk for KernelSU/Magisk, reverse-engineered from legacy (pre-v4)
Zygisk Next. Base for StrongBoxGone and RKP-Mfr-Auto-Match.

Duck Detector is **green** on the release build. What got it there, in order:
- `module/src/sepolicy.rule` — narrowed `allow * tmpfs * *` to `allow zygote tmpfs
  file *` (cleared DirtySepolicy).
- `anon_mem.cpp` (Mirage) — range-based matching via `register_module_range` /
  `dl_iterate_phdr` instead of matching the shared `"jit-cache"` memfd name, which
  was clobbering ART's JIT cache and crashing apps.
- `external/remoteloader` — the loader is mapped into zygote by a remote ELF loader
  (ported from BreZygisk/ReZygisk), so it never gets a linker soinfo. Cleared the
  Memory "abnormal soinfo address" DANGER.
- loader self-unmap — after specialization each app unmaps its own `libzygisk.so`
  image (hook `pthread_attr_setstacksize`, musttail into `munmap`). Cleared the
  Memory "maps-only module" / `dl_iterate_phdr` warning. Zygote stays resident.
- release build — strips `LOGV`/`LOGD` and redirects the log fd to the daemon, so
  the `zygisk-core64` tag never reaches system logcat. Cleared the logcat leak.

Mirage (anonymous-memory option) is presented as a signature WebUI card: gradient
hairline border, a haze that sweeps once when the card opens, a glyph that lights
up, a glowing toggle, and a live state line. `remoteloader` must be built
`-fno-lto` (its objcopy symbol-localize step cannot rewrite LTO bitcode).

## Architecture map

- `zygiskd/` — Rust daemon: module runtime, companion processes, control socket
  (`magisk_file` label), status.
- `loader/src/ptracer/monitor.cpp` — the monitor. Seizes **init (pid 1)** with
  `PTRACE_O_TRACEFORK` (line ~343) to catch zygote's birth; on `app_process` exec,
  stops zygote, detaches it with `SIGSTOP`, and spawns `zygisk-ptrace` to inject.
- `loader/src/ptracer/ptracer.cpp` — `trace_zygote()`: seizes the zygote with
  `PTRACE_O_EXITKILL`, `inject_on_main()` remote-maps `libzygisk.so`
  (`rl_inject_loader`, no soinfo), restores entry, resumes, detaches.
- `loader/src/injector/{hook,entry}.cpp` — the injected loader: installs Zygisk
  PLT/JNI hooks on `nativeForkAndSpecialize` etc., loads modules via CSOLoader
  (`external/csoloader`, no soinfo), self-unmaps per app after specialize.
- `module/src/webroot/` — WebUI (`index.html`, `app.js`, `style.css`, `i18n.js`).
- `module/src/*.sh` — lifecycle (`post-fs-data.sh`, `service.sh`, `customize.sh`).

## OPEN PROBLEM — ptrace GETEVENTMSG detection (unsolved)

Detector: **wu.Zygisk.Detector v1.7** (same method as `apkunpacker/DetectZygisk`,
from ReZygisk issue #171). It is **not** TracerPid-based. In an app it:
1. `fork()`s a child,
2. the child `ptrace(PTRACE_ATTACH)`es its own parent (the app),
3. `waitpid`,
4. `ptrace(PTRACE_GETEVENTMSG)` on the parent.

On a ptrace-Zygisk device the returned message is **the zygote pid** — a value that
leaks from the `PTRACE_EVENT_FORK` the monitor's `PTRACE_O_TRACEFORK` on init
produces when init forks zygote, and which persists down the process tree. The
detector's screen literally prints `Zygote Pid: <n>` — that printed number is the
leaked `GETEVENTMSG` value. This method flags **every** ptrace Zygisk (ZN, ReZygisk,
NeoZygisk) and does **not** flag Magisk's own zygisk (different injection).

### Build-31 attempt (did NOT work on 6.1.176)

In `ptracer.cpp` `trace_zygote()`, on the success path after injection
(`STOPPED_WITH(SIGCONT, 0)`), before detaching zygote: resume zygote into one
`PTRACE_SYSCALL` stop, intending to reset zygote's `ptrace_message` to 0 so apps
forked afterwards inherit 0:

```
if (ptrace(PTRACE_SYSCALL, pid, 0, SIGCONT) != -1) { WAIT_OR_DIE; ptrace(PTRACE_DETACH, pid, 0, 0); }
else { ptrace(PTRACE_DETACH, pid, 0, SIGCONT); }
```

Result: boots fine, no regression, Duck still green — but wu.Zygisk.Detector is
**still red**, still printing the zygote pid. The DetectZygisk author noted the
single `PTRACE_SYSCALL` clear worked "on their device," i.e. it is kernel/ROM
specific; HyperOS 3 / 6.1.176 / mt6989 behaves differently. The scrub is kept as
minor hardening but is not a fix.

### Hypotheses to test (needs on-device instrumentation)

- **H1 — wrong source.** The app's `ptrace_message` may not be inherited from
  zygote via `copy_process` on this kernel; it may be set by a different event.
  Measure the actual value: a tiny native harness in an app that reproduces the
  detector (fork → `PTRACE_ATTACH` parent → `GETEVENTMSG`) and logs it, compared
  across app types.
- **H2 — wrong process.** Only the main `zygote64` is scrubbed. Apps may come from
  the **usap** pool or **app_zygote**, or from `zygote32`, whose `ptrace_message`
  was never scrubbed. Scrub every zygote variant and the usap pool.
- **H3 — syscall-stop doesn't zero it.** On this kernel `GETEVENTMSG` after a
  syscall-stop may return the last *event* message rather than 0. Verify; if so,
  find a primitive that actually zeroes `ptrace_message`, or force an event whose
  message is 0.
- **H4 — continuous re-seat.** init stays seized with `TRACEFORK` for zygote-restart
  detection, so the message is re-produced on every init fork. Consider dropping
  `TRACEFORK` on init after the first zygote is caught and re-arming only on zygote
  death (risk: missing a restart).
- **H5 — timing.** Zygote may fork its first children (preload/usap) before the
  scrub runs or before detach completes. Ensure the scrub finishes before zygote
  resumes forking.

### Debug plan

This is kernel/ROM-specific and cannot be solved blind. With the device: build the
reproducer harness above, log `GETEVENTMSG` per app class (main-zygote app vs usap
vs app_zygote), correlate with boot-trace lines added to the ptracer scrub (log the
pid scrubbed), and determine which process's `ptrace_message` the detector reads;
then scrub that one with the right primitive. If it stays fragile, do not
over-invest — Taproot removes the entire ptrace surface and is the real answer.

## TAPROOT — kernel-level (LKM) injection

Goal: inject `libzygisk.so` into zygote from the kernel, **with no ptrace**, as a
standalone `.ko` on stock official KernelSU (+ SUSFS). No ptrace means no TracerPid,
no `PTRACE_EVENT_FORK`/`GETEVENTMSG` leak (the open problem above disappears), no
fork-probe, and the remote-loader soinfo trick and self-unmap become unnecessary.

### Mechanism (from studying YukiZygisk)

At zygote exec, the kernel replaces the native `AT_ENTRY` auxv value with a
trampoline. A small freestanding resolver (no imports/relocations/TLS) runs inside
zygote after Bionic initializes the executable, validates `AT_BASE`, resolves the
linker exports `__loader_android_dlopen_ext` (4-arg, with caller), `__loader_dlsym`,
`__loader_dladdr`, `__loader_dlclose`, `__loader_dl_iterate_phdr`, `__loader_dlerror`,
pins `libc.so` by identity, loads the loader from a staged fd, then jumps to the
real entry. See the reference write-up captured from YukiSU
(`docs/yukizygisk-native-bootstrap.md` in that repo) for the resolver/handoff
details.

### Strategy: adapt and replicate, do not copy

YukiZygisk cannot be lifted file-for-file into a standalone `.ko` — it is part of
the YukiSU kernel, not a module. Evidence from the source:
- `kernel/feature/yukizygisk/Kbuild` adds every object to `kernelsu-objs` (compiled
  into the kernelsu core) and even wires its SELinux rules into `selinux/rules.o`.
- the exec trigger is a `ksu_lsm_hook` on `selinux_bprm_committed_creds` (`exec.c`,
  via `hook/lsm_hook.h` + `infra/hook_lifetime.h`) — KSU's own in-kernel LSM-hook
  framework, not reachable from a loadable module.
- it reads KSU-internal state: `ksu_is_safe_mode_requested`,
  `ksu_export_uid_policy_snapshot`, `READ_ONCE(ksu_module_mounted)` (`main.c`), and
  the userspace half demands YukiSU's `YZ_RUNTIME_CAP_NATIVE_LIBC_BOOTSTRAP_V1`.
Using it as-is means shipping the YukiSU kernel, which makes AkarZygisk redundant.

So replicate the **technique** as Akar's own GPL code, crediting YukiSU/YukiZygisk
in the source (understated, same tone as the ZN credit). Two halves:

**Replicate** (the hard, KSU-independent core — their `injector.c`, `payload.c`,
`early_native.c`, `native_stub.h`, `native_blob{32,64}.h`): the `AT_ENTRY`
trampoline + freestanding resolver described above. It operates on the target's own
memory/registers and is the reusable part — re-implement it, don't invent it.

**Replace** (the KSU-integration glue — write our own):
- *trigger*: instead of KSU's LSM-hook framework, install our own exec hook from the
  `.ko` — a kprobe (candidates below), resolving unexported symbols via
  `/proc/kallsyms` + lkmloader, the `rkpvb.ko` pattern we already ship.
- *target decision*: drop the KSU safe-mode / uid-policy / module-mount reads;
  Akar's own daemon decides who to inject.
- *userspace*: wire the resolver to load Akar's `libzygisk.so` and hand off to the
  existing `zygiskd` + loader — no YukiSU Core, no ksud handshake, no capability bit.

Net: M2 is "port YukiZygisk's trampoline/resolver onto our own kprobe trigger and
daemon," not "invent a kernel injector from nothing" — still the long pole, but
standing on a proven, tested mechanism.

### Exec-hook candidates (kprobe trigger)

A kprobe-based LKM that hooks the exec path and stages the trampoline from the
`.ko`, in the target's own context (like `rkpvb.ko` does nofault user copies).
Candidate hook points to evaluate on-device (check availability from the kernel
dump first): the auxv/stack setup during ELF load (`create_elf_tables`,
`load_elf_binary`), `begin_new_exec`/`finalize_exec`, or `do_execveat_common`
followed by manipulating the new `mm`'s stack to rewrite `AT_ENTRY`. Reuse the
nofault user-copy pattern from `rkpvb.ko` (untag the address, `pagefault_disable`,
`__copy_{from,to}_user_inatomic`). Prove the hook before attempting any memory
write (M1). Note YukiZygisk's own trigger is the `selinux_bprm_committed_creds` LSM
point — a kprobe on that same function is the most faithful replication.

### Mode selection — `inject_mode`

Config key `inject_mode` in `/data/adb/akar-zygisk/config`: `auto` (default) |
`lkm` | `ptrace`.
- `auto` → LKM when a usable object exists for this kernel (built-in KMI match,
  self-built, or made-from-boot), else ptrace.
- `ptrace` → force the legacy monitor (the test toggle).
- `lkm` → force kernel injection (self-built non-GKI who want it).
Default is LKM on supported / self-built devices; the toggle forces ptrace.
Wiring: startup (`post-fs-data.sh` / `service.sh` / daemon) resolves the mode — if
LKM, load the Taproot `.ko` via the loader and **skip** the ptrace monitor; else
start the monitor. The WebUI toggle writes `inject_mode`.

### Delivery / build — port from RKP-Mfr-Auto-Match (do not reinvent)

RKP already solves the whole loader + build + self-build pipeline. Port and
generalize it (drop the rkpvb-specific vb_state/Duck logic; parameterize module
name, `.ko` directory, insmod params):
- `lkm/DESIGN.md`, `lkm/kernel/` — kernel object layout + DDK Kbuild.
- `module/rkpvb_lkm.sh` → `akar_lkm.sh`: KMI detect (`kmi_of`/`detect_kmi`),
  `setkmi` pin, built-in/custom/made `.ko` pick (`pick_ko`), insert via lkmloader
  with insmod fallback, hot load/unload, boot-load with the `$GUARD` bootloop
  guard, `status`, `dump`, `install`, `make <boot-image>`.
- `module/filepick.sh` — the WebUI file picker (.ko / boot image from /sdcard).
- `tools/custom-lkm/build.sh` + `.github/workflows/custom-lkm.yml` — self-build
  against the phone's own config in the user's fork (`dump` → upload → `install`).
- `.github/workflows/build.yml` lkm matrix — one object per KMI in
  `ghcr.io/ylarod/ddk-min:<kmi>`; loader job builds `maxsteeel/lkmloader` with zig.
lkmloader patches vermagic and resolves unexported symbols from `/proc/kallsyms`,
so a generic GKI object inserts on an OEM kernel. Publish the `.ko` as a raw
release asset (the phone's downloaders need it unzipped).

### Milestones

- **M0 — foundation, no kernel risk.** Port the RKP loader into Akar (generalized
  `akar_lkm.sh` + filepick), add the `inject_mode` config + resolution in startup,
  and stand up the per-KMI DDK CI for `android14-6.1` (object slot can be empty /
  a stub at first). Userspace + CI only. **Start here.**
- **M1 — prove the hook, minimal risk.** A trivial `.ko` (built by M0's CI, loaded
  by the loader) that only kprobes the exec path and writes a boot-trace line when
  zygote starts. Confirms the hook fires on 6.1.176. No memory writes, no injection.
- **M2 — real injection, the long pole.** Replicate YukiZygisk's AT_ENTRY
  trampoline + freestanding resolver (see "adapt and replicate" above) retargeted to
  load Akar's `libzygisk.so`. Built and flashed incrementally, boot-trace guarded;
  validate the Zygisk module stack still loads and that wu.Zygisk.Detector goes clean.
- After M2 passes on-device, `auto` resolves to LKM; ptrace remains the fallback.

## Deferred until injection works (owner's call)

- WebUI: show the resolved inject mode on the Status screen.
- Live **Active ✅ / ❌** in `module.prop` `description` (shown in the KSU manager
  module list), driven by a post-boot status check that rewrites the description.

## Open risks

- Standalone kernel zygote injection on stock KSU is bleeding-edge and
  bootloop-prone. Stage every step; keep `main` on the ptrace path until Taproot is
  proven on the device.
- `module/update.json` `zipUrl` points at a fixed `akar-zygisk-release.zip` asset
  that CI does not produce (it uploads the versioned zip). Pre-existing; fix if the
  root-manager update button is wanted (upload a stable-named asset, or point the
  updater at the releases API as the WebUI already does).
