# Menyoo DX12 options for the PengVIn QoL trainer

Archived planning notes. For what the port supports now, see the [PengVIn usage guide](../../pengvin/USAGE.md).

Keep actions that save time, recover from a problem, or make a free-roam setup easy to repeat. Put difficulty-changing cheats under explicit sandbox controls, not in normal story-mode defaults. These are recommendations, not claims of stock Nightly support.

## Recommended QoL shortlist

### Story and normal free roam

| Area | Keep | Why |
| --- | --- | --- |
| Player · P01, P03, P06, P09 | **Heal & Refill** (health, armor, stamina), **Clean Blood & Dirt**, **Unstick Player**, **Fix World Prompts**, and separate **Clear Wanted / Wipe Heat** actions. For Body & Stats, show live fitness and attribute ranks read-only. | Less menu digging and better recovery without rewriting progression. Limit recovery actions so they don't cancel active mission scripts. |
| Cash & inventory · P04, P05 | **Read balances** for pocket cash, checking, savings, and stash. **Search and grant individual ordinary consumables, meds, or unlocked tools** in small quantities. | Avoid inventory busywork without granting mission items or bypassing unlocks. Keep cash grants separate from the readout. |
| Vehicle · V01, V02, V07, V08, V10 | **Spawner search and categories** for supported vehicles, **Spawn Inside Vehicle**, **Fix & Clean**, **Flip Upright**, **Fuel Tank + Refill Fuel**, **Warp to Last Car**, **Remove Tracker**, **Door Locks**, and a **Speedometer HUD** with unit selection. | Fewer abandoned drives. Warp only to the known last car if it still exists; don't substitute a random one. |
| Weapons · G01, G02, G03, G04, G07 | **Weapon Locker** search, categories, and equip; **Refill Current / All Ammo**; **Clean Active Weapon**; **named loadouts**. | Faster prep and setup changes. Equip owned weapons first. Applying a loadout must not delete weapons outside it. |
| Teleport · T01–T06 | **Waypoint teleport + rebindable hotkey**, **teleport with the current car**, **named saved spots** (save/use/delete), **legacy Favourites import**, and a short landmark list (safehouses, garages, shops). **Return to Pre-Teleport Position** is a new port idea, not an upstream recall button. | Useful routes without a giant atlas. Keep destination streaming and safe landing checks; don't warp while a mission controls the player or car. |
| World · W02–W05 | **Exact hour/minute**, time presets, **Pause Clock**, weather presets and **Return Weather to Game**, **Traffic/Ped Density** with a vanilla reset, and **Pause Trainer Effects**. | Easy free-roam setup and recovery. Reset only trainer-owned changes, not mission or save state. |

### Explicit sandbox controls

| Area | Keep | Boundary |
| --- | --- | --- |
| Player · P01, P04, P06, P09, P19 | **God Mode**, **Never Wanted**, **Infinite Stamina**, **Fast Run**, **No Ragdoll**, **Bullet / Fire / Collision Proofs**, and one small **Add Pocket Cash** action. | Cheats off by default. Cash is a deliberate save-affecting action, not a balance lock. |
| Vehicle · V01, V05, V06, V08, V10 | **Vehicle God Mode**, **Bulletproof Tires**, **Seatbelt**, **Infinite Fuel**, and **Save/Spawn a Favorite Ride** with settings the port can actually restore. **Claim Current Car** stays manual, conditional on verifying that ownership survives save/reload. | No auto-claim or max upgrade. Scope continuous effects to the intended car. |
| Weapons · G01–G03 | **Grant Selected Weapon**, one **Balanced Loadout**, **Infinite Ammo**, and **No Reload**. | No mass unlock or inventory wipe. Separate granting from normal equip/refill. |
| Teleport / World · T05, W02 | **Exact XYZ / copy current coordinates** and one **Slow Motion** preset with **Reset to 1×**. | Coordinates don't bypass safe landing checks. No automatic warp on pin placement. |

## Set aside for your review

These are the closest calls. **Everything else not named in the shortlist is also set aside**, not deleted. The full inventory below keeps the exact labels and submenu paths.

| Area | Worth rescuing if you use it | Leave out by default |
| --- | --- | --- |
| Player | **Physique presets + Reset Body**, **saved outfits**, **Fast Swim / Never Drown**, **No Slow-Mo Cams**, **Partner God Mode**, **Clear Irredeemable**, and **global bounty reset** beyond the existing Wipe Heat. | Animal transformations, model swaps, animation toys, bodyguard armies, RPG maxing, relationship/karma locks, bank unlocks/caps, and heist gear kits. |
| Vehicle | Paint and deeper tuning, **Auto-Drive**, **No Cam Auto-Center**, auto-repair/auto-flip, and **Enter RV Interior**. | Auto-claim, vehicle deletion, key/cloner bypasses, drift/handling rewrites, rainbow effects, and manual gearbox. |
| Weapons | **No Recoil**, **No Weapon Degradation**, ammo variants, scope/suppressor changes, and **Weapons in Interiors**. | Rapid fire, one-hit kills, explosive/fire ammo, aimbot, NPC weapons, and removing purchased or stored weapons. |
| Teleport | Map POI lookup, coordinate HUD, placing pins at saved spots, and **Forward (+5m)** as an emergency escape. | Auto-teleport on pin placement, nearest-car teleport, and a full atlas or waypoint manager. |
| World | **Restart Checkpoint** if the built-in restart falls short, **Freeze World** for screenshots, low-density presets, and lighting controls. | Mission launching/skips, permanent map reveals, auto-unlocking doors, mass cleanup, crowd antics, and water-level changes. |

Already-ported extras are not being removed. The required list below supersedes both earlier review tables.

## Required additions and Nightly status

Keep quick actions on Player; put the details in Vitals & Cores, Movement & Recovery, Body & Stats, and Cash & BuckMe. Keep spawn cleanup next to the spawner and pin editing under Teleport. Use one account picker for add/remove; confirm zeroing, deleting, maxing stats, and outfit overwrite. Display toggle state on the row. None of these features needs dropping just to keep the menu short.

| Required | Status and guardrails |
| --- | --- |
| **Pocket cash and BuckMe:** refresh balances; add, remove, and zero each account. | Pocket and BuckMe Checking use native deposits and withdrawals and report the balance after the game processes the request. BuckMe must already be set up in the save. |
| **Physique presets and reset; Max All Stats; Clear Irredeemable; Relationship and Karma locks.** | Attribute controls, Relationship, Criminal Profile & Karma, six quick physique presets, 16 story physique presets, Reset Body, and criminal-record history reset are ported. |
| **Heal & Refill; HP/stamina/focus consumable-style buffs; Infinite Stamina; master and per-core Infinite Cores.** | Health/armor/stamina refill, Focus controls, master **Infinite Cores**, **Refill All Cores**, separate Infinite Armor / Survival Core toggles, and a 60-second **All Buffs** one-time buff over the Health, Stamina and Focus boost natives are ported. |
| **Fast Run, Fast Swim, Never Drown, No Ragdoll, Unflinchable, Drunk Mode, Auto-Clean, No Slow-Mo Cams.** | All eight are in the port. Fast Swim boosts along the camera direction with sprint + forward while swimming or diving. The port labels Never Drown **Unlimited Breath** and has no separate breath toggle. |
| **Wanted level and Menyoo Wipe Heat.** | `.12` adds a 0–6 picker without raising the game's cap. Existing Wipe Heat ports verified player, witness and vehicle cleanup effects, but not Menyoo's global bounty engine call or its forced internal setter. |
| **Unstick Player, Use Scenario, Force Ragdoll, Fix World Prompts.** | Ported, including greeting/interaction restoration and nearby NPC interaction flags. |
| **Disable Hunger & Tiredness, Clear Fatigue, Fresh Face.** | Clear Fatigue and Fresh Face reset both the active ped and the active protagonist's story attributes. **Disable Hunger & Tiredness** holds Hunger, Fatigue and Overfed at a rested baseline, resets metabolism timers and replenishes the survival core. |
| **Take Nearest NPC's Outfit as an exact 1:1 swap.** | Dropped from scope with the other character outfit tools. |
| **Delete one trainer-spawned vehicle.** | `.13` adds **Vehicle → Spawn Cleanup**. It confirms one last identified trainer spawn, checks the pool generation and both driver and passenger occupancy, and verifies deletion. An unknown or ambiguous spawn is never a deletion target. |
| **Steal Nearest Car.** | **Vehicle → Steal Nearest Car** scans the vehicle pool within 220 m, targets the nearest live vehicle, unlocks it, clears and moves only its actual driver, then warps the player into the driver seat. Locked, occupied and NPC race-meet cars use this same path. |
| **Waypoint Manager** with Menyoo presets and custom pins. | `.12`: choose among 35 Menyoo landmarks or saved locations; save an active Pause Map pin, recall it, and clear it. Picking a pin never teleports. Named entries can be imported through `Favourites.ini`. |
| **License Plate Text.** | **Vehicle → Set License Plate...** accepts up to eight uppercase letters, numbers and spaces, writes the vehicle mod-component plate text and rebuilds the live plate shader through the title's plate setters. |

