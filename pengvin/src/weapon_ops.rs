use pengvin_kit::pengvin_mod::hooks::{Memory, Natives};
use pengvin_kit::prelude::{Character, Host, Player};
use serde::{Deserialize, Serialize};
use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

// Scarlett 1.0.2.1, from Menyoo's installed rvas.json. The integer-only calls
// below use the guarded host Win64 bridge; script natives use two-cell ped refs.
const TITLE_TIMESTAMP: u32 = 1_794_606_036;
const ITEM_INFO: usize = 0x0A92_2FC0;
const WEAPON_INFO: usize = 0x0AAE_38B8;
const COMPONENT_INFO: usize = 0x0A92_2F88;
const INFO_BASE: usize = 0x0AB8_3EC0;
const CATALOG_DB: usize = 0x0ABB_75A0;
const INVALID_TX: usize = 0x0AB3_CD80;
const NO_ITEM_ID: usize = 0x0ABB_6900;
const GET_TEXT: usize = 0x010F_BF80;
const LOOKUP_CATALOG: usize = 0x00B1_ED80;
const PED_INVENTORY: usize = 0x050A_B0D0;
const PED_INVENTORY_ALT: usize = 0x004D_D470;
const PED_METAPED: usize = 0x00FE_83B0;
const PED_WEAPON_MGR: usize = 0x051C_ADA0;
const CURRENT_WEAPON: usize = 0x0509_75B0;
const SLOT_WEAPON: usize = 0x006C_11E0;
const HELD_OBJECT: usize = 0x04A9_8E00;
const SCRIPT_HANDLE: usize = 0x002A_6520;
const WEAPON_OBJECT_COMPONENT: usize = 0x0523_F870;
const WEAPON_COMPONENT: usize = 0x0505_0850;
const DEGRADATION_VTABLE: usize = 0x061F_B550;
const WEAR_SETTERS: [usize; 3] = [0x04A9_8D90, 0x04AA_2480, 0x04A9_8E70];
const WEAPON_ADD: usize = 0x02EE_4C60;
const WEAPON_AMMO_ADD: usize = 0x02EE_4FF0;
const CREATE_BATCH: usize = 0x02EC_2410;
const ADD_WEAPON_TO_BATCH: usize = 0x0101_1FB0;
const SUBMIT_BATCH: usize = 0x00DA_ABA0;
const INV_READY: usize = 0x0012_9270;
const FIND_SLOTS: usize = 0x008F_8C70;
const MAKE_CHANGE: usize = 0x02EB_A520;
const ADD_CHANGE: usize = 0x015A_4F20;
const FREE_CHANGE: usize = 0x00BF_E920;
const COMMIT_TX: usize = 0x00DA_ABA0;
const FREE_MEMORY: usize = 0x04D9_C130;
const QUIET_ITEM_REASON: u32 = 0xE4DF_46D5;
const INV_GET_ID_FROM_PED: u64 = 0x5C09_919C_EC2D_CB5D;
const INV_GET_GUID_FROM_ITEMID: u64 = 0xE7A3_7576_7792_02C1;
const INV_GET_ITEM: u64 = 0x3B54_6F76_68FF_1710;
const INV_GET_ITEM_CHILD: u64 = 0xD4C7_C4BB_3265_B7A0;
const CHARACTER_ITEM: u32 = 0x4F31_C2D3;
const WEAPON_LOCKER_ITEM: u32 = 0x7A2B_BA25;
const CHARACTER_SLOT_JASON: u32 = 0xD07C_7F8D;
const CHARACTER_SLOT_LUCIA: u32 = 0xDEA7_1BFA;
const SET_AMMO_INDEX: usize = 0x012E_0B90;
const SET_CLIP: usize = 0x00DF_A360;
const GET_ATTACH_COMPONENT: usize = 0x04F3_9FD0;
const ATTACH_LIST_ADD: usize = 0x0255_1070;
const ATTACH_LIST_REMOVE: usize = 0x0255_1150;
const APPLY_ATTACH_LIST: usize = 0x03B1_6CB0;
const REMOVE_WEAPON_TYPE: usize = 0x04AA_5F00;
const INV_MANAGER: usize = 0x0A92_2BD8;
const LOOKUP_INV_BY_ID: usize = 0x00B4_4D50;
const GET_LINKED_INV: usize = 0x0010_36C0;
const GET_WEAPON_INFO: usize = 0x011F_FE60;
const UNARMED_GROUP: u32 = 0xA00F_C1E4;
const PED_POOL: usize = 0x0ABB_6918;
const POOL_STORAGE: usize = 0x00;
const POOL_ELEM_SIZE: usize = 0x08;
const POOL_MAX_COUNT: usize = 0x0C;
const POOL_FLAGS: usize = 0x28;

const HAS_WEAPON: u64 = 0x770B_D743_7213_4FD0;
const SET_CURRENT: u64 = 0xAB68_83F3_5209_6D4D;
const AMMO_TYPE: u64 = 0xCD94_608B_8015_2C74;
const GET_AMMO: u64 = 0xAA86_B93E_C62D_DFCE;
const MAX_AMMO: u64 = 0x85DF_36CC_23E9_EDD3;
const SET_AMMO: u64 = 0xEE18_9281_A02E_1E0F;
const REASONS: [u64; 3] = [0x0665_32DD, 0xBC94_03C8, 0xE519_1663];
const UNARMED: [u32; 2] = [0x5595_784F, 0xA271_9263];
const CLASSES: [&str; 6] = [
    "Pistols & Sidearms",
    "SMGs",
    "Rifles & Snipers",
    "Shotguns",
    "Heavy & Throwables",
    "Melee",
];
const LOADOUT_LIMIT: usize = 48;
const UNAVAILABLE: &str = "Weapon and inventory operations require Scarlett 1.0.2.1 in gameplay";
const FAULT: &str = "The game's weapon or inventory call failed";
const CATALOG_UNAVAILABLE: &str = "The game's inventory catalog is not ready";
const SLOTS_UNAVAILABLE: &str = "Cannot read all of the player's weapon slots";
const STORAGE_INCOMPLETE: &str = "Could not check all of the character's weapon storage";
const DRAW_FIRST: &str = "Draw a weapon first";
type Op<T> = Result<T, &'static str>;

#[derive(Clone)]
pub(crate) struct Weapon {
    pub hash: u32,
    pub name: String,
    pub category: &'static str,
    direct: bool,
    firearm: bool,
}

pub(crate) struct Attachment {
    pub hash: u32,
    pub name: String,
}

#[repr(align(16))]
struct Aligned<T>(T);

