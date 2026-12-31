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
pub(crate) const HANDLE_CODE: [u8; 35] = [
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
            || exists(natives, self.guid) != Some(true)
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

fn entity_model(memory: Memory, entity: usize) -> Option<u64> {
    let archetype = pointer(memory, entity.checked_add(0x20)?)?;
    bytes(memory, archetype.checked_add(0x60)?).map(u64::from_le_bytes)
}

fn driver_empty(natives: Natives, [a, b]: [u64; 2]) -> bool {
    // SAFETY: GET_PED_IN_VEHICLE_SEAT takes the vehicle cells and driver seat index.
    matches!(
        unsafe { natives.call::<2>(DRIVER, &[a, b, u64::from(u32::MAX)]) },
        Some([0, 0])
    )
}

#[derive(Clone, Copy)]
pub(crate) struct NearbyVehicle {
    pub cells: [u64; 2],
    pub entity: usize,
    pub position: Vec3,
    slot: LiveSlot,
}

impl NearbyVehicle {
    pub(crate) fn has_seats(self, host: Host) -> bool {
        self.slot.is_current(host.memory())
            && entity_model(host.memory(), self.entity)
                .is_some_and(|model| model_has_seats(host.natives(), model))
            && self.slot.is_current(host.memory())
    }

    pub(crate) fn is_current(self, host: Host) -> bool {
        exists(host.natives(), self.cells) == Some(true) && self.slot.is_current(host.memory())
    }
}

#[derive(Clone, Copy)]
struct LiveSlot {
    address: usize,
    flag: u32,
    entity: usize,
}

impl LiveSlot {
    fn is_current(self, memory: Memory) -> bool {
        bytes(memory, self.address).map(u32::from_le_bytes) == Some(self.flag)
    }

    fn cells(self, memory: Memory, handle_fn: usize) -> Option<[u64; 2]> {
        if bytes::<1>(memory, self.entity.checked_add(0x30)?)? != [2] || !self.is_current(memory) {
            return None;
        }
        let mut guid = VehicleRef([0; 2]);
        // SAFETY: the checked title pool entity and aligned output cells.
        unsafe {
            memory.call_win64(
                handle_fn,
                &[self.entity as u64, guid.0.as_mut_ptr() as u64, 2],
            )
        }
        .ok()?;
        (guid.0[0] != 0 && self.is_current(memory)).then_some(guid.0)
    }
}

fn occupied_slots(memory: Memory, pool: Pool) -> impl Iterator<Item = LiveSlot> {
    let mut flags = vec![0; pool.capacity * 4];
    let bulk_read = memory.read(pool.slots, &mut flags);
    (0..pool.capacity).filter_map(move |index| {
        let offset = index * 4;
        let address = pool.slots.checked_add(offset)?;
        let flag = if bulk_read {
            u32::from_le_bytes(flags[offset..offset + 4].try_into().unwrap())
        } else {
            u32::from_le_bytes(bytes(memory, address)?)
        };
        if flag & MASK != MASK {
            return None;
        }
        Some(LiveSlot {
            address,
            flag,
            entity: pool.storage.checked_add(index * 0x100)?,
        })
    })
}

/// Returns live vehicles in the title's vehicle pool within `max_distance` of `center`.
pub(crate) fn nearby_vehicles(
    host: Host,
    center: Vec3,
    max_distance: f32,
    exclude: &[[u64; 2]],
) -> Vec<NearbyVehicle> {
    if !center.x.is_finite()
        || !center.y.is_finite()
        || !center.z.is_finite()
        || !max_distance.is_finite()
        || max_distance <= 0.0
    {
        return Vec::new();
    }
    let Some(pool) = pool(host) else {
        return Vec::new();
    };
    let memory = host.memory();
    let natives = host.natives();
    let Some(handle_fn) = host.title_base().checked_add(HANDLE_RVA) else {
        return Vec::new();
    };
    if bytes(memory, handle_fn).as_ref() != Some(&HANDLE_CODE) {
        return Vec::new();
    }
    let mut found = Vec::new();
    for slot in occupied_slots(memory, pool) {
        let Some(cells) = slot.cells(memory, handle_fn) else {
            continue;
        };
        if exclude.contains(&cells) || exists(natives, cells) != Some(true) {
            continue;
        }
        // SAFETY: the newly resolved live vehicle cells plus the coords flag.
        let Some([xy, z]) = (unsafe { natives.call::<2>(COORDS, &[cells[0], cells[1], 1]) }) else {
            continue;
        };
        let position = Vec3::new(
            f32::from_bits(xy as u32),
            f32::from_bits((xy >> 32) as u32),
            f32::from_bits(z as u32),
        );
        let distance = position.distance(center);
        if distance.is_finite() && distance <= max_distance {
            found.push((
                distance,
                NearbyVehicle {
                    cells,
                    entity: slot.entity,
                    position,
                    slot,
                },
            ));
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, vehicle)| vehicle).collect()
}

pub(crate) fn vehicle_entity_for_cells(host: Host, cells: [u64; 2]) -> Option<usize> {
    let pool = pool(host)?;
    let memory = host.memory();
    let handle_fn = host.title_base().checked_add(HANDLE_RVA)?;
    if bytes(memory, handle_fn).as_ref() != Some(&HANDLE_CODE) {
        return None;
    }
    occupied_slots(memory, pool)
        .find(|slot| slot.cells(memory, handle_fn) == Some(cells))
        .map(|slot| slot.entity)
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
            if entity_model(memory, entity) != Some(self.model) {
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
    use pengvin_kit::prelude::Kit;

    #[test]
    fn tracked_spawn_requires_a_live_guid_even_when_the_slot_matches() {
        const BASE: usize = 0x0001_4000_0000;
        const HEADER: usize = 0x2000_0000;
        const POOL: Pool = Pool {
            storage: 0x3000_0000,
            slots: 0x4000_0000,
            capacity: 1,
        };

        unsafe extern "C" fn read(address: usize, out: *mut u8, len: usize) -> bool {
            // SAFETY: the test host supplies a writable buffer of `len` bytes.
            let out = unsafe { std::slice::from_raw_parts_mut(out, len) };
            match (address, len) {
                (a, 8) if a == BASE + POOL_RVA => out.copy_from_slice(&HEADER.to_le_bytes()),
                (HEADER, 0x38) => {
                    out.fill(0);
                    out[..8].copy_from_slice(&POOL.storage.to_le_bytes());
                    out[8..12].copy_from_slice(&0x100u32.to_le_bytes());
                    out[12..16].copy_from_slice(&1u32.to_le_bytes());
                    out[0x28..0x30].copy_from_slice(&POOL.slots.to_le_bytes());
                    out[0x30..0x34].copy_from_slice(&MASK.to_le_bytes());
                }
                (a, 4) if a == POOL.slots => out.copy_from_slice(&MASK.to_le_bytes()),
                _ => return false,
            }
            true
        }

        let title = pengvin_test::Title::builder()
            .host(|host| {
                host.title_timestamp = 1_794_606_036;
                host.title_base = BASE;
                host.title_image_size = (POOL_RVA + 9) as u32;
                host.memory.read = read;
            })
            .start_with(|_| Ok(()));
        title.answer("0x00C5E83C65A878C9", |_| [2]);
        title.answer("0x8F49AC9944BF22DD", |_| [0, 0]);
        title.answer("0x61E3F9C208A4F29D", |_| []);
        let spawn = TrackedSpawn {
            pool: POOL,
            slot_addr: POOL.slots,
            slot: MASK,
            guid: [12, 34],
            model: 56,
        };
        let host = title.host();
        let seat = || title.run(|| spawn.seat(host, host.game().player().unwrap()));

        title.answer("0xD1F0E9882BD42914", |_| [0]);
        assert_eq!(seat(), Err("Spawned; driver seat not available"));
        assert!(title.calls("0x61E3F9C208A4F29D").is_empty());

        title.answer("0xD1F0E9882BD42914", |args| {
            assert_eq!(args, [12, 34]);
            [1]
        });
        assert_eq!(seat(), Ok(()));
        let [a, b] = pengvin_test::PLAYER;
        assert_eq!(
            title.calls("0x61E3F9C208A4F29D"),
            [vec![a, b, 12, 34, u32::MAX.into()]]
        );
    }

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
