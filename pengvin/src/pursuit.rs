use pengvin_kit::pengvin_mod::hooks::Natives;
use pengvin_kit::prelude::Player;

// The stock script natives verified by the SDK's Player wrapper. The brief hold and
// one retry follow Kerosene's clear-wanted behavior without changing witness flags.
const GET_CAP: u64 = 0x1D48_67B5_2FB3_052E;
const SET_CAP: u64 = 0x11DC_91E6_D75B_42D3;
const HOLD: f64 = 1.0;
const WATCH: f64 = 1.5;

pub enum Progress {
    Pending,
    WipeHeat,
    Finished { traces_cleaned: bool },
    Reacquired,
    Cancelled,
}

#[derive(Clone, Copy)]
enum Phase {
    Holding { old_cap: Option<u32> },
    Watching { traces_cleaned: bool },
}

pub struct PursuitWipe {
    player: [u64; 2],
    phase: Phase,
    remaining: f64,
    retried: bool,
}

fn cap(natives: Natives) -> Option<u32> {
    // SAFETY: script-thread zero-argument getter returning an i32 wanted cap.
    unsafe { natives.call::<1>(GET_CAP, &[]) }
        .map(|[result]| result as u32)
        .filter(|&cap| cap <= 6)
}

fn set_cap(natives: Natives, cap: u32) -> bool {
    // SAFETY: script-thread call, one integer cell carrying a previously read cap or zero.
    unsafe { natives.call_void(SET_CAP, &[u64::from(cap)]) }
}

impl PursuitWipe {
    pub fn begin(natives: Natives, player: Player) -> Result<Self, &'static str> {
        let cap = cap(natives).ok_or("Could not read the current wanted cap")?;
        if cap != 0 && !set_cap(natives, 0) {
            return Err("The game refused to pause pursuit");
        }
        player.clear_wanted_level();
        Ok(Self {
            player: player.cells(),
            phase: Phase::Holding {
                old_cap: (cap != 0).then_some(cap),
            },
            remaining: HOLD,
            retried: false,
        })
    }

    fn restore(&self, natives: Natives) {
        if let Phase::Holding { old_cap: Some(old) } = self.phase {
            // Restore only if the temporary cap is still in place.
            if cap(natives).is_none_or(|cap| cap == 0) {
                let _ = set_cap(natives, old);
            }
        }
    }

    pub fn poll(&mut self, natives: Natives, player: Option<Player>, dt: f64) -> Progress {
        let Some(player) = player.filter(|player| player.cells() == self.player) else {
            self.restore(natives);
            return Progress::Cancelled;
        };
        self.remaining -= dt.max(0.0);
        match self.phase {
            Phase::Holding { .. } => {
                if player.wanted_level().is_some_and(|stars| stars > 0) {
                    player.clear_wanted_level();
                }
                if self.remaining > 0.0 {
                    return Progress::Pending;
                }
                // Let the caller wipe the residue before restoring the old cap.
                Progress::WipeHeat
            }
            Phase::Watching { traces_cleaned } => {
                if player.wanted_level().is_some_and(|stars| stars > 0) {
                    if self.retried || cap(natives) == Some(0) {
                        return Progress::Reacquired;
                    }
                    if let Ok(mut retry) = Self::begin(natives, player) {
                        retry.retried = true;
                        *self = retry;
                        return Progress::Pending;
                    }
                    return Progress::Reacquired;
                }
                if self.remaining > 0.0 {
                    Progress::Pending
                } else {
                    Progress::Finished { traces_cleaned }
                }
            }
        }
    }

    pub fn finish_hold(&mut self, natives: Natives, traces_cleaned: bool) {
        self.restore(natives);
        self.phase = Phase::Watching { traces_cleaned };
        self.remaining = WATCH;
    }
}
