use pengvin_kit::pengvin_mod::hooks::Memory;
use pengvin_kit::prelude::{Host, Vehicle};

use crate::spawn_seat;

// Menyoo DX12 v4.3.2, config/rvas.json for Scarlett 1.0.2.1.
const TIMESTAMP: u32 = 1_794_606_036;
const IMAGE_SIZE: u32 = 0x0B06_D000;
const GET_MOD_COMP: usize = 0x04E6_8150;
const GET_SLOTS: usize = 0x0381_6DB0;
const GET_PARTS: usize = 0x0381_7190;
const GET_CURRENT: usize = 0x0124_4DC0;
const HEAP_FREE: usize = 0x04D9_C130;
const ADD: usize = 0x04AB_E000;
const REMOVE: usize = 0x04AA_5360;
const TEXT: usize = 0x010F_BF80;
const ITEM_STORE: usize = 0x0AB8_3EB8;
const ITEM_BASE: usize = 0x0AB8_3EC0;
const READ_SLOT: u64 = 0x5F92_5840_40AF_FA8B;
const ITEM_SLOT: u64 = 0xAC7E_989C_A030_3B7A;
const ROLL_CAGE: u32 = 0x7570_5483;
const ADD_QUEUE: usize = 0x288;
const REMOVE_QUEUE: usize = 0x290;

// Individual parts, not composite kits or wheel assemblies. Replacing a composite
// requires tracking every slot it affects instead of just the selected slot.
const SLOTS: &[(u32, &str)] = &[
    (ROLL_CAGE, "Roll Cage"),
    (0xD418_625E, "Chassis"),
    (0xC183_FDE2, "Sub Frame"),
    (0xC087_40AD, "Exterior Rollbars"),
    (0x2169_93EA, "Interior"),
    (0xF977_AF0D, "Seats"),
    (0x8CB8_1681, "Spoiler"),
    (0xE7A4_B1F5, "Front Bumper"),
    (0x7057_084C, "Front Bullbar"),
    (0x8D48_FD33, "Rear Bumper"),
    (0x473D_DC0C, "Splitter"),
    (0xE646_752C, "Diffuser"),
    (0xA0E3_AB7F, "Skirts"),
    (0x8011_6E55, "Exhaust"),
    (0x659D_A09B, "Hood"),
    (0x8D0C_F489, "Hood Accessories"),
    (0x0796_D948, "Hood Catches"),
    (0xB55E_9119, "Trunk"),
    (0x1872_9F39, "Trunk Accessories"),
    (0x4D2E_23EA, "Trunk Catches"),
    (0xBC96_A7E5, "Roof"),
    (0xF7DF_3BD4, "Grille"),
    (0x87C4_912B, "Doors"),
    (0x6618_31AD, "Snorkel"),
    (0x1324_C9DA, "Engine"),
    (0xDA2A_A669, "Turbo / Forced Induction"),
    (0x03BC_4FB4, "Transmission"),
    (0x3A25_339A, "Brakes"),
    (0xE6DE_018F, "Suspension"),
    (0x805D_8F10, "Livery"),
];

// Model-owned part omitted from the regular shop list. Hash and name from
// Menyoo DX12's released names.json; model key is PengVIn's cometretro entry.
const FACTORY_PARTS: &[(u64, u32, &str)] = &[(
    0xD13C_8787_9EDB_AE35,
    0x851E_E07C,
    "High-Street Roll Cage #9 (Factory)",
)];

#[derive(Debug)]
pub(crate) struct Garage {
    pub vehicle: [u64; 2],
    pub slots: Vec<Slot>,
    kit: u32,
}

#[derive(Debug)]
pub(crate) struct Slot {
    pub hash: u32,
    pub label: String,
    pub parts: Vec<Part>,
}

#[derive(Debug)]
pub(crate) struct Part {
    pub hash: u32,
    pub label: String,
}

#[repr(C)]
#[derive(Default)]
struct EngineArray {
    capacity: u32,
    count: u32,
    data: usize,
}

#[repr(C, align(16))]
struct Handle([u64; 2]);

struct Target {
    host: Host,
    memory: Memory,
    base: usize,
    cells: [u64; 2],
    id: u32,
    component: usize,
    model: u64,
    kit: u32,
}

fn pointer(value: u64) -> Option<usize> {
    (0x1_0000..0x8000_0000_0000)
        .contains(&value)
        .then_some(value as usize)
}

fn read<const N: usize>(memory: Memory, address: usize) -> Option<[u8; N]> {
    let mut out = [0; N];
    memory.read(address, &mut out).then_some(out)
}

fn word(memory: Memory, address: usize) -> Option<u32> {
    read(memory, address).map(u32::from_le_bytes)
}

fn address(memory: Memory, at: usize) -> Option<usize> {
    pointer(u64::from_le_bytes(read(memory, at)?))
}