## Full upstream inventory

This appendix covers **59 pages and 904 menu-row definitions** across the five menus and their nested branches. Shared pages appear once. Live catalog entries are grouped. Page IDs are references, not priorities. Older **QoL candidate** annotations in the inventory are not decisions; the shortlist above is the current recommendation. **Confirmed / Ported / Partial** refers to PengVIn `.11`; see [progress.md](progress.md) for game test status. Spooner, Online, Camera, Plugins, and Settings are outside this review.

## Player

### P01 — Player

Builder: `src/menu/player.rs:9`.

**Character & Progression**

- Wardrobe → P02 Wardrobe
- Body & Stats → P03 Body & Stats
- Cash & Bank → P04 Cash & Bank
- Inventory ({value}) → P05 Inventory
- Health & Proofs → P06 Health & Proofs
- Animations → P07 Animations
- Peds & Bodyguards → P08 Peds & Bodyguards
- Movement → P09 Movement

**Core Player Options**

- Heal & Refill — **Partial: Restore Health only; no combined refill.**
- God Mode _(toggle)_ — **Ported: God Mode.**
- Infinite Stamina _(toggle)_ — **QoL candidate**
- Never Wanted _(toggle)_ — **Confirmed on Nightly.**
- Wanted Level _(adjustment)_
- Lock Wanted Level _(toggle)_
- Always Unidentified (Hollow White Stars) _(toggle)_
- Wipe Heat — **Partial: current port does not reset the global bounty table or vehicle ownership.**
- Police Response Delay _(adjustment)_
- Invisibility _(toggle)_ — **Ported: model visibility only.**
- Ignored By Everyone _(toggle)_

### P02 — Wardrobe

Builder: `src/menu/player.rs:141`. Opens from P01 Player.

**Skins, Animals & Wardrobe**

- Skin Changer → P10 Skin Changer
- Play As Animals → P11 Play As Animals
- Wardrobe & Outfits → P12 Wardrobe & Outfits
- Tattoo Studio → P13 Tattoo Studio
- Nightlife & Party → P14 Nightlife & Party
- Randomize Wardrobe
- Fresh Face

### P03 — Body & Stats

Builder: `src/menu/player.rs:2256`. Opens from P01 Player.

**Body, Progression & Unlocks**

- Body, Fat & Muscle Presets → P15 Body Presets
- Relationship & Criminal Profile → P16 Criminal Profile
- Unlock Bank & Workshops
- Refresh Live Stats ({value})
- Browse Live Stats ({value}) → P17 Live Stats
- Dump Live Stats to TSV

**Body Morphs & Fitness**

- Granular Body Morphs ({value} Sliders) → P18 Body Morphs
- Metabolic Rate / Body Weight _(adjustment)_
- Gym Fat / Weight Level _(adjustment)_
- Gym Muscle / Strength Level _(adjustment)_
- Gym Cardio Level _(adjustment)_
- Gym Focus Level _(adjustment)_
- Max All Gym Stats (Lv. 5)
- No Gym Workout Cooldown _(toggle)_
- Clear All Workout Cooldowns

**Direct RPG Attribute Ranks (Lv. 0-10)**

- Strength, Grit, Instinct, Health, Stamina, and Focus ranks (each 0–10) _(separate adjustments)_ `src/menu/player.rs:2433`
- Max All RPG Attributes (Lv. 10)
- Repair Combat Focus
- Character Height (cm) _(adjustment)_
- Official Body Shape Preset _(adjustment)_

**Relationship Status**

- Live Relationship _(readout)_
- Relationship Status Mode _(adjustment)_
- Relationship Score Override _(adjustment)_
- Lock Relationship Status _(toggle)_

**Karma / Temperament ("Irredeemable" Status)**

- Live Karma / Temperament _(readout)_
- Pin Karma to Selected Level _(toggle)_
- Pinned Karma Rank / Score _(adjustment)_
- Pin Current Live Karma
- Clear Irredeemable (Reset +25 Clean)
- Set Irredeemable (Tier 0)
- Profile Target _(adjustment)_
- Karma / Temperament Preset _(adjustment)_
- Karma / Temperament Raw Score _(adjustment)_
- Lock Karma / Profile _(toggle)_
- Refresh Live Relationship & Profile
- Session Ops _(readout)_

### P04 — Cash & Bank

Builder: `src/menu/player.rs:450`. Opens from P01 Player.

**Live Story Mode Balances**

- Pocket Cash _(readout)_
- Checking (BuckMe) _(readout)_
- Phone Savings _(readout)_
- Safe / Stash Bag _(readout)_
- Total Net Cash _(readout)_
- Refresh Balances — **QoL candidate**
- Unlock Bank & Workshops
- Lock Wallet (Pocket Cash) _(toggle)_
- Lock BuckMe (Checking) _(toggle)_
- Lock Cash _(toggle)_
- Free Purchases _(toggle)_
- Unlock Cash Caps (Spendable) _(toggle)_
- Cash Cap Limit _(adjustment)_
- Set Custom Cash Cap...
- Phone Savings Cap _(adjustment)_
- Set Custom Savings Cap...
- Repair Overflowed Cash Caps
- Repair BuckMe Accounts

**Add Cash**

- Cash Account _(adjustment)_
- Add $1,000 ({acct_tag}) — **QoL candidate**
- Add $10,000 ({acct_tag}) — **QoL candidate**
- Add $100,000 ({acct_tag}) — **QoL candidate**
- Add $1,000,000 ({acct_tag}) — **QoL candidate**
- Add $10,000,000 ({acct_tag}) — **QoL candidate**
- Set Exact Cash... ({acct_tag})

**Remove Cash**

- Remove $1,000 ({acct_tag})
- Remove $10,000 ({acct_tag})
- Remove $100,000 ({acct_tag})
- Remove $1,000,000 ({acct_tag})
- Remove $10,000,000 ({acct_tag})
- Remove Custom Cash... ({acct_tag})
- Zero Out Account ({acct_tag})

### P05 — Inventory

Builder: `src/menu/player.rs:266`. Opens from P01 Player.

**Quick Packs & Controls**

- Give Buffs & Meds Pack — **QoL candidate**
- Give Tools & Heist Gear Kit

**Backpacks & Functional Carry Bags**

- Functional bag / selected bag type
- Remove / Unequip Carry Bag

**All Inventory Items**

- Give All in Category ({cat_lbl}, x{qty})
- Item Category _(adjustment)_
- Grant Quantity _(adjustment)_
- Search / edit current search
- Clear Inventory Search

**Catalog groups and results**

- Grant an item from the filtered inventory catalog (quantity applies) — **QoL candidate**
- No Inventory Items Matched _(readout)_

### P06 — Health & Proofs

Builder: `src/menu/player.rs:390`. Opens from P01 Player.

**Health, Cores & Proofs**

- Damage Proofs → P19 Damage Proofs
- Refill All Cores — **Partial: Restore Health only.** — **QoL candidate**
- Infinite Cores _(toggle)_
- Partner God Mode _(toggle)_
- Disable Hunger & Tiredness _(toggle)_
- Keep Dirt & Blood _(toggle)_
- Clean Blood & Dirt — **QoL candidate**
- Clear Bounty & Heat — **Partial: Wipe Heat is present; no global bounty reset.**
- Infinite Focus _(toggle)_
- CCTV Stealth Shield _(toggle)_
- No Civilian Panic _(toggle)_

**Combat & Realism**

- No Witnesses _(toggle)_
- One-Shot Enemies _(toggle)_
- Never Drown _(toggle)_
- Bulletproof in Cars _(toggle)_
- Keep Engine On _(toggle)_
- No Auto-Holster _(toggle)_
- No Melee Knockout _(toggle)_
- Never Lose Hat _(toggle)_
- Force Stealth Stance _(toggle)_

### P07 — Animations

Builder: `src/menu/player.rs:2928`. Opens from P01 Player.

**Full In-Game Animation Player**

