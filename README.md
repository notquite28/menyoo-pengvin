# Menyoo for PengVIn

A native Linux trainer for GTA VI story mode. It runs as a PengVIn mod without a Windows runner or DXGI proxy. This port does not include Menyoo Online, Object Spooner, or free camera.

## What you can do

- Spawn and search for vehicles, remove trackers, refuel, and repair your car.
- Teleport on foot or in your current vehicle, save locations, and manage map pins.
- Equip owned weapons from the Weapon Locker, grant weapons separately, and save or apply loadouts.
- Adjust health, wanted level, physique, story cash, time, weather, and population density. Pin frequent actions in Favourites or run supported `.ms` macros.

## Install

You need Linux x86-64, GTA VI title build `1.0.2.1`, and a PengVIn build with mod ABI `1.9`.

Download the Linux archive from [GitHub Releases](https://github.com/notquite28/menyoo-pengvin/releases/latest) and extract its `menyoo-pengvin/` folder into the mods directory selected in the PengVIn launcher. To build from source, run this from the repository root with Rust `1.89` or newer:

```sh
cargo build --manifest-path pengvin/Cargo.toml --release --locked
```

Create `menyoo-pengvin/` in that same mods directory and copy `pengvin/mod.toml` and `pengvin/target/release/libmenyoo_pengvin.so` into it. Enable **Menyoo for PengVIn** in the launcher and start story mode.

## Default controls

| Action | Keyboard | Controller |
| --- | --- | --- |
| Open or close the menu | `F7` | `RB` + D-pad Down |
| Navigate or change a value | Arrow keys | D-pad |
| Select / go back | Enter / Backspace | A / B |
| Search menu options | `Ctrl+F` while the menu is open | Select **Search...** and type on the keyboard |
| Pin or unpin a favourite | Tab | Y |
| Teleport to the active waypoint | `F6` | |

Rebind shortcuts in PengVIn's mod hotkeys. See the [usage guide](pengvin/USAGE.md) for imports, macros, and troubleshooting, and the [port status](pengvin/PROGRESS.md) for the in-game checks still needed on Nightly.

## Credits and license

Based on [Menyoo DX12](https://github.com/joeplenty/menyoo-dx12) by joeplenty. Licensed under the [MIT License](LICENSE).