impl Target {
    fn open(host: Host, vehicle: Vehicle) -> Result<Self, &'static str> {
        let base = host.title_base();
        if host.title_timestamp() != TIMESTAMP
            || host.title_image_size() != IMAGE_SIZE
            || base == 0
            || base.checked_add(IMAGE_SIZE as usize).is_none()
            || !host.natives().on_script_thread()
        {
            return Err("Apex Parts requires GTA VI 1.0.2.1 in story mode");
        }
        let cells = vehicle.cells();
        let entity = spawn_seat::vehicle_entity_for_cells(host, cells)
            .ok_or("Could not locate the occupied vehicle")?;
        let memory = host.memory();
        let id = word(memory, entity + 0x9C)
            .filter(|&id| id != 0)
            .ok_or("Could not read the vehicle ID")?;
        // SAFETY: the live vehicle's ECS ID and the 1.0.2.1 accessor signature.
        let component = unsafe { memory.call_win64(base + GET_MOD_COMP, &[id.into()]) }
            .ok()
            .and_then(pointer)
            .ok_or("This vehicle does not support parts")?;
        let model = address(memory, entity + 0x20)
            .and_then(|info| read(memory, info + 0x60))
            .map(u64::from_le_bytes)
            .filter(|&model| model != 0)
            .ok_or("Could not read the vehicle model")?;
        let kit = word(memory, component + 0x2E0).ok_or("Could not read the vehicle mod kit")?;
        Ok(Self {
            host,
            memory,
            base,
            cells,
            id,
            component,
            model,
            kit,
        })
    }

    fn list(&self, slot: Option<u32>) -> Result<Vec<u32>, &'static str> {
        let mut list = EngineArray::default();
        let out = &raw mut list as u64;
        // SAFETY: zeroed engine array, live ECS ID, and title-owned allocator on the script tick.
        let result = unsafe {
            match slot {
                Some(slot) => self
                    .memory
                    .call_win64(self.base + GET_PARTS, &[self.id.into(), slot.into(), out]),
                None => self
                    .memory
                    .call_win64(self.base + GET_SLOTS, &[self.id.into(), out]),
            }
        };
        result.map_err(|_| "Couldn't scan the vehicle's parts")?;
        if list.data == 0 && list.count == 0 {
            return Ok(Vec::new());
        }
        if pointer(list.data as u64).is_none()
            || list.data % 4 != 0
            || !(1..=65_536).contains(&list.capacity)
        {
            return Err("The game returned an invalid part list");
        }
        let parts = if list.count <= list.capacity && list.count <= 4096 {
            let mut parts = vec![0u32; list.count as usize];
            // SAFETY: u32 accepts all bit patterns; the byte view covers precisely the vector.
            let bytes = unsafe {
                std::slice::from_raw_parts_mut(parts.as_mut_ptr().cast::<u8>(), parts.len() * 4)
            };
            self.memory.read(list.data, bytes).then_some(parts)
        } else {
            None
        };
        // SAFETY: the successful list call supplied this validated allocation on this script thread.
        unsafe {
            self.memory
                .call_win64(self.base + HEAP_FREE, &[list.data as u64])
        }
        .map_err(|_| "Couldn't release the game's part list")?;
        parts.ok_or("Couldn't read the game's part list")
    }

    fn text(&self, hash: u32) -> Option<String> {
        // SAFETY: the game text lookup takes a name hash and a BOOL.
        let ptr =
            pointer(unsafe { self.memory.call_win64(self.base + TEXT, &[hash.into(), 0]) }.ok()?)?;
        crate::title_memory::read_text(self.memory, ptr, &mut [0; 128])
            .filter(|&text| text != "NULL")
            .map(str::to_owned)
    }

    fn part_info(&self, item: u32) -> Option<usize> {
        let store = address(self.memory, self.base + ITEM_STORE)?;
        let pool = address(self.memory, self.base + ITEM_BASE)?;
        let offsets = address(self.memory, store + 0x18)?;
        let count = word(self.memory, store + 0x14)? as usize;
        if count == 0 || count > 250_000 {
            return None;
        }
        let mut entry = |index: usize| {
            let offset = word(self.memory, offsets + index * 4)? as usize;
            (offset != 0).then(|| pool + offset)
        };
        if read::<2>(self.memory, store + 0x20).is_some_and(|[a, b]| a == 1 && b != 1) {
            let (mut lo, mut hi) = (0, count);
            while lo < hi {
                let mid = lo + (hi - lo) / 2;
                let ptr = entry(mid)?;
                match word(self.memory, ptr + 0x20)?.cmp(&item) {
                    std::cmp::Ordering::Less => lo = mid + 1,
                    std::cmp::Ordering::Equal => return Some(ptr),
                    std::cmp::Ordering::Greater => hi = mid,
                }
            }
            None
        } else {
            (0..count)
                .filter_map(&mut entry)
                .find(|&ptr| word(self.memory, ptr + 0x20) == Some(item))
        }
    }

    fn unblock(&self, info: usize) -> Result<(), &'static str> {
        let error = "Couldn't unlock the selected part";
        if read(self.memory, info + 0x19) != Some([1]) {
            return Ok(());
        }
        let bit = u16::from_le_bytes(read(self.memory, info + 0x6C).ok_or(error)?);
        if bit > 0x41F {
            return Ok(());
        }
        let address_word = self.component + 0x3D0 + usize::from(bit / 32) * 4;
        let flags = word(self.memory, address_word).ok_or(error)?;
        let mask = 1u32 << (bit % 32);
        if flags & mask == 0 {
            return Ok(());
        }
        let count_at = self.component + 0x45C;
        let count = word(self.memory, count_at).ok_or(error)?;
        if count > 2048 {
            return Err(error);
        }
        let dirty_at = self.component + 0x4E9;
        let [dirty] = read(self.memory, dirty_at).ok_or(error)?;
        let (mut refs_write, mut count_write) = (None, None);
        let (mut entries, mut kept) = (Vec::new(), Vec::new());
        let new_count;
        let old_count = count.to_le_bytes();
        if count != 0 {
            let refs = address(self.memory, self.component + 0x460).ok_or(error)?;
            entries.resize(count as usize * 4, 0);
            if !self.memory.read(refs, &mut entries) {
                return Err(error);
            }
            let removed = u32::from(bit).to_le_bytes();
            if let Some(first) = entries.chunks_exact(4).position(|entry| entry == removed) {
                let tail = &entries[first * 4..];
                kept.extend(
                    tail[4..]
                        .chunks_exact(4)
                        .filter(|&entry| entry != removed)
                        .flatten()
                        .copied(),
                );
                if !kept.is_empty() {
                    refs_write = Some((refs + first * 4, &kept[..], &tail[..kept.len()]));
                }
                new_count = ((first + kept.len() / 4) as u32).to_le_bytes();
                count_write = Some((count_at, &new_count[..], &old_count[..]));
            }
        }
        let old_flags = flags.to_le_bytes();
        let new_flags = (flags & !mask).to_le_bytes();
        let old_dirty = [dirty];
        let new_dirty = [dirty | 0x10];
        let writes = [
            refs_write,
            count_write,
            Some((address_word, &new_flags, &old_flags)),
            Some((dirty_at, &new_dirty, &old_dirty)),
        ];
        for (index, &write) in writes.iter().enumerate() {
            let Some((at, new, _)) = write else {
                continue;
            };
            // SAFETY: bounded overflow list and documented unlock fields on the live component.
            if !unsafe { self.memory.write(at, new) } {
                let mut restored = true;
                for &(at, _, old) in writes[..index].iter().rev().flatten() {
                    // SAFETY: restore the original bytes at each completed write.
                    restored &= unsafe { self.memory.write(at, old) };
                }
                return Err(if restored {
                    error
                } else {
                    "Couldn't unlock the selected part or restore its unlock state"
                });
            }
        }
        Ok(())
    }

    fn queue(&self, offset: usize) -> Option<(usize, usize)> {
        let ptr = u64::from_le_bytes(read(self.memory, self.component + offset)?);
        if ptr == 0 {
            return Some((0, 0));
        }
        let ptr = pointer(ptr)?;
        let cap = word(self.memory, ptr + 8)?;
        let len = word(self.memory, ptr + 12)?;
        (len <= cap && cap <= 4096).then_some((ptr, len as usize))
    }

    fn queued(&self, offset: usize, hash: u32) -> Option<bool> {
        let (ptr, len) = self.queue(offset)?;
        let mut found = Some(false);
        for i in 0..len {
            match address(self.memory, ptr + 0x10 + i * 8)
                .and_then(|def| word(self.memory, def + 0x20))
            {
                Some(item) if item == hash => return Some(true),
                Some(_) => {}
                None => found = None,
            }
        }
        found
    }

    fn change(&self, rva: usize, item: u32) -> bool {
        let handle = Handle(self.cells);
        // SAFETY: original Menyoo's Win64 apply/remove wrappers take an aligned vehicle handle
        // and a part hash; the live ECS component has already been resolved.
        unsafe {
            self.memory
                .call_win64(self.base + rva, &[&raw const handle as u64, item.into()])
        }
        .is_ok()
    }

    fn current(&self, slot: u32) -> Option<u32> {
        let mut part = 0u32;
        // SAFETY: original slot reader writes a u32 for the live ECS vehicle ID and slot.
        unsafe {
            self.memory.call_win64(
                self.base + GET_CURRENT,
                &[&raw mut part as u64, self.id.into(), slot.into()],
            )
        }
        .ok()
        .map(|_| part)
    }

    fn scan(&self) -> Result<Garage, &'static str> {
        let factory: Vec<_> = FACTORY_PARTS
            .iter()
            .filter(|&&(model, _, _)| model == self.model)
            .filter_map(|&(_, item, name)| {
                let slot = item_slot(self.host, item).filter(|&slot| slot != 0)?;
                Some((slot, item, name))
            })
            .collect();
        let unlisted = factory
            .iter()
            .filter(|&&(slot, _, _)| !SLOTS.iter().any(|&(hash, _)| hash == slot))
            .map(|&(slot, _, _)| (slot, "Roll Cage"));
        let offered = self.list(None)?;
        let mut slots = Vec::new();
        for (hash, label) in SLOTS.iter().copied().chain(unlisted) {
            let factory_in_slot = || factory.iter().filter(|&&(slot, _, _)| slot == hash);
            let mut items = if offered.contains(&hash) {
                self.list(Some(hash))?
            } else {
                Vec::new()
            };
            items.extend(factory_in_slot().map(|&(_, item, _)| item));
            if items.is_empty() {
                continue;
            }
            let current = self
                .current(hash)
                .ok_or("Couldn't read the equipped part")?;
            items.sort_unstable();
            items.dedup();
            let mut parts = Vec::with_capacity(items.len());
            for item in items {
                if item == 0 || item_slot(self.host, item) != Some(hash) {
                    continue;
                }
                let label = factory_in_slot()
                    .find(|&(_, part, _)| *part == item)
                    .map(|&(_, _, name)| name.to_owned())
                    .or_else(|| self.text(item));
                if label.as_deref().is_some_and(is_damage_variant) {
                    continue;
                }
                parts.push(Part {
                    hash: item,
                    label: label.unwrap_or_else(|| format!("Part 0x{item:08X}")),
                });
            }
            if !parts.is_empty()
                && (hash == ROLL_CAGE
                    || factory_in_slot().next().is_some()
                    || parts.iter().any(|part| part.hash != current))
            {
                parts.sort_by(|a, b| a.label.cmp(&b.label));
                slots.push(Slot {
                    hash,
                    label: label.to_owned(),
                    parts,
                });
            }
        }
        Ok(Garage {
            vehicle: self.cells,
            slots,
            kit: self.kit,
        })
    }

    fn install(&self, garage: &Garage, slot: u32, item: u32) -> Result<&'static str, &'static str> {
        if garage.vehicle != self.cells || garage.kit != self.kit {
            return Err("Vehicle or mod kit changed; scan again");
        }
        if !garage.slots.iter().any(|category| {
            category.hash == slot && category.parts.iter().any(|part| part.hash == item)
        }) || item_slot(self.host, item) != Some(slot)
        {
            return Err("That part doesn't belong to this slot");
        }
        if ![ADD_QUEUE, REMOVE_QUEUE]
            .into_iter()
            .all(|q| self.queue(q).is_some_and(|(_, len)| len == 0))
        {
            return Err("Wait for the vehicle's current part changes");
        }
        let current = self.current(slot).ok_or("Couldn't read the equipped part")?;
        if current == item {
            return Ok("Part is already installed");
        }
        if let Some(info) = self.part_info(item) {
            self.unblock(info)?;
        }
        if current != 0 {
            let removed = self.change(REMOVE, current);
            let pending = self.queued(REMOVE_QUEUE, current);
            if !removed || pending != Some(true) {
                let equipped = self.current(slot);
                if !removed || equipped != Some(0) {
                    // The outgoing part can still read as equipped until its queued removal runs.
                    if !(pending == Some(false) && equipped == Some(current))
                        && !self.restore_part(slot, current)
                    {
                        return Err("Couldn't confirm removal or restore the old part");
                    }
                    return Err(if pending.is_none() {
                        "Couldn't confirm removal; kept the old part"
                    } else {
                        "The game didn't remove the old part"
                    });
                }
            }
        }
        if self.change(ADD, item)
            && (self.queued(ADD_QUEUE, item) == Some(true) || self.current(slot) == Some(item))
        {
            return Ok("Vehicle part change submitted");
        }
        if current != 0 && !self.restore_part(slot, current) {
            return Err("The new part was refused and the old part couldn't be restored");
        }
        Err("The game didn't accept that part")
    }

    fn restore_part(&self, slot: u32, item: u32) -> bool {
        // Re-adding the same part cancels its pending removal on this build.
        self.change(ADD, item)
            && self.queued(REMOVE_QUEUE, item) == Some(false)
            && (self.current(slot) == Some(item) || self.queued(ADD_QUEUE, item) == Some(true))
    }
}

