# Menyoo for PengVIn

A native Linux story-mode trainer for GTA VI. Spawn vehicles, use weapon loadouts, save teleport locations, run macros, and adjust player and world settings. This port does not need a DXGI proxy or Windows runner.

[Usage guide](USAGE.md) · [Port progress and verification](PROGRESS.md)

## Requirements

- Linux x86-64 and GTA VI title build `1.0.2.1`.
- PengVIn with mod ABI `1.9`.
- Rust `1.89` or later to build from source.

## Build and install

From the repository root:

```sh
cargo build --manifest-path pengvin/Cargo.toml --release --locked
```

Create `menyoo-pengvin/` inside the mods folder selected in the PengVIn launcher. Copy these files into it:

- `pengvin/mod.toml`
- `pengvin/target/release/libmenyoo_pengvin.so`

Enable **Menyoo for PengVIn** in the launcher, then start story mode. Press `F7` or `RB` + D-pad Down to open the menu. Use Up/Down to browse, Enter or A to select, Backspace or B to go back, and Tab or Y to pin actions to **Favourites**.

`F6` travels to a map waypoint, `Alt+T` moves forward, `Alt+H` heals the player, and `Alt+B` toggles Bullet Time. Rebind these shortcuts in PengVIn's mod hotkeys. For settings, imports, file locations, and troubleshooting, see the [usage guide](USAGE.md).

The original [Menyoo DX12](https://github.com/joeplenty/menyoo-dx12) is by joeplenty. The port and the Windows source in the parent tree are under the [MIT license](../LICENSE).
