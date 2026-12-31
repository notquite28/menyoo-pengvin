# Menyoo for PengVIn progress

Target: stock NVIDIA Nightly, title build 1.0.2.1, PengVIn mod ABI 1.9. No custom runtime or VISE dependency. See [build and install](pengvin/README.md). This port does not yet have feature parity with Menyoo DX12.

## Confirmed in NVIDIA Nightly

- Native mod loads and the trainer menu opens.
- Road vehicle spawning and manual tracker removal work.
- Never Wanted, Infinite Ammo, and No Reload work.
- Ammo refill and long-distance teleport worked after their fixes. Nearby teleports worked before the streaming fix.
- Clear Wanted Level can leave red heat stars. It is separate from Wipe Heat. The detached camera failed in-game and was removed.

## Implemented, awaiting in-game testing

- Latest stock Nightly package: `4.3.2-pengvin.45`. **All Buffs** is now a one-time 60-second timed buff that applies Health, Stamina and Focus together and turns them off automatically (pressing again refreshes the timer), not a persistent toggle. Removed the broken **Give Inventory Item** page and inventory-item grant code. **Alt+H** is player-only Quick Heal (health, armor and stamina; no vehicle repair) with a player toast and a direct key fallback, and **Alt+B** remains Bullet Time. Also includes `.44` Weapon Locker inventory-tree scanning for stored locker/trunk weapons and longarms, `.42` **Forward (+5m)** / **Alt+T**, and `.41` Weapon Locker and Grant Weapon coverage.

- Latest stock Nightly package: `4.3.2-pengvin.28` in `dist/menyoo-pengvin/`. This is the build to test after `.27`. Teleport no longer starts a scene load; it requests collision and polls for destination ground for up to 3 seconds, with explicit positive heights teleporting immediately. Fast Swim now targets Menyoo's 13.5 m/s horizontal swim speed. **Body & Stats** separates **Relationship** from **Criminal Profile & Karma**; Professional sets Karma to `+10` and a **Karma Score** selector covers `-100..+10`. **Cash & BuckMe** uses a Cash Amount selector and the obsolete unverified cash signatures no longer block every cash action. **World → Time** has Clock Hour/Clock Minute selectors and **Apply Clock Time**. **Main → Favourites** pins rows with Tab/controller Y and saves `MenuFavourites.tsv`. **Health & Recovery** adds **Infinite Breath**. From `.26`: **Protagonist** selector for Jason/Lucia/Both; results render in a popup below the menu. From `.24`: World/Time-Weather and weather/category groupings plus Left/Right selectors with **Apply**. From `.23`: 44 real GTA VI landmarks and direct **Teleport to Landmark**. See [required additions](menyoo-options.md#required-additions-and-nightly-status) for the rest of the requested scope.
- From `.22`: **Teleport to Waypoint**, **Return to Remembered Location**, saved-location travel, and macro teleports work while in a vehicle and move the current vehicle with you. **Remember Current Location** can save a vehicle position and heading too.
- From `.21`: The menu uses a wider responsive card with rounded corners, subtle shadow and outline, header/footer separators, selected-row accent, right-aligned counts for vehicle categories, and ON/OFF pill badges. Starting a macro selects **Stop Running Script** so Enter stops it; stopping cancels remaining steps and pending macro travel. The vehicle spawner uses Menyoo-style class labels where stock categories are coarser.
- From `.19`: **Vehicle → Vehicle Spawner** shows class folders before the vehicle list, plus **Saved Vehicles** and **All Vehicles**.
- From `.18`: **Health & Recovery** adds **Use Nearest Scenario** and **Fix World Prompts** (stock-native tasks and prompt flags; internal prompt-manager reset is not included).
- From `.17`: **Body & Stats → Relationship & Karma → Criminal Profile & Karma** reads the current protagonist's Karma/profile, sets Professional / Hardened / Violent / Psycho / Irredeemable, clears Irredeemable, and locks the profile. The criminal-record history counter reset is still open.
- From `.16`: **Cash & BuckMe** adds guarded transaction-based pocket and BuckMe additions, plus remove and zero presets. BuckMe remove/zero edits the live stacks and may require a reload before bank transactions; use it as a recovery control. Relationship reads/sets points and supports a lock.
- From `.15`: **Body & Stats** reads, maxes and resets 13 stock attribute ranks. **Cash & BuckMe** reads live Pocket, BuckMe checking and Stash balances.
- From `.14`: **Movement & Physics** adds Fast Run, Fast Swim, No Ragdoll, Unflinchable, Drunk Mode, Auto-Clean, and No Slow-Mo Cams toggles.
- From `.13`: **Vehicle → Spawn Cleanup** removes one last identified spawn, only while empty. **Health & Recovery** adds Refill Focus and Infinite Focus for players who've unlocked the ability.
- From `.12`: Test combined Heal & Refill, Infinite Stamina, Never Drown, Unstick and Force Ragdoll on dry ground, the wanted picker, and the Waypoint Manager's Menyoo presets and custom map pins.
- From `.11`: hide/show the player, pause/resume the clock, recover an overturned car, and lock/unlock an occupied car.
- From `.10`: Imported vehicle presets apply saved dirt, invincibility, bulletproof tires and tracker preference when spawn seating identifies the car. The Vehicle menu has a tire protection toggle, and World lists all 33 SDK weather presets.

- One-press Wipe Heat clears pursuit and the player's red heat records, also cleaning the player's crime flags and the occupied car. It does not clear the global bounty table or reset vehicle ownership.
- Spawn-in-seat uses a before/after vehicle-pool match following Topper's approach. Matching must be unambiguous; otherwise it skips seating and automatic tracker removal.
- Player and vehicle actions, menu toggle badges, controller navigation, appearance and input settings, weather and time controls, persistent teleport locations, and the supported `.ms` macro commands have automated coverage in varying degrees. This is not a substitute for a run on Nightly.

## Still unported
- Physique presets and Reset Body, the criminal-record history counter reset, per-core Infinite Cores toggles, and full Fix World Prompts cleanup.
- Full vehicle customization and saved presets, including custom paint, mod kits, parts and attachments; saved presets currently restore only the supported settings above.
- Vehicle damage/fuel/seatbelt aids, spawner search, speedometer, and Warp to Last Car.
- Refill All Ammo, Clean Active Weapon, attachments, ammo variants, named loadouts, and Balanced Loadout.
- Traffic/ped density controls, Pause Trainer Effects, Restart Checkpoint, Freeze World, and lighting controls.

## Out of scope
- Wardrobe, saved outfits, exact Take Nearest NPC's Outfit copying, tattoos, animations, walk styles, model swaps, bodyguards, first-person camera, freecam, and Object Spooner.
- Full Menyoo macro compatibility, language packs, native plugins, and Menyoo Online/co-op.
