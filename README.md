# RoseRS

A small native Windows app for ROSESELSA / ROSE Technics earphones, headphones,
speakers and the AURAMIC wireless microphone. Written in Rust with egui, in the
same Material 3 look as SplendidRS. English only, with light, dark and system themes.

RoseRS is an independent project. It is not made or supported by ROSESELSA or
ROSE Technics.

## What it does

- Battery, firmware version and connection state
- Noise control with levels, wind reduction, adaptive and extreme modes
- Equalizer presets, ten-band custom curves you can save, bass boost, gain,
  hearing protection, codec, spatial audio
- Touch, tap and wheel actions, noise control cycle, prompt volume and language
- Game mode, dual device, in-ear detection, find my device
- Speaker groups, headset recording mode, and the full microphone panel
- 54 models, plus a preview mode to look at any of them without the hardware

It does not install firmware. Use the official app for that.

## Build

Needs the `x86_64-pc-windows-gnu` Rust toolchain, `windres` for the icon and
Inno Setup 6 for the installer.

    cargo test
    cargo build --release
    powershell -File build.ps1    # all of the above plus the installer

`RoseRS.exe --diagnose` writes what the radio and the first device report to
`%TEMP%\RoseRS-diagnose.txt`. It changes no setting.

## Layout

| Path | Contents |
| --- | --- |
| `data/models.json` | What each model supports |
| `src/proto` | The four wire protocols |
| `src/link` | Bluetooth serial and LE connections, device discovery, preview device |
| `src/pages`, `src/ui` | Screens and widgets |
| `tests/data` | Reference bytes for every command |
