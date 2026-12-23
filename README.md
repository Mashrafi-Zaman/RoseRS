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

1. Download `RoseRS-setup.exe` from the
   [latest release](https://github.com/Mashrafi-Zaman/RoseRS/releases/latest).
2. Run it and choose **Install for me only** (no administrator rights needed) or
   **Install for all users** (asks for administrator permission).
3. Close the ROSELINK app, since a device talks to one app at a time, then open RoseRS.

It needs Windows 10 or 11 with Bluetooth. Windows may show a SmartScreen warning because
the installer is not signed. Updating keeps the choice from step 2 and doesn't ask again.
To change it, uninstall RoseRS first; your settings stay.

## Features

**Devices**
- Finds ROSE devices nearby and shows each one with its picture, ready to connect
- Keeps a list of the devices you added and connects by itself
- Device check with the usual causes when a device can't be found
- Connection popup with the battery levels, which can be turned off
- Nickname, model, firmware version, codec and connection type

**Battery**
- Level of the left and right earphone and the case, with charging marks for all three
- The case doesn't report that it is charging, so RoseRS works it out from the rising level
- Last known case level, and when it was updated, while no earphone is in the case
- Low battery warning

**Sound**
- Equalizer presets with their measured sound curve (Ceramics MK2)
- Ten-band custom equalizer: drag the points, save your own curves, reset
- Noise cancelling with levels, wind reduction, transparency, adaptive and extreme modes
- Noise cancelling with a single earphone, if you allow it
- Codec choice, bass boost, gain, hearing protection and spatial audio

**Controls**
- Touch, tap and wheel actions for each side
- Which noise control modes a press steps through
- Prompt volume and language
- Game mode, dual device, in-ear detection, find my device

**Other devices**
- Speaker groups, headset recording mode, and the full AURAMIC microphone panel

**App**
- Light, dark and system themes
- Installer for one user or for all users

What you see depends on what your model supports. RoseRS knows 54 models; only the
Ceramics MK2 has been tested on real hardware so far. It does not update firmware: use
the official app for that.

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
