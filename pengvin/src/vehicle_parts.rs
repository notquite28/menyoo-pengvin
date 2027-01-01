use std::collections::HashMap;
use std::path::Path;

use pengvin_kit::pengvin_mod::hooks::Memory;
use pengvin_kit::prelude::{Host, Vehicle};
use serde::Deserialize;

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
const ADD_QUEUE: usize = 0x288;
const REMOVE_QUEUE: usize = 0x290;
const STOCK: u32 = 0;

// Labels for the most common slots when names.json and title text aren't available.
const SLOT_LABELS: &[(u32, &str)] = &[
    (0x7570_5483, "Roll Cage"),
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

// The DX12 shop filter retains these performance upgrades even with a zero shop mask.
const ALWAYS_SHOP: [u32; 4] = [0xF58A_DD5B, 0x045F_8274, 0x0E23_8755, 0x587B_20F4];

#[derive(Default)]
pub(crate) struct Workshop {
    names: Option<HashMap<u32, String>>,
    edits: HashMap<([u64; 2], u32, u32), SlotEdit>,
}

#[derive(Clone, Copy)]
struct SlotEdit {
    stock: u32,
    outgoing: u32,
    submitted: u32,
}

impl SlotEdit {
    fn matches(self, current: u32) -> bool {
        current == self.outgoing || current == self.submitted
    }
}

#[derive(Default, Deserialize)]
struct CatalogNames {
    #[serde(default)]
    vehicle_mod_items: HashMap<String, String>,
}

fn load_names(host: Host) -> HashMap<u32, String> {
    [
        Path::new(host.data_dir()).join("names.json"),
        Path::new(host.mod_dir()).join("menyooStuff/names.json"),
        Path::new(host.title_dir()).join("mods/menyooStuff/names.json"),
    ]
    .into_iter()
    .filter_map(|path| std::fs::read_to_string(path).ok())
    .filter_map(|text| {
        serde_json::from_str::<CatalogNames>(text.trim_start_matches('\u{feff}')).ok()
    })
    .map(|names| names.vehicle_mod_items)
    .find(|names| !names.is_empty())
    .unwrap_or_default()
    .into_iter()
    .filter_map(|(key, label)| {
        let key = key.trim();
        let key = key
            .strip_prefix("0x")
            .or_else(|| key.strip_prefix("0X"))
            .unwrap_or(key);
        let hash = u32::from_str_radix(key, 16).ok()?;
        (hash != STOCK && valid_label(&label)).then_some((hash, label))
    })
    .collect()
}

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
    kit: u32,
}

#[derive(Clone, Copy)]
struct Catalog {
    memory: Memory,
    offsets: usize,
    pool: usize,
    count: usize,
    sorted: bool,
}

impl Catalog {
    fn entry(self, index: usize) -> Option<(u32, usize)> {
        let offset = word(self.memory, self.offsets + index * 4)? as usize;
        if offset == 0 {
            return None;
        }
        let entry = self.pool + offset;
        Some((word(self.memory, entry + 0x20)?, entry))
    }

    fn entries(self) -> impl Iterator<Item = (u32, usize)> {
        (0..self.count).filter_map(move |index| self.entry(index))
    }

