use pengvin_kit::pengvin_mod::hooks::{Memory, Natives};
use pengvin_kit::prelude::{Host, Player, Vec3};

// Title 1.0.2.1. Pool layout and result filtering from Topper Trainer's vehicle_spawn.cpp;
// the GUID constructor fingerprint is documented by ViceHook (patterns.cpp, entity_handle).
const POOL_RVA: usize = 0x0ABB_E8C8;
const HANDLE_RVA: usize = 0x002A_6520;
const MASK: u32 = 0x1FFFF;
const EXISTS: u64 = 0xD1F0_E988_2BD4_2914;
const COORDS: u64 = 0x6C66_0BB2_5792_A0F9;
const SEAT_COUNT: u64 = 0x00C5_E83C_65A8_78C9;
const DRIVER: u64 = 0x8F49_AC99_44BF_22DD;
const SEAT: u64 = 0x61E3_F9C2_08A4_F29D;
const HANDLE_CODE: [u8; 35] = [
    0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x38, 0xC5, 0xF8, 0x57, 0xC0, 0x48, 0x89, 0xD6,
    0x48, 0x89, 0xCF, 0xC5, 0xF8, 0x29, 0x44, 0x24, 0x20, 0x41, 0x83, 0xF8, 0x02, 0x74, 0x20, 0x41,
    0x83, 0xF8, 0x01,
];

#[derive(Clone, Copy, PartialEq, Eq)]
struct Pool {
    storage: usize,
    slots: usize,
    capacity: usize,
}

#[repr(align(16))]
struct VehicleRef([u64; 2]);

#[derive(Clone, Copy)]
pub struct TrackedSpawn {
    pool: Pool,
    slot_addr: usize,
    slot: u32,
    guid: [u64; 2],
    model: u64,
}

impl TrackedSpawn {
    pub fn cells(self) -> [u64; 2] {
        self.guid
    }

    fn same_slot(self, host: Host) -> bool {
        pool(host) == Some(self.pool)
            && bytes(host.memory(), self.slot_addr).map(u32::from_le_bytes) == Some(self.slot)
    }

    pub fn seat(self, host: Host, player: Player) -> Result<(), &'static str> {
        if !player.is_on_foot() || player.is_swimming() {
            return Err("Spawned; player no longer available for seating");
        }
        let natives = host.natives();
        if !self.same_slot(host)
            || !model_has_seats(natives, self.model)
            || !driver_empty(natives, self.guid)
        {
            return Err("Spawned; driver seat not available");
        }
        let [a, b] = player.cells();
        let [c, d] = self.guid;
        // SAFETY: the stock route::seat uses the two live handles and signed seat index.
        if !unsafe { natives.call_void(SEAT, &[a, b, c, d, u64::from(u32::MAX)]) } {
            return Err("Spawned; the game refused the seat request");
        }
        Ok(())
    }
}

fn exists(natives: Natives, guid: [u64; 2]) -> Option<bool> {
    // SAFETY: DOES_ENTITY_EXIST takes the two reference cells.
    unsafe { natives.call::<1>(EXISTS, &guid) }.map(|[yes]| yes as u8 != 0)
}

fn model_has_seats(natives: Natives, model: u64) -> bool {
    // SAFETY: GET_VEHICLE_MODEL_NUMBER_OF_SEATS takes the full model key and returns an i32.
    unsafe { natives.call::<1>(SEAT_COUNT, &[model]) }.is_some_and(|[count]| count as i32 > 0)
}

fn driver_empty(natives: Natives, [a, b]: [u64; 2]) -> bool {
    // SAFETY: GET_PED_IN_VEHICLE_SEAT takes the vehicle cells and driver seat index.
    matches!(
        unsafe { natives.call::<2>(DRIVER, &[a, b, u64::from(u32::MAX)]) },
        Some([0, 0])
    )
}

pub struct Snapshot {
    pool: Pool,
    before: Vec<u8>,
    handle_fn: usize,
    player: [u64; 2],
    model: u64,
    target: Vec3,
}

fn bytes<const N: usize>(memory: Memory, address: usize) -> Option<[u8; N]> {
    let mut buffer = [0; N];
    memory.read(address, &mut buffer).then_some(buffer)
}

fn pointer(memory: Memory, address: usize) -> Option<usize> {
    let value = usize::from_le_bytes(bytes(memory, address)?);
    (value >= 0x10000).then_some(value)
}

fn pool(host: Host) -> Option<Pool> {
    if host.title_timestamp() != 1_794_606_036 || host.title_image_size() as usize <= POOL_RVA + 8 {
        return None;
    }
    let memory = host.memory();
    let address = pointer(memory, host.title_base().checked_add(POOL_RVA)?)?;
    let data = bytes::<0x38>(memory, address)?;
    let q = |offset| usize::from_le_bytes(data[offset..offset + 8].try_into().unwrap());
    let d = |offset| u32::from_le_bytes(data[offset..offset + 4].try_into().unwrap());
    let (storage, slots, capacity) = (q(0), q(0x28), d(0xC) as usize);
    (storage >= 0x10000
        && slots >= 0x10000
        && (1..=16384).contains(&capacity)
        && d(8) == 0x100
        && d(0x30) == MASK)
        .then_some(Pool {
            storage,
            slots,
            capacity,
        })
}