#[repr(C, align(16))]
struct SlotList {
    capacity: u32,
    count: u32,
    data: *mut u8,
    inline: [u8; 4 * 0x38],
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct InfoTable {
    relative: usize,
    offsets: usize,
    count: usize,
}

impl InfoTable {
    fn entries(self, e: Engine) -> impl Iterator<Item = Option<u32>> {
        (0..self.count).map(move |i| e.word(self.offsets + i * 4))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct CatalogTable {
    rows: usize,
    count: usize,
}

#[derive(Clone, Copy)]
struct Engine {
    host: Host,
    mem: Memory,
    base: usize,
    image_end: usize,
}

impl Engine {
    fn open(host: Host) -> Op<Self> {
        let base = host.title_base();
        let length = host.title_image_size() as usize;
        let image_end = base.checked_add(length).ok_or(UNAVAILABLE)?;
        if base == 0
            || length < CATALOG_DB + 8
            || host.title_timestamp() != TITLE_TIMESTAMP
            || !host.natives().on_script_thread()
        {
            return Err(UNAVAILABLE);
        }
        Ok(Self {
            host,
            mem: host.memory(),
            base,
            image_end,
        })
    }

    fn read<const N: usize>(self, addr: usize) -> Option<[u8; N]> {
        let mut out = [0; N];
        self.mem.read(addr, &mut out).then_some(out)
    }

    fn word(self, addr: usize) -> Option<u32> {
        self.read(addr).map(u32::from_le_bytes)
    }
    fn short(self, addr: usize) -> Option<u16> {
        self.read(addr).map(u16::from_le_bytes)
    }
    fn address(self, addr: usize) -> Option<usize> {
        self.read(addr).map(usize::from_le_bytes)
    }
    fn ptr(self, addr: usize) -> Option<usize> {
        self.address(addr).filter(|&p| valid_ptr(p))
    }

    fn call(self, rva: usize, args: &[u64]) -> Op<u64> {
        self.call_address(self.base + rva, args)
    }

    fn call_address(self, addr: usize, args: &[u64]) -> Op<u64> {
        if !(self.base..self.image_end).contains(&addr) {
            return Err(UNAVAILABLE);
        }
        // SAFETY: all call sites use verified 1.0.2.1 signatures on the script tick;
        // dereferenceable arguments are title-validated pointers or live stack buffers.
        unsafe { self.mem.call_win64(addr, args) }.map_err(|_| FAULT)
    }

    fn text(self, hash: u32) -> Option<String> {
        let p = self.call(GET_TEXT, &[hash.into(), 0]).ok()? as usize;
        if !valid_ptr(p) {
            return None;
        }
        let mut bytes = [0u8; 128];
        let mut n = 0;
        while n < bytes.len() {
            // Do not read across a page just to get a short terminated string.
            let address = p + n;
            let size = (bytes.len() - n).min(4096 - (address & 4095));
            if !self.mem.read(address, &mut bytes[n..n + size]) {
                return None;
            }
            if let Some(zero) = bytes[n..n + size].iter().position(|&b| b == 0) {
                let text = std::str::from_utf8(&bytes[..n + zero]).ok()?.trim();
                return (!text.is_empty() && !text.chars().any(char::is_control))
                    .then(|| text.to_owned());
            }
            n += size;
        }
        None
    }

    fn info_source(self, rva: usize, max: usize) -> Op<InfoTable> {
        let relative = self.ptr(self.base + INFO_BASE).ok_or(CATALOG_UNAVAILABLE)?;
        let table = self.ptr(self.base + rva).ok_or(CATALOG_UNAVAILABLE)?;
        let offsets = self.ptr(table + 0x18).ok_or(CATALOG_UNAVAILABLE)?;
        let count = self.word(table + 0x14).ok_or(CATALOG_UNAVAILABLE)? as usize;
        if count > max {
            return Err(CATALOG_UNAVAILABLE);
        }
        Ok(InfoTable {
            relative,
            offsets,
            count,
        })
    }

    fn info_table(self, rva: usize, max: usize) -> Op<impl Iterator<Item = usize>> {
        let table = self.info_source(rva, max)?;
        Ok(table
            .entries(self)
            .flatten()
            .filter(move |&off| off != 0)
            .map(move |off| table.relative + off as usize))
    }

    fn lookup(self, db: usize, function: usize, hash: u32) -> Op<Option<usize>> {
        let db = self.ptr(self.base + db).ok_or(CATALOG_UNAVAILABLE)?;
        let entry = self.call(function, &[db as u64, hash.into()])? as usize;
        Ok(valid_ptr(entry).then_some(entry))
    }

    fn tx(self, tx: u32) -> Op<bool> {
        let invalid = self.word(self.base + INVALID_TX).ok_or(FAULT)?;
        Ok(tx != 0 && tx != invalid)
    }

    fn catalog_source(self) -> Op<CatalogTable> {
        let db = self
            .ptr(self.base + CATALOG_DB)
            .ok_or(CATALOG_UNAVAILABLE)?;
        Ok(CatalogTable {
            rows: self.ptr(db + 0x58).ok_or(CATALOG_UNAVAILABLE)?,
            count: self.short(db + 0x60).ok_or(CATALOG_UNAVAILABLE)? as usize,
        })
    }

    fn catalog_lookup(self, table: CatalogTable) -> Op<HashMap<u32, (usize, bool)>> {
        let mut entries = HashMap::with_capacity(table.count);
        for i in 0..table.count {
            let p = table.rows + i * 0x68;
            let row: [u8; 0x19] = self.read(p).ok_or(CATALOG_UNAVAILABLE)?;
            let key = u32::from_le_bytes(row[0..4].try_into().unwrap());
            let item = u32::from_le_bytes(row[0x10..0x14].try_into().unwrap());
            if item != 0 {
                entries.entry(item).or_insert((p, false));
            }
            if key != 0 {
                entries.insert(key, (p, row[0x18] & 1 == 0));
            }
        }
        Ok(entries)
    }
}

fn valid_ptr(p: usize) -> bool {
    (0x10001..0x0000_8000_0000_0000).contains(&p)
}
fn real_hash(hash: u32) -> bool {
    hash != 0 && !UNARMED.contains(&hash)
}

struct Arsenal {
    e: Engine,
    player: Player,
    ped: usize,
    id: u32,
    manager: OnceCell<Op<usize>>,
}

#[derive(Default)]
struct Carried {
    weapons: Vec<(usize, u32)>,
    complete: bool,
}

impl Arsenal {
    fn open(host: Host, player: Player) -> Op<Self> {
        let e = Engine::open(host)?;
        let ped = crate::stock_stats::exact_player_ped(host, player)?;
        let id = e.word(ped + 0x9C).ok_or("Player entity ID unavailable")?;
        Ok(Self {
            e,
            player,
            ped,
            id,
            manager: OnceCell::new(),
        })
    }

    fn require_metaped(&self) -> Op<()> {
        valid_ptr(self.e.call(PED_METAPED, &[self.id.into()])? as usize)
            .then_some(())
            .ok_or("The current character cannot carry weapons")
    }

    fn inventory(&self, getter: usize) -> Op<Option<usize>> {
        let p = self.e.call(getter, &[self.id.into()])? as usize;
        Ok(valid_ptr(p).then_some(p))
    }

    fn inventory_for_weapons(&self) -> Op<usize> {
        self.inventory(PED_INVENTORY_ALT)?
            .ok_or("Player weapon inventory is not ready")
    }

    fn manager(&self) -> Op<usize> {
        *self.manager.get_or_init(|| {
            let p = self.e.call(PED_WEAPON_MGR, &[self.id.into()])? as usize;
            valid_ptr(p)
                .then_some(p)
                .ok_or("Player weapon wheel is not ready")
        })
    }

    fn current(&self, manager: usize) -> Op<usize> {
        Ok(self
            .e
            .call(CURRENT_WEAPON, &[(manager + 0x1410) as u64, 0])? as usize)
    }

    fn read_weapon_hash(&self, weapon: usize) -> Option<u32> {
        let item_info = self.e.ptr(weapon + 0x28)?;
        self.e.word(item_info + 0x20)
    }

    fn weapon_hash(&self, weapon: usize) -> Option<u32> {
        self.read_weapon_hash(weapon).filter(|&h| real_hash(h))
    }

    fn active(&self) -> Op<usize> {
        let p = self.current(self.manager()?)?;
        (valid_ptr(p) && self.weapon_hash(p).is_some())
            .then_some(p)
            .ok_or(DRAW_FIRST)
    }

    fn carried(&self) -> Op<Carried> {
        const MAX_SLOTS: usize = 32;
        let mgr = self.manager()?;
        let count = self.e.short(mgr + 0x1490).ok_or(SLOTS_UNAVAILABLE)? as usize;
        let mut carried = Carried {
            weapons: Vec::with_capacity(8),
            complete: count <= MAX_SLOTS,
        };
        let mut record = |p| {
            if p == 0 || carried.weapons.iter().any(|&(ptr, _)| ptr == p) {
                return;
            }
            match valid_ptr(p).then(|| self.read_weapon_hash(p)).flatten() {
                Some(hash) if real_hash(hash) => carried.weapons.push((p, hash)),
                Some(_) => (),
                None => carried.complete = false,
            }
        };
        record(self.current(mgr)?);
        if count != 0 {
            let slots = self.e.ptr(mgr + 0x1488).ok_or(SLOTS_UNAVAILABLE)?;
            let mut readable = true;
            for i in 0..count.min(MAX_SLOTS) {
                match self.e.address(slots + i * 8) {
                    Some(0) => (),
                    Some(slot) if valid_ptr(slot) => {
                        record(self.e.call(SLOT_WEAPON, &[slot as u64])? as usize);
                    }
                    _ => readable = false,
                }
            }
            carried.complete &= readable;
        }
        Ok(carried)
    }

    fn has(&self, hash: u32) -> Op<bool> {
        let [a, b] = self.player.cells();
        // SAFETY: SDK Weapon::ped_has signature (ped, hash, int, BOOL).
        unsafe {
            self.natives()
                .call::<1>(HAS_WEAPON, &[a, b, hash.into(), 0, 0])
        }
        .map(|[value]| value as u8 != 0)
        .ok_or("Weapon ownership unavailable")
    }

    fn equip_known(&self, hash: u32) -> Op<bool> {
        let [a, b] = self.player.cells();
        // SAFETY: SDK Weapon::equip signature. SkipCanEquip=1 and reason=0 are
        // Menyoo's direct-draw arguments (select-only is false).
        if !unsafe {
            self.natives()
                .call_void(SET_CURRENT, &[a, b, hash.into(), 1, 0, 0, 1, 0])
        } {
            return Err("The game refused to equip this weapon");
        }
        Ok(self.player.weapon() == Some(hash))
    }

    fn natives(&self) -> Natives {
        self.e.host.natives()
    }

    fn ammo_type(&self, hash: u32) -> Op<Option<u32>> {
        let [a, b] = self.player.cells();
        // SAFETY: live ped cells and the 32-bit equipped/carried weapon key.
        unsafe { self.natives().call::<1>(AMMO_TYPE, &[a, b, hash.into()]) }
            .map(|[result]| Some(result as u32).filter(|&h| h != 0))
            .ok_or("Could not resolve the weapon's ammunition type")
    }

    fn reserve(&self, ammo: u32) -> Op<u32> {
        let [a, b] = self.player.cells();
        // SAFETY: vi-natives GET_PED_AMMO_BY_TYPE, 3 cells including the ped.
        unsafe { self.natives().call::<1>(GET_AMMO, &[a, b, ammo.into()]) }
            .map(|[value]| (value as i32).max(0) as u32)
            .ok_or("Could not read reserve ammo")
    }

    fn cap(&self, hash: u32) -> Op<Option<u32>> {
        let [a, b] = self.player.cells();
        let mut count = 0i32;
        // SAFETY: 1.0.2.1 GET_MAX_AMMO takes a writable i32 before the weapon hash.
        let [ok] = unsafe {
            self.natives()
                .call::<1>(MAX_AMMO, &[a, b, (&raw mut count) as u64, hash.into()])
        }
        .ok_or("Could not read reserve ammo capacity")?;
        Ok((ok as u8 != 0 && count > 0).then_some(count as u32))
    }

    fn set_reserve(&self, ammo: u32, qty: u32) -> Op<()> {
        let [a, b] = self.player.cells();
        // SAFETY: SET_PED_AMMO_BY_TYPE uses a live ped, 32-bit key/count, and trailing zero.
        unsafe {
            self.natives()
                .call_void(SET_AMMO, &[a, b, ammo.into(), qty.into(), 0])
        }
        .then_some(())
        .ok_or("The game refused the reserve ammo update")
    }

    fn fill_clips(&self) -> Op<usize> {
        let mut filled = 0;
        for (p, _) in self.carried()?.weapons {
            if let Some(max) = self.e.word(p + 0x11A0).filter(|&n| (1..=999).contains(&n)) {
                self.e.call(SET_CLIP, &[p as u64, max.into(), u64::MAX])?;
                filled += 1;
            }
        }
        Ok(filled)
    }

    fn add_ammo(&self, inventory: usize, hash: u32) -> Op<bool> {
        for reason in REASONS {
            let mut tx = 0u32;
            // Same native capacity-capped top-up as Menyoo, including throwable stacks.
            self.e.call(
                WEAPON_AMMO_ADD,
                &[
                    (inventory + 0x190) as u64,
                    (&raw mut tx) as u64,
                    hash.into(),
                    999,
                    reason,
                ],
            )?;
            if self.e.tx(tx)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn add_weapon(&self, inv: usize, hash: u32) -> Op<bool> {
        let vtable = self
            .e
            .ptr(inv)
            .ok_or("Player weapon inventory has no vtable")?;
        let get_id = self
            .e
            .ptr(vtable + 8)
            .ok_or("Player weapon inventory ID unavailable")?;
        let id = self.e.call_address(get_id, &[inv as u64])? as u32;
        let mut desc = Aligned([0u8; 0x90]);
        let callback = Aligned([0u8; 0x110]);
        for (offset, value) in [
            (0x28, 1u32),
            (0x2C, 1),
            (0x64, hash),
            (0x70, REASONS[2] as u32),
            (0x78, 0xA121_2100),
            (0x7C, 2),
        ] {
            desc.0[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        // Use item-info key +0x64, not the ghost-producing raw weapon key +0x60.
        // On-person first, then the engine's own overflow route when holsters are full.
        for target in [id, 0]
            .into_iter()
            .enumerate()
            .filter_map(|(i, id)| (i != 0 || id != 0).then_some(id))
        {
            desc.0[0x6C..0x70].copy_from_slice(&target.to_le_bytes());
            let mut tx = 0u32;
            self.e.call(
                WEAPON_ADD,
                &[
                    (inv + 0x190) as u64,
                    (&raw mut tx) as u64,
                    desc.0.as_ptr() as u64,
                    callback.0.as_ptr() as u64,
                ],
            )?;
            if self.e.tx(tx)? && tx & 0xFF00 != 0 {
                return Ok(true);
            }
        }
        self.add_weapon_batch(inv, hash)
    }

    fn add_weapon_batch(&self, inv: usize, hash: u32) -> Op<bool> {
        let reason = REASONS[0];
        let mut batch = self.e.call(CREATE_BATCH, &[inv as u64, reason, 0, 0])?;
        if !valid_ptr(batch as usize) {
            return Ok(false);
        }
        let mut desc = [0u64; 6];
        desc[3] = u64::from(hash) << 32; // CLoadOutWeapon::weapon_hash32 at +0x1C.
        let mut entry = Aligned([0u8; 0x20]);
        let added = self.e.call(
            ADD_WEAPON_TO_BATCH,
            &[
                desc.as_ptr() as u64,
                self.ped as u64,
                0,
                entry.0.as_mut_ptr() as u64,
                batch,
                1,
                reason,
            ],
        );
        let mut tx = 0u32;
        // Submit also releases the title-owned batch, even when its item could not be added.
        let submitted = self.e.call(
            SUBMIT_BATCH,
            &[inv as u64, (&raw mut tx) as u64, (&raw mut batch) as u64],
        );
        added?;
        submitted?;
        self.e.tx(tx)
    }

    fn add_item(&self, hash: u32, qty: u32) -> Op<bool> {
        let inv = self
            .inventory(PED_INVENTORY)?
            .or(self.inventory(PED_INVENTORY_ALT)?)
            .ok_or("Player inventory is not ready")?;
        let id = self.e.word(inv + 0x0C).ok_or(FAULT)?;
        let storage = self
            .e
            .read::<8>(inv + 0x10)
            .map(u64::from_le_bytes)
            .ok_or(FAULT)?;
        let query = self
            .e
            .ptr(inv + 0x198)
            .ok_or("Player inventory transaction query is not ready")?;
        let invalid = self.e.word(self.e.base + INVALID_TX).ok_or(FAULT)?;
        let mut tx_id = 0u32;
        let mut granted = false;
        let qty = qty.min(25);
        let preferred =
            character_node_guid(self.e.host.natives(), self.player, self.player.character())
                .map(|[a, b]| ([a, b], [a.rotate_left(32), b.rotate_left(32)]));
        let base = self.e.base;
        let guard = self.e.host.memory_ext();
        guard
            .run_guarded(|| unsafe {
                type ReadyFn = unsafe extern "win64" fn(u32, u64) -> u32;
                type NewTransactionFn = unsafe extern "win64" fn(u64, u32, u8, u32) -> u64;
                type FindSlotsFn =
                    unsafe extern "win64" fn(u64, u32, i64, *mut SlotList, u64, u64) -> u8;
                type MakeChangeFn = unsafe extern "win64" fn(
                    *mut u8,
                    u32,
                    i64,
                    *const u8,
                    u32,
                    u8,
                    u32,
                    *const u8,
                    u64,
                    u8,
                );
                type AddChangeFn = unsafe extern "win64" fn(u64, *const u8, u8);
                type FreeChangeFn = unsafe extern "win64" fn(*mut u8);
                type CommitFn = unsafe extern "win64" fn(u64, *mut u32, *mut u64);
                type FreeMemoryFn = unsafe extern "win64" fn(*mut u8);
                let ready: ReadyFn = std::mem::transmute(base + INV_READY);
                let new_transaction: NewTransactionFn = std::mem::transmute(base + CREATE_BATCH);
                let find_slots: FindSlotsFn = std::mem::transmute(base + FIND_SLOTS);
                let make_change: MakeChangeFn = std::mem::transmute(base + MAKE_CHANGE);
                let add_change: AddChangeFn = std::mem::transmute(base + ADD_CHANGE);
                let free_change: FreeChangeFn = std::mem::transmute(base + FREE_CHANGE);
                let commit: CommitFn = std::mem::transmute(base + COMMIT_TX);
                let free_memory: FreeMemoryFn = std::mem::transmute(base + FREE_MEMORY);
                if ready(id, storage) == 0 {
                    return;
                }
                let query = query as u64;
                let tx = new_transaction(query, QUIET_ITEM_REASON, 0, 0);
                if tx == 0 {
                    return;
                }
                let mut added = 0u32;
                let mut empty_id = Aligned([0u8; 16]);
                std::ptr::copy_nonoverlapping(
                    (base + NO_ITEM_ID) as *const u8,
                    empty_id.0.as_mut_ptr(),
                    16,
                );
                for _ in 0..qty {
                    let mut slots = SlotList {
                        capacity: 4,
                        count: 0,
                        data: std::ptr::null_mut(),
                        inline: [0u8; 4 * 0x38],
                    };
                    slots.data = slots.inline.as_mut_ptr();
                    let found = find_slots(query, hash, 1, &mut slots, 0, 0) != 0;
                    let mut slot_copy = Aligned([0u8; 0x38]);
                    let mut fallback_copy = Aligned([0u8; 0x38]);
                    let mut slot_id = 0u32;
                    let mut fallback_id = 0u32;
                    if found && !slots.data.is_null() {
                        let limit = slots.count.min(slots.capacity).min(8) as usize;
                        for index in 0..limit {
                            let slot = slots.data.add(index * 0x38);
                            let owner_lo = (slot as *const u64).read_unaligned();
                            let owner_hi = (slot.add(8) as *const u64).read_unaligned();
                            let fits = (slot.add(0x20) as *const i64).read_unaligned();
                            let id_value = (slot.add(0x30) as *const u32).read_unaligned();
                            if id_value == 0 || owner_lo == 0 || owner_hi == 0 || fits <= 0 {
                                continue;
                            }
                            let mine = preferred.is_some_and(|(raw, swapped)| {
                                (owner_lo == raw[0] && owner_hi == raw[1])
                                    || (owner_lo == swapped[0] && owner_hi == swapped[1])
                            });
                            if mine {
                                std::ptr::copy_nonoverlapping(slot, slot_copy.0.as_mut_ptr(), 0x38);
                                slot_id = id_value;
                                break;
                            }
                            if fallback_id == 0 {
                                std::ptr::copy_nonoverlapping(
                                    slot,
                                    fallback_copy.0.as_mut_ptr(),
                                    0x38,
                                );
                                fallback_id = id_value;
                            }
                        }
                    }
                    if slot_id == 0 && fallback_id != 0 {
                        slot_copy.0.copy_from_slice(&fallback_copy.0);
                        slot_id = fallback_id;
                    }
                    if !slots.data.is_null() && slots.data != slots.inline.as_mut_ptr() {
                        free_memory(slots.data);
                    }
                    if slot_id == 0 {
                        break;
                    }
                    let mut change = Aligned([0u8; 0x200]);
                    make_change(
                        change.0.as_mut_ptr(),
                        hash,
                        1,
                        slot_copy.0.as_ptr(),
                        slot_id,
                        0,
                        QUIET_ITEM_REASON,
                        empty_id.0.as_ptr(),
                        0,
                        1,
                    );
                    add_change(tx, change.0.as_ptr(), 0);
                    free_change(change.0.as_mut_ptr());
                    added += 1;
                }
                if added != 0 {
                    let changes = *((tx + 0x16C) as *const u32);
                    if changes != 0 {
                        let mut commit_tx = tx;
                        commit(query, &mut tx_id, &mut commit_tx);
                        granted = true;
                    } else {
                        let vtable = *(tx as *const *const usize);
                        let delete: unsafe extern "win64" fn(u64, u32) =
                            std::mem::transmute(*vtable.add(3));
                        delete(tx, 1);
                    }
                } else {
                    let vtable = *(tx as *const *const usize);
                    let delete: unsafe extern "win64" fn(u64, u32) =
                        std::mem::transmute(*vtable.add(3));
                    delete(tx, 1);
                }
            })
            .map_err(|_| FAULT)?;
        Ok(granted && tx_id != 0 && tx_id != invalid)
    }

    fn held_object(&self) -> Op<Option<usize>> {
        let handle = Aligned(self.player.cells());
        let p = self.e.call(HELD_OBJECT, &[handle.0.as_ptr() as u64])? as usize;
        Ok(valid_ptr(p).then_some(p))
    }
}

fn category(group: u32, kind: u32, firearm: bool, name: &str) -> &'static str {
    let lower = name.to_ascii_lowercase();
    if [
        " bite",
        " maul",
        " kick",
        " antler",
        " venom",
        "animal attack",
        "cougar attack",
        "tank cannon",
        "turret",
        "water cannon",
        "manure spray",
    ]
    .iter()
    .any(|s| lower.contains(s))
        || matches!(lower.as_str(), "missile" | "missiles" | "rockets")
    {
        return "Vehicle & Special";
    }
    if !["bat", "club", "racket", "cue"]
        .iter()
        .any(|s| lower.contains(s))
        && [
            "football",
            "basketball",
            "volleyball",
            "soccer",
            "rugby",
            "beach ball",
            "baseball",
            "softball",
            "tennis ball",
            "golf ball",
            "frisbee",
            "disc",
            "easter egg",
            "snowball",
            "water balloon",
            "toy",
        ]
        .iter()
        .any(|s| lower.contains(s))
    {
        return "Props & Toys";
    }
    match group {
        0x18D5_FA97 | 0xBE5B_8969 | 0x2926_8262 => CLASSES[0],
        0xC6E9_A5C5 => CLASSES[1],
        0x39D5_C192 | 0xB7BB_D827 | 0x451B_04BC | 0xDC8F_B3E9 => CLASSES[2],
        0x3343_1399 => CLASSES[3],
        0xA27A_4F9F | 0x9928_27F7 | 0x5C4C_5883 | 0xB5FD_67CD => CLASSES[4],
        0xD493_21D4 | 0xA00F_C1E4 => CLASSES[5],
        _ if kind == 4 => CLASSES[4],
        _ if !firearm => CLASSES[5],
        _ if kind == 2 => CLASSES[0],
        _ => CLASSES[2],
    }
}

type WeaponNames = HashMap<String, String>;

#[derive(Default)]
struct TitleCache {
    base: usize,
    names: Option<CachedNames>,
    catalog: Option<Rc<CatalogSnapshot>>,
}

struct CachedNames {
    names: Option<Rc<WeaponNames>>,
    retry_at: Instant,
}

thread_local! {
    static TITLE_CACHE: RefCell<TitleCache> = RefCell::default();
}

fn title_cache<T>(base: usize, access: impl FnOnce(&mut TitleCache) -> T) -> T {
    TITLE_CACHE.with_borrow_mut(|cache| {
        if cache.base != base {
            *cache = TitleCache {
                base,
                ..TitleCache::default()
            };
        }
        access(cache)
    })
}

fn weapon_names(e: Engine) -> Option<Rc<WeaponNames>> {
    if let Some(names) = title_cache(e.base, |cache| {
        cache
            .names
            .as_ref()
            .filter(|entry| entry.names.is_some() || Instant::now() < entry.retry_at)
            .map(|entry| entry.names.clone())
    }) {
        return names;
    }
    #[derive(Deserialize)]
    struct Names {
        weapons: WeaponNames,
    }
    let data = Path::new(e.host.data_dir());
    let title = Path::new(e.host.title_dir());
    let mods = Path::new(e.host.mod_dir());
    let names = [
        data.join("names.json"),
        mods.join("menyooStuff/names.json"),
        title.join("mods/menyooStuff/names.json"),
    ]
    .into_iter()
    .filter_map(|path| fs::read_to_string(path).ok())
    .find_map(|text| serde_json::from_str::<Names>(text.trim_start_matches('\u{feff}')).ok())
    .map(|value| Rc::new(value.weapons));
    title_cache(e.base, |cache| {
        cache.names = Some(CachedNames {
            names: names.clone(),
            retry_at: Instant::now() + Duration::from_secs(1),
        });
    });
    names
}

#[derive(Clone, Copy)]
struct RawCatalogRow {
    hash: u32,
    item: usize,
    info: usize,
    cat: Option<usize>,
    group: u32,
    kind: u32,
    firearm: bool,
    direct: bool,
}

fn plausible_text_hash(hash: u32) -> bool {
    if hash < 0x0001_0000 || hash == u32::MAX {
        return false;
    }
    let top = hash & 0x7F80_0000;
    !((0x3B80_0000..=0x4480_0000).contains(&top) && (hash & 0x0000_FFFF) == 0)
}

fn cached_text(e: Engine, hash: u32, cache: &mut HashMap<u32, Option<String>>) -> Option<String> {
    if let Some(text) = cache.get(&hash) {
        return text.clone();
    }
    let text = e.text(hash);
    cache.insert(hash, text.clone());
    text
}

fn calibrate_text_offsets(
    e: Engine,
    samples: &[usize],
    byte_len: usize,
    cache: &mut HashMap<u32, Option<String>>,
) -> Vec<usize> {
    let sample_n = samples.len().min(16);
    if sample_n == 0 {
        return Vec::new();
    }
    let mut hits = HashMap::<usize, (usize, HashSet<String>)>::new();
    for &p in &samples[..sample_n] {
        for off in (0..byte_len).step_by(4) {
            if let Some(hash) = e.word(p + off)
                && plausible_text_hash(hash)
                && let Some(name) = cached_text(e, hash, cache)
            {
                let entry = hits.entry(off).or_default();
                entry.0 += 1;
                entry.1.insert(name);
            }
        }
    }
    let mut ranked: Vec<(usize, usize, usize)> = hits
        .into_iter()
        .map(|(off, (hits, unique))| (off, hits, unique.len()))
        .filter(|&(_, hits, unique)| hits >= 2 || (sample_n <= 4 && unique >= 1))
        .collect();
    ranked.sort_by(|a, b| {
        b.2.cmp(&a.2)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| a.0.cmp(&b.0))
    });
    ranked.truncate(3);
    ranked.into_iter().map(|(off, _, _)| off).collect()
}

fn title_case_weapon_name(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut cap_next = true;
    for ch in raw.chars() {
        if ch == '_' || ch == '-' || ch == ' ' {
            out.push(' ');
            cap_next = true;
        } else if cap_next {
            out.push(ch.to_ascii_uppercase());
            cap_next = false;
        } else {
            out.push(ch.to_ascii_lowercase());
        }
    }
    out
}

fn inline_weapon_name(e: Engine, ptr: usize) -> Option<String> {
    let buf: [u8; 0x90] = e.read(ptr)?;
    for off in (0..0x78usize).step_by(4) {
        if !buf[off].is_ascii_alphabetic() {
            continue;
        }
        let mut len = 0usize;
        let mut ok = true;
        while off + len < buf.len() && len < 26 {
            let b = buf[off + len];
            if b == 0 {
                break;
            }
            if b.is_ascii_alphanumeric() || b == b'_' || b == b'-' {
                len += 1;
            } else {
                ok = false;
                break;
            }
        }
        if ok && (4..=24).contains(&len) && off + len < buf.len() && buf[off + len] == 0 {
            let s = std::str::from_utf8(&buf[off..off + len]).ok()?;
            let upper = s.to_ascii_uppercase();
            if upper.starts_with("WEAPON_") && s.len() >= 7 {
                return Some(title_case_weapon_name(&s[7..]));
            }
            if upper.starts_with("W_") && s.len() >= 2 {
                return Some(title_case_weapon_name(&s[2..]));
            }
        }
    }
    None
}

fn resolve_catalog_name(
    e: Engine,
    row: &RawCatalogRow,
    names: Option<&WeaponNames>,
    catalog_offsets: &[usize],
    item_offsets: &[usize],
    info_offsets: &[usize],
    cache: &mut HashMap<u32, Option<String>>,
) -> (String, Option<u32>) {
    for (ptr, offsets) in [
        (row.cat, catalog_offsets),
        (Some(row.item), item_offsets),
        (Some(row.info), info_offsets),
    ] {
        let Some(ptr) = ptr else { continue };
        for &off in offsets {
            if let Some(hash) = e.word(ptr + off)
                && let Some(name) = cached_text(e, hash, cache)
            {
                return (name, Some(hash));
            }
        }
    }
    if let Some(name) = cached_text(e, row.hash, cache) {
        return (name, Some(row.hash));
    }
    let key = format!("0x{:08x}", row.hash);
    if let Some(name) = names.and_then(|names| names.get(&key)) {
        return (name.clone(), None);
    }
    if let Some(name) = inline_weapon_name(e, row.item).or_else(|| inline_weapon_name(e, row.info))
    {
        return (name, None);
    }
    (
        format!("{} [{key}]", if row.firearm { "Firearm" } else { "Weapon" }),
        None,
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct CatalogSources {
    store: CatalogTable,
    weapons: InfoTable,
    items: InfoTable,
}

struct CatalogSnapshot {
    sources: CatalogSources,
    rows: Vec<Weapon>,
    complete: bool,
    text_probe: Option<(u32, String)>,
    refresh_at: Instant,
}

fn catalog_rows(e: Engine) -> Op<Rc<CatalogSnapshot>> {
    let sources = CatalogSources {
        store: e.catalog_source()?,
        weapons: e.info_source(WEAPON_INFO, 32_768)?,
        items: e.info_source(ITEM_INFO, 32_768)?,
    };
    // The addresses are only a generation check. The cached rows own all
    // their data, and the player, manager and inventories are resolved live.
    if let Some(cached) = title_cache(e.base, |cache| cache.catalog.clone())
        && cached.sources == sources
        && Instant::now() < cached.refresh_at
        && cached
            .text_probe
            .as_ref()
            .is_none_or(|(hash, text)| e.text(*hash).as_ref() == Some(text))
    {
        return Ok(cached);
    }

    let store = e.catalog_lookup(sources.store)?;
    let names = weapon_names(e);
    let mut complete =
        sources.store.count != 0 && sources.weapons.count != 0 && sources.items.count != 0;
    let mut seen = HashSet::new();
    let mut raw = Vec::new();
    for (table, primary) in [(sources.weapons, true), (sources.items, false)] {
        for off in table.entries(e) {
            let off = off.ok_or(CATALOG_UNAVAILABLE)?;
            if off == 0 {
                continue;
            }
            let item = table.relative + off as usize;
            let hash = e.word(item + 0x20).ok_or(CATALOG_UNAVAILABLE)?;
            if !real_hash(hash) || seen.contains(&hash) {
                continue;
            }
            let cat = store.get(&hash).copied();
            if !primary && cat.is_none() {
                continue;
            }
            let Some(info) = e.address(item + 0x28) else {
                complete = false;
                continue;
            };
            if !valid_ptr(info) {
                continue;
            }
            let Some(data) = e.address(info + 0x10) else {
                complete = false;
                continue;
            };
            if !valid_ptr(data) {
                continue;
            }
            let group = e.word(data + 0x2C);
            let kind = e.word(data + 0x30);
            let ammo_count = e.short(info + 0x118);
            complete &= !primary || (group.is_some() && kind.is_some() && ammo_count.is_some());
            let ammo_count = ammo_count.unwrap_or(0);
            let mode = (1..=32)
                .contains(&ammo_count)
                .then(|| e.ptr(info + 0x110).and_then(|modes| e.ptr(modes)))
                .flatten();
            let firearm = mode
                .and_then(|p| e.ptr(p + 0x30))
                .and_then(|p| e.word(p + 0x20))
                .is_some_and(|h| h != 0);
            if firearm
                && cat.is_none()
                && !mode
                    .and_then(|p| e.ptr(p + 0x10))
                    .and_then(|p| e.word(p + 0x18))
                    .map(f32::from_bits)
                    .is_some_and(|d| d.is_finite() && d > 0.0)
            {
                continue;
            }
            if !firearm
                && cat.is_none()
                && !matches!(e.word(data + 0x28), Some(1..=64))
                && !names
                    .as_ref()
                    .is_some_and(|names| names.contains_key(&format!("0x{hash:08x}")))
            {
                continue;
            }
            seen.insert(hash);
            raw.push(RawCatalogRow {
                hash,
                item,
                info,
                cat: cat.map(|(ptr, _)| ptr),
                group: group.unwrap_or(0),
                kind: kind.unwrap_or(u32::MAX),
                firearm,
                direct: cat.is_some_and(|(_, direct)| direct),
            });
        }
    }
    let mut text_cache = HashMap::new();
    let catalog_samples: Vec<usize> = raw.iter().filter_map(|row| row.cat).take(16).collect();
    let item_samples: Vec<usize> = raw.iter().map(|row| row.item).take(16).collect();
    let info_samples: Vec<usize> = raw.iter().map(|row| row.info).take(16).collect();
    let catalog_offsets = calibrate_text_offsets(e, &catalog_samples, 0x68, &mut text_cache);
    let item_offsets = calibrate_text_offsets(e, &item_samples, 0xA0, &mut text_cache);
    let info_offsets = calibrate_text_offsets(e, &info_samples, 0xA0, &mut text_cache);
    let mut weapons = Vec::with_capacity(raw.len());
    let mut text_probe = None;
    let mut has_fallback_name = false;
    for row in raw {
        let (name, text_hash) = resolve_catalog_name(
            e,
            &row,
            names.as_deref(),
            &catalog_offsets,
            &item_offsets,
            &info_offsets,
            &mut text_cache,
        );
        if let Some(hash) = text_hash {
            if text_probe.is_none() {
                text_probe = Some((hash, name.clone()));
            }
        } else {
            has_fallback_name = true;
        }
        let category = category(row.group, row.kind, row.firearm, &name);
        if category == "Vehicle & Special" {
            continue;
        }
        weapons.push(Weapon {
            hash: row.hash,
            name,
            category,
            direct: row.direct,
            firearm: row.firearm,
        });
    }
    weapons.sort_unstable_by(|a, b| {
        b.direct
            .cmp(&a.direct)
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.hash.cmp(&b.hash))
    });
    complete &= !weapons.is_empty();
    // Refresh fallback labels even if the sampled string stays unchanged.
    // During startup the text database may not resolve any strings yet.
    let retry = match (text_probe.is_some(), has_fallback_name) {
        (false, _) => 1,
        (true, true) => 10,
        (true, false) => 60,
    };
    let snapshot = Rc::new(CatalogSnapshot {
        sources,
        rows: weapons,
        complete,
        text_probe,
        refresh_at: Instant::now() + Duration::from_secs(retry),
    });
    if complete {
        title_cache(e.base, |cache| cache.catalog = Some(Rc::clone(&snapshot)));
    }
    Ok(snapshot)
}

pub(crate) fn catalog(host: Host) -> Op<Vec<Weapon>> {
    Ok(catalog_rows(Engine::open(host)?)?.rows.clone())
}

fn owned_rows(arsenal: &Arsenal, rows: &[Weapon]) -> Op<Vec<Weapon>> {
    let carried = arsenal.carried().unwrap_or_default();
    owned_rows_with_storage(arsenal, rows, &[], &carried.weapons)
}

fn owned_rows_with_storage(
    arsenal: &Arsenal,
    rows: &[Weapon],
    stored: &[u32],
    carried: &[(usize, u32)],
) -> Op<Vec<Weapon>> {
    let extra_hashes = || {
        stored
            .iter()
            .copied()
            .chain(carried.iter().map(|&(_, hash)| hash))
    };
    let mut extras: HashSet<_> = extra_hashes().collect();
    let mut owned = Vec::new();
    for row in rows {
        if extras.remove(&row.hash) || arsenal.has(row.hash)? {
            owned.push(row.clone());
        }
    }
    let names = OnceCell::new();
    // Keep known weapons even if their metadata is missing from the catalog.
    for hash in extra_hashes() {
        if !extras.remove(&hash) {
            continue;
        }
        let carried_ptr = carried
            .iter()
            .find_map(|&(p, key)| (key == hash).then_some(p));
        let name = arsenal
            .e
            .text(hash)
            .or_else(|| {
                names
                    .get_or_init(|| weapon_names(arsenal.e))
                    .as_ref()
                    .and_then(|names| names.get(&format!("0x{hash:08x}")).cloned())
            })
            .or_else(|| {
                carried_ptr.and_then(|p| {
                    arsenal
                        .e
                        .ptr(p + 0x28)
                        .and_then(|item_info| inline_weapon_name(arsenal.e, item_info))
                })
            })
            .unwrap_or_else(|| format!("Weapon [0x{hash:08x}]"));
        let firearm = carried_ptr
            .and_then(|p| arsenal.e.word(p + 0x11A0))
            .is_some_and(|n| n > 0);
        let data = carried_ptr.and_then(|p| {
            arsenal
                .e
                .ptr(p + 0x28)
                .and_then(|i| arsenal.e.ptr(i + 0x28))
                .and_then(|i| arsenal.e.ptr(i + 0x10))
        });
        let group = data.and_then(|p| arsenal.e.word(p + 0x2C)).unwrap_or(0);
        let kind = data
            .and_then(|p| arsenal.e.word(p + 0x30))
            .unwrap_or(u32::MAX);
        let category = category(group, kind, firearm, &name);
        owned.push(Weapon {
            hash,
            name,
            category,
            direct: false,
            firearm,
        });
    }
    Ok(owned)
}

struct StorageBudget {
    calls: usize,
    groups: usize,
    complete: bool,
}

impl StorageBudget {
    fn new() -> Self {
        // Shared across the character tree, ped pool and all inventory tables.
        Self {
            calls: 4096,
            groups: 4096,
            complete: true,
        }
    }

    fn spend_calls(&mut self, calls: usize) -> bool {
        let Some(left) = self.calls.checked_sub(calls) else {
            self.complete = false;
            return false;
        };
        self.calls = left;
        true
    }

    fn call(&mut self, e: Engine, rva: usize, args: &[u64]) -> Option<u64> {
        if !self.spend_calls(1) {
            return None;
        }
        let result = e.call(rva, args).ok();
        self.complete &= result.is_some();
        result
    }

    fn group(&mut self) -> bool {
        let Some(left) = self.groups.checked_sub(1) else {
            self.complete = false;
            return false;
        };
        self.groups = left;
        true
    }
}

struct StorageScan {
    budget: StorageBudget,
    inventories: HashSet<usize>,
    weapons: WeaponScan,
}

#[derive(Default)]
struct WeaponScan {
    weapon_info: HashMap<u32, bool>,
    hashes: Vec<u32>,
}

struct StoredWeapons {
    hashes: Vec<u32>,
    complete: bool,
}

impl WeaponScan {
    fn record(&mut self, e: Engine, budget: &mut StorageBudget, hash: u32, confirmed: bool) {
        match self.weapon_info.get(&hash) {
            Some(true) => return,
            Some(false) if !confirmed => return,
            _ => (),
        }
        let is_weapon = if confirmed {
            true
        } else {
            let Some(ptr) = budget.call(e, GET_WEAPON_INFO, &[u64::from(hash)]) else {
                return;
            };
            valid_ptr(ptr as usize)
        };
        if is_weapon {
            if self.hashes.len() >= 128 {
                budget.complete = false;
                return;
            }
            self.hashes.push(hash);
        }
        self.weapon_info.insert(hash, is_weapon);
    }
}

impl StorageScan {
    fn inventory(&mut self, e: Engine, inv: usize) {
        if self.inventories.contains(&inv) {
            return;
        }
        if self.inventories.len() >= 512 {
            self.budget.complete = false;
            return;
        }
        self.inventories.insert(inv);
        let Some((inner, groups)) = e
            .ptr(inv + 0x10)
            .and_then(|inner| e.word(inner + 0x60).map(|n| (inner, n)))
        else {
            self.budget.complete = false;
            return;
        };
        if groups == 0 {
            return;
        }
        let Some(table) = e.ptr(inner + 0x68).filter(|_| groups <= 4096) else {
            self.budget.complete = false;
            return;
        };
        for group in 0..groups as usize {
            if !self.budget.group() {
                return;
            }
            let base = table + group * 0x190;
            let Some(ctrl) = e.read::<16>(base) else {
                self.budget.complete = false;
                return;
            };
            for (slot, &control) in ctrl.iter().enumerate() {
                if control & 0x80 != 0 {
                    continue;
                }
                let entry = base + 0x10 + slot * 0x18;
                let Some((item, hash)) = e.ptr(entry + 0x10).and_then(|item| {
                    let hash = e.ptr(item + 0x38).and_then(|meta| e.word(meta + 0x20))?;
                    Some((item, hash))
                }) else {
                    self.budget.complete = false;
                    continue;
                };
                if real_hash(hash) {
                    let confirmed = e
                        .ptr(item + 0x78)
                        .and_then(|meta| e.ptr(meta + 0x28))
                        .and_then(|data| e.ptr(data + 0x10))
                        .and_then(|info| e.word(info + 0x2C))
                        .is_some_and(|group| group != 0 && group != UNARMED_GROUP);
                    self.weapons.record(e, &mut self.budget, hash, confirmed);
                }
            }
        }
    }
}

struct ManagerScan {
    ptr: usize,
    npc_inventories: HashSet<usize>,
    looked_up: HashSet<u32>,
    followed: HashSet<u32>,
}

impl ManagerScan {
    fn record(&self, e: Engine, scan: &mut StorageScan, inv: usize) {
        if valid_ptr(inv) && !self.npc_inventories.contains(&inv) {
            scan.inventory(e, inv);
        }
    }

    fn probe(&mut self, e: Engine, scan: &mut StorageScan, mut id: u32) {
        while id != 0 && id != u32::MAX {
            if scan.budget.calls == 0 {
                scan.budget.complete &= self.followed.contains(&id);
                return;
            }
            if !self.followed.insert(id) {
                return;
            }
            let alternate = ((id & 0xFFFF_FF00) == 0xC000_0000).then_some(id | 0x100);
            for key in std::iter::once(id).chain(alternate) {
                if self.looked_up.insert(key) {
                    let Some(inv) =
                        scan.budget
                            .call(e, LOOKUP_INV_BY_ID, &[self.ptr as u64, key.into()])
                    else {
                        return;
                    };
                    self.record(e, scan, inv as usize);
                }
            }
            let Some(next) = scan.budget.call(e, GET_LINKED_INV, &[id.into()]) else {
                return;
            };
            id = next as u32;
        }
    }
}

impl Arsenal {
    fn npc_inventory_ptrs(&self, budget: &mut StorageBudget) -> Option<HashSet<usize>> {
        let e = self.e;
        let pool = e.ptr(e.base + PED_POOL)?;
        let max_count = e.word(pool + POOL_MAX_COUNT)? as usize;
        if max_count > 32_768 {
            return None;
        }
        let mut out = HashSet::new();
        if max_count == 0 {
            return Some(out);
        }
        let storage = e.ptr(pool + POOL_STORAGE)?;
        let elem_size = e.word(pool + POOL_ELEM_SIZE)? as usize;
        let flags = e.ptr(pool + POOL_FLAGS)?;
        if !(64..=32_768).contains(&elem_size) {
            return None;
        }
        let valid_mask = e.word(pool + 0x30)?;
        let mut seen = HashSet::new();
        for index in 0..max_count {
            let value = e.word(flags + index * 4)?;
            let active = if valid_mask != 0 {
                value & valid_mask == valid_mask
            } else {
                value != 0
            };
            let ped = storage + index * elem_size;
            if !active || ped == self.ped {
                continue;
            }
            let id = e.word(ped + 0x9C)?;
            if id == 0 || !seen.insert(id) {
                continue;
            }
            for getter in [PED_INVENTORY, PED_INVENTORY_ALT] {
                let inv = budget.call(e, getter, &[id.into()])? as usize;
                if valid_ptr(inv) {
                    out.insert(inv);
                }
            }
        }
        Some(out)
    }

    fn scan_manager_inventories(&self, scan: &mut StorageScan) {
        if scan.budget.calls == 0 || scan.budget.groups == 0 {
            scan.budget.complete = false;
            return;
        }
        let e = self.e;
        let Some(ptr) = e.ptr(e.base + INV_MANAGER) else {
            scan.budget.complete = false;
            return;
        };
        // A partial NPC scan cannot establish which global inventories belong
        // to other peds. Skip them rather than crediting someone else's weapons.
        let Some(npc_inventories) = self.npc_inventory_ptrs(&mut scan.budget) else {
            scan.budget.complete = false;
            return;
        };
        let mut manager = ManagerScan {
            ptr,
            npc_inventories,
            looked_up: HashSet::new(),
            followed: HashSet::new(),
        };
        for id in (0xC000_0001u32..=0xC000_000F).chain(0xC000_0106..=0xC000_0108) {
            manager.probe(e, scan, id);
        }
        let Some(groups) = e.word(ptr + 0x77C8).filter(|&n| n <= 4096) else {
            scan.budget.complete = false;
            return;
        };
        if groups == 0 {
            return;
        }
        let Some(table) = e.ptr(ptr + 0x77D0) else {
            scan.budget.complete = false;
            return;
        };
        for group in 0..groups as usize {
            if !scan.budget.group() {
                return;
            }
            let base = table + group * 0x110;
            let Some(ctrl) = e.read::<16>(base) else {
                scan.budget.complete = false;
                return;
            };
            for (slot, &control) in ctrl.iter().enumerate() {
                if control & 0x80 != 0 {
                    continue;
                }
                let entry = base + 0x10 + slot * 0x10;
                let Some(bytes) = e.read::<16>(entry) else {
                    scan.budget.complete = false;
                    continue;
                };
                let id = u32::from_le_bytes(bytes[..4].try_into().unwrap());
                let inv = usize::from_le_bytes(bytes[8..].try_into().unwrap());
                manager.record(e, scan, inv);
                manager.probe(e, scan, id);
            }
        }
    }

    fn stored_weapon_hashes(&self) -> StoredWeapons {
        let mut scan = StorageScan {
            budget: StorageBudget::new(),
            inventories: HashSet::new(),
            weapons: WeaponScan::default(),
        };
        for getter in [PED_INVENTORY, PED_INVENTORY_ALT] {
            if let Some(inv) = scan.budget.call(self.e, getter, &[self.id.into()]) {
                let inv = inv as usize;
                if valid_ptr(inv) {
                    scan.inventory(self.e, inv);
                }
            }
        }
        let weapons = &mut scan.weapons;
        scan_locker(
            self.natives(),
            self.player,
            self.player.character(),
            &mut scan.budget,
            |hash, budget| weapons.record(self.e, budget, hash, false),
        );
        self.scan_manager_inventories(&mut scan);
        StoredWeapons {
            hashes: scan.weapons.hashes,
            complete: scan.budget.complete,
        }
    }
}

fn inventory_id(natives: Natives, player: Player) -> Option<u32> {
    // SAFETY: live player reference; returns the inventory id (signed in the game's script).
    let [raw] = unsafe { natives.call::<1>(INV_GET_ID_FROM_PED, &player.cells()) }?;
    let id = raw as u32;
    (id != 0 && id != u32::MAX).then_some(id)
}

fn inventory_guid(natives: Natives, inv: u32, item: u32, slot: u32) -> Option<[u64; 2]> {
    let mut zero = Aligned([0u64; 4]);
    let mut out = Aligned([0u64; 4]);
    // SAFETY: parent and output are aligned 16-byte buffers owned by this function.
    let [ok] = unsafe {
        natives.call::<1>(
            INV_GET_GUID_FROM_ITEMID,
            &[
                u64::from(inv),
                zero.0.as_mut_ptr() as u64,
                u64::from(item),
                u64::from(slot),
                out.0.as_mut_ptr() as u64,
            ],
        )
    }?;
    (ok != 0).then(|| [out.0[0], out.0[1]])
}

fn inventory_item_record(
    natives: Natives,
    inv: u32,
    guid: [u64; 2],
) -> Option<(u32, u32, [u64; 2])> {
    let mut parent = Aligned([guid[0], guid[1], 0, 0]);
    let mut out = Aligned([0u8; 128]);
    // SAFETY: aligned parent and output buffers; the game writes at most 128 bytes.
    let [ok] = unsafe {
        natives.call::<1>(
            INV_GET_ITEM,
            &[
                u64::from(inv),
                parent.0.as_mut_ptr() as u64,
                out.0.as_mut_ptr() as u64,
                0,
            ],
        )
    }?;
    if ok == 0 {
        return None;
    }
    parse_inventory_item(&out.0)
}

fn inventory_item_child(
    natives: Natives,
    inv: u32,
    guid: [u64; 2],
    index: u32,
) -> Option<(u32, u32, [u64; 2])> {
    let mut parent = Aligned([guid[0], guid[1], 0, 0]);
    let mut out = Aligned([0u8; 128]);
    // SAFETY: aligned parent and output buffers; index is bounded by the parent record's count.
    let [ok] = unsafe {
        natives.call::<1>(
            INV_GET_ITEM_CHILD,
            &[
                u64::from(inv),
                parent.0.as_mut_ptr() as u64,
                u64::from(index),
                out.0.as_mut_ptr() as u64,
            ],
        )
    }?;
    if ok == 0 {
        return None;
    }
    parse_inventory_item(&out.0)
}

fn parse_inventory_item(bytes: &[u8; 128]) -> Option<(u32, u32, [u64; 2])> {
    let item = u32::from_le_bytes(bytes[0x10..0x14].try_into().ok()?);
    let kids = u32::from_le_bytes(bytes[0x38..0x3C].try_into().ok()?);
    let guid = [
        u64::from_le_bytes(bytes[0..8].try_into().ok()?),
        u64::from_le_bytes(bytes[8..16].try_into().ok()?),
    ];
    Some((item, kids, guid))
}

struct LockerScan {
    natives: Natives,
    inv: u32,
    visited: HashSet<[u64; 2]>,
}

impl LockerScan {
    fn collect(
        &mut self,
        guid: [u64; 2],
        depth: usize,
        budget: &mut StorageBudget,
        visit: &mut impl FnMut(u32, &mut StorageBudget),
    ) {
        if !self.visited.insert(guid) || !budget.spend_calls(1) {
            return;
        }
        let Some((_, kids, _)) = inventory_item_record(self.natives, self.inv, guid) else {
            budget.complete = false;
            return;
        };
        if depth == 0 {
            budget.complete &= kids == 0;
            return;
        }
        for index in 0..kids {
            if !budget.spend_calls(1) {
                return;
            }
            let Some((item, _, child)) = inventory_item_child(self.natives, self.inv, guid, index)
            else {
                budget.complete = false;
                break;
            };
            if item == WEAPON_LOCKER_ITEM || item == CHARACTER_ITEM {
                self.collect(child, depth - 1, budget, visit);
            } else if real_hash(item) {
                visit(item, budget);
            }
        }
    }
}

fn character_node(
    natives: Natives,
    player: Player,
    character: Option<Character>,
) -> Option<(u32, [u64; 2])> {
    let slot = match character {
        Some(Character::Jason) => CHARACTER_SLOT_JASON,
        Some(Character::Lucia) => CHARACTER_SLOT_LUCIA,
        None => return None,
    };
    let inv = inventory_id(natives, player)?;
    let node = inventory_guid(natives, inv, CHARACTER_ITEM, slot)?;
    Some((inv, node))
}

fn character_node_guid(
    natives: Natives,
    player: Player,
    character: Option<Character>,
) -> Option<[u64; 2]> {
    character_node(natives, player, character).map(|(_, node)| node)
}

fn scan_locker(
    natives: Natives,
    player: Player,
    character: Option<Character>,
    budget: &mut StorageBudget,
    mut visit: impl FnMut(u32, &mut StorageBudget),
) {
    if character.is_none() || !budget.spend_calls(2) {
        return;
    }
    let Some((inv, node)) = character_node(natives, player, character) else {
        budget.complete = false;
        return;
    };
    LockerScan {
        natives,
        inv,
        visited: HashSet::new(),
    }
    .collect(node, 2, budget, &mut visit);
}

pub(crate) fn owned(host: Host, player: Player) -> Op<Vec<Weapon>> {
    let arsenal = Arsenal::open(host, player)?;
    let catalog = catalog_rows(arsenal.e)?;
    let stored = arsenal.stored_weapon_hashes();
    let carried = arsenal.carried().unwrap_or_default();
    owned_rows_with_storage(&arsenal, &catalog.rows, &stored.hashes, &carried.weapons)
}

pub(crate) fn equip(host: Host, player: Player, hash: u32) -> Op<()> {
    ensure_idle()?;
    let arsenal = Arsenal::open(host, player)?;
    if !real_hash(hash) {
        return Err("That is not a weapon");
    }
    if !arsenal.has(hash)? {
        let stored = arsenal.stored_weapon_hashes();
        if !stored.hashes.contains(&hash) {
            return Err(if stored.complete {
                "This character does not own that weapon"
            } else {
                STORAGE_INCOMPLETE
            });
        }
        let inv = arsenal.inventory_for_weapons()?;
        if !arsenal.add_weapon(inv, hash)? {
            return Err("The game rejected equipping this stored weapon");
        }
        let _ = arsenal.add_ammo(inv, hash);
    }
    if !arsenal.equip_known(hash)? {
        queue(player, Job::Equip(vec![hash]));
    }
    Ok(())
}

pub(crate) fn grant(host: Host, player: Player, hash: u32) -> Op<()> {
    ensure_idle()?;
    let arsenal = Arsenal::open(host, player)?;
    arsenal.require_metaped()?;
    let catalog = catalog_rows(arsenal.e)?;
    if !catalog.rows.iter().any(|w| w.hash == hash) {
        return Err("This is not a playable weapon in the live catalog");
    }
    let inv = arsenal.inventory_for_weapons()?;
    let has = arsenal.has(hash)?;
    if !has && !arsenal.add_weapon(inv, hash)? {
        return Err("The game rejected the weapon grant");
    }
    arsenal.add_ammo(inv, hash)?;
    if !has || !arsenal.equip_known(hash)? {
        queue(player, Job::Equip(vec![hash]));
    }
    Ok(())
}

fn balanced_hashes(rows: &[Weapon]) -> Vec<u32> {
    let blocked = |w: &Weapon| {
        let name = w.name.to_ascii_lowercase();
        !CLASSES.contains(&w.category)
            || [
                "bullhead",
                "placeholder",
                "blank",
                "dummy",
                "unused",
                "debug",
                "test_",
                "unarmed",
                "fists",
                "phone",
                "camera",
                "binoculars",
                "fishing rod",
                "metal detector",
                "flashlight",
            ]
            .iter()
            .any(|s| name.contains(s))
            || matches!(
                name.as_str(),
                "assault rifle" | "shotgun" | "pistol" | "rifle" | "smg" | "weapon"
            )
    };
    let use_direct = rows.iter().any(|w| w.direct && !blocked(w));
    let pool: Vec<_> = rows
        .iter()
        .filter(|w| real_hash(w.hash) && !blocked(w) && (!use_direct || w.direct))
        .collect();
    let mut selected = Vec::with_capacity(12);
    for _ in 0..3 {
        for class in CLASSES {
            if selected.len() == 12 {
                return selected;
            }
            if let Some(w) = pool
                .iter()
                .find(|w| w.category == class && !selected.contains(&w.hash))
            {
                selected.push(w.hash);
            }
        }
    }
    for firearm_first in [true, false] {
        for w in &pool {
            if selected.len() == 12 {
                return selected;
            }
            if (!firearm_first || w.firearm) && !selected.contains(&w.hash) {
                selected.push(w.hash);
            }
        }
    }
    selected
}

pub(crate) fn balanced(host: Host, player: Player) -> Op<usize> {
    ensure_idle()?;
    let arsenal = Arsenal::open(host, player)?;
    arsenal.require_metaped()?;
    let catalog = catalog_rows(arsenal.e)?;
    let inv = arsenal.inventory_for_weapons()?;
    let mut accepted = Vec::with_capacity(12);
    for hash in balanced_hashes(&catalog.rows) {
        if arsenal.has(hash)? || arsenal.add_weapon(inv, hash)? {
            arsenal.add_ammo(inv, hash)?;
            accepted.push(hash);
        }
    }
    let count = accepted.len();
    if count == 0 {
        return Err("No balanced loadout weapons were accepted by this character's inventory");
    }
    queue(player, Job::Equip(accepted));
    Ok(count)
}

pub(crate) fn refill_all(host: Host, player: Player) -> Op<usize> {
    let a = Arsenal::open(host, player)?;
    let owned = owned_rows(&a, &catalog_rows(a.e)?.rows)?;
    if owned.is_empty() {
        return Err("This character is not carrying any weapons");
    }
    let inv = a.inventory_for_weapons()?;
    let mut reserve = HashMap::<u32, u32>::new();
    let mut fallback = Vec::new();
    for w in &owned {
        match (a.ammo_type(w.hash)?, a.cap(w.hash)?) {
            (Some(ammo), Some(cap)) => {
                reserve
                    .entry(ammo)
                    .and_modify(|n| *n = (*n).max(cap))
                    .or_insert(cap);
            }
            _ if w.firearm || w.category == CLASSES[4] => fallback.push(w.hash),
            _ => (),
        }
    }
    let mut updates = reserve.len();
    for (ammo, cap) in reserve {
        if a.reserve(ammo)? < cap {
            a.set_reserve(ammo, cap)?;
        }
    }
    for hash in fallback {
        updates += usize::from(a.add_ammo(inv, hash)?);
    }
    let clips = a.fill_clips()?;
    if updates == 0 && clips == 0 {
        return Err("No carried weapon has refillable ammunition");
    }
    Ok(owned.len())
}

pub(crate) fn clean_active(host: Host, player: Player) -> Op<()> {
    let a = Arsenal::open(host, player)?;
    let active = a.active()?;
    let mut components = [None, None];
    let mut handles = [Some(Aligned(player.cells())), None];
    if let Some(object) = a.held_object()? {
        let mut handle = Aligned([0; 2]);
        a.e.call(
            SCRIPT_HANDLE,
            &[object as u64, handle.0.as_mut_ptr() as u64, 2],
        )?;
        if handle.0 != [0; 2] {
            handles[1] = Some(handle);
        }
        if let Some(id) = a.e.word(object + 0x9C).filter(|&id| id != 0) {
            let p = a.e.call(WEAPON_OBJECT_COMPONENT, &[id.into()])? as usize;
            if p != active && valid_ptr(p) {
                components[1] = degradation(a.e, p)?;
            }
        }
    }
    components[0] = degradation(a.e, active)?;
    if components.iter().all(Option::is_none) && handles[1].is_none() {
        return Err("This weapon has no accessible wear component");
    }
    for handle in handles.into_iter().flatten() {
        for rva in WEAR_SETTERS {
            type SetWear = unsafe extern "win64" fn(*const u64, f32);
            // SAFETY: the gated title's setters take a pointer to an aligned
            // script handle and a float, which the integer bridge cannot pass.
            let set: SetWear = unsafe { std::mem::transmute(a.e.base + rva) };
            a.e.host
                .memory_ext()
                .run_guarded(|| unsafe {
                    set(handle.0.as_ptr(), 0.0);
                })
                .map_err(|_| "The game refused to clear weapon wear")?;
        }
    }
    for comp in components.into_iter().flatten() {
        let f28 = a.e.short(comp + 0x28).ok_or(FAULT)? & !0x001C;
        let f2c = a.e.word(comp + 0x2C).ok_or(FAULT)? & !0x003F;
        // SAFETY: the component is resolved on this weapon and its vtable is
        // checked; these are Menyoo's wear channels and only its wear flag bits.
        if !unsafe {
            a.e.mem.write(comp + 0x94, &[0; 12])
                && a.e.mem.write(comp + 0x28, &f28.to_le_bytes())
                && a.e.mem.write(comp + 0x2C, &f2c.to_le_bytes())
        } {
            return Err("Could not clear the weapon's degradation component");
        }
    }
    Ok(())
}

fn degradation(e: Engine, p: usize) -> Op<Option<usize>> {
    let Some(count @ 1..=64) = e.word(p + 0x754) else {
        return Ok(None);
    };
    let Some(array) = e.ptr(p + 0x758) else {
        return Ok(None);
    };
    let comp = e.call(WEAPON_COMPONENT, &[count.into(), array as u64, 0xF8C4_FCF4])? as usize;
    Ok((valid_ptr(comp) && e.ptr(comp) == Some(e.base + DEGRADATION_VTABLE)).then_some(comp))
}

fn attachment_category(name: &str) -> Option<&'static str> {
    let n = name.to_ascii_lowercase();
    [
        (
            &[
                "suppressor",
                "silencer",
                "muzzle",
                "compensator",
                "flash hider",
                "choke",
            ][..],
            "Suppressor / Muzzle",
        ),
        (
            &[
                "scope",
                "optic",
                "red dot",
                "reflex sight",
                "iron sight",
                "acog",
            ],
            "Scope / Optic",
        ),
        (
            &["magazine", "speedloader", "drum mag", "extended clip"],
            "Magazine / Clip",
        ),
        (
            &[
                "foregrip",
                "bipod",
                "handguard",
                "picatinny",
                "weapon barrel",
            ],
            "Grip / Barrel",
        ),
        (
            &[
                "weapon light",
                "tactical light",
                "laser sight",
                "weapon flashlight",
            ],
            "Flashlight / Laser",
        ),
        (
            &["weapon finish", "weapon tint", "weapon camo", "weapon wrap"],
            "Finish / Tint",
        ),
    ]
    .into_iter()
    .find_map(|(words, category)| words.iter().any(|w| n.contains(w)).then_some(category))
}

fn physical_info(e: Engine, info: usize) -> Option<u32> {
    (e.read::<1>(info + 0x19)?[0] != 0)
        .then(|| e.word(info + 0x20))
        .flatten()
        .filter(|h| *h != 0)
}

pub(crate) fn attachments(host: Host) -> Op<Vec<Attachment>> {
    let e = Engine::open(host)?;
    let mut result = Vec::new();
    let mut seen = HashSet::new();
    for info in e.info_table(COMPONENT_INFO, 8192)? {
        if let Some(hash) = physical_info(e, info).filter(|h| seen.insert(*h)) {
            let name = e
                .text(hash)
                .unwrap_or_else(|| format!("3D Component [0x{hash:08x}]"));
            let category = attachment_category(&name).unwrap_or("3D Component");
            result.push(Attachment {
                hash,
                name: format!("{category}: {name}"),
            });
        }
    }
    let catalog = e.catalog_lookup(e.catalog_source()?)?;
    for (hash, (entry, _)) in catalog {
        if e.word(entry) != Some(hash) || seen.contains(&hash) {
            continue;
        }
        let Some(name) = e
            .word(entry + 0x10)
            .and_then(|h| e.text(h))
            .or_else(|| e.text(hash))
        else {
            continue;
        };
        if let Some(category) = attachment_category(&name) {
            result.push(Attachment {
                hash,
                name: format!("{category}: {name}"),
            });
        }
    }
    result.sort_unstable_by(|a, b| a.name.cmp(&b.name).then_with(|| a.hash.cmp(&b.hash)));
    Ok(result)
}

pub(crate) fn set_attachment(host: Host, player: Player, hash: u32, remove: bool) -> Op<()> {
    let a = Arsenal::open(host, player)?;
    a.active()?;
    let is_physical =
        a.e.info_table(COMPONENT_INFO, 8192)?
            .any(|info| physical_info(a.e, info) == Some(hash));
    if is_physical {
        let object = a.held_object()?.ok_or(DRAW_FIRST)?;
        let id =
            a.e.word(object + 0x9C)
                .filter(|&id| id != 0)
                .ok_or(DRAW_FIRST)?;
        let component = a.e.call(GET_ATTACH_COMPONENT, &[id.into()])? as usize;
        if !valid_ptr(component) || a.e.ptr(component + 0x1F08).is_none() {
            return Err("The drawn weapon has no attachment manager");
        }
        let mut buffer = Aligned([0u8; 0x290]);
        buffer.0[0] = 0x28;
        buffer.0[0x148] = 0x28;
        let rva = if remove {
            ATTACH_LIST_REMOVE
        } else {
            ATTACH_LIST_ADD
        };
        a.e.call(rva, &[buffer.0.as_mut_ptr() as u64, hash.into()])?;
        let contents = if remove {
            &buffer.0[0x14A..]
        } else {
            &buffer.0[2..0x148]
        };
        if !contents.iter().any(|&b| b != 0) {
            return Err("The game rejected that attachment");
        }
        a.e.call(
            APPLY_ATTACH_LIST,
            &[component as u64, buffer.0.as_ptr() as u64],
        )?;
        return Ok(());
    }
    if remove {
        return Err("Only physical attachments can be removed from the drawn weapon");
    }
    let Some(entry) = a.e.lookup(CATALOG_DB, LOOKUP_CATALOG, hash)? else {
        return Err("Unknown weapon attachment");
    };
    let name =
        a.e.word(entry + 0x10)
            .and_then(|h| a.e.text(h))
            .or_else(|| a.e.text(hash));
    if name.as_deref().and_then(attachment_category).is_none() {
        return Err("That inventory item is not a weapon attachment");
    }
    a.add_item(hash, 1)?
        .then_some(())
        .ok_or("The game rejected the attachment inventory grant")
}

fn ammo_modes(e: Engine, weapon_info: usize) -> Op<(usize, usize)> {
    let count = e
        .short(weapon_info + 0x118)
        .ok_or("Weapon ammo modes unavailable")? as usize;
    if !(2..=16).contains(&count) {
        return Err("The drawn weapon has no alternate ammo variants");
    }
    let table = e
        .ptr(weapon_info + 0x110)
        .ok_or("Weapon ammo modes unavailable")?;
    Ok((table, count))
}

fn mode_index(e: Engine, table: usize, count: usize, ammo: usize) -> Option<usize> {
    // The array can contain mode records or the active CAmmoInfo pointer.
    (0..count).find(|&i| {
        e.ptr(table + i * 8).is_some_and(|mode| {
            mode == ammo || e.ptr(mode + 0x30) == Some(ammo) || e.ptr(mode + 0x28) == Some(ammo)
        })
    })
}

pub(crate) fn cycle_ammo(host: Host, player: Player) -> Op<()> {
    ensure_idle()?;
    let a = Arsenal::open(host, player)?;
    let weapon = a.active()?;
    let info =
        a.e.ptr(weapon + 0x28)
            .and_then(|i| a.e.ptr(i + 0x28))
            .ok_or("The drawn weapon has no ammo definition")?;
    let (table, count) = ammo_modes(a.e, info)?;
    let ammo =
        a.e.ptr(weapon + 0x18)
            .ok_or("The active ammo variant is unavailable")?;
    let index =
        mode_index(a.e, table, count, ammo).ok_or("Could not match the active ammo variant")?;
    let next = (index + 1) % count;
    let mode =
        a.e.ptr(table + next * 8)
            .ok_or("The next ammo variant is unavailable")?;
    // Use the same two item keys as Windows: the inventory award key and CAmmoInfo::hash.
    let target = if mode == ammo || a.e.ptr(table + index * 8) == Some(ammo) {
        mode
    } else {
        a.e.ptr(mode + 0x30)
            .or_else(|| a.e.ptr(mode + 0x28))
            .ok_or("The next ammo variant has no ammo definition")?
    };
    let key =
        a.e.word(target + 0x20)
            .filter(|&h| h != 0)
            .ok_or("The next ammo variant has no item key")?;
    let award =
        a.e.ptr(target + 0x10)
            .and_then(|p| a.e.word(p + 8))
            .filter(|&h| h != 0 && h != key);
    let already_owned = a.reserve(key)? > 0;
    if !already_owned
        && !a.add_item(key, 240)?
        && !award
            .map(|h| a.add_item(h, 240))
            .transpose()?
            .unwrap_or(false)
    {
        return Err("The game rejected the alternate ammo grant");
    }
    if already_owned && switch_ammo(&a, weapon, next)? {
        return Ok(());
    }
    let hash = a.weapon_hash(weapon).ok_or(DRAW_FIRST)?;
    queue(player, Job::Ammo { hash, next });
    Ok(())
}

fn switch_ammo(a: &Arsenal, weapon: usize, next: usize) -> Op<bool> {
    let info =
        a.e.ptr(weapon + 0x28)
            .and_then(|i| a.e.ptr(i + 0x28))
            .ok_or("The drawn weapon has no ammo definition")?;
    let (table, count) = ammo_modes(a.e, info)?;
    if next >= count {
        return Err("The drawn weapon's ammo variants changed");
    }
    a.e.call(SET_AMMO_INDEX, &[weapon as u64, next as u64, 1])?;
    Ok(a.e
        .ptr(weapon + 0x18)
        .and_then(|p| mode_index(a.e, table, count, p))
        == Some(next))
}

#[derive(Serialize, Deserialize)]
struct Loadout {
    name: String,
    #[serde(default)]
    active_weapon_hash: WireHash,
    weapons: Vec<SavedWeapon>,
}

#[derive(Serialize, Deserialize)]
struct SavedWeapon {
    hash: WireHash,
    ammo: u32,
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum WireHash {
    Hex(String),
    Number(u32),
}
impl Default for WireHash {
    fn default() -> Self {
        Self::Number(0)
    }
}
impl WireHash {
    fn new(hash: u32) -> Self {
        Self::Hex(format!("0x{hash:08x}"))
    }
    fn value(&self) -> Op<u32> {
        match self {
            Self::Number(h) => Ok(*h),
            Self::Hex(s) => s
                .strip_prefix("0x")
                .or_else(|| s.strip_prefix("0X"))
                .and_then(|s| u32::from_str_radix(s, 16).ok())
                .ok_or("Loadout contains an invalid weapon hash"),
        }
    }
}

fn loadout_path(dir: &Path, name: &str) -> Op<PathBuf> {
    if name.is_empty()
        || name.len() > 96
        || name != name.trim()
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b' ' | b'-' | b'_'))
    {
        return Err("Name must use 1–96 letters, digits, spaces, hyphens or underscores");
    }
    Ok(dir.join("Loadouts").join(format!("{name}.json")))
}

pub(crate) fn list_loadouts(dir: &Path) -> Op<Vec<String>> {
    let mut names = Vec::new();
    let entries = match fs::read_dir(dir.join("Loadouts")) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(names),
        Err(_) => return Err("Could not read the Loadouts folder"),
    };
    for entry in entries {
        let entry = entry.map_err(|_| "Could not read a loadout file entry")?;
        let path = entry.path();
        if path.extension().is_some_and(|s| s == "json")
            && entry.file_type().is_ok_and(|t| t.is_file())
            && let Some(name) = path.file_stem().and_then(|s| s.to_str())
            && loadout_path(dir, name).is_ok()
        {
            names.push(name.to_owned());
        }
    }
    names.sort_unstable();
    Ok(names)
}

pub(crate) fn save_loadout(host: Host, player: Player, dir: &Path, name: &str) -> Op<usize> {
    let path = loadout_path(dir, name)?;
    let a = Arsenal::open(host, player)?;
    let rows = owned_rows(&a, &catalog_rows(a.e)?.rows)?;
    let current = player.weapon().filter(|&h| real_hash(h));
    let mut weapons = Vec::new();
    for row in rows
        .iter()
        .filter(|w| Some(w.hash) == current)
        .chain(rows.iter().filter(|w| Some(w.hash) != current))
    {
        if !loadout_weapon(row) {
            continue;
        }
        let ammo = a
            .ammo_type(row.hash)?
            .map(|h| a.reserve(h))
            .transpose()?
            .unwrap_or(0)
            .min(99_999);
        weapons.push(SavedWeapon {
            hash: WireHash::new(row.hash),
            ammo,
        });
        if weapons.len() == LOADOUT_LIMIT {
            break;
        }
    }
    if weapons.is_empty() {
        return Err("No carried weapons to save");
    }
    let count = weapons.len();
    let active = current
        .filter(|h| weapons.iter().any(|w| w.hash.value() == Ok(*h)))
        .unwrap_or(0);
    let loadout = Loadout {
        name: name.to_owned(),
        active_weapon_hash: WireHash::new(active),
        weapons,
    };
    let bytes =
        serde_json::to_vec_pretty(&loadout).map_err(|_| "Could not encode the weapon loadout")?;
    fs::create_dir_all(dir.join("Loadouts")).map_err(|_| "Could not create the Loadouts folder")?;
    fs::write(path, bytes).map_err(|_| "Could not save the weapon loadout")?;
    Ok(count)
}

fn loadout_weapon(w: &Weapon) -> bool {
    let name = w.name.to_ascii_lowercase();
    real_hash(w.hash)
        && w.category != "Vehicle & Special"
        && !["phone", "unarmed", "fists", "satchel", "wallet"]
            .iter()
            .any(|s| name.contains(s))
}

fn decode_loadout(bytes: &[u8]) -> Op<(Vec<(u32, u32)>, u32)> {
    let loadout: Loadout =
        serde_json::from_slice(bytes).map_err(|_| "Invalid weapon loadout JSON")?;
    let mut entries = Vec::new();
    for w in loadout.weapons {
        let h = w.hash.value()?;
        if real_hash(h)
            && !entries.iter().any(|&(hash, _)| hash == h)
            && entries.len() < LOADOUT_LIMIT
        {
            entries.push((h, w.ammo.min(99_999)));
        }
    }
    let first = entries.first().ok_or("Loadout contains no weapons")?.0;
    let active = loadout.active_weapon_hash.value()?;
    let active = if entries.iter().any(|&(hash, _)| hash == active) {
        active
    } else {
        first
    };
    Ok((entries, active))
}

pub(crate) fn apply_loadout(host: Host, player: Player, dir: &Path, name: &str) -> Op<usize> {
    ensure_idle()?;
    let path = loadout_path(dir, name)?;
    let bytes = fs::read(path).map_err(|_| "Could not read the weapon loadout")?;
    let (desired, active) = decode_loadout(&bytes)?;
    let a = Arsenal::open(host, player)?;
    a.require_metaped()?;
    a.inventory_for_weapons()?;
    let catalog = catalog_rows(a.e)?;
    if !catalog.complete {
        return Err(CATALOG_UNAVAILABLE);
    }
    if desired.iter().any(|&(hash, _)| {
        !catalog
            .rows
            .iter()
            .any(|w| w.hash == hash && loadout_weapon(w))
    }) {
        return Err("Loadout contains a weapon unavailable to this title");
    }
    // Replace carried weapons only. A locker scan includes storage that must
    // not be removed, and a truncated wheel scan is not safe to replace.
    let carried = a.carried()?;
    if !carried.complete {
        return Err(SLOTS_UNAVAILABLE);
    }
    let current = owned_rows_with_storage(&a, &catalog.rows, &[], &carried.weapons)?;
    let removals: Vec<_> = current
        .iter()
        .filter(|w| loadout_weapon(w) && !desired.iter().any(|&(h, _)| h == w.hash))
        .map(|w| w.hash)
        .collect();
    let count = desired.len();
    // Remove only unwanted weapon types, not the player's tools, other character's inventory, or stash.
    let handle = Aligned(player.cells());
    for &hash in &removals {
        a.e.call(REMOVE_WEAPON_TYPE, &[handle.0.as_ptr() as u64, hash.into()])?;
    }
    queue(
        player,
        Job::Replace {
            desired,
            active,
            removals,
        },
    );
    Ok(count)
}

pub(crate) fn delete_loadout(dir: &Path, name: &str) -> Op<()> {
    fs::remove_file(loadout_path(dir, name)?).map_err(|_| "Could not delete the weapon loadout")
}

enum Job {
    Equip(Vec<u32>),
    Ammo {
        hash: u32,
        next: usize,
    },
    Replace {
        desired: Vec<(u32, u32)>,
        active: u32,
        removals: Vec<u32>,
    },
    RestoreAmmo {
        desired: Vec<(u32, u32)>,
        active: u32,
    },
}

struct Pending {
    job: Job,
    cells: [u64; 2],
    ticks: u8,
}

static PENDING: Mutex<Option<Pending>> = Mutex::new(None);

fn lock_pending(slot: &Mutex<Option<Pending>>) -> MutexGuard<'_, Option<Pending>> {
    slot.lock().unwrap_or_else(|poison| {
        let mut pending = poison.into_inner();
        *pending = None;
        slot.clear_poison();
        pending
    })
}

pub(crate) fn pending() -> bool {
    lock_pending(&PENDING).is_some()
}
pub(crate) fn cancel() {
    lock_pending(&PENDING).take();
}

fn ensure_idle() -> Op<()> {
    lock_pending(&PENDING)
        .is_none()
        .then_some(())
        .ok_or("Wait for the pending weapon action to finish")
}

fn queue(player: Player, job: Job) {
    *lock_pending(&PENDING) = Some(Pending {
        job,
        cells: player.cells(),
        ticks: 24,
    });
}

pub(crate) fn tick(host: Host, player: Player) -> Op<()> {
    let Some(mut pending) = lock_pending(&PENDING).take() else {
        return Ok(());
    };
    if pending.cells != player.cells() {
        return Err("Weapon action cancelled because the player changed");
    }
    let a = Arsenal::open(host, player)?;
    match &mut pending.job {
        Job::Equip(candidates) => {
            for &hash in candidates.iter() {
                if a.has(hash)? && a.equip_known(hash)? {
                    return Ok(());
                }
            }
        }
        Job::Ammo { hash, next } => {
            let weapon = a.active()?;
            if a.weapon_hash(weapon) != Some(*hash) {
                return Err("Ammo change cancelled because the drawn weapon changed");
            }
            if switch_ammo(&a, weapon, *next)? {
                return Ok(());
            }
        }
        Job::Replace {
            desired,
            active,
            removals,
        } => {
            let mut waiting = false;
            for &hash in removals.iter() {
                waiting |= a.has(hash)?;
            }
            if !waiting {
                let inv = a.inventory_for_weapons()?;
                for &(hash, _) in desired.iter() {
                    if !a.has(hash)? && !a.add_weapon(inv, hash)? {
                        return Err(
                            "The game rejected part of the loadout; check weapon carry limits",
                        );
                    }
                }
                queue(
                    player,
                    Job::RestoreAmmo {
                        desired: std::mem::take(desired),
                        active: *active,
                    },
                );
                return Ok(());
            }
        }
        Job::RestoreAmmo { desired, active } => {
            let mut waiting = false;
            for &(hash, _) in desired.iter() {
                waiting |= !a.has(hash)?;
            }
            if !waiting && a.equip_known(*active)? {
                let mut reserves = HashMap::<u32, u32>::new();
                for &(hash, qty) in desired.iter() {
                    if let Some(ammo) = a.ammo_type(hash)? {
                        let qty = a.cap(hash)?.map_or(qty, |cap| cap.min(qty));
                        reserves
                            .entry(ammo)
                            .and_modify(|n| *n = (*n).max(qty))
                            .or_insert(qty);
                    }
                }
                for (ammo, qty) in reserves {
                    a.set_reserve(ammo, qty)?;
                }
                return Ok(());
            }
        }
    }
    pending.ticks -= 1;
    if pending.ticks == 0 {
        return Err("Weapon action did not finish; check the weapon wheel and carry limits");
    }
    *lock_pending(&PENDING) = Some(pending);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poisoned_pending_job_is_discarded_and_future_jobs_survive() {
        let slot = Mutex::new(Some(Pending {
            job: Job::Equip(vec![1]),
            cells: [0; 2],
            ticks: 1,
        }));
        let _ = std::panic::catch_unwind(|| {
            let _guard = slot.lock().unwrap();
            panic!("interrupted weapon action");
        });

        let mut recovered = lock_pending(&slot);
        assert!(recovered.is_none());
        *recovered = Some(Pending {
            job: Job::Equip(vec![2]),
            cells: [0; 2],
            ticks: 1,
        });
        drop(recovered);
        assert!(matches!(
            lock_pending(&slot).take().map(|pending| pending.job),
            Some(Job::Equip(hashes)) if hashes == [2]
        ));
    }

    #[test]
    fn text_hash_candidates_skip_zero_float_and_sentinel_words() {
        assert!(!plausible_text_hash(0));
        assert!(!plausible_text_hash(u32::MAX));
        assert!(!plausible_text_hash(0x3F80_0000));
        assert!(!plausible_text_hash(0x4480_0000));
        assert!(plausible_text_hash(0x9B1C_613C));
        assert!(plausible_text_hash(0xA120_AF7B));
    }

    #[test]
    fn inline_model_names_are_titled_like_menyoo() {
        assert_eq!(title_case_weapon_name("ZHANGWU_TYPE_9"), "Zhangwu Type 9");
        assert_eq!(
            title_case_weapon_name("BINOCULARS_HIGHTECH"),
            "Binoculars Hightech"
        );
    }

    #[test]
    fn catalog_uses_calibrated_struct_text_hash_before_raw_fallback() {
        use pengvin_test::Title;
        use std::cell::RefCell;

        const HOST_BASE: usize = 0x0001_4000_0000;
        const HEAP: usize = 0x0003_0000_0000;
        const CAT_DB: usize = HEAP;
        const CAT_ROW: usize = HEAP + 0x100;
        const REL_BASE: usize = HEAP + 0x1000;
        const ITEM: usize = HEAP + 0x2000;
        const INFO: usize = HEAP + 0x3000;
        const DATA: usize = HEAP + 0x4000;
        const WEAPON_TABLE: usize = HEAP + 0x5000;
        const ITEM_TABLE: usize = HEAP + 0x6000;
        const OFFSETS: usize = HEAP + 0x7000;
        const TEXT: usize = HEAP + 0x8000;
        const HASH: u32 = 0xA120_AF7B;
        const TEXT_HASH: u32 = 0x9B1C_613C;
        thread_local! {
            static HEAP_DATA: RefCell<Vec<u8>> = RefCell::new(vec![0; 0x10000]);
        }
        fn put(address: usize, bytes: &[u8]) {
            let offset = address - HEAP;
            HEAP_DATA
                .with_borrow_mut(|heap| heap[offset..offset + bytes.len()].copy_from_slice(bytes));
        }
        unsafe extern "C" fn read_mock(address: usize, out: *mut u8, len: usize) -> bool {
            let out = unsafe { std::slice::from_raw_parts_mut(out, len) };
            let slot = match address {
                a if a == HOST_BASE + CATALOG_DB && len == 8 => Some(CAT_DB as u64),
                a if a == HOST_BASE + INFO_BASE && len == 8 => Some(REL_BASE as u64),
                a if a == HOST_BASE + WEAPON_INFO && len == 8 => Some(WEAPON_TABLE as u64),
                a if a == HOST_BASE + ITEM_INFO && len == 8 => Some(ITEM_TABLE as u64),
                _ => None,
            };
            if let Some(value) = slot {
                out.copy_from_slice(&value.to_le_bytes());
                return true;
            }
            if address < HEAP || address + len > HEAP + 0x10000 {
                return false;
            }
            HEAP_DATA.with_borrow(|heap| {
                out.copy_from_slice(&heap[address - HEAP..address - HEAP + len]);
            });
            true
        }
        unsafe extern "C" fn call_mock(
            address: usize,
            args: *const u64,
            len: usize,
            out: *mut u64,
            _: *mut u32,
        ) -> bool {
            if address != HOST_BASE + GET_TEXT || len != 2 {
                return false;
            }
            let args = unsafe { std::slice::from_raw_parts(args, len) };
            let value = if args[0] as u32 == TEXT_HASH {
                TEXT as u64
            } else {
                0
            };
            unsafe { out.write(value) };
            true
        }
        put(CAT_DB + 0x58, &(CAT_ROW as u64).to_le_bytes());
        put(CAT_DB + 0x60, &1u16.to_le_bytes());
        put(CAT_ROW, &HASH.to_le_bytes());
        put(CAT_ROW + 0x10, &HASH.to_le_bytes());
        put(CAT_ROW + 0x20, &TEXT_HASH.to_le_bytes());
        put(REL_BASE, &0u64.to_le_bytes());
        put(ITEM + 0x20, &HASH.to_le_bytes());
        put(ITEM + 0x28, &(INFO as u64).to_le_bytes());
        put(ITEM + 0x60, &TEXT_HASH.to_le_bytes());
        put(INFO + 0x10, &(DATA as u64).to_le_bytes());
        put(INFO + 0x70, &TEXT_HASH.to_le_bytes());
        put(ITEM_TABLE + 0x14, &1u32.to_le_bytes());
        put(ITEM_TABLE + 0x18, &(OFFSETS as u64).to_le_bytes());
        put(WEAPON_TABLE + 0x18, &(OFFSETS as u64).to_le_bytes());
        put(OFFSETS, &((ITEM - REL_BASE) as u32).to_le_bytes());
        put(TEXT, b"Binoculars\0");

        let title = Title::builder()
            .host(|host| {
                host.title_timestamp = TITLE_TIMESTAMP;
                host.title_base = HOST_BASE;
                host.title_image_size = 0x0B00_0000;
                host.memory.read = read_mock;
                host.memory.call_win64 = call_mock;
            })
            .start::<crate::Menyoo>();
        title.run(|| {
            let engine = Engine::open(title.host()).unwrap();
            let startup = catalog_rows(engine).unwrap();
            assert!(!startup.complete);
            assert_eq!(startup.rows[0].name, "Binoculars");

            put(WEAPON_TABLE + 0x14, &1u32.to_le_bytes());
            let ready = catalog_rows(engine).unwrap();
            assert!(ready.complete);
            assert_eq!(ready.rows.len(), 1);
            assert_eq!(ready.rows[0].hash, HASH);
            assert_eq!(ready.rows[0].name, "Binoculars");

            put(TEXT, b"Field Glasses\0");
            let updated = catalog_rows(engine).unwrap();
            assert_eq!(updated.rows[0].name, "Field Glasses");
        });
    }

    #[test]
    fn inventory_tree_walk_reads_weapons_from_the_character_locker() {
        use pengvin_kit::Kit;
        use pengvin_test::Title;

        const PISTOL: u32 = 0x1111_1111;
        const RIFLE: u32 = 0x2222_2222;
        let title = Title::start::<crate::Menyoo>();
        title.answer("0x5C09919CEC2DCB5D", |_| [0xC000_0003]);
        title.answer("0xE7A37576779202C1", |args| {
            assert_eq!(args[2] as u32, CHARACTER_ITEM);
            assert_eq!(args[3] as u32, CHARACTER_SLOT_JASON);
            // SAFETY: the native writes a 16-byte GUID to the provided aligned buffer.
            unsafe {
                let out = args[4] as *mut u64;
                out.write(0x1111_2222_3333_4444);
                out.add(1).write(0x5555_6666_7777_8888);
            }
            [1]
        });
        title.answer("0x3B546F7668FF1710", |args| {
            // SAFETY: args[1] is the aligned parent GUID and args[2] a 128-byte output buffer.
            let guid = unsafe { *(args[1] as *const u64) };
            let kids = if guid == 0x1111_2222_3333_4444 { 1 } else { 2 };
            unsafe {
                let out = args[2] as *mut u8;
                std::ptr::write_bytes(out, 0, 128);
                *(out.add(0x38) as *mut u32) = kids;
            }
            [1]
        });
        title.answer("0xD4C7C4BB3265B7A0", |args| {
            // SAFETY: args[1] is the aligned parent GUID and args[3] a 128-byte output buffer.
            let guid = unsafe { *(args[1] as *const u64) };
            let index = args[2] as u32;
            let (item, kids, g0, g1) = match (guid, index) {
                (0x1111_2222_3333_4444, 0) => (WEAPON_LOCKER_ITEM, 2, 0xAAAA, 0xBBBB),
                (0xAAAA, 0) => (PISTOL, 0, 1, 2),
                (0xAAAA, 1) => (RIFLE, 0, 3, 4),
                _ => return [0],
            };
            // SAFETY: the output buffer is 128 bytes and aligned.
            unsafe {
                let out = args[3] as *mut u8;
                std::ptr::write_bytes(out, 0, 128);
                (out as *mut u64).write(g0);
                (out.add(8) as *mut u64).write(g1);
                *(out.add(0x10) as *mut u32) = item;
                *(out.add(0x38) as *mut u32) = kids;
            }
            [1]
        });
        title.run(|| {
            let host = title.host();
            let player = host.game().player().unwrap();
            for (mut budget, expected, complete) in [
                (StorageBudget::new(), &[PISTOL, RIFLE][..], true),
                (
                    StorageBudget {
                        calls: 6,
                        ..StorageBudget::new()
                    },
                    &[PISTOL][..],
                    false,
                ),
            ] {
                let mut items = Vec::new();
                scan_locker(
                    host.natives(),
                    player,
                    Some(Character::Jason),
                    &mut budget,
                    |hash, _| items.push(hash),
                );
                assert_eq!(items.as_slice(), expected);
                assert_eq!(budget.complete, complete);
            }
        });
    }

    #[test]
    fn loadout_rejects_paths_and_reuses_windows_hash_format() {
        assert!(loadout_path(Path::new("root"), "../Take").is_err());
        assert!(loadout_path(Path::new("root"), "nested\\Take").is_err());
        assert_eq!(
            loadout_path(Path::new("root"), "My kit").unwrap(),
            Path::new("root/Loadouts/My kit.json")
        );
        let json = br#"{"name":"My kit","active_weapon_hash":"0xdeadbeef","weapons":[{"hash":"0x5595784f","ammo":10},{"hash":"0x12345678","ammo":999999},{"hash":305419896,"ammo":1},{"hash":"0x04030201","ammo":19}]}"#;
        assert_eq!(
            decode_loadout(json).unwrap(),
            (vec![(0x1234_5678, 99_999), (0x0403_0201, 19)], 0x1234_5678)
        );
        assert!(
            decode_loadout(br#"{"name":"Bad","weapons":[{"hash":"nothing","ammo":16}]}"#).is_err()
        );
    }

    #[test]
    fn balanced_spreads_classes_and_skips_toys_and_placeholder_rows() {
        let weapon = |hash, name: &str, category| Weapon {
            hash,
            name: name.to_owned(),
            category,
            direct: true,
            firearm: true,
        };
        let rows = [
            weapon(1, "Dummy SMG", CLASSES[1]),
            weapon(2, "Basketball", "Props & Toys"),
            weapon(3, "Service Pistol", CLASSES[0]),
            weapon(4, "Another Pistol", CLASSES[0]),
            weapon(5, "Compact SMG", CLASSES[1]),
            weapon(6, "Deer Rifle", CLASSES[2]),
            weapon(7, "Pump Shotgun", CLASSES[3]),
            weapon(8, "Grenade", CLASSES[4]),
            weapon(9, "Bat", CLASSES[5]),
            weapon(3, "Duplicate key", CLASSES[5]),
        ];
        assert_eq!(balanced_hashes(&rows), [3, 5, 6, 7, 8, 9, 4]);
    }
}
