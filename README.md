# RightDisplay

Drives the display of the **Thermalright Peerless Assassin 140 Digital** CPU cooler on Linux and Windows.
A small replacement for the vendor software that needs neither HWiNFO nor .NET.

> Unofficial project, not affiliated with or endorsed by Thermalright. Use at your own risk.

![Settings window](docs/screenshot.png)

## Features

- **Pages:** processor, graphics card, memory, SSD, network, clock and date, ticker text and a custom page
  with freely assignable fields, alternating if you like
- **Lighting:** 24 effects, for the whole display or separately for digits, top bar, double line and corner;
  including meters, history and per-core load driven by live readings, and LEDs painted one by one
- **Readings:** update interval from 0.25 to 10 s, smoothing, °C/°F
- **Extras:** heat warning, night mode, presets and your own profiles
- User interface in English and German, following the system language

A service drives the display. The window only changes the settings and can be closed afterwards.

## Supported hardware

USB ID `0416:8001` with model byte 80 (141 LEDs). Other Thermalright coolers share the USB ID but have
different LED chains; they are detected and rejected.

| | Linux | Windows |
|---|---|---|
| Status | tested on real hardware | tested in a Windows 11 VM with the real display; sensors of real hardware still to be confirmed |
| CPU temperature and power | k10temp / coretemp, RAPL | via [PawnIO](https://pawnio.eu) |
| NVIDIA | NVML | NVML |
| AMD Radeon | amdgpu (untested) | AMD Display Library, otherwise the Windows graphics kernel (untested) |
| Other graphics cards | – | Windows graphics kernel: temperature, clock, load (no power) |

## Linux

Needs a Rust toolchain and systemd.

    cargo build --release
    linux/install.sh                # also updates an existing installation
    linux/install.sh --uninstall

Runs as `rightdisplay.service`. Log: `journalctl -u rightdisplay`.
Print all readings and graphics sources once: `sudo rightdisplay sensors`.

## Windows

`./package.sh` cross-compiles on Linux and creates `package/RightDisplay-Windows.zip`. Unpack it, double-click
`install.cmd`, then quit the vendor software and remove it from autostart. Uninstall: `install.cmd uninstall`.

For an unattended installation run `install.ps1 -PawnIO yes` (or `no`) in an elevated PowerShell.
The service writes its log to `%ProgramData%\RightDisplay\service.log`. `rightdisplay sensors` in a terminal
prints every reading and what each graphics source finds.

Windows only exposes CPU temperature and power through a kernel driver. RightDisplay uses PawnIO (signed,
open source) and the installer offers to install it. Without it those two readings show `--`.

## Brightness

100 % equals the maximum of the vendor software (40 % duty per LED). Up to 250 % is possible, but above 100 %
the sum of all LEDs is capped (`SUM_LIMIT` in `src/usb.rs`), because the display only announces 100 mA on USB.

## Source overview

| File | Content |
|---|---|
| `src/display.rs` | LED chain, digits, effects (shared by service and preview) |
| `src/usb.rs` | USB protocol |
| `src/sensors*.rs` | Readings per operating system |
| `src/gpu_windows.rs` | Graphics cards without NVML on Windows |
| `src/log.rs` | Service log |
| `src/service.rs` | Service loop |
| `src/window.rs` | Settings window |
| `src/presets.rs` | Ready-made moods |
| `src/lang.rs` | German translation |

Settings and profiles live in `/var/lib/rightdisplay` or `%ProgramData%\RightDisplay`.
Set `RIGHTDISPLAY_DIR` to use another directory for experiments.

## Credits and license

[GPL-3.0-or-later](LICENSE).

- The USB protocol and the LED order come from
  [Lexonight1/thermalright-trcc-linux](https://github.com/Lexonight1/thermalright-trcc-linux) (GPL-3.0-or-later).
- `windows/module` contains signed modules from
  [PawnIO.Modules](https://github.com/namazso/PawnIO.Modules) (LGPL-2.1-or-later).

Thermalright and Peerless Assassin are trademarks of their respective owners and are only used to describe
compatibility.