fn changed_slots(before: &[u8], after: &[u8]) -> impl Iterator<Item = (usize, u32)> {
    before
        .chunks_exact(4)
        .zip(after.chunks_exact(4))
        .enumerate()
        .filter_map(|(i, (old, new))| {
            let slot = u32::from_le_bytes(new.try_into().unwrap());
            (old != new && slot & MASK == MASK).then_some((i, slot))
        })
}

impl Snapshot {
    pub fn take(host: Host, player: Player, model: u64, target: Vec3) -> Option<Self> {
        let pool = pool(host)?;
        let memory = host.memory();
        let handle_fn = host.title_base().checked_add(HANDLE_RVA)?;
        if bytes(memory, handle_fn)? != HANDLE_CODE {
            return None;
        }
        let mut before = vec![0; pool.capacity * 4];
        memory.read(pool.slots, &mut before).then_some(Self {
            pool,
            before,
            handle_fn,
            player: player.cells(),
            model,
            target,
        })
    }

    pub fn identify(self, host: Host, player: Player) -> Result<TrackedSpawn, &'static str> {
        if player.cells() != self.player {
            return Err("Spawned; player changed before the car was identified");
        }
        let pool = pool(host)
            .filter(|pool| *pool == self.pool)
            .ok_or("Spawned; vehicle pool changed")?;
        let memory = host.memory();
        let natives = host.natives();
        let mut after = vec![0; self.before.len()];
        if !memory.read(pool.slots, &mut after) {
            return Err("Spawned; could not read vehicle slots");
        }
        let mut found = None;
        for (index, slot) in changed_slots(&self.before, &after) {
            let Some(entity) = pool.storage.checked_add(index * 0x100) else {
                continue;
            };
            let Some(kind) = entity
                .checked_add(0x30)
                .and_then(|addr| bytes::<1>(memory, addr))
            else {
                continue;
            };
            if kind[0] != 2 {
                continue;
            }
            let Some(archetype) = entity
                .checked_add(0x20)
                .and_then(|addr| pointer(memory, addr))
            else {
                continue;
            };
            if archetype
                .checked_add(0x60)
                .and_then(|addr| bytes(memory, addr))
                .map(u64::from_le_bytes)
                != Some(self.model)
            {
                continue;
            }
            let Some(slot_addr) = pool.slots.checked_add(index * 4) else {
                continue;
            };
            let stable = || bytes(memory, slot_addr).map(u32::from_le_bytes) == Some(slot);
            if !stable() {
                continue;
            }
            let mut guid = VehicleRef([0; 2]);
            // SAFETY: the checked 1.0.2.1 constructor takes a live pool entity and an aligned
            // two-cell output. The slot generation was rechecked, and the host guards the call.
            if unsafe {
                memory.call_win64(
                    self.handle_fn,
                    &[entity as u64, guid.0.as_mut_ptr() as u64, 2],
                )
            }
            .is_err()
                || guid.0[0] == 0
            {
                continue;
            }
            // SAFETY: verified script natives, using the newly resolved vehicle's two cells.
            let Some([xy, z]) = (unsafe { natives.call::<2>(COORDS, &[guid.0[0], guid.0[1], 1]) })
            else {
                continue;
            };
            let pos = Vec3::new(
                f32::from_bits(xy as u32),
                f32::from_bits((xy >> 32) as u32),
                f32::from_bits(z as u32),
            );
            let distance = pos.distance(self.target);
            if !distance.is_finite()
                || distance > 6.0
                || exists(natives, guid.0) != Some(true)
                || !stable()
            {
                continue;
            }
            unique_candidate(
                &mut found,
                TrackedSpawn {
                    pool,
                    slot_addr,
                    slot,
                    guid: guid.0,
                    model: self.model,
                },
            )?;
        }
        found.ok_or("Spawned; could not identify the new vehicle")
    }
}

fn unique_candidate<T>(found: &mut Option<T>, candidate: T) -> Result<(), &'static str> {
    if found.is_some() {
        return Err("Spawned; multiple matching vehicles, skipped seating");
    }
    *found = Some(candidate);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seatless_models_fail_the_native_seat_check() {
        let title = pengvin_test::Title::start_with(|_| Ok(()));
        let model = 0x8121_59B6_3354_BDF5;
        title.answer("0x00C5E83C65A878C9", move |args| {
            assert_eq!(args, [model]);
            [0]
        });
        assert!(!title.run(|| model_has_seats(title.host().natives(), model)));
    }

    #[test]
    fn ignores_existing_and_freed_slots() {
        let old = [MASK, MASK | (1 << 20), MASK, 1]
            .map(u32::to_le_bytes)
            .concat();
        let new = [MASK, MASK | (2 << 20), 1, MASK]
            .map(u32::to_le_bytes)
            .concat();
        assert_eq!(
            changed_slots(&old, &new).collect::<Vec<_>>(),
            [(1, MASK | (2 << 20)), (3, MASK)]
        );
    }

    #[test]
    fn does_not_choose_one_of_two_matching_new_vehicles() {
        let mut found = None;
        assert_eq!(unique_candidate(&mut found, [20, 21]), Ok(()));
        assert_eq!(
            unique_candidate(&mut found, [30, 31]),
            Err("Spawned; multiple matching vehicles, skipped seating")
        );
    }
}
