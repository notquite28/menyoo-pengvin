# Menyoo for PengVIn usage guide

Menyoo is a native Linux story-mode trainer for GTA VI title build `1.0.2.1` and PengVIn mod ABI `1.9`. Use the [quick start](README.md) to build and enable it. The Windows installer, DXGI proxy, and Windows Menyoo configuration do not apply to this port.

Back up your story save before changing cash, criminal history, body presets, or carried weapons. Disabling the mod or stopping a macro does not undo changes already made to the game.

## Controls

| Action | Keyboard | Controller |
| --- | --- | --- |
| Open or close the menu | `F7` | `RB` + D-pad Down |
| Move through rows | Up / Down | D-pad Up / Down |
| Change a value shown in `< >` | Left / Right | D-pad Left / Right |
| Select or confirm | Enter | A |
| Go back | Backspace | B |
| Close from any page | Esc | `RB` + D-pad Down |
| Skip one page of rows | Page Up / Page Down | LB / RB |
| Pin or unpin a row | Tab | Y |

A selector changes the pending value. Use its **Apply** row where one is provided. For text fields, type on the keyboard. Confirm with Enter or A, or cancel with Esc or B. The menu footer shows action status; readouts and macro notifications appear below the panel.

To find a menu option, select **Search...** on the main menu or press `Ctrl+F` from any open menu. Type part of an option or page name and confirm. Search ignores capitalization and matches all the words you enter. Select a result to jump to the original row without running it. For individual vehicle models, use **Vehicle Spawner → Search Vehicles...**.

These hotkeys also work with the menu closed. Rebind them in PengVIn's mod hotkeys.

| Default | Action |
| --- | --- |
| `F6` | Teleport to the active map waypoint |
| `Alt+T` | Move 5 m forward with a 0.35 m lift, using the current vehicle if occupied |
| `Alt+H` | Quick Heal: refill the player's health, armor, and stamina without repairing a vehicle |
| `Alt+B` | Toggle Bullet Time at 0.35× |

In PengVIn's mod settings, choose a **Modern** or **Classic** header. Enable **Allow movement while Menyoo is open** to pass movement input to the game. Automatic spawn seating can be turned off there too.

## Favourites and locations

- **Pin a menu action:** Highlight a supported row and press Tab or Y. Open **Favourites**, the first row of the main menu, to use it. Press Tab or Y again on the original or pinned row to remove it. Not all rows can be pinned. The limit is 64.
- **Remember one spot for this session:** Use **Teleport → Remember Current Location**, then **Return to Remembered Location**. In a vehicle, the remembered position and heading come from the vehicle.
- **Keep a location between sessions:** Stand on foot on dry ground and use **Teleport → Saved Locations → Save This Location**. Select its entry to travel there. Remove it under **Delete Saved Location**.
- **Keep a map pin:** Place it on the map and choose **Teleport → Waypoint Manager → Save Active Map Pin**. **Saved Waypoints** places a map pin without moving you; **Saved Locations** travels to the same coordinates.

## Teleport safely

Place a waypoint, then press `F6` or select **Teleport to Waypoint**. The trainer resolves ground from streamed collision. If the ground does not load in time, the player stays put. Entering, leaving, or switching vehicles while waiting cancels the move. Retry once you are on foot or in the vehicle you want to take with you.

**Teleport to XYZ...** accepts three finite coordinates separated by commas or spaces, such as `123.4, 567.8, 20.0`. It uses the supplied height without checking the ground, so use coordinates you know are safe. **Copy Coordinates** needs `wl-copy` on Wayland or `xclip` on X11. **Return to Pre-Teleport Position** returns the character who teleported to the last departure point and consumes that return location.

## Spawn and manage vehicles

Stand on foot and open **Vehicle → Vehicle Spawner**. Browse by class, pick **Special & Saved → All Vehicles**, or use **Search Vehicles...** to search by name or model. Face clear, level ground for road vehicles and leave extra space for aircraft. Spawn boats from shore or a dock facing open water. For trains, stand on a clear straight track and face along the rails. Trailers and rail models do not auto-seat.

To import a Menyoo DX12 vehicle preset, copy its JSON file from `menyooStuff/Vehicles/` into the PengVIn data directory's `Vehicles/` folder. Restart the title and open **Vehicle Spawner → Special & Saved → Saved Vehicles**. A uniquely identified spawn gets its saved dirt and invincibility settings even if automatic seating is off. Road presets can also apply tire protection and request tracker removal. Paint, tuning, and attachments do not transfer.

For an occupied vehicle, use **Repair + Clean Vehicle**, **Refuel**, **Remove Tracker**, **Toggle Door Locks**, or **Flip Vehicle Upright**. **Set License Plate...** accepts six letters or digits.

**Vehicle → Apex Parts** lists compatible parts for the occupied vehicle's current kit. Pick a slot, then select a part. Use **Stock / None** to restore what was fitted before this trainer first changed the slot, including an empty slot. That history lasts for the current story session. An optional DX12 `names.json` in the PengVIn data directory adds part and slot names. Apex Parts requires title build `1.0.2.1`.

## Weapons and loadouts

