# RoseRS

A small native Windows app for ROSESELSA / ROSE Technics earphones, headphones,
speakers and the AURAMIC wireless microphone. Written in Rust with egui, in the
same Material 3 look as SplendidRS. English only, with light, dark and system themes.

RoseRS is an independent project. It is not made or supported by ROSESELSA or
ROSE Technics.

| | |
| --- | --- |
| ![Device page](docs/device.png) | ![Sound page with the measured curve](docs/sound.png) |
| ![Connection popup](docs/popup.png) | ![Light theme](docs/device-light.png) |

<details><summary>Controls page</summary>

![Controls page](docs/controls.png)

</details>

## Install

Download `RoseRS-setup.exe` from the
[latest release](https://github.com/Mashrafi-Zaman/RoseRS/releases/latest). It needs
Windows 10 or 11 with Bluetooth, and no administrator rights. Close the ROSELINK app
first: a device talks to one app at a time.

## What it does

- Finds ROSE devices nearby, keeps a list of the ones you added, and connects by itself
- Battery with the last known case level and case charging, firmware version, nickname and connection popup
- Noise control with levels, wind reduction, adaptive and extreme modes
- Equalizer presets with their measured sound curve (Ceramics MK2), ten-band
  custom curves you can save, bass boost, gain, hearing protection, codec, spatial audio
- Touch, tap and wheel actions, noise control cycle, prompt volume and language
- Game mode, dual device, in-ear detection, find my device
- Speaker groups, headset recording mode, and the full microphone panel
- 54 models. Only the Ceramics MK2 has been tested on real hardware so far

It does not update firmware. Use the official app for that.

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
| `src/link` | Bluetooth serial and LE connections, device discovery |
| `src/pages`, `src/ui` | Screens and widgets |
| `tests/data` | Reference bytes for every command |
| `docs` | Screenshots (sample data) |

## Licence

The source code is under the [MIT licence](LICENSE). The Roboto fonts in
`assets/fonts` are by Google, under the [Apache License 2.0](assets/fonts/LICENSE).
ROSESELSA, ROSE Technics, ROSELINK and the model names belong to their owners.
