# Changelog

## 0.5.1

- Windows: AMD Radeon cards were not recognized in the AMD Display Library, because its vendor field is unreliable.
  The program fell back to the Windows graphics kernel, which reports no power, fan or memory use. Cards are now
  recognized by their device id.
- `rightsaiddisplay sensors` lists every sensor the Radeon driver reports.

## 0.5.0

- Windows: *Search for updates* in the settings window (Extras › Program). It downloads the package of the latest
  GitHub release, checks its SHA-256 checksum and installs it after one Windows prompt. Only when you press the
  button; the settings stay.
- Windows: a proper uninstaller with an entry under *Installed apps*, also reachable from the settings window.
  It asks whether to keep the settings and leaves the display dark.
- The settings window shows the version and links to the releases.
- New command `rightsaiddisplay off` switches the display dark.

## 0.4.0

- Renamed to RightSaidDisplay. The installers remove earlier versions (RightDisplay, Kuehlerdisplay) and keep
  the settings of RightDisplay.
- Warns when another program drives the display as well, and a second service refuses to start.
- Release packages carry the version in their name and come with SHA-256 checksums.

## 0.3.0

- AMD Radeon on Windows through the AMD Display Library, otherwise the Windows graphics kernel.
- The settings window falls back to Direct3D or Vulkan when OpenGL is missing and reports errors visibly.
- Service log on Windows; `rightsaiddisplay sensors` prints to the console and reports every graphics source.
- Reset everything or a single zone to defaults.
- Digits stay readable with every pattern; a hint with a fix when they are dark.
- Windows installer: PawnIO without winget, unattended mode.

## 0.2.0

- Pages for memory, SSD, network, clock, text and a custom page; 24 effects in four zones; presets, profiles,
  heat warning, night mode; brightness above the vendor maximum.

## 0.1.0

- First version: CPU and GPU readings, six effects, Linux and Windows.