**Weapons → Weapon Locker** lists carried and stored weapons for the active character. Select one to equip it. If it is stored, the trainer tries to move it into the carried inventory. **Grant Weapon** lists weapons the current title exposes to the trainer. Use **Refill Current Weapon** for just the drawn weapon, or **Refill All Ammo** for the loadout. Draw a weapon before changing its ammo variant or attachments.

To save carried weapons and ammo, use **Weapons → Weapon Loadouts → Save Current Loadout...**. Select a saved name to apply it. Applying a loadout replaces eligible carried weapons that are not in the saved set; it does not replace the other character's inventory or locker storage. **Delete Loadout** removes the saved file. Wait for weapon actions to finish before applying another loadout or switching characters.

## Player, cash, and world tools

- **Player → Health & Recovery:** **All Buffs** keeps Health, Stamina, and Focus boosted with no trainer timer. Turning it off stops refreshing the boosts without clearing them. Enable it again after dying, loading a save, or switching characters. The dedicated Focus controls require the story unlock. Core refills and hunger controls require title build `1.0.2.1`.
- **Player → Movement & Physics:** With **Fast Swim** on, hold Shift + W or Left Stick Forward + A while swimming or diving to boost toward the camera.
- **Player → Body & Stats:** Read or reset attribute ranks, set relationship points or profile and karma, and choose a physique preset. **Reset Body** restores the body defaults. **Clear Wanted Level** clears pursuit; use **Wipe Heat** when red heat remains. A new crime can bring wanted stars back.
- **Player → Cash & BuckMe:** Set the amount with Left/Right, then select an add or remove action for Pocket Cash or BuckMe. **Set to $0** withdraws the whole balance from the chosen account. BuckMe Checking must already be set up in the story save. Wait for the result before submitting another transaction. You may receive less than the amount you entered; the footer reports the confirmed change.
- **World:** Set the clock, weather, or population density. Use **Return Weather to Game** or **Reset Population Density** to hand control back. **Pause Trainer Effects** pauses recurring effects, not the game itself. It does not undo previous actions.

## Write a macro

Save a plain-text `.ms` file in the data directory's `scripts/` folder before starting the title. Open **Scripts & Macros** and select it by filename. When a script starts, the menu selects **Stop Running Script** so Enter or A can stop the remaining steps. Stopping also cancels a teleport started by that script if it is still waiting for ground.

Example `Evening.ms`:

```text
# Move the story clock to evening, then show a reminder.
set_time 18:30
wait 500
notify Evening | Clock set to 18:30
```

| Command | Example and behavior |
| --- | --- |
| `notify` | `notify Title \| Message` shows a notification. A single message works too. |
| `wait` / `sleep` | `wait 500` waits 500 ms. Waits are clamped to 10–60,000 ms. |
| `repeat` / `end` | `repeat 3` starts a block; close it with `end`. The repeat count must be 1–100. |
| `set_time` | `set_time 18:30:00` sets the clock. Minutes and seconds can be omitted. |
| `set_time_scale` / `time_scale` | `set_time_scale 0.5` slows the game. Values are clamped to 0.1–1.0. Use `1.0` to restore normal speed. |
| `god_mode`, `never_wanted` | `never_wanted on` enables the effect. Use `off` to turn it back off. |
| `teleport` / `tp` | `teleport 123.4 567.8 0` travels to a ground destination. Unlike **Teleport to XYZ...**, this command can wait for ground. |

Blank lines and lines starting with `#` or `//` are ignored. Scripts are limited to 256 KiB and 4,096 steps after expanding repeats. An invalid or unsupported line prevents the entire script from loading; check the mod log for the filename and error. Windows Menyoo scripts that use other commands must be adapted.

## Files, updates, and troubleshooting

`<mods>` is the mods folder selected in the PengVIn launcher. The installed mod lives in `<mods>/menyoo-pengvin/`. Its data is separate, in `<mods>/.pengvin/data/menyoo-pengvin/`:

| Path within the data directory | Contents |
| --- | --- |
| `MenuFavourites.tsv` | Pinned menu rows |
| `Favourites.ini` | Saved locations and waypoints. Back this file up before importing a Windows `Favourites.ini`. |
| `Vehicles/` | Imported vehicle presets |
| `Weapons/Loadouts/` | Named weapon loadout JSON files |
| `scripts/` | Macro `.ms` files |

Close the title before updating. Replace `mod.toml` and `libmenyoo_pengvin.so` together, keeping the same installation folder name so the mod keeps using the same data directory. To stop using the trainer, disable it in the launcher. Keep the data directory if you want to reinstall later.

- **Menu does not open:** Check that Menyoo is enabled, both installed files are next to each other, and you are in story mode on a supported title build. Check the hotkey binding and focus the game window.
- **An action is unavailable:** Wait until loading or a protagonist switch finishes. Check the footer for the specific requirement, such as a drawn weapon, open ground, or a story unlock.
- **A preset or macro is missing:** Check the case of the folder name and the file extension, then restart the title. Check `<mods>/.pengvin/logs/menyoo-pengvin.log` for rejected files.
- **Reporting an issue:** Include the mod version, title build, PengVIn version, exact menu path, and relevant log lines. For teleport, seating, or locker issues, say whether you were on foot or in a vehicle and which character was active.