- Animation Player ({value} Clips) → P20 Animation Player
- Walk & Movement Styles → P21 Walk Styles
- Peds & Bodyguards → P08 Peds & Bodyguards
- Movement Animation Style _(adjustment)_
- Attack / Bite Nearest Target (NPC/Animal)
- Speak / Bark / Roar Now

**World Scenarios & Emotes**

- Use Nearest World Scenario
- Hands Up / Surrender
- Hold Crouch -&gt; Prone (Commando) _(toggle)_
- Alert / Guard Stance
- Crouch Stance
- Go Prone (Commando Crawl)
- Cover / Rest (Kneel-Sit)
- Cower / Take Cover
- Play Dead / Ragdoll Drop
- Clear Tasks / Stand Up

**Tactical Ped Actions**

- Restrain / Handcuff Nearest Ped
- Unrestrain / Free Nearest Ped
- Body Carry Nearest Ped _(toggle)_
- Carry Dismembered Corpses _(toggle)_
- Unlock Nearby Corpse Carry

### P08 — Peds & Bodyguards

Builder: `src/menu/player.rs:3240`. Opens from P01 Player, P07 Animations, W01 World.

- names.json Missing _(readout)_
- Skin Changer → P10 Skin Changer
- NPC Weapons → G06 NPC Weapons

**Nearest NPC Quick Actions**

- Become Nearest NPC
- Copy Nearest NPC Outfit
- Recruit Closest NPC as Bodyguard
- Arm Nearest NPC

**Armed Squad & Combat AI**

- Active Defenders _(readout)_
- Active Attackers _(readout)_
- Spawn Role _(adjustment)_
- Squad Firearm _(adjustment)_
- Defender Invincibility _(toggle)_
- Bodyguards Follow Player _(toggle)_
- Bodyguard Accuracy _(adjustment)_
- Bodyguard Engagement Range _(adjustment)_
- Bodyguard Car Sidearm _(adjustment)_
- Summon Armed Bodyguard
- Summon Armed Attacking Hitman
- Spawn Bodyguard Escort Car

**Wave Survival Arena**

- Wave Survival Status _(readout)_
- Restart Wave Survival (Wave 1) / Start Wave Survival Arena
- Escalate To Next Wave Now
- Stop & Despawn Wave Arena
- Summon Pet Companion
- Board Nearest Train
- Spawn 3v3 Shootout

**Squad Orders & Cleanup**

- Order: Attack Nearest Threat
- Order: Regroup & Follow Me
- Order: Hold & Guard Position
- Order: Hands Up (Surrender)
- Arm All Defenders (Selected Gun)
- Dismiss All Attackers
- Dismiss All Defenders

**Ped Model Catalog**

- Search / edit filter
- Clear Ped Search
- Ped Category Filter _(adjustment)_
- Copy the selected ped model hash
- Scan / rescan the catalog

**Catalog groups and results**

- Spawn Live Ped (generated row; see source) `src/menu/player.rs:3404`
- No Peds Match Filter _(readout)_

### P09 — Movement

Builder: `src/menu/player.rs:218`. Opens from P01 Player.

**Movement & Physics**

- Fast Run _(toggle)_
- Fast Swim _(toggle)_
- No Ragdoll _(toggle)_ — **QoL candidate**
- Unflinchable _(toggle)_
- Drunk Mode _(toggle)_
- Auto-Clean _(toggle)_
- No Slow-Mo Cams _(toggle)_

**Recovery & Utility**

- Unstick Player — **QoL candidate**
- Disable Hunger & Tiredness _(toggle)_
- Clear Fatigue
- Fresh Face
- Use Scenario
- Force Ragdoll
- Fix World Prompts — **QoL candidate**
- Max All Stats

### P10 — Skin Changer

Builder: `src/menu/player.rs:1537`. Opens from P02 Wardrobe, P08 Peds & Bodyguards, P12 Wardrobe & Outfits.

**Inline folders:** Main & Story Characters, Law & Emergency, Gangs & Hostiles, Civilians (Male), Civilians (Female), Animals & Wildlife, Other NPCs, All Skins.

- names.json Missing _(readout)_

**Active Player Skin**

- WARNING: Do Not Save as NPC _(readout)_
- Active Skin _(readout)_
- Front-Facing Preview Camera _(toggle)_
- Preview Camera Angle _(adjustment)_
- Become Nearest NPC (Swap Model)
- Wear Appearance Mode (Keep Protag Rig) _(toggle)_
- Wear Mode: Head + Hair Only _(toggle)_
- Appearance Outfit Variant _(adjustment)_
- Apply Custom Outfit Hash...
- Appearance Swap Status _(readout)_
- Revert Character Appearance
- Keep Weapons on Model Change _(toggle)_
- Permanent Skin Override (Cutscenes) _(toggle)_
- Lock Current Skin Permanently
- Clear Permanent Skin & Restore
- Restore Original Character
- Restore Male Lead
- Restore Female Lead
- Current Skin Outfits & Clothing → P12 Wardrobe & Outfits

**Transformed Attack, Voices & Walk Style**

- Attack / Bite Nearest Target
- Animal Roar / Warn
- Auto-Bind Animal Attack (LMB / R / RT / B) _(toggle)_
- Speak / Bark / Roar Now
- Tap R3 for Random Voice (NPC/Animal) _(toggle)_
- Play Random Voice Now
- Voice Line Style _(adjustment)_
- Vocalization / Pain Type _(adjustment)_
- Movement Animation Style _(adjustment)_

**Browse & Swap Playable Skins**

- Gender Filter _(adjustment)_
- Protagonist Voice on NPC Swap _(toggle)_
- Search / edit current search
- Clear Skin Search

**Catalog groups and results**

- Become Player Skin (generated row; see source) `src/menu/player.rs:1847`
- Search / edit current search
- Clear Skin Search
- Scan / rescan the catalog
- Become Skin by Hash / Name...
- Copy the selected player model hash

**Character & Ped Folders**

- Open a player model group
- Category Filter _(adjustment)_

**Catalog groups and results**

- Become Player Skin (generated row; see source) `src/menu/player.rs:1921`
- No Skins Match Filter _(readout)_

### P11 — Play As Animals

Builder: `src/menu/player.rs:1930`. Opens from P02 Wardrobe.

**Inline folders:** Mammals, Birds, Fish & Marine, Reptiles, Amphibians & Crabs, All Animals.

- names.json Missing _(readout)_

**Animal Controls & Safeguards**

- Active Animal / Skin _(readout)_
- Restore Original Character
- Restore Male Lead
- Restore Female Lead
- Random Fur / Scale Variation
- Bite / Charge Nearest Target
- Animal Roar / Warn
- Auto-Bind Animal Attack (LMB / R / RT / B) _(toggle)_
- Bark / Growl / Roar Now
- Tap R3 for Random Voice (NPC/Animal) _(toggle)_
- Play Random Voice Now
- Vocalization Type (0..13) _(adjustment)_
- Teleport to Deep Ocean Water
- Animal Jump (Spacebar / A / Cross) _(toggle)_
- Jump Now
- Bird Flight Boost (Spacebar) _(toggle)_

**Browse Playable Animals**

- Search / edit current search
- Clear Animal Search

**Catalog groups and results**

- Become Animal Skin (generated row; see source) `src/menu/player.rs:2088`
- No Animals Found _(readout)_
- Search / edit current search
- Clear Animal Search
- Scan / rescan the catalog

**Species Folders (AnimalMode={value})**

- Open a catalog folder

**Matching Animals ({value})**

- Become Animal Skin (generated row; see source) `src/menu/player.rs:2167`
- No Animals Match Search _(readout)_

### P12 — Wardrobe & Outfits

Builder: `src/menu/player.rs:622`. Opens from P02 Wardrobe, P10 Skin Changer.

**Quick Strip & Base Presets**

- Strip All Clothes (Player)
- Underwear Only Preset (Player)
- Restore Pre-Strip / Default Outfit (Player)
- Strip Clothes (Nearby World NPCs)
- Continuous Strip World NPCs _(toggle)_
- Strip NPCs Gender Filter _(adjustment)_

**Saved Outfits, Part Saver & Hair**

- Front-Facing Preview Camera _(toggle)_
- Preview Camera Angle _(adjustment)_
- Lock Custom Hair in Closets _(toggle)_
- Snapshot Current Hair & Grooming
- Saved Outfits & Body ({value}) → P22 Saved Outfits
- Save Current Outfit + Body... (.json)
- Clothing Part Saver & Transfer → P23 Part Transfer
- Take Nearest NPC's Outfit (1-Click Exact)
- Clothing, Hair & Accessories ({value}) → P24 Clothing & Hair
- Apply Component Hash / ID...
- Tattoo Studio ({value} Tattoos) → P13 Tattoo Studio
- Wear Character Appearance (Keep Protag Rig) → P10 Skin Changer

