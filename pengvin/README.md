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

- **Player:** Restore Health, Clear Wanted Level, God Mode and Never Wanted. **Wipe Heat** requests a forced wanted reset, clears the player's red-star records, and calls Menyoo DX12's global bounty reset on title build 1.0.2.1. It clears the player's bounty flag and blood, blocks crime reporting by nearby NPCs, and cleans and unlocks the occupied vehicle without changing ownership. There is no grace period: a new crime can bring back wanted stars immediately. **Clear Wanted Level** only clears active pursuit.
- **Vehicle:** Spawner with Menyoo-style class folders, **Repair + Clean Vehicle**, engine controls, **Steal Nearest Car**, **Set License Plate...**, and **Save Current Vehicle...**. Steal Nearest Car skips vehicles without a usable driver seat and looks within 220 m. Set License Plate accepts six letters or numbers and stores them in the game's `123  456` format with two spaces between the three-character blocks. In the plate and preset name prompts, press Enter or A to apply, or Escape or B to cancel. On title 1.0.2.1, **Seat player in spawned vehicle** is on by default. Menyoo looks for one new matching vehicle near the spawn point and requests its driver seat when available. If it cannot identify one vehicle, it leaves you on foot. Leave other spawners idle; PengVIn's result has no request ID. Use **Remove Tracker** while seated to remove a tracker manually.
- **Weapons:** Refill the held weapon, toggle infinite ammo, or toggle no reload.
- **Teleport:** Go to a waypoint, remember one spot for the session, or keep persistent spots under **Saved Locations**. Copy your Windows `Favourites.ini` into `<mods>/.pengvin/data/menyoo-pengvin/` before starting. New saves append to that file. Teleport works on foot or in a vehicle; the current vehicle moves with you. Ground destinations request collision and poll for a Menyoo-style downward collision probe at the target before moving; while collision streams, you stay at your origin (4-second foot timeout, 6.5-second vehicle timeout). Waypoint Z is ignored when resolving ground. Explicit saved locations and skydive landmarks keep their saved height, with a local floor check for saved locations below 350 m.
- **World:** **Time** and **Weather** are separate submenus. **Time** has Clock Hour and Clock Minute selectors, **Apply Clock Time**, the four time presets, and **Toggle Freeze Clock**. **Weather** has the four shortcuts, **All Weather Presets** (grouped into Clear & Fair, Clouds, Haze & Mist, Fog, Rain, Storms, and Special), and a button to return weather control to the game.

**Toggle Invisibility** changes the player model's visibility; it does not clear pursuit. **Flip Vehicle Upright** attempts upright placement on nearby ground, and **Toggle Door Locks** leaves special game-controlled lock modes alone. Both vehicle actions require you to be in the car.

**Body & Stats** now opens **Relationship** and **Criminal Profile & Karma** as separate submenus. **Criminal Profile & Karma** reads and edits the criminal profile and Karma score. **Protagonist** selects **Jason**, **Lucia**, or **Both** (default); Read, Apply Profile, Apply Karma Score, Clear Irredeemable, and Lock operate on every selected protagonist. GTA VI's Karma score runs from `-100` to `+10`; **Professional** is set to the cleanest value `+10`, and the **Karma Score** selector steps by 5 across the full range. **Profile**, **Karma Score**, **Relationship Points**, **Wanted Level**, **Cash Amount**, and the clock selectors show `< value >`; Left/Right changes the value, then **Apply** commits it. The profile lock restores the score and condition every second. The criminal-profile record counter reset is not included yet.

**Player → Health & Recovery** has **Use Nearest Scenario**, **Fix World Prompts**, **Clear Fatigue**, **Fresh Face**, **Disable Hunger & Tiredness**, **Infinite Cores**, and **Refill All Cores**. Use Scenario sends the nearest nearby scenario task while on foot and dry. Fix World Prompts clears stuck player tasks and the player's prompt-suppression flags; if a shop or mission prompt remains stuck, try reopening the Pause Menu or leaving and returning. **Clear Fatigue** resets tiredness for the active protagonist. **Fresh Face** also resets the other fatigue-related face attributes and clears visible dirt and damage. **Disable Hunger & Tiredness** holds Hunger, Fatigue and Overfed at a rested baseline and resets metabolism timers. **Infinite Cores** periodically refills health, armor, stamina, survival cores and Focus. **Disable Hunger & Tiredness**, **Infinite Cores**, and **Refill All Cores** require title build 1.0.2.1.

