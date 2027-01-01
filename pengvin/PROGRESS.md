# PengVIn port progress

This page tracks the active port. The [archived Nightly notes](../docs/archive/progress.md) record earlier builds and are not a current feature list. See the [usage guide](USAGE.md) for controls, workflows, and troubleshooting.

## Current target

Test release `4.3.2-pengvin.49` targets GTA VI title build `1.0.2.1` on Linux x86-64 with PengVIn mod ABI `1.9`.

## Recent source changes

- **Vehicle → Apex Parts** discovers compatible slots and parts on the occupied vehicle and can restore a slot to its pre-edit state.
- **All Buffs** keeps Health, Stamina, and Focus boosted until you turn it off, die, load a save, or switch characters. It doesn't consume inventory items or show a game popup.
- **Search...** on the main menu and `Ctrl+F` find menu options and jump to the original row without running it. Search includes fixed commands on list pages, preserves the previous selection on Back, and shows action feedback while results are open.
- Saved Vehicles applies supported preset settings even when automatic seating is off. Spawn seating checks that the tracked vehicle still exists.
- Pending ground teleports cancel if the player enters, leaves, or switches vehicles. An abandoned temporary file no longer blocks favourites saves.
- Periodic hunger and core refills no longer zero metabolism field `0x374`. The one-shot reset is unchanged. Its effect on body height still needs an in-game check.
- Cash receipts report the observed balance change. A partial deposit waits only for the accepted amount, and a completed transaction cannot settle twice. Cash page balance reads run about four times a second between explicit refreshes.
- Invalid profile tiers and relationship points are rejected, as are non-finite move rates and time scales. A macro with `repeat 0` does not run.
- Weapon catalog metadata is reused between actions. Locker searches have an overall limit, and loadout replacement stops before removing weapons if the required scan is incomplete. A poisoned pending-weapon lock discards the interrupted job rather than disabling future actions.
- Linux CI now builds and tests PengVIn with its lockfile. The Windows and server workspace also uses a lockfile in CI and release builds. A parity test covers transmit interval boundaries shared by the trainer-only stub and the multiplayer protocol.

## Verification

The Linux release uses the locked PengVIn manifest. The Windows and server workspace is separate and is not part of this release.

Earlier stock Nightly runs confirmed that the menu loads, road vehicles spawn, manual tracker removal works, and Never Wanted, Infinite Ammo, No Reload, ammo refill, and long-distance teleport work. Those results do not verify the new changes.

From the repository root, run the same locked test command as Linux CI:

```sh
cargo test --locked --manifest-path pengvin/Cargo.toml
```

## Nightly checks still needed

1. Equip a physique preset after enabling **Disable Hunger & Tiredness** or **Infinite Cores**. Check that it survives several refreshes, then check what happens when each toggle is enabled again.
2. Try a distant waypoint on foot and while driving. Change vehicles during one attempt and verify that the teleport cancels without moving the player or replacing the previous return position.
3. On a backed-up story save, verify a deposit that hits an account limit. Compare the receipt with the actual balance. Check that the locker can find and equip a stored longarm, then apply a loadout and verify that stored weapons stay in storage.

The port is for story mode. It does not include Windows Menyoo's co-op, Object Spooner, or free camera.
