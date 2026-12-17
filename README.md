# RightSaidDisplay

Drives the segment display of the **Thermalright Peerless Assassin 140 Digital** CPU cooler on Linux and
Windows. A small, free replacement for the vendor software (TRCC) that needs neither HWiNFO nor .NET.

> Unofficial project, not affiliated with or endorsed by Thermalright. Use at your own risk.

![Settings window](docs/screenshot.png)

## Features

- **Pages:** processor, graphics card, memory, SSD, network, clock and date, scrolling text and a custom page
  with freely assignable fields, alternating with cut, fade or wipe
- **Lighting:** 24 effects such as rainbow, comet, fire, aurora or plasma, for the whole display or separately
  for digits, top bar, double line and corner; meters, history and per-core load driven by live readings;
  paint every LED yourself
- **Readings:** update interval from 0.25 to 10 seconds, smoothing, °C or °F
- **Extras:** heat warning, night mode, 12 presets, your own profiles, reset to defaults
- **Brightness** up to 250 % of the vendor maximum, with a cap on the total current
- User interface in English and German, following the system language

A small service drives the display. The settings window only changes the settings and can be closed afterwards.

## Supported hardware

Only the **Peerless Assassin 140 Digital**: USB ID `0416:8001` ("Nuvoton HID Transfer") with model byte 80
and 141 LEDs. Other Thermalright "Digital" coolers share the USB ID but have different LED layouts; the program
detects and rejects them.

| | Linux | Windows |
|---|---|---|
| Tested on | Ubuntu 26.04 (Ryzen 9 5950X, RTX 3050) | Windows 11 desktop and virtual machine |
| CPU temperature and power | k10temp / coretemp, RAPL | through the [PawnIO](https://pawnio.eu) driver |
| NVIDIA | NVML | NVML |
| AMD Radeon | amdgpu | AMD Display Library |
| Other graphics cards | – | Windows graphics kernel: temperature, clock, load (no power) |

## Installation

Download the package for your system from [Releases](../../releases). The checksums are in `SHA256SUMS.txt`.

### Linux

Needs systemd and an x86-64 system.

    tar xf RightSaidDisplay-*-linux-x86_64.tar.gz
    RightSaidDisplay/install.sh               # asks for sudo; run it again to update
    RightSaidDisplay/install.sh --uninstall

The settings window is in the application menu. The service runs as `rightsaiddisplay.service`
(`journalctl -u rightsaiddisplay`).

### Windows

1. Unpack the zip and double-click `install.cmd`. It asks for administrator rights once.
2. The installer offers the PawnIO driver, which Windows needs to report CPU temperature and power.
   Without it those two readings show `--`.
3. Quit the vendor software (TRCC) and remove it from autostart, otherwise both fight over the display and
   it flickers. RightSaidDisplay warns you if it finds it running.

The settings window is in the start menu. For an unattended installation run `install.ps1 -PawnIO yes` (or `no`)
in an elevated PowerShell.

**Updating:** in the settings window under *Extras › Program › Search for updates*. The window asks GitHub for the
latest release, shows what changed, downloads the Windows package, checks it against `SHA256SUMS.txt` and runs its
installer; Windows asks for administrator rights once, and the settings stay. GitHub is only contacted when you
press the button. You can always download a release yourself and run `install.cmd` again instead.

**Uninstalling:** *Settings › Apps › Installed apps › RightSaidDisplay › Uninstall*, the button under *Extras* in
the settings window, or `install.cmd uninstall`. It asks whether to delete your settings as well and leaves the
display dark. PawnIO stays because other programs may use it; it has its own entry under Installed apps. For
scripts: `uninstall.ps1 -Quiet` (add `-RemoveSettings` to delete them) in `C:\Program Files\RightSaidDisplay`.

**Warnings you may see:** the program is not code-signed, so SmartScreen may ask "Windows protected your PC";
choose *More info*, then *Run anyway*. Some virus scanners are suspicious of programs that talk to a kernel
driver such as PawnIO.

Updating removes earlier versions that ran under the names *RightDisplay* or *Kuehlerdisplay* and keeps the
settings of RightDisplay.

## Troubleshooting

| Problem | What to do |
|---|---|
| The display flickers | Another program drives it as well, usually the vendor software. The window names it. |
| The digits stay dark | The window explains why (no page selected, lighting off, brightness 0) and offers a fix. |
| No CPU temperature on Windows | Install PawnIO. Virtual machines never report it. |
| The window does not open | Start it with `rightsaiddisplay --renderer wgpu` (for machines without OpenGL). |
| Anything else | Run `rightsaiddisplay sensors` in a terminal; it prints every reading and graphics source. The service log is in `%ProgramData%\RightSaidDisplay\service.log` or the systemd journal. |

## Brightness

100 % equals the maximum of the vendor software (40 % duty per LED). Up to 250 % is possible, but above 100 %
the sum of all LEDs is capped (`SUM_LIMIT` in `src/usb.rs`), because the display only announces 100 mA on USB.
Saturated colors therefore get much brighter, white hardly at all.

## Building

Needs Rust 1.95 or later.

    cargo test
    cargo build --release
    linux/install.sh

`./package.sh` builds both packages on Linux; the Windows part is cross-compiled with
[cargo-zigbuild](https://github.com/rust-cross/cargo-zigbuild) and zig.

| File | Content |
|---|---|
| `src/display.rs` | LED chain, digits, effects (shared by service and preview) |
| `src/usb.rs` | USB protocol |
| `src/sensors*.rs`, `src/gpu_windows.rs` | Readings per operating system |
| `src/service.rs` | Service loop |
| `src/window.rs` | Settings window |
| `src/presets.rs` | Ready-made moods |
| `src/rivals.rs` | Detects other programs driving the display |
| `src/update.rs` | Update check and download from the GitHub releases (Windows) |
| `src/lang.rs` | German translation |
| `windows/*.ps1` | Installer, updater and uninstaller for Windows |

Settings and profiles live in `/var/lib/rightsaiddisplay` or `%ProgramData%\RightSaidDisplay`. Set
`RIGHTSAIDDISPLAY_DIR` to use another directory for experiments.

## Contributing

Bug reports and pull requests are welcome. Please include the output of `rightsaiddisplay sensors` and the
service log. Support for other coolers needs someone who owns one and maps its LED chain; the protocol is the
same.

## Credits and license

[GPL-3.0-or-later](LICENSE).

- The USB protocol and the LED order come from
  [Lexonight1/thermalright-trcc-linux](https://github.com/Lexonight1/thermalright-trcc-linux) (GPL-3.0-or-later).
- Reading AMD graphics cards on Windows follows
  [LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor) (MPL-2.0).
- `windows/module` contains signed modules from
  [PawnIO.Modules](https://github.com/namazso/PawnIO.Modules) (LGPL-2.1-or-later).

Thermalright and Peerless Assassin are trademarks of their respective owners and are only used to describe
compatibility.