**Quick Load Saved Outfits ({value})**

- Load Saved Outfit (generated row; see source) `src/menu/player.rs:755`

**Backpacks & Functional Carry Bags**

- Functional bag / selected bag type
- Remove / Unequip Carry Bag

**Variation Randomizer & Texture Variants**

- Cycle Equipped Outfit Textures (Fix Dark Look)
- Randomize Equipped Outfit Textures (Bright/Alt)
- Randomize Outfit (Full Reroll)
- Wardrobe Preset Index _(adjustment)_

**Story Mode Outfits ({value})**

- Active Outfit ID _(readout)_
- Apply Outfit by Numeric ID / Hash...
- Scan / rescan live outfit catalog
- Copy the selected wardrobe item hash
- Gender Filter _(adjustment)_
- Search outfits / edit current search
- Clear Outfit Search
- Outfit Numeric ID Stepper _(adjustment)_

**Matched Outfits ({matched} / {value})**

- Apply Live Outfit (generated row; see source) `src/menu/player.rs:914`
- More Outfits Available _(readout)_
- No Outfits Match Search _(readout)_

### P13 — Tattoo Studio

Builder: `src/menu/player.rs:1447`. Opens from P02 Wardrobe, P12 Wardrobe & Outfits.

**Tattoo Target & Atomic Removal**

- Target: Nearest Human NPC _(toggle)_
- Remove ALL Tattoos (1-Click Atomic)
- Remove Current Zone Tattoos ({zone_lbl})

**Filter & Search**

- Anatomical Zone Filter _(adjustment)_
- Search / edit current search
- Clear Tattoo Search

**Tattoo Catalog ({value} / {value})**

- No Tattoos Loaded _(readout)_
- Apply Catalog Tattoo (generated row; see source) `src/menu/player.rs:1515`
- More Tattoos Available _(readout)_

### P14 — Nightlife & Party

Builder: `src/menu/player.rs:3429`. Opens from P02 Wardrobe.

**Quick Strip & Outfit Actions**

- Strip All Clothes (Player)
- Restore Pre-Strip / Default Outfit (Player)
- Strip Nearby NPCs (One-Shot)
- Auto-Strip World NPCs _(toggle)_
- Strip NPCs Gender Filter _(adjustment)_
- Take Nearest NPC's Outfit (1-Click Exact)
- Wear Nearest NPC Appearance
- Become Nearest NPC (Swap Model)

**Quick Dance & Nightlife Animations**

- Animation Target _(adjustment)_
- Stop Animation / Clear Tasks
- Select a listed activity
- Browse Full Animation Player → P20 Animation Player

**Quick Nightlife & Club Teleports**

- Select a listed location
- Open Teleport Atlas & Bookmarks → T04 Saved Spots & Atlas

**Quick Featured Characters (Spawn / Become)**

- Scan Live Ped Catalog
- Spawn Live Ped (generated row; see source) `src/menu/player.rs:3610`
- Become Player Skin (generated row; see source) `src/menu/player.rs:3616`

### P15 — Body Presets

Builder: `src/menu/player.rs:2180`. Opens from P03 Body & Stats.

**Fat, Muscle & Height**

- Body Fat (Skinny..Heavy) _(adjustment)_
- Body Muscle (Lean..Jacked) _(adjustment)_
- Muscle Definition (Abs/Flex) _(adjustment)_
- Body Height / Scale _(adjustment)_
- Lock Fat/Muscle Across Outfits _(toggle)_
- Active Body Profile _(readout)_
- Separate Protagonist Body Profiles _(toggle)_
- Re-Apply Active Body Profile Now

**Quick Physique Presets**

- Preset: Slim / Lean
- Preset: Athletic / Fit
- Preset: Shredded / Ripped
- Preset: Bodybuilder / Strong
- Preset: Heavy / Stocky
- Preset: Powerlifter / Broad
- Reset Body to Default
- Restore Vanilla Body from Stats

**Body Build Presets (0-15)**

- Engine Body Preset _(adjustment)_

### P16 — Criminal Profile

Builder: `src/menu/player.rs:2580`. Opens from P03 Body & Stats.

**Relationship Status**

- Live Relationship _(readout)_
- Relationship Status Mode _(adjustment)_
- Relationship Score Override _(adjustment)_
- Lock Relationship Status _(toggle)_

**Karma / Temperament ("Irredeemable" Status)**

- Live Karma / Temperament _(readout)_
- Pin Karma to Selected Level _(toggle)_
- Pinned Karma Rank / Score _(adjustment)_
- Pin Current Live Karma
- Clear Irredeemable (Reset +25 Clean)
- Set Irredeemable (Tier 0)
- Profile Target _(adjustment)_
- Karma / Temperament Preset _(adjustment)_
- Karma / Temperament Raw Score _(adjustment)_
- Lock Karma / Profile _(toggle)_

**Criminal Record & Partner Stats**

- Live Record Stats _(readout)_
- Reset Criminal Record & Heat Stats
- Browse Criminal Stats
- Browse Relationship Stats
- Refresh Live Relationship & Profile

### P17 — Live Stats

Builder: `src/menu/player.rs:2843`. Opens from P03 Body & Stats.

- Search / edit current search
- Clear Stat Search
- Stat Category Filter _(adjustment)_
- Edit Increment Step _(adjustment)_
- Refresh Live CStatMap
- Dump Live Stats to TSV

**Live Stats ({capped} / {total_matched} Shown)**

- No Stats Found _(readout)_
- Edit a selected scanned stat (filtered by category and search) _(adjustment)_ `src/menu/player.rs:2913`

### P18 — Body Morphs

Builder: `src/menu/player.rs:2771`. Opens from P03 Body & Stats.

**Granular Body Proportion Controls**

- Target: Nearest Human NPC _(toggle)_
- Body Region Filter _(adjustment)_
- Extended Overdrive Range (-1.5..+2.0) _(toggle)_
- Reset All Body Morphs (0.0)
- Active Morph Overrides _(readout)_

**Body Morph Sliders ({value} / {value})**

- No Body Morphs Loaded _(readout)_
- Adjust a scanned body morph (one slider per matching body region entry) _(adjustment)_ `src/menu/player.rs:2828`

### P19 — Damage Proofs

Builder: `src/menu/player.rs:433`. Opens from P06 Health & Proofs.

- All-Proof God Mode _(toggle)_ — **Ported: God Mode.**

**Individual Damage Proofs**

- Bullet Proof, Fire Proof, Collision Proof, Melee Proof, Explosion Proof, Projectile Proof _(toggle)_

### P20 — Animation Player

Builder: `src/menu/player.rs:3132`. Opens from P07 Animations, P14 Nightlife & Party.

**Playback Controls**

- Search / edit current search
- Clear Animation Search
- Animation Category _(adjustment)_
- Loop Animation _(toggle)_
- Upper-Body Only (Walk While Animating) _(toggle)_
- Hold Last Frame _(toggle)_
- Target Ped _(adjustment)_
- Stop Animation (Graceful)
- Stop Animation (Instant Snap)

**Clips ({value} / {value}  /  Played: {value})**

- Play Catalog Anim (generated row; see source) `src/menu/player.rs:3223`
- No Animations Loaded / Matched _(readout)_

### P21 — Walk Styles

Builder: `src/menu/player.rs:3005`. Opens from P07 Animations.

**Combat Locomotion & Quick Actions**

- Combat Walk / Jog / Sprint (Action Mode) _(toggle)_
- Reset Walk Style to Default (Vanilla)
- Copy Walk Style from Nearest NPC
- Scan / rescan the catalog
- Search / edit current search
- Clear Walk Style Search

**Sub-Motion Style (Within Archetype)**

- Sub-Motion Style (Within Archetype) _(adjustment)_
- Show Full Jog/Sprint Styles Only _(toggle)_

**Named Human NPC Walk Styles ({value} Shown)**

- Scanning Live Human Walk Styles... _(readout)_
- No Matching Walk Styles _(readout)_
- Apply Npc Walk Archetype (generated row; see source) _(adjustment)_ `src/menu/player.rs:3121`

### P22 — Saved Outfits

Builder: `src/menu/player.rs:940`. Opens from P12 Wardrobe & Outfits.

