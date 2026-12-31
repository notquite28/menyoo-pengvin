# PengVIn port progress

This page tracks the active port. The [archived Nightly notes](../docs/archive/progress.md) record earlier builds and are not a current feature list. See the [usage guide](USAGE.md) for controls, workflows, and troubleshooting.

## Current target

The source manifests identify this build as `4.3.2-pengvin.45`. The port targets GTA VI title build `1.0.2.1` on Linux x86-64 with PengVIn mod ABI `1.9`. The changes below are in the source tree. They have not been verified in a new Nightly package or in-game run.

## Recent source changes

- Spawn seating checks that the tracked vehicle still exists. Pending ground teleports cancel if the player enters, leaves, or switches vehicles. An abandoned temporary file no longer blocks favourites saves.
- Periodic hunger and core refills no longer zero metabolism field `0x374`. The one-shot reset is unchanged. Its effect on body height still needs an in-game check.
- Cash receipts report the observed balance change. A partial deposit waits only for the accepted amount, and a completed transaction cannot settle twice. Cash page balance reads run about four times a second between explicit refreshes.
- Invalid profile tiers and relationship points are rejected, as are non-finite move rates and time scales. A macro with `repeat 0` does not run.
- Weapon catalog metadata is reused between actions. Locker searches have an overall limit, and loadout replacement stops before removing weapons if the required scan is incomplete. A poisoned pending-weapon lock discards the interrupted job rather than disabling future actions.
- Linux CI now builds and tests PengVIn with its lockfile. The Windows and server workspace also uses a lockfile in CI and release builds. A parity test covers transmit interval boundaries shared by the trainer-only stub and the multiplayer protocol.

## Verification

The latest code pass built the Linux mod, passed 89 targeted PengVIn tests, and passed Clippy for all PengVIn targets with warnings denied. The protocol pacing and stub parity tests passed. Locked Windows proxy dependency resolution passed, but the Windows binaries were not built in that pass.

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
