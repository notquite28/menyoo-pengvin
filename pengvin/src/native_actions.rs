use pengvin_kit::pengvin_mod::hooks::Natives;
use pengvin_kit::prelude::{Player, Vehicle};

// GTA VI 1.0.2.1. The SDK's vise_game.hpp verifies the ammo calls.
const REFILL_AMMO: u64 = 0x543F_AA0B_F5D5_4848;
const GET_INFINITE_AMMO: u64 = 0xBA8D_5AFA_8221_D032;
const SET_INFINITE_AMMO: u64 = 0xB974_9640_0434_A90C;
const GET_INFINITE_CLIP: u64 = 0xA4B3_40BD_B025_5DE6;
const SET_INFINITE_CLIP: u64 = 0x4943_58BE_0455_E1F9;

pub fn refill(natives: Natives, player: Player) -> Result<&'static str, &'static str> {
    // SAFETY: script-thread caller, two cells for the live ped, and one BOOL result.
    match unsafe { natives.call::<1>(REFILL_AMMO, &player.cells()) } {
        Some([result]) if result as u8 != 0 => Ok("Ammo refilled"),
        Some(_) => Err("No ammo refilled for the current weapon"),
        None => Err("Ammo refill native unavailable"),
    }
}

pub fn toggle_ammo(
    natives: Natives,
    player: Player,
    clip: bool,
) -> Result<&'static str, &'static str> {
    let (get, set) = if clip {
        (GET_INFINITE_CLIP, SET_INFINITE_CLIP)
    } else {
        (GET_INFINITE_AMMO, SET_INFINITE_AMMO)
    };
    let [a, b] = player.cells();
    // SAFETY: script-thread caller, two cells for the live ped and a BOOL result.
    let [current] = unsafe { natives.call::<1>(get, &[a, b]) }.ok_or("Ammo state unavailable")?;
    let enabled = current as u8 == 0;
    // SAFETY: the same ped cells followed by the BOOL to write.
    if !unsafe { natives.call_void(set, &[a, b, u64::from(enabled)]) } {
        return Err("Ammo setting unavailable");
    }
    Ok(match (clip, enabled) {
        (true, true) => "No reload on",
        (true, false) => "No reload off",
        (false, true) => "Infinite ammo on",
        (false, false) => "Infinite ammo off",
    })
}

// https://kerosene.gg/research/vehicles/trackers/ documents the part slot and all five items.
const READ_PART: u64 = 0x5F92_5840_40AF_FA8B;
const REMOVE_PART: u64 = 0xBAF4_5734_DD93_7C4E;
const TRACKER_SLOT: u64 = 0x8C57_0222;
const TRACKERS: [u64; 5] = [
    0x8BC8_BE8D,
    0x3A40_2C7E,
    0xBCD8_A25F,
    0x6CFD_DD3E,
    0x2147_F71C,
];

fn tracker(natives: Natives, vehicle: Vehicle) -> Result<Option<u64>, &'static str> {
    let [a, b] = vehicle.cells();
    // SAFETY: script-thread caller, two cells for the live vehicle followed by the slot hash.
    let [item] = unsafe { natives.call::<1>(READ_PART, &[a, b, TRACKER_SLOT]) }
        .ok_or("Tracker slot unavailable")?;
    let item = item & u64::from(u32::MAX);
    match item {
        0 => Ok(None),
        item if item != (a & u64::from(u32::MAX)) && TRACKERS.contains(&item) => Ok(Some(item)),
        _ => Err("Could not read a known tracker from this vehicle"),
    }
}

pub struct TrackerCheck {
    vehicle: Vehicle,
    remaining: f64,
}

impl TrackerCheck {
    pub fn start(natives: Natives, vehicle: Vehicle) -> Result<Option<Self>, &'static str> {
        let Some(item) = tracker(natives, vehicle)? else {
            return Ok(None);
        };
        let [a, b] = vehicle.cells();
        // SAFETY: the slot read confirmed a fitted tracker on this exact live vehicle. The remove
        // native requires a mod component (proved by the fitted item), and takes three cells.
        let removed = unsafe { natives.call_void(REMOVE_PART, &[a, b, item]) };
        if !removed {
            return Err("Tracker removal native unavailable");
        }
        // SAFETY: the same live vehicle; the native also accepts a slot hash. The removal queues
        // an item update; it does not free the vehicle or its mod component.
        let _ = unsafe { natives.call_void(REMOVE_PART, &[a, b, TRACKER_SLOT]) };
        Ok(Some(Self {
            vehicle,
            remaining: 0.5,
        }))
    }

    pub fn result(&mut self, natives: Natives, dt: f64) -> Option<&'static str> {
        self.remaining -= dt;
        if self.remaining > 0.0 {
            return None;
        }
        if !self.vehicle.exists() {
            return Some("Vehicle despawned before tracker check");
        }
        Some(match tracker(natives, self.vehicle) {
            Ok(None) => "Tracker slot is now empty",
            Ok(Some(_)) => "The tracker is still fitted",
            Err(why) => why,
        })
    }
}