- Save Current Outfit + Body... (.json)
- Delete Mode (Select To Remove) _(toggle)_
- Keep Protagonist on NPC Outfits _(toggle)_

**Saved Outfits ({value})**

- No Saved Outfits Yet _(readout)_
- Generated label (see source) `src/menu/player.rs:985`

### P23 — Part Transfer

Builder: `src/menu/player.rs:1009`. Opens from P12 Wardrobe & Outfits.

**Take Nearest NPC Outfit**

- Take Nearest NPC's Outfit (Exact 1:1 Swap)
- Take Nearest NPC's Full Look (Keep Protag Rig)
- Clear Old Clothes on Full Apply _(toggle)_

**Inspect & Copy Clothes**

- Copy My Current Outfit
- Inspect Current Ped Clothes
- Copy Nearest NPC's Clothes
- Copy All Inspected -&gt; Clipboard
- Save Clipboard Preset ({clip_or_insp_cnt})... (.json)

**Apply Cross-Ped Transfer**

- Apply Clipboard -&gt; Player ({value})
- Apply Clipboard -&gt; Nearest NPC ({value})
- Part Row Click Action _(adjustment)_

**Inspected Parts ({value}  /  {g_lbl})**

- Interact Inspected Part (generated row; see source) `src/menu/player.rs:1112`

**Saved Part Presets ({value})**

- Apply Saved Part Preset (generated row; see source) `src/menu/player.rs:1130`

### P24 — Clothing & Hair

Builder: `src/menu/player.rs:1140`. Opens from P12 Wardrobe & Outfits.

**Inline folders:** Hair, Beards, Hats, Shades, Shirts, Jackets, Pants, Shorts, Shoes, Bags, Masks, Watches, Gloves, Underwear, All Items.

- Search / edit current search
- Clear Clothing Search
- Target: Player / Nearest NPC _(adjustment)_
- Last Equipped Texture / Color Variant _(adjustment)_

**Catalog groups and results**

- Equip Wardrobe Catalog Item (generated row; see source) `src/menu/player.rs:1239`
- No Items Matched _(readout)_

**Wardrobe Controls**

- Search / edit current search
- Clear Clothing Search
- Target: Player / Nearest NPC _(adjustment)_
- Gender Filter _(adjustment)_
- Front-Facing Preview Camera _(toggle)_
- Preview Camera Angle _(adjustment)_
- Lock Custom Hair in Closets _(toggle)_
- Snapshot Current Hair & Grooming
- Stack Mode (Merge Accessories) _(toggle)_
- Hairstyles & Grooming Only _(toggle)_
- Last Equipped Texture / Color Variant _(adjustment)_
- Apply Component Hash / ID...
- Copy the selected wardrobe item hash

**Wardrobe Slot Folders**

- Open a catalog folder
- Clothing Slot Filter _(adjustment)_
- Remove Active Slot ({slot_lbl})

**Catalog groups and results**

- Equip Wardrobe Catalog Item (generated row; see source) `src/menu/player.rs:1428`
- No Items Loaded / Matched _(readout)_

## Vehicle

### V01 — Vehicle

Builder: `src/menu/vehicle.rs:9`.

- Spawner → V02 Spawner
- Customs → V03 Customs
- Apex Parts → V04 Apex Parts
- Saved Vehicles → V05 Saved Vehicles
- Handling → V06 Handling
- Driving Aids → V07 Driving Aids
- Ownership & Fuel → V08 Ownership

**Quick Actions**

- Fix & Clean — **Ported as separate Repair and Clean actions.**
- Flip Upright — **Ported using ground placement; needs a Nightly test.**
- Register / Claim Current Car — **QoL candidate**
- God Mode _(toggle)_
- Infinite Fuel _(toggle)_ — **QoL candidate**
- Seatbelt _(toggle)_ — **QoL candidate**
- Delete Vehicle

### V02 — Spawner

Builder: `src/menu/vehicle.rs:292`. Opens from V01 Vehicle.

**Inline folders:** Super, Sports, Sports Classics, Muscle, Coupes, Sedans, Compacts, SUVs, Off-Road, Motorcycles, Vans, Trucks & Utility, Emergency / Police, Military & Armored, Helicopters, Planes, Boats, Cycles & Trains, All Vehicles.

- Search / edit current search
- Clear Search Filter

**Catalog groups and results**

- Spawn a selected live-catalog vehicle — **Partial: road spawns confirmed; no live scanner or full catalog.**
- No Vehicles Match Filter _(readout)_

**Catalog groups and results**

- Spawn a selected built-in vehicle — **Partial: road model spawning; no full upstream catalog.**
- Search / edit filter
- Clear Search Filter
- Saved Vehicles ({value}) → V05 Saved Vehicles
- Register / Claim Current Car — **QoL candidate**
- Spawn by Model Name...
- Scan / rescan the catalog

**Vehicle Classes**

- Open a catalog folder — **QoL candidate**
- Open a catalog folder — **QoL candidate**

**Spawn Settings**

- Spawn Inside Vehicle _(toggle)_ — **Ported: uses a unique vehicle-pool match; needs a Nightly test.**
- Keep Previous Spawned Cars _(toggle)_
- Auto-Claim Spawned Vehicles _(toggle)_
- Live 3D Ghost Preview (Hover) _(toggle)_
- Snap Vehicle Thumbnail (PNG)
- Copy the selected vehicle model hash

**Catalog groups and results**

- Spawn a selected live-catalog vehicle — **Partial: road spawns confirmed; no live scanner or full catalog.**
- No Vehicles Match Filter _(readout)_

**Vehicles**

- Spawn a selected built-in vehicle — **Partial: road model spawning; no full upstream catalog.**

**Extra Vehicles**

- Spawn a selected stock catalog vehicle — **Partial: flat stock road catalog; no aircraft, boats, trains or trailers.**

### V03 — Customs

Builder: `src/menu/vehicle.rs:609`. Opens from V01 Vehicle.

**Body Mods & Garage Submenus**

- Apex Customs Parts ({value} Slots) → V04 Apex Parts
- Extras (1-13) & Neon Tubes → V09 Extras & Neon
- Lights & Fuel → V10 Lights & Fuel
- Advanced Tuning & Paint IDs → V11 Tuning IDs
- Max Upgrade & Repair (All)
- Max Performance Only
- Randomize Current Vehicle (Mods+Paint)
- Fix & Wash Vehicle — **Ported as separate Repair and Clean actions.**
- Saved Vehicles → V05 Saved Vehicles
- Vehicle Invincibility _(toggle)_

**Paint Jobs & Respray (160 Named Paints)**

- Primary Paint (Main Body) _(adjustment)_
- Secondary Paint (Roof / Trim) _(adjustment)_
- Pearlescent Sheen (Sunlight) _(adjustment)_
- Wheel & Trim Accent Paint _(adjustment)_
- Paint Gloss / Clearcoat _(adjustment)_
- Body Livery / Decal Index _(adjustment)_
- Rainbow Paint Mode _(toggle)_
- Custom Primary Red _(adjustment)_
- Custom Primary Green _(adjustment)_
- Custom Primary Blue _(adjustment)_
- Custom Secondary Red _(adjustment)_
- Custom Secondary Green _(adjustment)_
- Custom Secondary Blue _(adjustment)_

**Performance Upgrades**

- Toggle Veh Mod Bit (generated row; see source) _(toggle)_ `src/menu/vehicle.rs:718`
- Engine Power Multiplier _(adjustment)_
- Handling / Driving Style _(adjustment)_

**Wheels & Tires**

- Bulletproof Tires _(toggle)_ — **Ported with a live toggle badge.**
- Drift / Low-Grip Tires _(toggle)_
- Tire Grip Multiplier _(adjustment)_
- Tire Compound Preset _(adjustment)_

**Lights & Underglow Neon**

- Headlights _(toggle)_
- High Beams _(toggle)_
- Neon Lights (All 4 Sides) _(toggle)_
-   Neon Tube: Left _(toggle)_
-   Neon Tube: Right _(toggle)_
-   Neon Tube: Front _(toggle)_
-   Neon Tube: Back _(toggle)_
- Rainbow Underglow Neon _(toggle)_
- Neon Red _(adjustment)_
- Neon Green _(adjustment)_
- Neon Blue _(adjustment)_

**License Plate, Windows & Appearance**

- License Plate Text: [{plate_disp}]
- Randomize License Plate
- Window Tint Level _(adjustment)_
- Window Tint Opacity (%) _(adjustment)_
- Dirt / Mud Level _(adjustment)_
- Vehicle Opacity (Alpha) _(adjustment)_
- Vehicle Doors, Hood & Trunk → V12 Doors