**Player → Heal & Refill** tops up health, armor zones and stamina. **Health & Recovery** has a separate stamina refill, Refill Focus, Infinite Focus, Infinite Stamina, Unlimited Breath, Unstick Player, and Force Ragdoll. Unstick and Force Ragdoll require dry ground on foot. **Unlimited Breath** prevents drowning while swimming or in a sinking vehicle. Focus controls require the story unlock.

**Movement & Physics** has Fast Run, Fast Swim, No Ragdoll, Unflinchable, Drunk Mode, Auto-Clean, and No Slow-Mo Cams. **Fast Swim** boosts you toward the camera while swimming or diving. Hold **Shift + W** or **left stick forward + A**. Look up to ascend or down to dive. Fast Run uses the game's 1.15 move-rate override plus a per-frame force on the ground. Auto-Clean periodically clears player blood, dirt, wetness, sweat and damage decals plus road-vehicle dirt. No Slow-Mo Cams resets script time scale to 1× when it drops during a scene; avoid combining it with a `.ms` slow-motion macro.

**Body & Stats** reads, maxes and resets 13 stock attribute ranks. **Body & Stats → Relationship** reads and sets points and can hold the current score with **Lock Relationship**. Body fat/muscle presets and the criminal-record history reset are not implemented.

**Cash & BuckMe** shows live balances and the selected amount for each action. Deposits use the game's cash slots and respect the active account's limits. Remove and Set to $0 use native withdrawals. Wait for the resulting balance before starting another transaction. BuckMe Checking must already be set up in the save.

**Set Wanted Level** requests 0–6 stars without changing the game's cap; lowering the level clears stars before applying the selection, and the result is confirmed before the menu reports it. Turn off Never Wanted before choosing a nonzero level. Wipe Heat remains separate.

**Teleport → Teleport to Landmark** warps directly to one of 44 GTA VI landmarks. **Teleport → Waypoint Manager → GTA VI Landmarks** places a map pin instead without moving you. For your own waypoint, drop a pin on the Pause Map, then use **Save Active Map Pin**. It appears in both **Saved Waypoints** and **Saved Locations**; pick it in Saved Waypoints to set the pin, or Saved Locations to teleport. Waypoints always resolve destination ground from streamed collision, even if the map reports a nonzero Z. Saved locations and skydive landmarks keep their explicit positive height. Import named entries in `Favourites.ini`.

## Menyoo vehicle files

Copy Menyoo DX12 `menyooStuff/Vehicles/*.json` files into `<mods>/.pengvin/data/menyoo-pengvin/Vehicles/`. The mod reads them at title startup and lists them above the stock catalog. Invalid imports are logged in `<mods>/.pengvin/logs/menyoo-pengvin.log`.

**Save Current Vehicle...** writes a compatible JSON file to `Vehicles/` with the model and the dirt, invincibility and bulletproof tire settings it can read. The preset requests tracker removal only if the saved road car's tracker slot was empty. It does not save the plate or neon; loading the file in Menyoo DX12 leaves the plate alone and does not enable neon. Restart the mod to list the file in **Saved Vehicles**.

Helicopters and planes need wide, level ground ahead. For a boat, stand on shore or a dock and face open water. Service aircraft and boats also appear under **Emergency & Military**. Trailers and rail models appear under **Cycles & Trains** without automatic seating. For rail models, stand on a clear straight track and face along it. The spawner requests one rail model, not a working mission train or a set of coupled cars.

With **Seat player in spawned vehicle** enabled and a unique vehicle match, imports apply saved dirt and invincibility. Road models also apply saved bulletproof tires and use automatic tracker removal unless `disable_tracker` is `false`. You can toggle **Bulletproof Tires** on the car you're in. Paint, tuning, attachments and other saved properties do not transfer.

## Menyoo macros

Put `.ms` files in `<mods>/.pengvin/data/menyoo-pengvin/scripts/` before launch. Open **Scripts & Macros** to run one. Starting a script selects **Stop Running Script**; press Enter to stop it. Supported commands: `notify`, `wait`, `repeat`/`end`, `set_time`, `set_time_scale`, `god_mode`, `never_wanted`, and `teleport`. Teleport requires loaded ground, and time scale is limited to `0.1` to `1.0`. A script containing unsupported commands does not run; the mod log identifies the first error. Stopping a script does not undo its previous commands.