fn is_damage_variant(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    [
        "wreck",
        "burnt",
        "burned",
        "charred",
        "destroyed",
        "damaged",
        "broken",
        "smashed",
        "crushed",
        "shattered",
    ]
    .iter()
    .any(|bad| name.contains(bad))
}

fn read_slot(host: Host, [a, b]: [u64; 2], slot: u32) -> Option<u32> {
    // SAFETY: these are the live vehicle's two reference cells and the slot hash.
    unsafe { host.natives().call::<1>(READ_SLOT, &[a, b, slot.into()]) }
        .map(|[part]| part as u32)
        .filter(|&part| part == 0 || part != a as u32)
}

fn item_slot(host: Host, item: u32) -> Option<u32> {
    // SAFETY: the connector takes just the item hash, and returns its slot hash.
    unsafe { host.natives().call::<1>(ITEM_SLOT, &[item.into()]) }.map(|[slot]| slot as u32)
}

pub(crate) fn scan(host: Host, vehicle: Vehicle) -> Result<Garage, &'static str> {
    Target::open(host, vehicle)?.scan()
}

pub(crate) fn equipped(host: Host, vehicle: Vehicle, slot: u32) -> Option<u32> {
    read_slot(host, vehicle.cells(), slot)
}

pub(crate) fn install(
    host: Host,
    vehicle: Vehicle,
    garage: &Garage,
    slot: u32,
    item: u32,
) -> Result<&'static str, &'static str> {
    if garage.vehicle != vehicle.cells() {
        return Err("Vehicle changed; scan again");
    }
    Target::open(host, vehicle)?.install(garage, slot, item)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pengvin_kit::prelude::{MOD_CTRL, VK_BACK, VK_DOWN, VK_F, VK_F7, VK_RETURN, VK_UP};
    use pengvin_test::Title;
    use std::cell::RefCell;

    const BASE: usize = 0x1000_0000;
    const COMP: usize = 0x3000_0000;
    const CATS: usize = COMP + 0x1000;
    const PARTS: usize = COMP + 0x2000;
    const ADD_STORAGE: usize = COMP + 0x3000;
    const REMOVE_STORAGE: usize = COMP + 0x4000;
    const DEFINITION: usize = COMP + 0x5000;
    const LABEL: usize = COMP + 0x6FF8;
    const POOL: usize = COMP + 0x7000;
    const POOL_FLAG: usize = COMP + 0x8000;
    const ENTITY: usize = COMP + 0x9000;
    const ARCHETYPE: usize = COMP + 0xA000;
    const REFS: usize = COMP + 0xB000;
    const COUNT: usize = COMP + 0x45C;
    const FLAGS: usize = COMP + 0x3D0;
    const DIRTY: usize = COMP + 0x4E9;
    const LOCK_BIT: u32 = 5;
    const ID: u32 = 47;
    const KIT: u32 = 0x2F24_9BB7;
    const MODEL: u64 = 0xD13C_8787_9EDB_AE35;
    const CAGE: u32 = 0x851E_E07C;
    const CELLS: [u64; 2] = [0x1122, 0x3344];
    const SPOILER: u32 = 0x8CB8_1681;
    const EXISTING: u32 = 0x1234_5678;
    const UPGRADE: u32 = 0x8765_4321;
    const DAMAGED: u32 = 0x8765_4322;
    const CHASSIS: u32 = 0xD418_625E;
    const CHASSIS_PART: u32 = 0x77CA_FE00;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct Unlock {
        refs: [u32; 2],
        count: u32,
        flags: u32,
        dirty: u8,
    }

    #[derive(Default)]
    struct State {
        freed: Vec<usize>,
        existing: u32,
        add: u32,
        remove: u32,
        reject: bool,
        unreadable_while_removing: usize,
        cells: [u64; 2],
        parts: [u32; 2],
        extra_slot: bool,
        unlock: Option<Unlock>,
        fail_write: usize,
    }

    thread_local! {
        static STATE: RefCell<State> = RefCell::default();
    }

    unsafe extern "C" fn read_mock(at: usize, out: *mut u8, len: usize) -> bool {
        // SAFETY: the host supplies a writable buffer of `len` bytes.
        let out = unsafe { std::slice::from_raw_parts_mut(out, len) };
        if at == POOL && len == 0x38 {
            out.fill(0);
            out[..8].copy_from_slice(&ENTITY.to_le_bytes());
            out[8..12].copy_from_slice(&0x100u32.to_le_bytes());
            out[12..16].copy_from_slice(&1u32.to_le_bytes());
            out[0x28..0x30].copy_from_slice(&POOL_FLAG.to_le_bytes());
            out[0x30..0x34].copy_from_slice(&0x1FFFFu32.to_le_bytes());
            return true;
        }
        if at == BASE + 0x002A_6520 && len == spawn_seat::HANDLE_CODE.len() {
            out.copy_from_slice(&spawn_seat::HANDLE_CODE);
            return true;
        }
        STATE.with_borrow(|s| {
            if s.remove != 0 && at == s.unreadable_while_removing {
                return false;
            }
            let value = match at {
                a if a == BASE + 0x0ABB_E8C8 => POOL as u64,
                POOL_FLAG => 0x1FFFF,
                a if a == ENTITY + 0x30 => 2,
                a if a == ENTITY + 0x9C => u64::from(ID),
                a if a == ENTITY + 0x20 => ARCHETYPE as u64,
                a if a == ARCHETYPE + 0x60 => MODEL,
                a if a == COMP + 0x2E0 => u64::from(KIT),
                CATS => u64::from(SPOILER) | (u64::from(CHASSIS) << 32),
                PARTS => u64::from(s.parts[0]) | (u64::from(s.parts[1]) << 32),
                a if a == PARTS + 8 => u64::from(CHASSIS_PART),
                LABEL if len == 8 => u64::from_le_bytes(*b"Burnt\0\0\0"),
                a if a == DEFINITION + 0x19 => 1,
                a if a == DEFINITION + 0x6C => u64::from(LOCK_BIT),
                a if a == COMP + 0x460 => REFS as u64,
                REFS | COUNT | FLAGS | DIRTY => {
                    let Some(unlock) = s.unlock else {
                        return false;
                    };
                    match at {
                        REFS => u64::from(unlock.refs[0]) | (u64::from(unlock.refs[1]) << 32),
                        COUNT => u64::from(unlock.count),
                        FLAGS => u64::from(unlock.flags),
                        _ => u64::from(unlock.dirty),
                    }
                }
                a if a == COMP + ADD_QUEUE => ADD_STORAGE as u64,
                a if a == COMP + REMOVE_QUEUE => REMOVE_STORAGE as u64,
                a if a == ADD_STORAGE + 8 || a == REMOVE_STORAGE + 8 => 16,
                a if a == ADD_STORAGE + 12 => u64::from(s.add != 0),
                a if a == REMOVE_STORAGE + 12 => u64::from(s.remove != 0),
                a if a == ADD_STORAGE + 0x10 => DEFINITION as u64,
                a if a == REMOVE_STORAGE + 0x10 => (DEFINITION + 0x80) as u64,
                a if a == DEFINITION + 0x20 => u64::from(s.add),
                a if a == DEFINITION + 0xA0 => u64::from(s.remove),
                _ => return false,
            };
            let bytes = value.to_le_bytes();
            let Some(bytes) = bytes.get(..len) else {
                return false;
            };
            out.copy_from_slice(bytes);
            true
        })
    }

    unsafe extern "C" fn write_mock(at: usize, data: *const u8, len: usize) -> bool {
        // SAFETY: the host lends `len` bytes for this call.
        let data = unsafe { std::slice::from_raw_parts(data, len) };
        STATE.with_borrow_mut(|s| {
            if at == s.fail_write {
                return false;
            }
            let unlock = s.unlock.as_mut().unwrap();
            match (at, data) {
                (REFS, &[a, b, c, d]) => unlock.refs[0] = u32::from_le_bytes([a, b, c, d]),
                (COUNT, &[a, b, c, d]) => unlock.count = u32::from_le_bytes([a, b, c, d]),
                (FLAGS, &[a, b, c, d]) => unlock.flags = u32::from_le_bytes([a, b, c, d]),
                (DIRTY, &[dirty]) => unlock.dirty = dirty,
                _ => return false,
            }
            true
        })
    }

    unsafe extern "C" fn call_mock(
        at: usize,
        args: *const u64,
        len: usize,
        result: *mut u64,
        _: *mut u32,
    ) -> bool {
        // SAFETY: the host supplies a live argument array of this length.
        let args = unsafe { std::slice::from_raw_parts(args, len) };
        let mut value = 0;
        let ok = STATE.with_borrow_mut(|s| {
            match (at - BASE, args) {
                (0x002A_6520, [entity, out, 2]) if *entity == ENTITY as u64 => {
                    // SAFETY: the pool lookup supplies a two-cell output buffer.
                    unsafe { (*out as *mut [u64; 2]).write(s.cells) };
                }
                (GET_MOD_COMP, [id]) if *id == u64::from(ID) => value = COMP as u64,
                (TEXT, [part, 0]) if *part == u64::from(DAMAGED) => value = LABEL as u64,
                (GET_SLOTS, [id, out]) if *id == u64::from(ID) => {
                    // SAFETY: the scan supplies a live pointer to EngineArray.
                    unsafe {
                        (*out as *mut EngineArray).write(EngineArray {
                            capacity: 2,
                            count: 1 + u32::from(s.extra_slot),
                            data: CATS,
                        })
                    };
                }
                (GET_PARTS, [id, slot, out]) if *id == u64::from(ID) => {
                    let (count, data) = match *slot as u32 {
                        SPOILER => (2, PARTS),
                        CHASSIS => (1, PARTS + 8),
                        _ => return false,
                    };
                    // SAFETY: the scan supplies a live pointer to EngineArray.
                    unsafe {
                        (*out as *mut EngineArray).write(EngineArray {
                            capacity: count,
                            count,
                            data,
                        })
                    };
                }
                (GET_CURRENT, [out, id, slot]) if *id == u64::from(ID) => {
                    // SAFETY: the reader supplies a live pointer to one u32.
                    unsafe {
                        (*out as *mut u32).write(if *slot == u64::from(SPOILER) {
                            s.existing
                        } else {
                            0
                        })
                    };
                }
                (HEAP_FREE, [ptr]) => s.freed.push(*ptr as usize),
                (REMOVE, [handle, item]) => {
                    // SAFETY: the wrapper supplies a live aligned Handle.
                    assert_eq!(unsafe { (*(*handle as *const Handle)).0 }, CELLS);
                    s.remove = *item as u32;
                }
                (ADD, [handle, item]) => {
                    // SAFETY: the wrapper supplies a live aligned Handle.
                    assert_eq!(unsafe { (*(*handle as *const Handle)).0 }, CELLS);
                    let item = *item as u32;
                    if s.remove == item {
                        s.remove = 0;
                    } else if !s.reject {
                        s.add = item;
                    }
                }
                _ => return false,
            }
            true
        });
        // SAFETY: result is the native call's output cell.
        unsafe { result.write(value) };
        ok
    }

    fn title() -> Title {
        STATE.with_borrow_mut(|state| {
            *state = State {
                cells: CELLS,
                parts: [UPGRADE, EXISTING],
                ..State::default()
            };
        });
        let title = Title::builder()
            .host(|host| {
                host.title_base = BASE;
                host.title_timestamp = TIMESTAMP;
                host.title_image_size = IMAGE_SIZE;
                host.memory.read = read_mock;
                host.memory.write = write_mock;
                host.memory.call_win64 = call_mock;
            })
            .start::<crate::Menyoo>();
        title.answer("0xAC7E989CA0303B7A", |args| {
            [match args[0] as u32 {
                CAGE => ROLL_CAGE.into(),
                UPGRADE | EXISTING | DAMAGED => SPOILER.into(),
                CHASSIS_PART => CHASSIS.into(),
                _ => 0,
            }]
        });
        title.answer("0xE5D157829F6B52FE", |_| STATE.with_borrow(|s| s.cells));
        title.answer("0xD1F0E9882BD42914", |_| [1]);
        title.answer("VEHICLE::GET_VEHICLE_TYRES_CAN_BURST", |_| [1]);
        title.answer("VEHICLE::GET_VEHICLE_DOOR_LOCK_STATUS", |_| [0]);
        title.answer("0x5F92584040AFFA8B", |_| [0]);
        title
    }

    fn search(title: &Title, query: &str) {
        assert!(title.press_with(VK_F, MOD_CTRL));
        title.type_text(query);
        title.press(VK_RETURN);
    }

    fn open_apex(title: &Title) {
        title.press(VK_F7);
        search(title, "apex parts");
        title.press(VK_RETURN);
        title.press(VK_RETURN);
        let draw = title.draw();
        assert!(draw.texts().contains(&"Rescan"));
        assert!(draw.texts().contains(&"Spoiler"));
    }

    fn target(host: Host, model: u64) -> Target {
        Target {
            host,
            memory: host.memory(),
            base: BASE,
            cells: CELLS,
            id: ID,
            component: COMP,
            model,
            kit: KIT,
        }
    }

    #[test]
    fn apex_parts_includes_the_comet_cage_only_for_that_model() {
        let title = title();
        title.run(|| {
            let host = title.host();
            let comet = target(host, MODEL);
            let garage = comet.scan().unwrap();
            let cage = garage.slots.iter().find(|s| s.hash == ROLL_CAGE).unwrap();
            assert_eq!(cage.parts[0].hash, CAGE);
            assert!(cage.parts[0].label.contains("Factory"));
            assert_eq!(STATE.with_borrow(|s| s.freed.clone()), [CATS, PARTS]);
            assert_eq!(
                comet.install(&garage, ROLL_CAGE, CAGE),
                Ok("Vehicle part change submitted")
            );
            assert_eq!(STATE.with_borrow(|s| s.add), CAGE);
            assert!(
                target(host, MODEL + 1)
                    .scan()
                    .unwrap()
                    .slots
                    .iter()
                    .all(|s| s.hash != ROLL_CAGE)
            );
        });
    }

    #[test]
    fn apex_parts_wont_stack_changes_or_leave_the_old_slot_empty_on_rejection() {
        let title = title();
        title.run(|| {
            let host = title.host();
            let car = target(host, MODEL);
            STATE.with_borrow_mut(|s| {
                s.existing = EXISTING;
                s.reject = true;
            });
            let garage = car.scan().unwrap();
            assert_eq!(
                car.install(&garage, SPOILER, EXISTING),
                Ok("Part is already installed")
            );
            assert_eq!(
                car.install(&garage, SPOILER, UPGRADE),
                Err("The game didn't accept that part")
            );
            assert_eq!(STATE.with_borrow(|s| (s.add, s.remove)), (0, 0));

            STATE.with_borrow_mut(|s| s.reject = false);
            assert_eq!(
                car.install(&garage, SPOILER, UPGRADE),
                Ok("Vehicle part change submitted")
            );
            assert_eq!(
                car.install(&garage, ROLL_CAGE, CAGE),
                Err("Wait for the vehicle's current part changes")
            );
            assert_eq!(
                car.install(&garage, SPOILER, EXISTING),
                Err("Wait for the vehicle's current part changes")
            );
            assert_eq!(
                Target {
                    kit: KIT + 1,
                    ..car
                }
                .install(&garage, SPOILER, UPGRADE),
                Err("Vehicle or mod kit changed; scan again")
            );
            assert_eq!(
                STATE.with_borrow(|s| (s.add, s.remove)),
                (UPGRADE, EXISTING)
            );
        });
    }

    #[test]
    fn apex_parts_cancels_removal_when_the_queue_is_unreadable() {
        let title = title();
        title.run(|| {
            STATE.with_borrow_mut(|s| s.existing = EXISTING);
            let car = target(title.host(), MODEL);
            let garage = car.scan().unwrap();
            for unreadable in [REMOVE_STORAGE + 12, DEFINITION + 0xA0] {
                STATE.with_borrow_mut(|s| s.unreadable_while_removing = unreadable);
                assert_eq!(
                    car.install(&garage, SPOILER, UPGRADE),
                    Err("Couldn't confirm removal; kept the old part")
                );
                assert_eq!(
                    STATE.with_borrow(|s| (s.existing, s.remove, s.add)),
                    (EXISTING, 0, 0)
                );
            }
        });
    }

    #[test]
    fn apex_parts_unlock_restores_bookkeeping_after_write_failure() {
        let title = title();
        title.run(|| {
            let car = target(title.host(), MODEL);
            let original = Unlock {
                refs: [LOCK_BIT, 9],
                count: 2,
                flags: (1 << LOCK_BIT) | (1 << 9),
                dirty: 1,
            };
            for fail_at in [REFS, COUNT, FLAGS, DIRTY] {
                STATE.with_borrow_mut(|s| {
                    s.unlock = Some(original);
                    s.fail_write = fail_at;
                });
                assert_eq!(
                    car.unblock(DEFINITION),
                    Err("Couldn't unlock the selected part")
                );
                assert_eq!(STATE.with_borrow(|s| s.unlock), Some(original));
            }

            STATE.with_borrow_mut(|s| s.fail_write = 0);
            car.unblock(DEFINITION).unwrap();
            assert_eq!(
                STATE.with_borrow(|s| s.unlock),
                Some(Unlock {
                    refs: [9, 9],
                    count: 1,
                    flags: 1 << 9,
                    dirty: 0x11,
                })
            );
        });
    }

    #[test]
    fn apex_parts_filters_damage_labels_at_the_end_of_a_page() {
        let title = title();
        title.run(|| {
            STATE.with_borrow_mut(|s| s.parts = [DAMAGED, UPGRADE]);
            let garage = target(title.host(), MODEL).scan().unwrap();
            let spoiler = garage
                .slots
                .iter()
                .find(|slot| slot.hash == SPOILER)
                .unwrap();
            assert!(
                spoiler
                    .parts
                    .iter()
                    .map(|part| part.hash)
                    .eq([UPGRADE])
            );
        });
    }

    #[test]
    fn apex_parts_rescan_replaces_the_visible_parts_list() {
        let title = title();
        open_apex(&title);
        title.press(VK_UP);
        title.press(VK_RETURN);
        assert!(title.draw().texts().contains(&"Part 0x12345678"));
        title.press(VK_BACK);
        title.press(VK_DOWN);

        STATE.with_borrow_mut(|s| s.parts = [UPGRADE, 0]);
        title.press(VK_RETURN);
        title.press(VK_UP);
        title.press(VK_RETURN);
        let draw = title.draw();
        assert!(draw.texts().contains(&"Part 0x87654321"));
        assert!(!draw.texts().contains(&"Part 0x12345678"));
    }

    #[test]
    fn apex_parts_search_back_restores_slot_by_hash_for_the_same_vehicle() {
        let title = title();
        open_apex(&title);
        title.press(VK_UP);
        search(&title, "repair");

        STATE.with_borrow_mut(|s| s.extra_slot = true);
        title.press(VK_BACK);
        let draw = title.draw();
        assert!(draw.texts().contains(&"Chassis"));
        assert!(draw.texts().contains(&"4 / 4"));
        title.press(VK_RETURN);
        assert!(title.draw().texts().contains(&"Part 0x87654321"));

        title.press(VK_DOWN);
        search(&title, "repair");
        title.press(VK_BACK);
        let draw = title.draw();
        assert!(draw.texts().contains(&"Part 0x87654321"));
        assert!(draw.texts().contains(&"2 / 2"));

        search(&title, "repair");
        STATE.with_borrow_mut(|s| s.cells[0] += 1);
        title.press(VK_BACK);
        let draw = title.draw();
        assert!(draw.texts().contains(&"1 / 4"));
        assert!(draw.texts().contains(&"Rescan"));
        assert!(!draw.texts().contains(&"Part 0x87654321"));
    }
}