**Quick Paint & Neon Swatches**

- Neon: {name} _(adjustment)_

**Primary RGB Swatches**

- Apply Veh Paint Preset (generated row; see source) _(adjustment)_ `src/menu/vehicle.rs:771`

**Secondary RGB Swatches**

- 2nd: {name} _(adjustment)_

### V04 — Apex Parts

Builder: `src/menu/vehicle.rs:792`. Opens from V01 Vehicle, V03 Customs.

**Customs Quick Actions**

- Scan Current Vehicle Mod Slots ({value} Found)
- Show Hidden / All Mod Categories _(toggle)_
- Apply Hidden Vehicle Mod by Hash (0x...)
- Remove Vehicle Mod by Hash (0x...)
- 1-Click Max Out Vehicle (LSC Full Upgrade)
- Reset Vehicle to Stock
- Instant Wash Vehicle (Native)
- Headlights (Native) _(toggle)_
- High Beams _(toggle)_

**Window Tint Presets**

- Window Tint: None (0%)
- Window Tint: Light Smoke (30%)
- Window Tint: Dark Smoke (55%)
- Window Tint: Limo (90%)
- Window Tint: Pure Black (100%)

**Live Vehicle Mod Categories ({value} Slots  /  {value} Applied)**

- No Vehicle Mod Slots Scanned _(readout)_
- Open a listed Apex Parts category _(adjustment)_

### V05 — Saved Vehicles

Builder: `src/menu/vehicle.rs:1099`. Opens from V01 Vehicle, V02 Spawner, V03 Customs.

- Save Current Vehicle Build... (.json)
- Shareable Build Folder _(readout)_
- Delete Mode (Select To Remove) _(toggle)_

**Saved Rides ({value})**

- No Saved Rides Yet _(readout)_
- Generated label (see source) `src/menu/vehicle.rs:1133`

### V06 — Handling

Builder: `src/menu/vehicle.rs:67`. Opens from V01 Vehicle.

**Speed, Handling & Grip**

- Engine Power _(adjustment)_
- Heavy Vehicle / Increased Mass _(adjustment)_
- Max Speed _(adjustment)_
- Stance / Slam _(adjustment)_
- Bulletproof Tires _(toggle)_ — **Ported with a live toggle badge.**
- Drift Tires _(toggle)_
- Tire Grip _(adjustment)_
- Infinite Nitro _(toggle)_
- Hydraulics _(toggle)_

**State & Visuals**

- Auto-Repair _(toggle)_
- Auto-Flip _(toggle)_
- Invisible Vehicle _(toggle)_
- Freeze Vehicle _(toggle)_
- Rainbow Paint _(toggle)_
- Rainbow Neon _(toggle)_

### V07 — Driving Aids

Builder: `src/menu/vehicle.rs:92`. Opens from V01 Vehicle.

**Auto-Drive**

- Auto-Drive Status _(readout)_
- Drive to Waypoint
- Scenic Cruise
- Stop Auto-Drive
- Auto-Drive Speed _(adjustment)_
- Driving Style _(adjustment)_
- Cruise Hold (RT) _(toggle)_

**Manual Gearbox**

