<p align="center">
  <img src="module/src/webroot/logo.png" width="128" alt="Akar Zygisk">
</p>

<h1 align="center">Akar Zygisk</h1>

<p align="center">
  <a href="https://github.com/Najip/Akar-Zygisk/releases"><img src="https://img.shields.io/github/v/release/Najip/Akar-Zygisk?include_prereleases&label=release" alt="release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/Najip/Akar-Zygisk" alt="license"></a>
  <img src="https://img.shields.io/badge/root-KernelSU%20%7C%20Magisk-3d85f8" alt="root">
</p>

A standalone **Zygisk** for KernelSU and Magisk, with a WebUI that tells you at a glance whether
it is working. Zygisk is the layer that lets Zygisk modules — LSPosed and the rest — run inside
app processes; KernelSU needs a standalone one, and this is it.

## Quick start

1. Flash the zip from [Releases](https://github.com/Najip/Akar-Zygisk/releases) in KernelSU or
   Magisk (with Magisk's built-in Zygisk off). Reboot.
2. Open the module's WebUI. The Status tab shows **Working** or, if something is wrong, why.
3. Install your Zygisk modules as usual.

## What you get

- Works with current KernelSU and with Magisk.
- Runs standard Zygisk modules, and lists Zygisk Next API modules it finds.
- A WebUI: status, loaded modules, device info, log export, themes, and English / 中文 /
  Indonesia.
- **Mirage** — optional anonymous module memory.
- Module unmount that steps aside when SUSFS or KernelSU already handle it.

Something not working? Open the WebUI, use **Save log to Download**, and attach that file when
you report it.

## License

GPL-3.0. Built on the open-source Zygisk / Zygisk Next lineage, with thanks to their authors and
to the KernelSU, LSPosed and SUSFS communities. See `LICENSE` and the source file headers.
