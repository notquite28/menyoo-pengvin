# Menyoo for PengVIn

Native story-mode trainer for the title's 1.0.2.1 build, using the PengVIn 1.9 mod ABI. No DXGI proxy or Windows runner is needed. The original Windows Menyoo DX12 is by [joeplenty](https://github.com/joeplenty/menyoo-dx12) and remains in the parent tree under its [MIT license](../LICENSE).

## Build and install

From this directory on Linux x86-64:

```sh
cargo build --release --locked
```

Create `menyoo-pengvin/` inside the mods folder selected in the PengVIn launcher. Copy `mod.toml` and `target/release/libmenyoo_pengvin.so` there, enable the mod in the launcher, then start story mode.

F7 or RB + D-Pad Down opens and closes the menu by default. Rebind **Toggle Menyoo** in PengVIn's mod hotkeys. Browse with Up/Down or the D-pad and select with Enter or A. Backspace and B go up one level. Page Up/Page Down and the shoulder buttons move through long lists. Escape closes the menu. In PengVIn's mod settings, choose a Modern or Classic header and whether movement passes through while Menyoo is open.

- **Player:** Restore Health, Clear Wanted Level, God Mode and Never Wanted. **Wipe Heat** clears pursuit and red-star records on title build 1.0.2.1. It briefly holds the wanted cap at zero and restores it. It also clears the player's bounty flag and blood, blocks crime reporting by nearby NPCs, and cleans and unlocks the occupied vehicle. It does not reset the global bounty table or vehicle ownership. **Clear Wanted Level** only clears active pursuit.
- **Vehicle:** Spawn, repair, clean, start and stop the engine. On title 1.0.2.1, **Seat player in spawned vehicle** is on by default. Menyoo looks for one new matching vehicle near the spawn point, requests its driver seat, and checks and removes its tracker if fitted. If it cannot identify one vehicle, it leaves you on foot. Leave other spawners idle; PengVIn's result has no request ID. Use **Remove Tracker** while seated to remove a tracker manually.
- **Weapons:** Refill the held weapon, toggle infinite ammo, or toggle no reload.
- **Teleport:** Go to a waypoint, remember one spot for the session, or keep persistent spots under **Saved Locations**. Copy your Windows `Favourites.ini` into `<mods>/.pengvin/data/menyoo-pengvin/` before starting. New saves append to that file. Stand on foot and dry ground. Menyoo requests a scene load for distant destinations and leaves you at the origin if the destination doesn't load.
- **World:** Set the time, pause or resume the clock with **Toggle Freeze Clock**, and use **All Weather Presets** or return weather control to the game.

**Toggle Invisibility** changes the player model's visibility; it does not clear pursuit. **Flip Vehicle Upright** attempts upright placement on nearby ground, and **Toggle Door Locks** leaves special game-controlled lock modes alone. Both vehicle actions require you to be in the car.

**Body & Stats → Relationship & Karma → Criminal Record & Karma** reads the current protagonist's criminal profile and Karma score, sets Professional / Hardened / Violent / Psycho / Irredeemable, clears Irredeemable, and can lock the selected profile against drift. The lock restores the score and condition every second. The criminal-profile record counter reset is not included yet.

**Player → Heal & Refill** tops up health, armor zones and stamina. **Health & Recovery** includes a separate stamina refill, Refill Focus, Infinite Focus, Infinite Stamina, Never Drown, and Unstick Player and Force Ragdoll (dry ground on foot). Never Drown covers swimming and sinking vehicles. Focus controls only work once the game has unlocked the ability. **Movement & Physics** adds Fast Run, Fast Swim, No Ragdoll, Unflinchable, Drunk Mode, Auto-Clean, and No Slow-Mo Cams toggles. Fast Run and Fast Swim use the game's movement-rate override on foot or in water; Auto-Clean periodically clears player blood, dirt, wetness, sweat and damage decals plus road-vehicle dirt. No Slow-Mo Cams resets script time scale to 1× when it drops during a scene; avoid combining it with a `.ms` slow-motion macro. **Body & Stats** reads the 13 stock attribute ranks, raises them to 100, or resets them to default. **Body & Stats → Relationship & Karma** reads and sets relationship points (25/50/75/100) and can hold the current score with **Lock Relationship**. Body fat/muscle sculpt presets and the criminal-record history counter reset are not implemented yet. **Cash & BuckMe** refreshes balances and offers add/remove/zero actions: Pocket Cash uses the game’s cash transaction, BuckMe deposits use the game’s bank transaction with the account’s story limit, and remove/zero edits the live cash stacks. After a BuckMe remove/zero, reload your save if the bank stops accepting purchases or transfers. Use zero only to recover a bad balance. **Set Wanted Level** requests 0–6 stars without changing the game's cap; lowering the level clears stars before applying the selection, and the result is confirmed before the menu reports it. Turn off Never Wanted before choosing a nonzero level. Wipe Heat remains separate.

**Teleport → Waypoint Manager** places map pins without moving you. Choose one of the 35 Menyoo landmarks or a saved location. For your own waypoint, drop a pin on the Pause Map, then use **Save Active Map Pin**. It appears in both **Saved Waypoints** and **Saved Locations**; pick it in Saved Waypoints to set the pin, or Saved Locations to teleport. Import named entries in `Favourites.ini`.

## Menyoo vehicle files

Copy Menyoo DX12 `menyooStuff/Vehicles/*.json` files into `<mods>/.pengvin/data/menyoo-pengvin/Vehicles/`. The mod reads them at title startup and lists them above the stock catalog. Invalid imports are logged in `<mods>/.pengvin/logs/menyoo-pengvin.log`.

With **Seat player in spawned vehicle** enabled and a unique vehicle match, imports apply saved dirt, invincibility, and bulletproof tires. An explicit `disable_tracker: false` keeps the tracker; if the field is missing, the usual automatic removal applies. You can also toggle **Bulletproof Tires** on the car you're in. Paint, tuning, attachments and other saved properties do not transfer. Boats, aircraft, trains and trailers are not in the menu.

## Menyoo macros

Put `.ms` files in `<mods>/.pengvin/data/menyoo-pengvin/scripts/` before launch. Open **Scripts & Macros** to run one or stop it. Supported commands: `notify`, `wait`, `repeat`/`end`, `set_time`, `set_time_scale`, `god_mode`, `never_wanted`, and `teleport`. Teleport requires loaded ground, and time scale is limited to `0.1` to `1.0`. A script containing unsupported commands does not run; the mod log identifies the first error. Stopping a script does not undo its previous commands.