- Manual Gearbox _(toggle)_
- Controller Hold LB+RB Toggle _(toggle)_
- Current Gear _(readout)_
- Shift Up (] / PgUp)
- Shift Down ([ / PgDn)

**Camera & Speedometer**

- No Cam Auto-Center _(toggle)_
- Speedometer HUD _(toggle)_
- Speedometer Unit _(adjustment)_
- Speedo In-Car Only _(toggle)_
- Show Speedometer in 1P Driving _(toggle)_

### V08 — Ownership

Builder: `src/menu/vehicle.rs:188`. Opens from V01 Vehicle.

**Access & Keyless Unlock**

- Warp to Last Car
- Steal Nearest Car
- Unlock All Cars _(toggle)_
- Hotwire Nearest Car
- Grant Key Cloner
- Lock / Unlock Car _(toggle)_ — **Ported for normal lock states only.**

**Trackers & Personal Vehicle**

- Auto-Strip Trackers _(toggle)_
- Disable Tracker — **Manual removal confirmed; not an ongoing ping jammer.**
- Register / Claim Current Car — **QoL candidate**
- Auto-Claim Spawns _(toggle)_

**Engine, Radio & Interiors**

- Toggle Engine — **Ported as separate Start/Stop actions.**
- Engine Power _(toggle)_ — **Ported as separate Start/Stop actions.**
- Engine Health _(toggle)_
- Mute Radio _(toggle)_
- Enter RV Interior

### V09 — Extras & Neon

Builder: `src/menu/vehicle.rs:1047`. Opens from V03 Customs.

**Per-Channel Underglow Neon**

- Neon Left Channel _(toggle)_
- Neon Right Channel _(toggle)_
- Neon Front Channel _(toggle)_
- Neon Back Channel _(toggle)_

**Audio & Roof / Trim Extras**

- Subwoofer System _(toggle)_
- Vehicle Extra #{extra_id} _(toggle)_

### V10 — Lights & Fuel

Builder: `src/menu/vehicle.rs:252`. Opens from V03 Customs.

**Fuel & Wash**

- Fuel Tank _(readout)_
- Refill Fuel (100%) — **QoL candidate**
- Infinite Fuel _(toggle)_ — **QoL candidate**
- Fuel Burn Rate _(adjustment)_
- Super Wash — **Partial: Clean removes dirt; not the full surface-layer wash.**

**Braking & Downforce**

- Super Brake (X) _(toggle)_
- Sticky Tires _(toggle)_
- Instant Full Stop

**Headlights, Siren & Lighting**

- Headlights Override _(toggle)_
- High Beams Override _(toggle)_
- Aux / Interior Lights _(toggle)_
- Emergency Lights & Siren _(toggle)_
- Headlight Brightness _(adjustment)_
- Light Channel Mode _(adjustment)_

**Hardware Performance Mods**

- Turbo Tuning, Nitrous System, Subwoofer System, Xenon Headlights, Hydraulics Kit, and Fire Retardant _(separate toggles)_ `src/menu/vehicle.rs:288`

### V11 — Tuning IDs

Builder: `src/menu/vehicle.rs:910`. Opens from V03 Customs.

**Numeric Mod / Extra & Handling IDs**

- Livery ID (0-255) _(adjustment)_
- Driving Style / Handling ID (0-32) _(adjustment)_
- Bitfield 1 Mod/Extra Slot (0-31) _(adjustment)_
-   Enable Bitfield 1 Slot #{value} _(toggle)_
- Bitfield 2 Mod/Extra Slot (0-31) _(adjustment)_
-   Enable Bitfield 2 Slot #{value} _(toggle)_
- Tire Compound / Grip Preset _(adjustment)_

**Named Classic Paint Slots (0-159)**

- Primary Paint (Main Body) _(adjustment)_
- Secondary Paint (Roof / Trim) _(adjustment)_
- Pearlescent Sheen (Sunlight) _(adjustment)_
- Wheel & Trim Accent Paint _(adjustment)_
- Window Tint ID (0-5) _(adjustment)_
- Neon Tube: Left _(toggle)_
- Neon Tube: Right _(toggle)_
- Neon Tube: Front _(toggle)_
- Neon Tube: Back _(toggle)_

**Performance, Grip & Downforce**

- Bulletproof Tires _(toggle)_ — **Ported with a live toggle badge.**
- Drift / Low-Grip Tires _(toggle)_
- Engine Power Multiplier _(adjustment)_
- Heavy Vehicle / Increased Mass _(adjustment)_
- Tire Grip Multiplier _(adjustment)_
- Vehicle Downforce / Gravity _(adjustment)_
- Paint Gloss / Wetness _(adjustment)_
- Dirt / Mud Level _(adjustment)_
- Tuning Ops Applied _(readout)_

### V12 — Doors

Builder: `src/menu/vehicle.rs:1068`. Opens from V03 Customs.

- Open All Doors
- Shut All Doors
- Pop / Detach All Doors
- Latch Open Hood / Roof
- Latch Open Trunk / Tailgate

**Individual Doors**

- Open {name}
- Shut {name}

## Weapons

### G01 — Weapons

Builder: `src/menu/weapons.rs:9`.

- Weapon Locker → G02 Weapon Locker
- Ammo & Loadout → G03 Ammo & Loadout
- Attachments & Wear ({value}) → G04 Attachments & Wear
- Combat Mods → G05 Combat Mods
- NPC Weapons → G06 NPC Weapons

**Core Weapon Cheats**

- Balanced Loadout — **QoL candidate**
- Refill All Ammo — **Partial: current-weapon refill confirmed; no all-weapons refill.** — **QoL candidate**
- Infinite Ammo _(toggle)_ — **Confirmed on Nightly.**
- No Reload _(toggle)_ — **Confirmed on Nightly.**
- No Recoil _(toggle)_ — **QoL candidate**
- Rapid Fire _(toggle)_
- One-Hit Kill _(toggle)_
- Damage Multiplier _(adjustment)_
- Weapons in Interiors _(toggle)_

### G02 — Weapon Locker

Builder: `src/menu/weapons.rs:77`. Opens from G01 Weapons.

**Inline folders:** Pistols, SMGs, Rifles & Snipers, Shotguns, Heavy & Throwables, Melee, All Player Weapons, Vehicle & Special.

- Search weapons / edit current search
- Clear Weapon Search

**Catalog groups and results**

- Equip a selected weapon from the live catalog — **QoL candidate**
- No Weapons Found _(readout)_
- Search weapons / edit current search
- Clear Weapon Search
- Scan / rescan live weapon catalog
- Assign Selected -&gt; Nearest NPC

**Weapon Folders**

- Open a catalog folder — **QoL candidate**

**Catalog groups and results**

- Equip a selected weapon from the live catalog — **QoL candidate**
- No Weapons Match Filter _(readout)_

### G03 — Ammo & Loadout

Builder: `src/menu/weapons.rs:400`. Opens from G01 Weapons.

**Saved & Quick Loadouts**

- Saved Loadouts ({value}) → G07 Saved Loadouts
- Instant Refill Ammo — **Current-weapon refill confirmed.**
- Unlock All Weapons in Trunk / Stash
- Pull Trunk Weapons to Hand

**Themed Loadout Presets**

- Street Brawler, Tactical SWAT, Heavy Assault, Stealth Assassin, Chaos Explosives, Classic Sidearm

**Quick Slot**

- Save Quick Loadout — **QoL candidate**
- Equip Quick Loadout ({saved_cnt}) — **QoL candidate**

### G04 — Attachments & Wear

Builder: `src/menu/weapons.rs:360`. Opens from G01 Weapons.

**Maintenance, Wear & Ammo**

- No Weapon Degradation _(toggle)_
- Clean Active Weapon (0% Wear)
- Weapon Soot Wear _(adjustment)_
- Weapon Dirt / Mud Wear _(adjustment)_
- Weapon Rust Wear _(adjustment)_
- Weapon Flashlight / Laser _(toggle)_
- Cycle Active Ammo Variant

**Optics & 3D Attachments**

- Scan / rescan the catalog
- Remove Last Attachment (0x{value})

**Discovered Attachments ({value})**

- No Attachments Scanned Yet _(readout)_
- Equip Live Attachment (generated row; see source) `src/menu/weapons.rs:390`

### G05 — Combat Mods

Builder: `src/menu/weapons.rs:259`. Opens from G01 Weapons.

**Special Ammo & Utility Guns**

- Explosive Ammo _(toggle)_
- Fire Ammo _(toggle)_
- Teleport Gun _(toggle)_
- Delete Gun _(toggle)_
- Rapid Fire Speed _(adjustment)_
- Fast Reloads _(toggle)_
- Rapid-Fire Trigger _(toggle)_
- Rapid-Fire Rate _(adjustment)_

**Aim, Rules & Gore**

- Soft-Lock Aimbot _(toggle)_
- Tranquilizer Rounds _(toggle)_
- Hurt Protected NPCs _(toggle)_
- Prevent Shop & Safehouse Lockdown _(toggle)_
- All-Weapons Drive-By _(toggle)_
- Hide Long Arms on Back _(toggle)_
- Multi-Dismemberment _(toggle)_
- Dismemberment Mode _(adjustment)_
- Custom Reticle _(adjustment)_

**Inventory Cleanup**

- Remove Current Weapon
- Remove All Weapons (Incl. Purchased)
- Remove All Weapons (Incl. Locker)

### G06 — NPC Weapons

Builder: `src/menu/weapons.rs:518`. Opens from P08 Peds & Bodyguards, G01 Weapons.

**World NPC Weapon Assignment**

- Selected NPC Weapon _(adjustment)_
- Target Search Radius _(adjustment)_
- Assign Selected Weapon -&gt; Nearest NPC
- Arm Nearby NPCs (Selected Weapon)
- Disarm Nearest NPC
- Disarm Nearby NPCs

**Safety & Telemetry**

- NPCs Armed / Disarmed _(readout)_
- Rescan Live Weapons Catalog

### G07 — Saved Loadouts

Builder: `src/menu/weapons.rs:463`. Opens from G03 Ammo & Loadout.

**Named Weapon Loadouts (JSON)**

- Save Current Weapon Loadout...
- Refresh Saved Loadouts
- Delete Mode (Select To Remove) _(toggle)_

**Saved Weapon Loadouts ({value})**

- No Saved Weapon Loadouts Yet _(readout)_
- Delete: {name}
- Equip a selected saved JSON loadout — **QoL candidate**

## Teleport

### T01 — Teleport

Builder: `src/menu/teleport.rs:9`.

**Waypoints & Warp**

- Teleport To Waypoint [F6] — **Confirmed on Nightly on foot; no F6 shortcut or occupied-vehicle support.**
- Auto-Teleport To Waypoint _(toggle)_
- Waypoint Manager [Shift+F6] → T02 Waypoint Manager
- Nearest Map POI — **QoL candidate**
- Forward (+5m)
- Into Nearest Car

**Locations & Saved Spots**

- World Landmarks ({poi_count}) → T03 World Landmarks
- Saved Spots ({value}) → T04 Saved Spots & Atlas
- Custom Coordinates → T05 Custom Coords
- Legacy Favourites → T06 Legacy Favourites

**HUD**

- Display Coords _(toggle)_

### T02 — Waypoint Manager

Builder: `src/menu/teleport.rs:53`. Opens from T01 Teleport.

- Active Waypoint _(readout)_
- Teleport To Waypoint [F6] — **Confirmed on Nightly on foot; no F6 shortcut or occupied-vehicle support.**
- Auto-Teleport To Waypoint _(toggle)_
- F6 / Shift+F6 Hotkeys _(toggle)_ — **QoL candidate**
- Waypoint Teleport Hotkey _(adjustment)_ — **QoL candidate**
- Auto-Pilot: Drive To Waypoint

**Drop / Plot Waypoint**

- Drop Waypoint By X, Y...
- Drop Waypoint Ahead (+120m)
- Drop Waypoint Ahead (+500m)
- Drop Waypoint At Landmark ({value}) → T07 Landmarks
- Drop Waypoint At Favourite → T08 Favourites

**Manage Pin**

- Save Active Waypoint To Favourites...
- Clear Active Waypoint

### T03 — World Landmarks

Builder: `src/menu/teleport.rs:177`. Opens from T01 Teleport.

**Catalog groups and results**

- Teleport to a listed atlas location

**World POI Folders**

- Open a World POI folder
- All Landmarks
- Teleport to a built-in landmark

### T04 — Saved Spots & Atlas

Builder: `src/menu/teleport.rs:281`. Opens from P14 Nightlife & Party, T01 Teleport.

- Save Current Spot... (teleports.json)
- Delete Bookmark Mode _(toggle)_

**Custom Bookmarks ({value})**

- No Custom Bookmarks Yet _(readout)_
- Teleport to a named bookmark, or delete it when Delete Bookmark Mode is on. **Partial:** the port saves and travels to spots in Favourites.ini, not teleports.json.

**World Atlas ({value} / {value})**

- Atlas Category _(adjustment)_
- World Atlas _(readout)_
- No Matching Locations _(readout)_
- Select a listed location

### T05 — Custom Coords

Builder: `src/menu/teleport.rs:257`. Opens from T01 Teleport.

- Grab Live Player XYZ — **QoL candidate**
- Input X, Y, Z...
-   X _(adjustment)_
-   Y _(adjustment)_
-   Z _(adjustment)_
- Teleport to Coords — **QoL candidate**
- Save To Favourites...

### T06 — Legacy Favourites

Builder: `src/menu/teleport.rs:267`. Opens from T01 Teleport.

- Save Named Spot...
- Quick Save Current XYZ — **Ported with automatic names into Favourites.ini.**

**Saved Locations**

- Teleport to a listed Favourites.ini entry — **Legacy Favourites.ini import and travel are in the port.**

### T07 — Landmarks

Builder: `src/menu/teleport.rs:146`. Opens from T02 Waypoint Manager.

- Set Waypoint Preset (generated row; see source) `src/menu/teleport.rs:148`

### T08 — Favourites

Builder: `src/menu/teleport.rs:157`. Opens from T02 Waypoint Manager.

- No Saved Favourites _(readout)_
- Set Waypoint Favourite (generated row; see source) `src/menu/teleport.rs:167`

## World

### W01 — World

Builder: `src/menu/world.rs:9`.

- Time → W02 Time
- Weather → W03 Weather
- Traffic & Peds → W04 Traffic & Peds
- Peds & Bodyguards → P08 Peds & Bodyguards
- Cleanup → W05 Cleanup
- Water Level → W06 Water Level
- Missions → W07 Missions

**World Actions**

- Reveal Full Map _(toggle)_
- Reset Map Fog
- Unlock Nearby Doors
- Auto-Unlock Doors _(toggle)_
- Freeze World _(toggle)_

### W02 — Time

Builder: `src/menu/world.rs:350`. Opens from W01 World.

**World Clock**

- Hour _(adjustment)_ — **QoL candidate**
- Minute _(adjustment)_ — **QoL candidate**
- Pause Clock _(toggle)_ — **Ported; needs a Nightly test.**
- Sync With System _(toggle)_
- Day Cycle Speed _(adjustment)_

**Quick Time Presets**

- Morning (07:00) — **Ported: Dawn, Noon, Dusk, Midnight.**
- Noon (12:00) — **Ported: Dawn, Noon, Dusk, Midnight.**
- Sunset (19:00) — **Ported: Dawn, Noon, Dusk, Midnight.**
- Midnight (00:00) — **Ported: Dawn, Noon, Dusk, Midnight.**

**Time Scale (Slow-Mo / Fast-Mo)**

- World Time Scale _(adjustment)_ — **Partial: time scale is available through .ms macros, not a World menu control.**
- 0.25x Bullet Time — **Partial: time scale is available through .ms macros, not a World menu control.**
- 0.50x Cinematic Slow-Mo — **Partial: time scale is available through .ms macros, not a World menu control.**
- 1.00x Normal Speed (Reset) — **Partial: time scale is available through .ms macros, not a World menu control.**
- 1.50x Fast-Mo — **Partial: time scale is available through .ms macros, not a World menu control.**
- 2.00x Turbo Speed — **Partial: time scale is available through .ms macros, not a World menu control.**
- Disable Cinematic Slow-Mo Cams _(toggle)_

**Game Speed**

- Game Speed _(adjustment)_
- Bullet Time On Aim _(toggle)_
- Bullet Time Scale _(adjustment)_
- Reset Game Speed — **QoL candidate**

**Clock HUD**

- Display Clock _(toggle)_
- 24-Hour Format _(toggle)_

### W03 — Weather

Builder: `src/menu/world.rs:178`. Opens from W01 World.

**Ground Snow & Physics**

- Enable Ground Snow & Physics
- Clear Ground Snow
- Ground Snow Coverage _(adjustment)_

**Weather Controls**

- Weather _(adjustment)_ — **Partial: 33 SDK presets instead of a live engine ID slider.**
- Lock Weather _(toggle)_ — **Ported as hold selected weather / return weather to game.**
- Cycle Weather
- Auto Weather Cycle _(toggle)_
- Auto Weather Interval _(adjustment)_
- Weather / Wind Intensity _(adjustment)_
- Custom Wind Speed _(adjustment)_
- Wind Direction _(adjustment)_
- Full Random Weather & Wind

**Sky & Atmosphere Color**

- Custom Sky Color (Reversible) _(toggle)_
- Sky Color Preset _(adjustment)_
- Sky Red (R) _(adjustment)_
- Sky Green (G) _(adjustment)_
- Sky Blue (B) _(adjustment)_
- Randomize Sky Color
- Rescan Weathers ({value})

**Weather Presets**

- Apply a selected live-catalog weather _(adjustment)_ — **Partial: 33 SDK presets; no runtime catalog scan.**

**Mood Presets**

- Apply a lighting preset _(adjustment)_

**Ambient GI & SSAO**

- Ambient Brightness _(adjustment)_
- Ambient Sky Tint → W08 Sky Tint RGB
- SSAO Strength _(adjustment)_
- SSAO Radius _(adjustment)_
- Hemisphere Bounce _(toggle)_
- EMP / Blackout _(toggle)_
- Reset Lighting

### W04 — Traffic & Peds

Builder: `src/menu/world.rs:93`. Opens from W01 World.

**Crowds & NPCs**

- Ghost Town (No NPCs) _(toggle)_
- Ped Density _(adjustment)_ — **QoL candidate**
- Low Ped Density (0.15x) _(toggle)_
- NPC Health _(adjustment)_
- Strip Nearby NPCs
- Auto-Strip NPCs _(toggle)_
- Strip NPCs Gender Filter _(adjustment)_

**Street Traffic**

- Empty Roads (No Traffic) _(toggle)_
- Traffic Density _(adjustment)_ — **QoL candidate**
- Low Traffic (0.15x) _(toggle)_

**Draw Distance / LOD**

- World LOD Scale _(adjustment)_
- LOD: 0.25x Performance
- LOD: 0.50x Low
- LOD: 1.00x Default
- LOD: 1.75x High
- LOD: 2.50x Ultra
- EMP Blackout _(toggle)_

### W05 — Cleanup

Builder: `src/menu/world.rs:150`. Opens from W01 World.

**Clear Area**

- Clear Entire Area (All)
- Clear Nearby Vehicles (80m)
- Clear Nearby Peds (80m)
- Clear Nearby Props (50m)

**Freeze / Unfreeze Nearby**

- Freeze Nearby Vehicles (60m)
- Unfreeze Nearby Vehicles (60m)
- Freeze Nearby Peds (60m)
- Unfreeze Nearby Peds (60m)

**World Reset & Recovery**

- Fix / Re-Enable World Prompts — **QoL candidate**
- Enter Nearest RV Interior
- Pause All Cheats _(toggle)_ — **QoL candidate**
- Reset Everything to Default (Vanilla)

### W06 — Water Level

Builder: `src/menu/world.rs:396`. Opens from W01 World.

**Global Sea Level**

- Sea Level Offset (m) _(adjustment)_
- Ocean Wave / Sea State _(adjustment)_
- Reset Normal Water & Sea Level

**Flood & Drain Presets**

- Normal Sea Level (0 m)
- Ankle Flood (+3 m)
- Street Flood (+8 m)
- Rooftop Flood (+25 m)
- Atlantis Deep Flood (+60 m)
- Drain Ocean (-50 m)

### W07 — Missions

Builder: `src/menu/world.rs:467`. Opens from W01 World.

**Active Mission Controls (Live Pause Channel)**

- Skip Current Mission Stage / Checkpoint
- Restart Current Mission Stage
- Restart Current Mission
- Quit Active Mission (Clean Exit)

**Live Mission Control (Async)**

- Mission Status _(readout)_
- Launch Next Shuffled Mission (Bag: {bag_rem}/{pool_len})
- Abort / Exit Active Mission Replay
- Refresh Mission Status
- Dump Script Store Diagnostics

**Filter & Search**

- Chapter Filter _(adjustment)_
- Search / edit current search
- Clear Mission Search

**Missions ({value} / {value})**

- No Missions Loaded _(readout)_
- No Matching Missions _(readout)_
- Launch a selected story mission or free-roam tutorial

### W08 — Sky Tint RGB

Builder: `src/menu/world.rs:332`. Opens from W03 Weather.

- Red _(adjustment)_
- Green _(adjustment)_
- Blue _(adjustment)_

**Presets**

- Apply Ambient Tint Preset (generated row; see source) _(adjustment)_ `src/menu/world.rs:340`

## Related source-only pages

These have builders but were not linked by an ordinary submenu row from the five roots in this checkout. They are not counted above. Some can be exposed through search, keybinds, or another mode.

- Superpowers — `src/menu/player.rs:187`
- Fun Guns — `src/menu/weapons.rs:328`
- Gravity Gun — `src/menu/weapons.rs:581`
- Vehicle Launch Gun — `src/menu/weapons.rs:627`
- World Chaos — `src/menu/world.rs:126`
- Zombie Mode — `src/menu/world.rs:436`
- Rainbomizer — `src/menu/world.rs:653`
- Chaos Randomizer — `src/menu/world.rs:816`
