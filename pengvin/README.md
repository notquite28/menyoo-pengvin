# Menyoo for PengVIn

Native story-mode trainer for the title's 1.0.2.1 build, using the PengVIn 1.9 mod ABI. No DXGI proxy or Windows runner is needed. The original Windows Menyoo DX12 is by [joeplenty](https://github.com/joeplenty/menyoo-dx12) and remains in the parent tree under its [MIT license](../LICENSE).

## Build and install

From this directory on Linux x86-64:

```sh
cargo build --release --locked
```

Create `menyoo-pengvin/` inside the mods folder selected in the PengVIn launcher. Copy `mod.toml` and `target/release/libmenyoo_pengvin.so` there, enable the mod in the launcher, then start story mode.

Read/print results and macro notifications appear in a popup below the menu panel instead of the top-right corner. F7 or RB + D-Pad Down opens and closes the menu by default. Rebind **Toggle Menyoo** in PengVIn's mod hotkeys. Browse with Up/Down or the D-pad and select with Enter or A. Left/Right changes selectors (shown with `< value >`). Backspace and B go up one level. Page Up/Page Down and the shoulder buttons move through long lists. Escape closes the menu. **Tab / controller Y** pins or unpins the highlighted option; **Favourites** in the Main Menu lists pinned options and saves them to `MenuFavourites.tsv`. In PengVIn's mod settings, choose a Modern or Classic header and whether movement passes through while Menyoo is open.

**Favourites** is the first row of the Main Menu.

- **Player:** Restore Health, Clear Wanted Level, God Mode and Never Wanted. **Wipe Heat** clears red-star records and calls Menyoo's global bounty reset on title build 1.0.2.1. A new crime can bring back wanted stars immediately.
- **Vehicle:** Spawner with Menyoo-style class folders and search, **Repair + Clean Vehicle**, engine controls, **Refuel**, **Steal Nearest Car**, and **Set License Plate...**. Steal Nearest Car skips vehicles without a usable driver seat and looks within 220 m. License plates accept six letters or numbers and store the game's `123  456` format. In plate/loadout prompts, Enter or A applies and Escape or B cancels.
- **Weapons:** **Weapon Locker** reads your character's inventory tree and lists carried and stored locker/trunk weapons, including longarms, then equips the selected one (moving stored weapons into the player inventory when needed). **Grant Weapon** lists the full live weapon catalog. Refill all ammo, clean the drawn weapon, cycle ammo variants, a balanced 12-weapon loadout, attach or remove components, and named loadouts are also available. Refill current weapon, infinite ammo and no reload remain separate.
- **Hotkeys:** **F6** Teleport to Waypoint, **Alt+T** **Forward (+5m)**, **Alt+H** **Quick Heal** (player only), and **Alt+B** **Bullet Time** (0.35x slow motion). Rebind or disable them in PengVIn's mod hotkeys.
- **Teleport:** Waypoint (F6), **Forward (+5m)** (Alt+T), remembered location, persistent **Saved Locations** with delete, landmarks, exact **XYZ** entry, **Copy Coordinates** (needs `wl-copy` on Wayland or `xclip` on X11), and **Return to Pre-Teleport Position**. **Forward (+5m)** shifts you and your current vehicle 5 m along the facing heading with the same Menyoo 0.35 m lift.
- **World:** Time with **Toggle Bullet Time** (Alt+B), Weather, population density with reset, **Pause Trainer Effects**, and **Restart Checkpoint**.

**Body & Stats** has stock attribute reads/max/reset, Relationship, Criminal Profile & Karma including **Reset Criminal History**, six quick **Physique Presets**, 16 **Story Physique Presets**, and **Reset Body**.

**Player → Health & Recovery** has **Use Nearest Scenario**, **Fix World Prompts**, **Clear Fatigue**, **Fresh Face**, **Disable Hunger & Tiredness**, **Infinite Cores**, **Refill All Cores**, **Infinite Armor**, and **Infinite Survival Core**. Fix World Prompts restores greeting prompts, clears player task/flag state, and clears nearby non-player interaction flags. The core refills and toggles require title build 1.0.2.1.

**Player → Heal & Refill** tops up health, armor zones and stamina. **Health & Recovery** also has stamina refill, Refill Focus, Infinite Focus, Infinite Stamina, **All Buffs**, Unlimited Breath, Unstick Player, and Force Ragdoll. **All Buffs** applies the Health, Stamina and Focus/Special Ability buffs together as a 60-second timed effect and then turns them off automatically; pressing it again restarts the 60 seconds. **Alt+H** runs player-only Quick Heal (health, armor and stamina; no vehicle repair); **Alt+B** toggles 0.35x Bullet Time. Focus controls require the story unlock.

**Movement & Physics** has Fast Run, Fast Swim, No Ragdoll, Unflinchable, Drunk Mode, Auto-Clean, and No Slow-Mo Cams. **Fast Swim** boosts toward the camera while swimming or diving: hold **Shift + W** or **left stick forward + A**.

**Cash & BuckMe** shows live balances and the selected amount. Deposits use the game's cash slots and respect the active account's limits. Remove and Set to $0 use native withdrawals. Wait for the resulting balance before starting another transaction. BuckMe Checking must already be set up in the save.

**Teleport** waits for collision and a downward ground probe for ground destinations. Waypoint Z is ignored when resolving ground. Saved locations and skydive landmarks keep their explicit positive height, with a local floor check for saved locations below 350 m.

## Menyoo vehicle files

Copy Menyoo DX12 `menyooStuff/Vehicles/*.json` files into `<mods>/.pengvin/data/menyoo-pengvin/Vehicles/`. The mod reads them at title startup and lists them above the stock catalog. Invalid imports are logged in `<mods>/.pengvin/logs/menyoo-pengvin.log`.

Helicopters and planes need wide, level ground ahead. A boat needs shore or a dock facing open water. Trailers and rail models appear under **Cycles & Trains** without automatic seating.

With **Seat player in spawned vehicle** enabled and a unique vehicle match, imports apply saved dirt and invincibility. Road models also apply saved bulletproof tires and tracker preference. Paint, tuning, attachments and other saved properties do not transfer.

## Menyoo macros

Put `.ms` files in `<mods>/.pengvin/data/menyoo-pengvin/scripts/` before launch. Open **Scripts & Macros** to run one. Starting a script selects **Stop Running Script**; press Enter to stop it. Supported commands: `notify`, `wait`, `repeat`/`end`, `set_time`, `set_time_scale`, `god_mode`, `never_wanted`, and `teleport`. Teleport requires loaded ground, and time scale is limited to `0.1` to `1.0`. A script containing unsupported commands does not run; the mod log identifies the first error. Stopping a script does not undo its previous commands.