    fn find(self, item: u32) -> Option<usize> {
        if !self.sorted {
            return self
                .entries()
                .find(|&(hash, _)| hash == item)
                .map(|(_, entry)| entry);
        }
        let (mut lo, mut hi) = (0, self.count);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let (hash, entry) = self.entry(mid)?;
            match hash.cmp(&item) {
                std::cmp::Ordering::Less => lo = mid + 1,
                std::cmp::Ordering::Equal => return Some(entry),
                std::cmp::Ordering::Greater => hi = mid,
            }
        }
        None
    }

    fn shop_eligible(self, entry: usize) -> Option<bool> {
        if read(self.memory, entry + 0x19) != Some([1]) {
            return None;
        }
        let info = address(self.memory, entry + 0x10)?;
        let [a, b, c, d, e, f] = read(self.memory, info + 0x40)?;
        Some(a | b | c | d | e | (f & 0x0F) != 0)
    }

    fn shop_flags(self, slots: &[(u32, Vec<u32>)]) -> HashMap<u32, Option<bool>> {
        let mut flags: HashMap<_, _> = slots
            .iter()
            .flat_map(|(_, parts)| parts.iter().map(|&hash| (hash, None)))
            .collect();
        if self.sorted {
            for (&hash, value) in &mut flags {
                *value = self.find(hash).and_then(|entry| self.shop_eligible(entry));
            }
        } else {
            // One walk, not one linear search per offered part.
            for (hash, entry) in self.entries() {
                if let Some(value) = flags.get_mut(&hash) {
                    *value = self.shop_eligible(entry);
                }
            }
        }
        flags
    }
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
        let kit = word(memory, component + 0x2E0).ok_or("Could not read the vehicle mod kit")?;
        Ok(Self {
            host,
            memory,
            base,
            cells,
            id,
            component,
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
            .filter(|&text| valid_label(text))
            .map(str::to_owned)
    }

    fn catalog(&self) -> Option<Catalog> {
        let store = address(self.memory, self.base + ITEM_STORE)?;
        let pool = address(self.memory, self.base + ITEM_BASE)?;
        let offsets = address(self.memory, store + 0x18)?;
        let count = word(self.memory, store + 0x14)? as usize;
        if !(1..=262_144).contains(&count) {
            return None;
        }
        Some(Catalog {
            memory: self.memory,
            offsets,
            pool,
            count,
            sorted: read::<2>(self.memory, store + 0x20).is_some_and(|[a, b]| a == 1 && b != 1),
        })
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

    fn key(&self, slot: u32) -> ([u64; 2], u32, u32) {
        (self.cells, self.kit, slot)
    }

    fn include_installed_slots(&self, slots: &mut Vec<u32>) {
        // The garage shop array can omit the slot of an already fitted factory part.
        let Some(count @ 1..=512) = word(self.memory, self.component + 0x304) else {
            return;
        };
        let Some(items) = address(self.memory, self.component + 0x308) else {
            return;
        };
        for i in 0..count as usize {
            if let Some(slot) = address(self.memory, items + i * 8)
                .and_then(|entry| word(self.memory, entry + 0x20))
                .filter(|&item| item != STOCK)
                .and_then(|item| item_slot(self.host, item))
                && !slots.contains(&slot)
            {
                slots.push(slot);
            }
        }
    }

    fn scan(&self, workshop: &Workshop) -> Result<Garage, &'static str> {
        let mut categories = self.list(None)?;
        self.include_installed_slots(&mut categories);
        for &(vehicle, kit, slot) in workshop.edits.keys() {
            if vehicle == self.cells && kit == self.kit && !categories.contains(&slot) {
                categories.push(slot);
            }
        }
        categories.sort_unstable();
        categories.dedup();
        let offers: Vec<_> = categories
            .into_iter()
            // Wear, rust and trackers aren't shop upgrades.
            .filter(|slot| !matches!(slot, 0 | 0x7593_9B79 | 0xC22B_0BD3 | 0x8C57_0222))
            .map(|slot| {
                let mut items = self.list(Some(slot))?;
                items.sort_unstable();
                items.dedup();
                items.retain(|&item| item != STOCK && item_slot(self.host, item) == Some(slot));
                Ok((slot, items))
            })
            .collect::<Result<_, _>>()?;
        let flags = self.catalog().map(|catalog| catalog.shop_flags(&offers));
        let mut slots = Vec::new();
        for (hash, items) in offers {
            let current = self
                .current(hash)
                .ok_or("Couldn't read the equipped part")?;
            let edited = workshop
                .edits
                .get(&self.key(hash))
                .is_some_and(|edit| edit.matches(current));
            let mut choices: Vec<_> = items
                .into_iter()
                .filter_map(|item| {
                    let label = self.label(workshop, item);
                    if label.as_deref().is_some_and(is_damage_variant) {
                        return None;
                    }
                    let shop = flags
                        .as_ref()
                        .and_then(|flags| flags.get(&item).copied().flatten());
                    Some((item, label, shop))
                })
                .collect();
            let has_shop_item = choices.iter().any(|(_, _, shop)| *shop == Some(true));
            choices.retain(|(item, label, shop)| {
                *shop != Some(false)
                    || ALWAYS_SHOP.contains(item)
                    || (!has_shop_item && label.is_some())
            });
            if !edited && !choices.iter().any(|(item, _, _)| *item != current) {
                continue;
            }
            if current != STOCK
                && !choices.iter().any(|(item, _, _)| *item == current)
                && item_slot(self.host, current) == Some(hash)
            {
                let label = self.label(workshop, current);
                if !label.as_deref().is_some_and(is_damage_variant) {
                    choices.push((current, label, None));
                }
            }
            let mut parts: Vec<_> = choices
                .into_iter()
                .map(|(hash, label, _)| Part {
                    hash,
                    label: label.unwrap_or_else(|| format!("Part 0x{hash:08X}")),
                })
                .collect();
            parts.sort_unstable_by(|a, b| a.label.cmp(&b.label).then_with(|| a.hash.cmp(&b.hash)));
            parts.push(Part {
                hash: STOCK,
                label: "Stock / None".into(),
            });
            let label = self
                .label(workshop, hash)
                .or_else(|| {
                    SLOT_LABELS
                        .iter()
                        .find(|(slot, _)| *slot == hash)
                        .map(|(_, name)| (*name).into())
                })
                .unwrap_or_else(|| format!("Mod Slot 0x{hash:08X}"));
            slots.push(Slot { hash, label, parts });
        }
        slots.sort_unstable_by(|a, b| a.label.cmp(&b.label).then_with(|| a.hash.cmp(&b.hash)));
        Ok(Garage {
            vehicle: self.cells,
            slots,
            kit: self.kit,
        })
    }

    fn label(&self, workshop: &Workshop, hash: u32) -> Option<String> {
        workshop
            .names
            .as_ref()
            .and_then(|names| names.get(&hash))
            .map(|name| {
                name.trim()
                    .strip_prefix("slotid_vmod_")
                    .unwrap_or(name.trim())
                    .replace('_', " ")
            })
            .or_else(|| self.text(hash))
    }

    fn install(
        &self,
        workshop: &mut Workshop,
        garage: &Garage,
        slot: u32,
        choice: u32,
    ) -> Result<&'static str, &'static str> {
        if garage.vehicle != self.cells || garage.kit != self.kit {
            return Err("Vehicle or mod kit changed; scan again");
        }
        if !garage.slots.iter().any(|category| {
            category.hash == slot && category.parts.iter().any(|part| part.hash == choice)
        }) || (choice != STOCK && item_slot(self.host, choice) != Some(slot))
        {
            return Err("That part doesn't belong to this slot");
        }
        if ![ADD_QUEUE, REMOVE_QUEUE]
            .into_iter()
            .all(|q| self.queue(q).is_some_and(|(_, len)| len == 0))
        {
            return Err("Wait for the vehicle's current part changes");
        }
        let current = self
            .current(slot)
            .ok_or("Couldn't read the equipped part")?;
        let key = self.key(slot);
        let edit = workshop
            .edits
            .get(&key)
            .copied()
            .filter(|edit| edit.matches(current));
        let restoring = choice == STOCK;
        let item = match (restoring, edit) {
            (true, Some(edit)) => edit.stock,
            (true, None) => return Ok("Apex Parts hasn't changed this slot"),
            (false, _) => choice,
        };
        if current == item {
            return Ok(if restoring {
                "Slot is already at stock"
            } else {
                "Part is already installed"
            });
        }
        if item != STOCK
            && let Some(info) = self.catalog().and_then(|catalog| catalog.find(item))
        {
            self.unblock(info)?;
        }
        self.replace(slot, current, item)?;
        // Keep both possible outcomes until the next queue-checked selection. A queued
        // operation can still be refused when the game drains the queue.
        workshop.edits.insert(
            key,
            SlotEdit {
                stock: edit.map_or(current, |edit| edit.stock),
                outgoing: current,
                submitted: item,
            },
        );
        Ok(if restoring {
            "Stock restore submitted"
        } else {
            "Vehicle part change submitted"
        })
    }

    fn replace(&self, slot: u32, current: u32, item: u32) -> Result<(), &'static str> {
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
        if item == STOCK
            || (self.change(ADD, item)
                && (self.queued(ADD_QUEUE, item) == Some(true) || self.current(slot) == Some(item)))
        {
            return Ok(());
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

fn valid_label(label: &str) -> bool {
    let label = label.trim();
    !label.is_empty()
        && !label.eq_ignore_ascii_case("NULL")
        && !label.starts_with("0x")
        && !label.starts_with("Mod 0x")
        && !label.chars().any(char::is_control)
}

fn is_damage_variant(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    [
        "wreck",
        "burnt",
        "burned",
        "burning",
        "charred",
        "torched",
        "destroyed",
        "damaged",
        "broken",
        "smashed",
        "crushed",
        "shattered",
        "exploded",
        "totaled",
        "derelict",
        "scorch",
        "ablaze",
        "ruined",
        "scrap",
        "junk",
        "debris",
        "onfire",
        "on_fire",
    ]
    .iter()
    .any(|bad| name.contains(bad))
        || name
            .split(|ch: char| ch == '_' || ch.is_ascii_whitespace())
            .skip(1)
            .any(|token| matches!(token, "dmg" | "burn" | "fire" | "flame"))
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

pub(crate) fn equipped(host: Host, vehicle: Vehicle, slot: u32) -> Option<u32> {
    read_slot(host, vehicle.cells(), slot)
}

impl Workshop {
    pub(crate) fn reset(&mut self) {
        self.edits.clear();
    }

    pub(crate) fn scan(&mut self, host: Host, vehicle: Vehicle) -> Result<Garage, &'static str> {
        let target = Target::open(host, vehicle)?;
        self.names.get_or_insert_with(|| load_names(host));
        target.scan(self)
    }

    pub(crate) fn install(
        &mut self,
        host: Host,
        vehicle: Vehicle,
        garage: &Garage,
        slot: u32,
        item: u32,
    ) -> Result<&'static str, &'static str> {
        if garage.vehicle != vehicle.cells() {
            return Err("Vehicle changed; scan again");
        }
        Target::open(host, vehicle)?.install(self, garage, slot, item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pengvin_kit::prelude::{Kit, MOD_CTRL, VK_BACK, VK_DOWN, VK_F, VK_F7, VK_RETURN, VK_UP};
    use pengvin_test::{Builder, Title};
    use std::cell::{OnceCell, RefCell};
    use std::rc::Rc;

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
    const MODEL: u64 = 0x4892_BE1F_9E76_DE37;
    const FACTORY: u32 = 0x0812_3021;
    const FACTORY_SLOT: u32 = 0x3077_6262;
    const OPTIONAL: u32 = 0x51AB_2234;
    const MODIFIERS: usize = COMP + 0xC000;
    const CATALOG: usize = COMP + 0xD000;
    const OFFSETS: usize = COMP + 0xE000;
    const ITEMS: usize = COMP + 0xF000;
    const META: usize = COMP + 0x10000;
    const NOT_SOLD: u32 = 0x8765_4323;
    const UNREADABLE: u32 = 0x8765_4324;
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
        factory_slot: bool,
        shop: bool,
        sorted_shop: bool,
        pool_flag: u32,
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
                POOL_FLAG => u64::from(s.pool_flag),
                a if a == ENTITY + 0x30 => 2,
                a if a == ENTITY + 0x9C => u64::from(ID),
                a if a == ENTITY + 0x20 => ARCHETYPE as u64,
                a if a == ARCHETYPE + 0x60 => MODEL,
                a if a == COMP + 0x2E0 => u64::from(KIT),
                a if a == COMP + 0x304 => u64::from(s.factory_slot),
                a if a == COMP + 0x308 => MODIFIERS as u64,
                MODIFIERS => (DEFINITION + 0x100) as u64,
                a if a == DEFINITION + 0x120 => u64::from(FACTORY),
                a if a == BASE + ITEM_STORE && s.shop => CATALOG as u64,
                a if a == BASE + ITEM_BASE && s.shop => ITEMS as u64,
                a if a == CATALOG + 0x14 => 3,
                a if a == CATALOG + 0x18 => OFFSETS as u64,
                a if a == CATALOG + 0x20 => u64::from(s.sorted_shop),
                a if (OFFSETS..OFFSETS + 12).contains(&a) => (a - OFFSETS + 4) as u64 * 16,
                a if a == ITEMS + 0x40 + 0x19
                    || a == ITEMS + 0x80 + 0x19
                    || a == ITEMS + 0xC0 + 0x19 =>
                {
                    1
                }
                a if a == ITEMS + 0x40 + 0x20 => {
                    u64::from(if s.sorted_shop { UPGRADE } else { NOT_SOLD })
                }
                a if a == ITEMS + 0x80 + 0x20 => {
                    u64::from(if s.sorted_shop { NOT_SOLD } else { UPGRADE })
                }
                a if a == ITEMS + 0xC0 + 0x20 => u64::from(UNREADABLE),
                a if a == ITEMS + 0x40 + 0x10 => (META + 0x40) as u64,
                a if a == ITEMS + 0x80 + 0x10 => (META + 0x80) as u64,
                a if a == ITEMS + 0xC0 + 0x10 => (META + 0xC0) as u64,
                a if a == META + 0x80 => {
                    if s.sorted_shop {
                        1
                    } else {
                        1 << 44
                    }
                }
                a if a == META + 0xC0 => {
                    if s.sorted_shop {
                        1 << 44
                    } else {
                        1
                    }
                }
                CATS => u64::from(SPOILER) | (u64::from(CHASSIS) << 32),
                PARTS => u64::from(s.parts[0]) | (u64::from(s.parts[1]) << 32),
                a if a == PARTS + 8 => u64::from(CHASSIS_PART),
                a if a == PARTS + 16 => u64::from(OPTIONAL),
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
                        FACTORY_SLOT if s.factory_slot => (1, PARTS + 16),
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
                        (*out as *mut u32).write(match *slot as u32 {
                            SPOILER => s.existing,
                            FACTORY_SLOT if s.factory_slot => FACTORY,
                            _ => STOCK,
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

    fn builder() -> Builder {
        STATE.with_borrow_mut(|state| {
            *state = State {
                cells: CELLS,
                parts: [UPGRADE, EXISTING],
                pool_flag: 0x1FFFF,
                ..State::default()
            };
        });
        Title::builder().host(|host| {
            host.title_base = BASE;
            host.title_timestamp = TIMESTAMP;
            host.title_image_size = IMAGE_SIZE;
            host.memory.read = read_mock;
            host.memory.write = write_mock;
            host.memory.call_win64 = call_mock;
        })
    }

    fn title() -> Title {
        let title = builder().start::<crate::Menyoo>();
        title.answer("0xAC7E989CA0303B7A", |args| {
            [match args[0] as u32 {
                FACTORY | OPTIONAL => FACTORY_SLOT.into(),
                UPGRADE | EXISTING | DAMAGED | NOT_SOLD | UNREADABLE => SPOILER.into(),
                CHASSIS_PART => CHASSIS.into(),
                _ => 0,
            }]
        });
        title.answer("0xE5D157829F6B52FE", |_| STATE.with_borrow(|s| s.cells));
        title.answer("0xD1F0E9882BD42914", |_| [1]);
        title.answer("VEHICLE::GET_VEHICLE_TYRES_CAN_BURST", |_| [1]);
        title.answer("VEHICLE::GET_VEHICLE_DOOR_LOCK_STATUS", |_| [0]);
        title.answer("0x5F92584040AFFA8B", |args| {
            [STATE.with_borrow(|s| {
                if args[2] == u64::from(SPOILER) {
                    u64::from(s.existing)
                } else {
                    0
                }
            })]
        });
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

    fn target(host: Host) -> Target {
        Target {
            host,
            memory: host.memory(),
            base: BASE,
            cells: CELLS,
            id: ID,
            component: COMP,
            kit: KIT,
        }
    }

    #[test]
    fn apex_parts_discovers_factory_slots_without_a_vehicle_exception() {
        let title = title();
        std::fs::write(
            title.data_dir().join("names.json"),
            r#"{"vehicle_mod_items":{"0x30776262":"Accessory Rack","0x08123021":"Factory Rack"}}"#,
        )
        .unwrap();
        STATE.with_borrow_mut(|s| s.factory_slot = true);
        title.run(|| {
            let host = title.host();
            let mut workshop = Workshop::default();
            let vehicle = host.game().player().unwrap().vehicle().unwrap();
            let garage = workshop.scan(host, vehicle).unwrap();
            let rack = garage
                .slots
                .iter()
                .find(|s| s.hash == FACTORY_SLOT)
                .unwrap();
            assert_eq!(rack.label, "Accessory Rack");
            assert_eq!(rack.parts[0].label, "Factory Rack");
            assert!(rack.parts.iter().any(|item| item.hash == OPTIONAL));
            assert_eq!(
                STATE.with_borrow(|s| s.freed.clone()),
                [CATS, PARTS + 16, PARTS]
            );
        });
    }

    #[test]
    fn apex_parts_wont_stack_changes_or_leave_the_old_slot_empty_on_rejection() {
        let title = title();
        title.run(|| {
            let host = title.host();
            let car = target(host);
            let mut workshop = Workshop::default();
            STATE.with_borrow_mut(|s| {
                s.existing = EXISTING;
                s.reject = true;
            });
            let garage = car.scan(&workshop).unwrap();
            assert_eq!(
                car.install(&mut workshop, &garage, SPOILER, EXISTING),
                Ok("Part is already installed")
            );
            assert_eq!(
                car.install(&mut workshop, &garage, SPOILER, UPGRADE),
                Err("The game didn't accept that part")
            );
            assert_eq!(STATE.with_borrow(|s| (s.add, s.remove)), (0, 0));

            STATE.with_borrow_mut(|s| s.reject = false);
            assert_eq!(
                car.install(&mut workshop, &garage, SPOILER, UPGRADE),
                Ok("Vehicle part change submitted")
            );
            assert_eq!(
                car.install(&mut workshop, &garage, SPOILER, EXISTING),
                Err("Wait for the vehicle's current part changes")
            );
            assert_eq!(
                Target {
                    kit: KIT + 1,
                    ..car
                }
                .install(&mut workshop, &garage, SPOILER, UPGRADE),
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
            let car = target(title.host());
            let mut workshop = Workshop::default();
            let garage = car.scan(&workshop).unwrap();
            for unreadable in [REMOVE_STORAGE + 12, DEFINITION + 0xA0] {
                STATE.with_borrow_mut(|s| s.unreadable_while_removing = unreadable);
                assert_eq!(
                    car.install(&mut workshop, &garage, SPOILER, UPGRADE),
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
            let car = target(title.host());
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
            let garage = target(title.host()).scan(&Workshop::default()).unwrap();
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
                    .eq([UPGRADE, STOCK])
            );
        });
    }

    #[test]
    fn apex_parts_filters_the_shop_mask_and_catalog_damage_names() {
        let title = title();
        title.run(|| {
            let car = target(title.host());
            let mut workshop = Workshop {
                names: Some(HashMap::from([(NOT_SOLD, "Mission Spoiler".into())])),
                ..Workshop::default()
            };
            for sorted_shop in [false, true] {
                for extra in [NOT_SOLD, UNREADABLE] {
                    STATE.with_borrow_mut(|s| {
                        s.shop = true;
                        s.sorted_shop = sorted_shop;
                        s.parts = [UPGRADE, extra];
                    });
                    let garage = car.scan(&workshop).unwrap();
                    let parts = &garage.slots[0].parts;
                    assert!(parts.iter().any(|part| part.hash == UPGRADE));
                    assert_eq!(
                        parts.iter().any(|part| part.hash == extra),
                        extra == UNREADABLE
                    );
                }
            }
            workshop.names = Some(HashMap::from([(UPGRADE, "Spoiler Torched".into())]));
            let garage = car.scan(&workshop).unwrap();
            assert!(
                !garage.slots[0]
                    .parts
                    .iter()
                    .any(|part| part.hash == UPGRADE)
            );
        });
    }

    fn finish_part_change() {
        STATE.with_borrow_mut(|s| {
            if s.remove == s.existing {
                s.existing = STOCK;
            }
            if s.add != STOCK {
                s.existing = s.add;
            }
            s.add = 0;
            s.remove = 0;
        });
    }

    #[test]
    fn apex_parts_restores_the_original_or_empty_slot_after_reopening() {
        for original in [EXISTING, STOCK] {
            let title = title();
            STATE.with_borrow_mut(|s| {
                s.existing = original;
                if original == STOCK {
                    s.parts = [UPGRADE, STOCK];
                }
            });
            open_apex(&title);
            title.press(VK_UP);
            title.press(VK_RETURN);
            if original != STOCK {
                title.press(VK_DOWN);
            }
            title.press(VK_RETURN);
            assert!(
                title
                    .draw()
                    .texts()
                    .contains(&"Vehicle part change submitted")
            );
            finish_part_change();
            assert_eq!(STATE.with_borrow(|s| s.existing), UPGRADE);

            title.press(VK_F7);
            title.press(VK_F7);
            title.press(VK_UP);
            title.press(VK_RETURN);
            title.press(VK_UP);
            assert!(title.draw().texts().contains(&"Stock / None"));
            title.press(VK_RETURN);
            assert!(title.draw().texts().contains(&"Stock restore submitted"));
            finish_part_change();
            assert_eq!(STATE.with_borrow(|s| s.existing), original);
        }
    }

    #[test]
    fn apex_parts_does_not_strip_an_untracked_slot() {
        let title = title();
        title.run(|| {
            let car = target(title.host());
            let mut workshop = Workshop::default();
            STATE.with_borrow_mut(|s| s.existing = EXISTING);
            let garage = car.scan(&workshop).unwrap();
            assert_eq!(
                car.install(&mut workshop, &garage, SPOILER, STOCK),
                Ok("Apex Parts hasn't changed this slot")
            );
            assert_eq!(
                STATE.with_borrow(|s| (s.existing, s.remove)),
                (EXISTING, STOCK)
            );
        });
    }

    #[test]
    fn saved_vehicle_applies_preset_settings_without_seating_the_player() {
        use crate::{Menyoo, NativeMod, SPAWN};

        let mod_instance = Rc::new(OnceCell::new());
        let instance = Rc::clone(&mod_instance);
        let title = builder().saved("seat_in_spawn", false).start_with(move |host| {
            let dir = Path::new(host.data_dir()).join("Vehicles");
            std::fs::create_dir_all(&dir).unwrap();
            for (file, data) in [
                ("dirt.json", r#"{"name":"Dirt","model_name":"banshee","hash64":"0x4892be1f9e76de37","dirt_level":0.7,"disable_tracker":false}"#),
                ("tracker.json", r#"{"name":"Tracker","model_name":"banshee","hash64":"0x4892be1f9e76de37","disable_tracker":true}"#),
            ] {
                std::fs::write(dir.join(file), data).unwrap();
            }
            assert!(instance.set(Menyoo::init(host)?).is_ok());
            Ok(())
        });
        title.world().player.position = [100.0, 200.0, 11.0];
        title.world().ground = Some(10.0);
        title.answer("0x6C660BB25792A0F9", |args| {
            let (y, z) = if args[..2] == CELLS {
                (206.0f32, 10.3f32)
            } else {
                (200.0, 11.0)
            };
            [
                u64::from(100.0f32.to_bits()) | (u64::from(y.to_bits()) << 32),
                u64::from(z.to_bits()),
            ]
        });
        title.answer("0xD1F0E9882BD42914", |_| [1]);
        title.answer("0x116EA2F58A73CB9F", |_| []);
        title.answer("0x5F92584040AFFA8B", |args| {
            [if args == [CELLS[0], CELLS[1], 0x8C57_0222] {
                0x8BC8_BE8D
            } else {
                0
            }]
        });
        title.answer("0xBAF45734DD937C4E", |_| []);
        let mod_instance = mod_instance.get().unwrap();
        let spawn = |index| {
            STATE.with_borrow_mut(|s| s.pool_flag = 0);
            mod_instance.menu.lock().unwrap().pending = Some(std::time::Instant::now());
            title
                .run(|| mod_instance.dispatch(&mod_instance.catalog.entries[index], true))
                .unwrap();
            assert_eq!(
                title.take_sent(),
                [(SPAWN.into(), format!("{MODEL} 100 206 10.3 0"))]
            );
            STATE.with_borrow_mut(|s| s.pool_flag = 0x1FFFF);
            mod_instance.menu.lock().unwrap().spawn_result("ok");
            title.run(|| mod_instance.tick(0, 0.016, true));
        };

        spawn(0);
        assert_eq!(
            title.calls("0x116EA2F58A73CB9F"),
            [vec![CELLS[0], CELLS[1], u64::from(0.7f32.to_bits())]]
        );
        assert!(title.calls("0xBAF45734DD937C4E").is_empty());
        spawn(1);
        assert_eq!(
            title.calls("0xBAF45734DD937C4E"),
            [
                vec![CELLS[0], CELLS[1], 0x8BC8_BE8D],
                vec![CELLS[0], CELLS[1], 0x8C57_0222]
            ]
        );
        assert!(title.calls("0x61E3F9C208A4F29D").is_empty());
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
        assert!(draw.texts().contains(&"3 / 3"));
        title.press(VK_RETURN);
        assert!(title.draw().texts().contains(&"Part 0x87654321"));

        title.press(VK_DOWN);
        search(&title, "repair");
        title.press(VK_BACK);
        let draw = title.draw();
        assert!(draw.texts().contains(&"Part 0x87654321"));
        assert!(draw.texts().contains(&"2 / 3"));

        search(&title, "repair");
        STATE.with_borrow_mut(|s| s.cells[0] += 1);
        title.press(VK_BACK);
        let draw = title.draw();
        assert!(draw.texts().contains(&"1 / 3"));
        assert!(draw.texts().contains(&"Rescan"));
        assert!(!draw.texts().contains(&"Part 0x87654321"));
    }
}
