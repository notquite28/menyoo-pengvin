# Menyoo for PengVIn

Native story-mode trainer for the title's 1.0.2.1 build, using the PengVIn 1.9 mod ABI. No DXGI proxy or Windows runner is needed. The original Windows Menyoo DX12 remains in the parent tree, under its MIT license.

## Build and install

From this directory on Linux x86-64:

```sh
cargo build --release --locked
```

Create `menyoo-pengvin/` inside the mods folder selected in the PengVIn launcher. Copy `mod.toml` and `target/release/libmenyoo_pengvin.so` there, enable the mod in the launcher, then start story mode.

F7 or RB + D-Pad Down opens and closes the menu by default. Rebind **Toggle Menyoo** in PengVIn's mod hotkeys. Browse with Up/Down or the D-pad and select with Enter or A. Backspace and B go up one level. Page Up/Page Down and the shoulder buttons move through long lists. Escape closes the menu. In PengVIn's mod settings, choose a Modern or Classic header and whether movement passes through while Menyoo is open.

- **Player:** Restore Health, Clear Wanted Level, God Mode and Never Wanted.
- **Vehicle:** Spawn, repair, clean, start and stop the engine. To strip a tracker, get in the vehicle and select **Remove Tracker**. The menu checks the slot after requesting removal. For spawning, stand on foot and face clear ground. Leave other vehicle spawners idle until PengVIn replies; its result is shared and has no request ID.
- **Weapons:** Refill the held weapon, toggle infinite ammo, or toggle no reload.
- **Teleport:** Go to a waypoint, remember one spot for the session, or keep persistent spots under **Saved Locations**. Copy your Windows `Favourites.ini` into `<mods>/.pengvin/data/menyoo-pengvin/` before starting. New saves append to that file. Teleport requires being on foot and the destination ground to be loaded.
- **World:** Set the time, hold a weather preset, or hand control of the weather back to the game.
- **Camera:** Toggle a detached camera, then close the menu. Use WASD to move, Q/E to descend or rise, arrows to aim, and Shift for faster movement. Reopen Menyoo to switch back. The camera stays within 80 meters of where it was activated.

## Menyoo vehicle files

Copy Menyoo DX12 `menyooStuff/Vehicles/*.json` files into `<mods>/.pengvin/data/menyoo-pengvin/Vehicles/`. The mod reads them at title startup and lists them above the stock catalog. Invalid imports are logged in `<mods>/.pengvin/logs/menyoo-pengvin.log`.

Imported entries spawn the stock road-vehicle model only. Paint, tuning, attachments and other saved properties do not transfer. Spawned vehicles can retain trackers; use **Remove Tracker** after getting in. The `disable_tracker` preset flag is not applied automatically. Boats, aircraft, trains and trailers are not in the menu.

## Menyoo macros

Put `.ms` files in `<mods>/.pengvin/data/menyoo-pengvin/scripts/` before launch. Open **Scripts & Macros** to run one or stop it. Supported commands: `notify`, `wait`, `repeat`/`end`, `set_time`, `set_time_scale`, `god_mode`, `never_wanted`, and `teleport`. Teleport requires loaded ground, and time scale is limited to `0.1` to `1.0`. A script containing unsupported commands does not run; the mod log identifies the first error. Stopping a script does not undo its previous commands.
