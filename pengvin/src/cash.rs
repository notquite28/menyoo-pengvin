use pengvin_kit::pengvin_mod::hooks::Memory;
use pengvin_kit::prelude::Host;

const TITLE_TIMESTAMP: u32 = 1_794_606_036;
const CASH_ITEM: u32 = 0x7C40_7083;
const POCKET_SLOT: u32 = 0x96F2_DE61;
const CHECKING_SLOT: u32 = 0x545A_A73A;
const CHECKING_ALT_SLOT: u32 = 0x3CC9_BCDC;
const LOCAL_PED: usize = 0x0AB5_6E38;
const PED_ENTITY_ID: usize = 0x9C;
const GET_INV: usize = 0x050A_B0D0;
const GET_INV_ALT: usize = 0x004D_D470;
const GET_BALANCE: usize = 0x00B1_EF00;
const LOOKUP_SLOT: usize = 0x0333_8D40;
const MAX_CAPACITY: usize = 0x0149_E500;
const FIND_SLOTS: usize = 0x008F_8C70;
const ADD_CTOR: usize = 0x02EB_A520;
const SUBMIT: usize = 0x01B1_11B0;
const ADD_DTOR: usize = 0x00BF_E920;
const REMOVE_GUID: usize = 0x0114_A4C0;
const PUBLISH: usize = 0x05A8_20C0;
const ADD_EMPTY_POCKET: usize = 0x02EC_47E0;
const INVALID_TX: usize = 0x0AB3_CD80;
const EMPTY_GUID: usize = 0x0ABB_6900;
const CHAR_ROOT_INDEX: usize = 0x098F_78B4;
const ADD_REASONS: [u64; 3] = [0xBC94_03C8, 0x0665_32DD, 0xE519_1663];
const REMOVE_REASONS: [u64; 3] = [0x8F86_DE4F, 0xBC94_03C8, 0x0665_32DD];
const POCKET_LEAF: u32 = 0xF824_8DC6;
const CHECKING_LEAVES: [u32; 5] = [
    0x5A70_9045,
    0x0068_54CF,
    0x81CC_2559,
    0x9E5F_7B71,
    0x33AF_F5CF,
];
const STARTER_WALLET_LEAF: u32 = 0x5EB6_DF7C;
const MAX_ADD: i64 = 25_000_000;
const SETTLE_TICKS: u8 = 14;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Bucket {
    Wallet,
    Bank,
}

impl Bucket {
    fn read_slots(self) -> &'static [u32] {
        match self {
            Self::Wallet => &[POCKET_SLOT],
            Self::Bank => &[CHECKING_SLOT, CHECKING_ALT_SLOT],
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Wallet => "Pocket Cash",
            Self::Bank => "BuckMe",
        }
    }
}

pub(crate) struct Cash {
    pub pocket: i64,
    pub buckme: i64,
}

fn read<const N: usize>(memory: Memory, addr: usize) -> Option<[u8; N]> {
    let mut bytes = [0; N];
    memory.read(addr, &mut bytes).then_some(bytes)
}

fn u32_at(memory: Memory, addr: usize) -> Option<u32> {
    read(memory, addr).map(u32::from_le_bytes)
}

fn ptr_at(memory: Memory, addr: usize) -> Option<usize> {
    read(memory, addr)
        .map(usize::from_le_bytes)
        .filter(|&ptr| ptr > 0x10000)
}

fn amount_at(memory: Memory, addr: usize) -> Option<i64> {
    read(memory, addr).map(i64::from_le_bytes)
}

fn valid_guid(guid: [u8; 16]) -> bool {
    guid[..8].iter().any(|&b| b != 0) && guid[8..].iter().any(|&b| b != 0)
}

struct Inventory {
    memory: Memory,
    base: usize,
    entity_id: u32,
    primary: usize,
}

type CashResult<T> = Result<T, &'static str>;

impl Inventory {
    fn open(host: Host) -> CashResult<Self> {
        let base = host.title_base();
        if host.title_timestamp() != TITLE_TIMESTAMP
            || base == 0
            || (host.title_image_size() as usize) < EMPTY_GUID + 16
        {
            return Err("Cash editing is unavailable on this title build");
        }
        let memory = host.memory();
        let entity_id = ptr_at(memory, base + LOCAL_PED)
            .and_then(|ped| u32_at(memory, ped + PED_ENTITY_ID))
            .filter(|&id| id != 0 && id != u32::MAX)
            .ok_or("Active protagonist inventory is unavailable")?;
        let mut inventory = Self {
            memory,
            base,
            entity_id,
            primary: 0,
        };
        let args = [u64::from(entity_id)];
        for (rva, error) in [
            (GET_INV, "Cash inventory lookup faulted"),
            (GET_INV_ALT, "Alternate cash inventory lookup faulted"),
        ] {
            let ptr = inventory.call(rva, &args, error)? as usize;
            if ptr > 0x10000 {
                inventory.primary = ptr;
                return Ok(inventory);
            }
        }
        Err("Active protagonist inventory is unavailable")
    }

    fn call(&self, rva: usize, args: &[u64], error: &'static str) -> CashResult<u64> {
        // SAFETY: the title revision and image size were checked before opening this inventory.
        // Integer cells and out-pointers below match the installed Menyoo Win64 bindings.
        unsafe { self.memory.call_win64(self.base + rva, args) }.map_err(|_| error)
    }

    fn slot_balance(&self, slot: u32) -> CashResult<i64> {
        self.call(
            GET_BALANCE,
            &[self.primary as u64, CASH_ITEM.into(), slot.into()],
            "Cash balance query faulted",
        )
        .map(|qty| (qty as i64).max(0))
    }

    fn balance(&self, bucket: Bucket) -> CashResult<i64> {
        bucket.read_slots().iter().try_fold(0i64, |total, &slot| {
            Ok(total.saturating_add(self.slot_balance(slot)?))
        })
    }

    fn slot_def(&self, hash: u32) -> CashResult<u64> {
        self.call(LOOKUP_SLOT, &[hash.into()], "Cash slot lookup faulted")
    }

    fn capacity(&self, bucket: Bucket, def: u64, slots: &[Slot]) -> CashResult<i64> {
        if def <= 0x10000 {
            return Ok(0);
        }
        let cap = self.call(
            MAX_CAPACITY,
            &[self.primary as u64, CASH_ITEM.into(), def],
            "Cash capacity query faulted",
        )? as i64;
        if bucket != Bucket::Bank || cap != -1 {
            return Ok(cap);
        }
        // Checking can have a raw unlimited leaf while its owned tiers still have a finite cap.
        let headroom = slots.iter().fold(0i64, |sum, slot| {
            sum.saturating_add(if slot.available < 0 {
                MAX_ADD
            } else {
                slot.available
            })
        });
        let checking = self.slot_balance(CHECKING_SLOT)?;
        Ok(if headroom >= MAX_ADD || (checking == 0 && headroom == 0) {
            -1
        } else {
            checking.saturating_add(headroom)
        })
    }

    fn slots(&self, owner: usize, def: u64, amount: i64, retry_one: bool) -> CashResult<Vec<Slot>> {
        if def <= 0x10000 {
            return Ok(Vec::new());
        }
        let mut list = SlotList {
            capacity: 4,
            count: 0,
            data: std::ptr::null_mut(),
            inline: [0; 4 * 0x38],
        };
        list.data = list.inline.as_mut_ptr();
        let ptr = (&raw mut list) as u64;
        let find = |quantity: i64| {
            self.call(
                FIND_SLOTS,
                &[owner as u64, CASH_ITEM.into(), quantity as u64, ptr, def, 0],
                "Cash slot search faulted",
            )
        };
        let result = (|| {
            let mut ok = find(amount)? as u8 != 0;
            if retry_one && list.count == 0 {
                ok = find(1)? as u8 != 0;
            }
            if (!retry_one && !ok) || list.data.is_null() {
                return Ok(Vec::new());
            }
            let inline = list.data == list.inline.as_mut_ptr();
            let count = list
                .count
                .min(list.capacity)
                .min(if inline { 4 } else { 16 });
            Ok((0..count)
                .filter_map(|index| {
                    let offset = index as usize * 0x38;
                    let entry = if inline {
                        list.inline[offset..offset + 0x38].try_into().ok()?
                    } else {
                        read::<0x38>(self.memory, (list.data as usize).checked_add(offset)?)?
                    };
                    Some(Slot {
                        parent: entry[..0x10].try_into().ok()?,
                        item: entry[0x10..0x20].try_into().ok()?,
                        available: i64::from_le_bytes(entry[0x20..0x28].try_into().ok()?),
                        hash: u32::from_le_bytes(entry[0x30..0x34].try_into().ok()?),
                    })
                })
                .collect())
        })();
        if !list.data.is_null() && list.data != list.inline.as_mut_ptr() {
            // Menyoo uses the zero-item reset to free a title-allocated slot list.
            let release = self.call(
                FIND_SLOTS,
                &[owner as u64, 0, 0, ptr, 0, 0],
                "Cash slot cleanup faulted",
            );
            result.and_then(|slots| release.map(|_| slots))
        } else {
            result
        }
    }

    fn valid_tx(&self, tx: u32) -> bool {
        tx != 0 && u32_at(self.memory, self.base + INVALID_TX) != Some(tx)
    }

    fn submit_add(&self, host: Host, slot: Slot, amount: i64, existing: bool) -> CashResult<bool> {
        if !valid_guid(slot.parent) || slot.hash == 0 {
            return Ok(false);
        }
        let parent = Guid(slot.parent);
        let item = Guid(if existing && valid_guid(slot.item) {
            slot.item
        } else {
            read(self.memory, self.base + EMPTY_GUID).unwrap_or_default()
        });
        // PengVIn's generic call_win64 accepts at most eight arguments. Menyoo's
        // ten-argument constructor needs a typed Win64 call under the host fault guard.
        type Constructor = unsafe extern "win64" fn(
            *mut u8,
            u32,
            i64,
            *const [u8; 16],
            u32,
            u8,
            u32,
            *const [u8; 16],
            u64,
            u8,
        ) -> *mut u8;
        // SAFETY: Inventory::open gates the title build and image size. ADD_CTOR and
        // the signature above are from Menyoo's bindings for that build.
        let constructor: Constructor = unsafe { std::mem::transmute(self.base + ADD_CTOR) };
        let guard = host.memory_ext();
        for reason in ADD_REASONS {
            let mut tx = 0u32;
            let mut request = AddRequest([0; 0x200]);
            let request_ptr = request.0.as_mut_ptr();
            // SAFETY: this runs synchronously on the script tick with aligned live buffers.
            guard
                .run_guarded(|| unsafe {
                    constructor(
                        request_ptr,
                        CASH_ITEM,
                        amount,
                        &parent.0,
                        slot.hash,
                        0,
                        reason as u32,
                        &item.0,
                        0,
                        1,
                    );
                })
                .map_err(|_| "Cash deposit request construction faulted")?;
            let ptr = request_ptr as u64;
            let submitted = self.call(
                SUBMIT,
                &[self.primary as u64, (&raw mut tx) as u64, ptr, 0],
                "Cash deposit submission faulted",
            );
            let cleanup = self.call(ADD_DTOR, &[ptr], "Cash deposit request cleanup faulted");
            submitted?;
            cleanup?;
            if self.valid_tx(tx) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn submit_empty_pocket(&self, amount: i64) -> CashResult<bool> {
        let mut flags = [0u8; 16];
        flags[0] = 1;
        for reason in ADD_REASONS {
            let mut tx = 0u32;
            self.call(
                ADD_EMPTY_POCKET,
                &[
                    self.primary as u64,
                    (&raw mut tx) as u64,
                    CASH_ITEM.into(),
                    amount as u64,
                    reason,
                    flags.as_ptr() as u64,
                ],
                "Empty Pocket Cash deposit faulted",
            )?;
            if self.valid_tx(tx) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn owners(&self) -> CashResult<[usize; 3]> {
        let alt = self.call(
            GET_INV_ALT,
            &[self.entity_id.into()],
            "Alternate cash inventory lookup faulted",
        )? as usize;
        let sub = (alt > 0x10000)
            .then(|| ptr_at(self.memory, alt + 0x198))
            .flatten()
            .unwrap_or(0);
        Ok([
            self.primary,
            if alt == self.primary { 0 } else { alt },
            if sub == self.primary || sub == alt {
                0
            } else {
                sub
            },
        ])
    }

    fn stacks(&self, bucket: Bucket, for_add: bool) -> CashResult<Vec<Stack>> {
        let slots = bucket.read_slots();
        let mut defs = [0; 2];
        let hashes = if for_add { &slots[..1] } else { slots };
        for (def, &hash) in defs.iter_mut().zip(hashes) {
            *def = self.slot_def(hash)?;
        }
        let mut stacks = Vec::new();
        let owners = if for_add {
            [self.primary, 0, 0]
        } else {
            self.owners()?
        };
        for owner in owners.into_iter().filter(|&owner| owner > 0x10000) {
            let mut guids = Vec::new();
            for def in defs {
                guids.extend(
                    self.slots(owner, def, MAX_ADD, true)?
                        .into_iter()
                        .filter_map(|slot| valid_guid(slot.item).then_some(slot.item)),
                );
            }
            self.scan_owner(owner, bucket, for_add, &guids, &mut stacks);
        }
        Ok(stacks)
    }

    fn scan_owner(
        &self,
        owner: usize,
        bucket: Bucket,
        for_add: bool,
        guids: &[[u8; 16]],
        stacks: &mut Vec<Stack>,
    ) {
        let memory = self.memory;
        let Some(inner) = ptr_at(memory, owner + 0x10) else {
            return;
        };
        let (Some(groups @ 1..=4096), Some(table)) =
            (u32_at(memory, inner + 0x60), ptr_at(memory, inner + 0x68))
        else {
            return;
        };
        let root = read::<1>(memory, self.base + CHAR_ROOT_INDEX)
            .filter(|&[index]| index < 32)
            .and_then(|[index]| ptr_at(memory, owner + 0x70 + index as usize * 8));
        for group in 0..groups as usize {
            let group = table + group * 0x190;
            let Some(ctrl) = read::<16>(memory, group) else {
                break;
            };
            for (index, byte) in ctrl.into_iter().enumerate() {
                if byte & 0x80 != 0 {
                    continue;
                }
                let entry = group + 0x10 + index * 0x18;
                let (Some(guid), Some(ptr)) = (read(memory, entry), ptr_at(memory, entry + 0x10))
                else {
                    continue;
                };
                if !valid_guid(guid)
                    || stacks.iter().any(|stack| stack.ptr == ptr)
                    || !self.is_cash(ptr)
                {
                    continue;
                }
                let hash = u32_at(memory, ptr + 0x40).unwrap_or_default();
                let matches_leaf = match bucket {
                    Bucket::Wallet => [POCKET_SLOT, POCKET_LEAF].contains(&hash),
                    Bucket::Bank => {
                        CHECKING_LEAVES.contains(&hash)
                            || hash == CHECKING_SLOT
                            || (!for_add
                                && [CHECKING_ALT_SLOT, STARTER_WALLET_LEAF].contains(&hash))
                    }
                };
                if if guids.is_empty() {
                    !matches_leaf || root.is_some_and(|root| !under_root(memory, ptr, root))
                } else {
                    !guids.contains(&guid)
                } {
                    continue;
                }
                let Some(amount) = amount_at(memory, ptr + 0x18).filter(|&amount| amount >= 0)
                else {
                    continue;
                };
                stacks.push(Stack {
                    owner,
                    ptr,
                    amount,
                    slot: Slot {
                        parent: ptr_at(memory, ptr + 0x30)
                            .and_then(|parent| read(memory, parent + 0x20))
                            .unwrap_or_default(),
                        item: guid,
                        hash,
                        available: 0,
                    },
                });
            }
        }
    }

    fn is_cash(&self, ptr: usize) -> bool {
        ptr_at(self.memory, ptr + 0x38).and_then(|meta| u32_at(self.memory, meta + 8))
            == Some(CASH_ITEM)
    }

    fn submit_remove(&self, stack: &Stack, amount: i64) -> CashResult<bool> {
        let guid = Guid(stack.slot.item);
        for reason in REMOVE_REASONS {
            let mut tx = 0u32;
            self.call(
                REMOVE_GUID,
                &[
                    stack.owner as u64,
                    (&raw mut tx) as u64,
                    guid.0.as_ptr() as u64,
                    amount as u64,
                    reason,
                ],
                "Cash withdrawal submission faulted",
            )?;
            if self.valid_tx(tx) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn publish(&self) -> CashResult<()> {
        self.call(
            PUBLISH,
            &[self.primary as u64],
            "Phone bank refresh faulted",
        )
        .map(|_| ())
    }
}

fn under_root(memory: Memory, mut ptr: usize, root: usize) -> bool {
    for _ in 0..10 {
        if ptr == root {
            return true;
        }
        let Some(parent) = ptr_at(memory, ptr + 0x30) else {
            break;
        };
        ptr = parent;
    }
    false
}

#[repr(C, align(16))]
struct SlotList {
    capacity: u32,
    count: u32,
    data: *mut u8,
    inline: [u8; 4 * 0x38],
}

#[repr(C, align(16))]
struct Guid([u8; 16]);

#[repr(C, align(16))]
struct AddRequest([u8; 0x200]);

#[derive(Clone, Copy)]
struct Slot {
    parent: [u8; 16],
    item: [u8; 16],
    available: i64,
    hash: u32,
}

struct Stack {
    owner: usize,
    ptr: usize,
    amount: i64,
    slot: Slot,
}

pub(crate) fn balances(host: Host) -> CashResult<Cash> {
    let inventory = Inventory::open(host)?;
    Ok(Cash {
        pocket: inventory.balance(Bucket::Wallet)?,
        buckme: inventory.balance(Bucket::Bank)?,
    })
}

#[derive(Clone, Copy)]
pub(crate) enum Edit {
    Add(i64),
    Remove(i64),
    Zero,
}

pub(crate) struct Pending {
    entity_id: u32,
    primary: usize,
    bucket: Bucket,
    before: i64,
    target: i64,
    edit: Edit,
    cap: i64,
    ticks: u8,
}

pub(crate) enum Start {
    Pending(Pending),
    Finished(String),
}

pub(crate) fn begin(host: Host, bucket: Bucket, edit: Edit) -> CashResult<Start> {
    let inv = Inventory::open(host)?;
    let before = inv.balance(bucket)?;
    let mut cap = 0;
    let target = match edit {
        Edit::Add(requested) => {
            let account_slot = bucket.read_slots()[0];
            let def = inv.slot_def(account_slot)?;
            let slots = inv.slots(inv.primary, def, MAX_ADD, false)?;
            cap = inv.capacity(bucket, def, &slots)?;
            let account_balance = if bucket == Bucket::Bank {
                inv.slot_balance(account_slot)?
            } else {
                before
            };
            let requested = requested.clamp(0, MAX_ADD);
            let amount = if cap > 0 {
                requested.min(cap.saturating_sub(account_balance).max(0))
            } else {
                requested
            };
            if amount == 0 {
                return Err("This cash account is at its current limit");
            }
            let mut remaining = amount;
            for slot in slots {
                let give = if slot.available < 0 {
                    remaining
                } else {
                    remaining.min(slot.available)
                };
                if give > 0 && inv.submit_add(host, slot, give, false)? {
                    remaining -= give;
                    if remaining == 0 {
                        break;
                    }
                }
            }
            if remaining == amount {
                let stacks = inv.stacks(bucket, true)?;
                let stack = stacks.iter().max_by_key(|stack| stack.amount);
                if let Some(stack) = stack {
                    if inv.submit_add(host, stack.slot, amount, true)? {
                        remaining = 0;
                    } else {
                        fallback_add(&inv, stack, account_balance, cap, amount)?;
                        return report(&inv, bucket, edit, before).map(Start::Finished);
                    }
                } else if bucket == Bucket::Wallet
                    && before == 0
                    && inv.submit_empty_pocket(amount)?
                {
                    remaining = 0;
                }
            }
            let accepted = amount - remaining;
            if accepted == 0 {
                return Err(if bucket == Bucket::Bank && cap == 0 && before == 0 {
                    "BuckMe Checking is not set up in this save"
                } else {
                    "The game refused the deposit"
                });
            }
            before.saturating_add(accepted)
        }
        Edit::Remove(_) | Edit::Zero => {
            let mut remaining = match edit {
                Edit::Remove(amount) => amount.clamp(0, before),
                _ => before,
            };
            if remaining == 0 {
                return Ok(Start::Finished(format!("{} is already $0", bucket.label())));
            }
            let requested = remaining;
            for stack in inv.stacks(bucket, false)? {
                let take = remaining.min(stack.amount);
                if take > 0 && inv.submit_remove(&stack, take)? {
                    remaining -= take;
                    if remaining == 0 {
                        break;
                    }
                }
            }
            if remaining == requested {
                return Err("The game refused the withdrawal from this account");
            }
            before - (requested - remaining)
        }
    };
    Ok(Start::Pending(Pending {
        entity_id: inv.entity_id,
        primary: inv.primary,
        bucket,
        before,
        target,
        edit,
        cap,
        ticks: SETTLE_TICKS,
    }))
}

fn fallback_add(
    inv: &Inventory,
    stack: &Stack,
    current: i64,
    cap: i64,
    amount: i64,
) -> CashResult<()> {
    let amount = if cap > 0 {
        amount.min(cap.saturating_sub(current))
    } else if cap == -1 {
        amount
    } else {
        0
    };
    if amount <= 0 || !inv.is_cash(stack.ptr) {
        return Err("The game did not apply the deposit");
    }
    let old = amount_at(inv.memory, stack.ptr + 0x18)
        .filter(|&old| old >= 0)
        .ok_or("Cash stack is unavailable")?;
    let new = old.saturating_add(amount).min(999_999_999);
    // SAFETY: this is a freshly located, verified currency stack for the active account.
    // Only Menyoo's last-resort deposit path writes quantity; withdrawals are always native.
    if new <= old || !unsafe { inv.memory.write(stack.ptr + 0x18, &new.to_le_bytes()) } {
        return Err("The game did not apply the deposit");
    }
    Ok(())
}

fn report(inv: &Inventory, bucket: Bucket, edit: Edit, before: i64) -> CashResult<String> {
    let now = inv.balance(bucket)?;
    let label = bucket.label();
    let status = match edit {
        Edit::Add(_) if now > before => format!("{label} +${} | Now ${now}", now - before),
        Edit::Remove(_) | Edit::Zero if now < before => {
            format!("{label} -${} | Now ${now}", before - now)
        }
        Edit::Add(_) => return Err("The game did not apply the deposit"),
        _ => return Err("The game did not apply the withdrawal"),
    };
    inv.publish()?;
    Ok(status)
}

impl Pending {
    pub(crate) fn tick(&mut self, host: Host) -> Option<CashResult<String>> {
        self.ticks = self.ticks.checked_sub(1)?;
        (self.ticks == 0).then(|| self.finish(host))
    }

    fn finish(&self, host: Host) -> CashResult<String> {
        let inv = Inventory::open(host)?;
        if inv.entity_id != self.entity_id || inv.primary != self.primary {
            return Err("Cash confirmation cancelled: active inventory changed");
        }
        if matches!(self.edit, Edit::Add(_)) {
            let current = inv.balance(self.bucket)?;
            if current >= self.before
                && current < self.target
                && let Some(stack) = inv
                    .stacks(self.bucket, true)?
                    .iter()
                    .max_by_key(|stack| stack.amount)
            {
                let cap_balance = if self.bucket == Bucket::Bank {
                    inv.slot_balance(CHECKING_SLOT)?
                } else {
                    current
                };
                // Keep an already committed partial deposit even if fallback has no more headroom.
                let result =
                    fallback_add(&inv, stack, cap_balance, self.cap, self.target - current);
                if current == self.before {
                    result?;
                }
            }
        }
        report(&inv, self.bucket, self.edit, self.before)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pengvin_kit::pengvin_mod::hooks::GuardedFn;
    use pengvin_test::Title;
    use std::cell::RefCell;

    fn title_base() -> usize {
        constructor_mock as *const () as usize - ADD_CTOR
    }
    const PED: usize = 0x0002_0000_0000;
    const INV: usize = PED + 0x1000;
    const INNER: usize = PED + 0x2000;
    const TABLE: usize = PED + 0x3000;
    const ITEMS: usize = PED + 0x4000;
    const PARENTS: usize = PED + 0x5000;
    const META: usize = PED + 0x6000;
    const DEF: usize = PED + 0x7000;
    const POCKET: usize = 0;
    const CHECKING: usize = 1;
    const CHECKING_TIER: usize = 2;
    const SAVINGS: usize = 3;

    fn guid(index: usize) -> [u8; 16] {
        [(index + 1) as u8; 16]
    }

    struct Ledger {
        id: u32,
        amounts: [i64; 4],
        queued: Vec<(usize, i64)>,
        request: Option<(usize, i64)>,
        writes: usize,
        publishes: usize,
        search_miss: bool,
        reject_add: Option<usize>,
        empty_pocket: bool,
        in_guard: bool,
        constructor_fault: bool,
    }

    impl Default for Ledger {
        fn default() -> Self {
            Self {
                id: 444,
                amounts: [1_000, 1_500, 1_000, 10_000],
                queued: Vec::new(),
                request: None,
                writes: 0,
                publishes: 0,
                search_miss: false,
                reject_add: None,
                empty_pocket: false,
                in_guard: false,
                constructor_fault: false,
            }
        }
    }

    thread_local! {
        static LEDGER: RefCell<Ledger> = RefCell::new(Ledger::default());
    }

    unsafe extern "C" fn read_mock(address: usize, out: *mut u8, len: usize) -> bool {
        let out = unsafe { std::slice::from_raw_parts_mut(out, len) };
        LEDGER.with_borrow(|ledger| {
            match address {
                a if a == title_base() + LOCAL_PED && len == 8 => {
                    out.copy_from_slice(&PED.to_le_bytes())
                }
                a if a == PED + PED_ENTITY_ID && len == 4 => {
                    out.copy_from_slice(&ledger.id.to_le_bytes())
                }
                a if a == INV + 0x10 && len == 8 => out.copy_from_slice(&INNER.to_le_bytes()),
                a if a == INNER + 0x60 && len == 4 => out.copy_from_slice(&1u32.to_le_bytes()),
                a if a == INNER + 0x68 && len == 8 => out.copy_from_slice(&TABLE.to_le_bytes()),
                TABLE if len == 16 => {
                    out.fill(0x80);
                    out[usize::from(ledger.empty_pocket)..4].fill(0);
                }
                a if a == META + 8 && len == 4 => out.copy_from_slice(&CASH_ITEM.to_le_bytes()),
                a if a == title_base() + EMPTY_GUID && len == 16 => out.fill(0),
                a if a == title_base() + INVALID_TX && len == 4 => {
                    out.copy_from_slice(&u32::MAX.to_le_bytes())
                }
                a if (TABLE + 0x10..TABLE + 0x70).contains(&a) => {
                    let (index, offset) = ((a - TABLE - 0x10) / 0x18, (a - TABLE - 0x10) % 0x18);
                    match (offset, len) {
                        (0, 16) => out.copy_from_slice(&guid(index)),
                        (0x10, 8) => out.copy_from_slice(&(ITEMS + index * 0x100).to_le_bytes()),
                        _ => return false,
                    }
                }
                a if (ITEMS..ITEMS + 0x400).contains(&a) => {
                    let (index, offset) = ((a - ITEMS) / 0x100, (a - ITEMS) % 0x100);
                    match (offset, len) {
                        (0x18, 8) => out.copy_from_slice(&ledger.amounts[index].to_le_bytes()),
                        (0x30, 8) => out.copy_from_slice(&(PARENTS + index * 0x100).to_le_bytes()),
                        (0x38, 8) => out.copy_from_slice(&META.to_le_bytes()),
                        (0x40, 4) => out.copy_from_slice(
                            &[
                                POCKET_LEAF,
                                CHECKING_LEAVES[0],
                                CHECKING_LEAVES[1],
                                0x937A_1270,
                            ][index]
                                .to_le_bytes(),
                        ),
                        _ => return false,
                    }
                }
                a if (PARENTS..PARENTS + 0x400).contains(&a)
                    && len == 16
                    && (a - PARENTS) % 0x100 == 0x20 =>
                {
                    out.copy_from_slice(&guid(4 + (a - PARENTS) / 0x100));
                }
                _ => return false,
            }
            true
        })
    }

    unsafe extern "C" fn write_mock(address: usize, data: *const u8, len: usize) -> bool {
        if !(ITEMS..ITEMS + 0x400).contains(&address)
            || (address - ITEMS) % 0x100 != 0x18
            || len != 8
        {
            return false;
        }
        LEDGER.with_borrow_mut(|ledger| {
            ledger.writes += 1;
            ledger.amounts[(address - ITEMS) / 0x100] =
                i64::from_le_bytes(unsafe { (data as *const [u8; 8]).read() });
        });
        true
    }

    unsafe extern "win64" fn constructor_mock(
        request: *mut u8,
        item_hash: u32,
        amount: i64,
        parent: *const [u8; 16],
        hash: u32,
        mode: u8,
        reason: u32,
        existing: *const [u8; 16],
        extra: u64,
        notify: u8,
    ) -> *mut u8 {
        // SAFETY: the constructor ABI receives two live GUID buffers from submit_add.
        let (parent, existing) = unsafe { (parent.read(), existing.read()) };
        LEDGER.with_borrow_mut(|ledger| {
            let index = [POCKET_LEAF, CHECKING_LEAVES[0], CHECKING_LEAVES[1]]
                .into_iter()
                .enumerate()
                .find_map(|(index, slot)| {
                    (hash == slot && parent == guid(4 + index)).then_some(index)
                });
            if let Some(index) = index
                && ledger.in_guard
                && item_hash == CASH_ITEM
                && mode == 0
                && ADD_REASONS.contains(&u64::from(reason))
                && existing
                    == if ledger.search_miss {
                        guid(index)
                    } else {
                        [0; 16]
                    }
                && extra == 0
                && notify == 1
            {
                ledger.request = Some((index, amount));
                request
            } else {
                std::ptr::null_mut()
            }
        })
    }

    unsafe extern "C" fn guard_mock(
        _: usize,
        callback: GuardedFn,
        arg: usize,
        _: *mut u32,
        _: *mut usize,
    ) -> bool {
        if LEDGER.with_borrow(|ledger| ledger.constructor_fault) {
            return false;
        }
        LEDGER.with_borrow_mut(|ledger| ledger.in_guard = true);
        // SAFETY: the SDK passes a synchronous callback and its live context.
        unsafe { callback(arg) };
        LEDGER.with_borrow_mut(|ledger| ledger.in_guard = false);
        true
    }

    unsafe extern "C" fn call_mock(
        address: usize,
        args: *const u64,
        len: usize,
        out: *mut u64,
        _: *mut u32,
    ) -> bool {
        // Match the stock PengVIn bridge's real argument limit.
        if len > 8 {
            return false;
        }
        let args = unsafe { std::slice::from_raw_parts(args, len) };
        LEDGER.with_borrow_mut(|ledger| {
            let value = match address - title_base() {
                GET_INV | GET_INV_ALT if args == [u64::from(ledger.id)] => INV as u64,
                GET_BALANCE if args[..2] == [INV as u64, CASH_ITEM.into()] => {
                    match args[2] as u32 {
                        POCKET_SLOT => ledger.amounts[POCKET] as u64,
                        CHECKING_SLOT => {
                            (ledger.amounts[CHECKING] + ledger.amounts[CHECKING_TIER]) as u64
                        }
                        CHECKING_ALT_SLOT => 0,
                        _ => return false,
                    }
                }
                LOOKUP_SLOT => match args[0] as u32 {
                    POCKET_SLOT => DEF as u64,
                    CHECKING_SLOT => DEF as u64 + 8,
                    CHECKING_ALT_SLOT => 0,
                    _ => return false,
                },
                MAX_CAPACITY if len == 3 => {
                    if args[2] == DEF as u64 {
                        2_000
                    } else {
                        4_000
                    }
                }
                FIND_SLOTS if len == 6 && args[..2] == [INV as u64, CASH_ITEM.into()] => {
                    let list = unsafe { &mut *(args[3] as *mut SlotList) };
                    let indices: &[_] = if ledger.search_miss {
                        &[]
                    } else if args[4] == DEF as u64 {
                        &[POCKET]
                    } else {
                        &[CHECKING, CHECKING_TIER]
                    };
                    list.count = indices.len() as u32;
                    for (entry, &index) in list.inline.chunks_exact_mut(0x38).zip(indices) {
                        let (hash, cap) = match index {
                            POCKET => (POCKET_LEAF, 2_000),
                            CHECKING => (CHECKING_LEAVES[0], 1_750),
                            _ => (CHECKING_LEAVES[1], 2_250),
                        };
                        entry[..0x10].copy_from_slice(&guid(4 + index));
                        entry[0x10..0x20].copy_from_slice(&guid(index));
                        entry[0x20..0x28]
                            .copy_from_slice(&(cap - ledger.amounts[index]).to_le_bytes());
                        entry[0x30..0x34].copy_from_slice(&hash.to_le_bytes());
                    }
                    1
                }
                SUBMIT if len == 4 => {
                    let Some(request) = ledger.request.take() else {
                        return false;
                    };
                    if ledger.reject_add != Some(request.0) {
                        ledger.queued.push(request);
                        unsafe { (args[1] as *mut u32).write(123) };
                    }
                    0
                }
                ADD_DTOR if len == 1 => 0,
                REMOVE_GUID if len == 5 && args[0] == INV as u64 => {
                    let item = unsafe { (args[2] as *const [u8; 16]).read() };
                    let index = (0..3).find(|&i| item == guid(i)).unwrap();
                    ledger.queued.push((index, -(args[3] as i64)));
                    unsafe { (args[1] as *mut u32).write(456) };
                    0
                }
                ADD_EMPTY_POCKET if len == 6 && args[2] == u64::from(CASH_ITEM) => {
                    ledger.queued.push((POCKET, args[3] as i64));
                    unsafe { (args[1] as *mut u32).write(321) };
                    0
                }
                PUBLISH if args == [INV as u64] => {
                    ledger.publishes += 1;
                    0
                }
                _ => return false,
            };
            unsafe { out.write(value) };
            true
        })
    }

    fn title() -> Title {
        Title::builder()
            .host(|host| {
                host.title_timestamp = TITLE_TIMESTAMP;
                host.title_base = title_base();
                host.title_image_size = 0x0B00_0000;
                host.memory.read = read_mock;
                host.memory.write = write_mock;
                host.memory.call_win64 = call_mock;
                host.memory_ext.run_guarded = guard_mock;
            })
            .start::<crate::Menyoo>()
    }

    fn pending(host: Host, bucket: Bucket, edit: Edit) -> Pending {
        match begin(host, bucket, edit).unwrap() {
            Start::Pending(pending) => pending,
            Start::Finished(message) => panic!("unexpected immediate completion: {message}"),
        }
    }

    fn settle(host: Host, mut pending: Pending, commit: bool) -> CashResult<String> {
        for _ in 1..SETTLE_TICKS {
            assert!(pending.tick(host).is_none());
        }
        LEDGER.with_borrow_mut(|ledger| {
            for (index, amount) in ledger.queued.drain(..) {
                if commit {
                    ledger.amounts[index] += amount;
                }
            }
        });
        let result = pending.tick(host).unwrap();
        assert!(pending.tick(host).is_none());
        result
    }

    #[test]
    fn constructor_fault_does_not_submit_or_change_either_balance() {
        let title = title();
        title.run(|| {
            let host = title.host();
            LEDGER.with_borrow_mut(|ledger| ledger.constructor_fault = true);
            for bucket in [Bucket::Wallet, Bucket::Bank] {
                assert!(matches!(
                    begin(host, bucket, Edit::Add(500)),
                    Err("Cash deposit request construction faulted")
                ));
            }
            LEDGER.with_borrow_mut(|ledger| {
                assert!(ledger.queued.is_empty());
                assert_eq!(ledger.writes, 0);
                ledger.constructor_fault = false;
            });
            let add = pending(host, Bucket::Wallet, Edit::Add(500));
            assert_eq!(
                settle(host, add, true).unwrap(),
                "Pocket Cash +$500 | Now $1500"
            );
        });
    }

    #[test]
    fn deposits_and_withdrawals_use_account_transactions_and_report_readback() {
        let title = title();
        title.run(|| {
            let host = title.host();
            let deposit = pending(host, Bucket::Wallet, Edit::Add(5_000));
            assert_eq!(balances(host).unwrap().pocket, 1_000);
            assert_eq!(
                settle(host, deposit, true).unwrap(),
                "Pocket Cash +$1000 | Now $2000"
            );
            let withdraw = pending(host, Bucket::Wallet, Edit::Remove(500));
            assert_eq!(
                settle(host, withdraw, true).unwrap(),
                "Pocket Cash -$500 | Now $1500"
            );
            let zero = pending(host, Bucket::Wallet, Edit::Zero);
            assert_eq!(
                settle(host, zero, true).unwrap(),
                "Pocket Cash -$1500 | Now $0"
            );

            let deposit = pending(host, Bucket::Bank, Edit::Add(2_000));
            assert_eq!(balances(host).unwrap().buckme, 2_500);
            LEDGER.with_borrow(|ledger| {
                assert_eq!(ledger.queued, [(CHECKING, 250), (CHECKING_TIER, 1_250)])
            });
            assert_eq!(
                settle(host, deposit, true).unwrap(),
                "BuckMe +$1500 | Now $4000"
            );
            let withdraw = pending(host, Bucket::Bank, Edit::Remove(2_000));
            assert_eq!(
                settle(host, withdraw, true).unwrap(),
                "BuckMe -$2000 | Now $2000"
            );
            let zero = pending(host, Bucket::Bank, Edit::Zero);
            assert_eq!(settle(host, zero, true).unwrap(), "BuckMe -$2000 | Now $0");
            LEDGER.with_borrow(|ledger| {
                assert_eq!(ledger.amounts[..SAVINGS], [0, 0, 0]);
                assert_eq!(ledger.amounts[SAVINGS], 10_000);
                assert_eq!(ledger.writes, 0);
                assert_eq!(ledger.publishes, 6);
            });
        });
    }

    #[test]
    fn partial_deposit_falls_back_only_for_accepted_transactions() {
        let title = title();
        title.run(|| {
            let host = title.host();
            for commit in [true, false] {
                LEDGER.with_borrow_mut(|ledger| {
                    *ledger = Ledger {
                        reject_add: Some(CHECKING_TIER),
                        ..Ledger::default()
                    };
                });
                let deposit = pending(host, Bucket::Bank, Edit::Add(2_000));
                assert_eq!(
                    settle(host, deposit, commit).unwrap(),
                    "BuckMe +$250 | Now $2750"
                );
                LEDGER.with_borrow(|ledger| {
                    assert_eq!(ledger.writes, usize::from(!commit));
                    assert_eq!(ledger.publishes, 1);
                });
            }
        });
    }

    #[test]
    fn an_unapplied_deposit_can_fall_back_but_a_withdrawal_never_writes_quantity() {
        let title = title();
        title.run(|| {
            let host = title.host();
            let add = pending(host, Bucket::Wallet, Edit::Add(500));
            LEDGER.with_borrow(|ledger| assert_eq!(ledger.writes, 0));
            assert_eq!(
                settle(host, add, false).unwrap(),
                "Pocket Cash +$500 | Now $1500"
            );
            let remove = pending(host, Bucket::Wallet, Edit::Remove(500));
            assert_eq!(
                settle(host, remove, false),
                Err("The game did not apply the withdrawal")
            );
            LEDGER.with_borrow(|ledger| {
                assert_eq!(ledger.amounts[POCKET], 1_500);
                assert_eq!(ledger.writes, 1);
            });
        });
    }

    #[test]
    fn an_empty_pocket_uses_the_native_payment_when_no_slot_is_found() {
        let title = title();
        title.run(|| {
            let host = title.host();
            LEDGER.with_borrow_mut(|ledger| {
                ledger.amounts[POCKET] = 0;
                ledger.empty_pocket = true;
                ledger.search_miss = true;
            });
            let add = pending(host, Bucket::Wallet, Edit::Add(500));
            assert_eq!(
                settle(host, add, true).unwrap(),
                "Pocket Cash +$500 | Now $500"
            );
            LEDGER.with_borrow(|ledger| assert_eq!(ledger.writes, 0));
        });
    }

    #[test]
    fn cash_menu_waits_for_commit_and_shows_the_actual_wallet_delta() {
        use pengvin_kit::prelude::{VK_DOWN, VK_F7, VK_RETURN, VK_UP};

        let title = title();
        for key in [
            VK_F7, VK_DOWN, VK_RETURN, VK_UP, VK_RETURN, VK_DOWN, VK_DOWN, VK_RETURN,
        ] {
            title.press(key);
        }
        assert!(
            title
                .draw()
                .texts()
                .contains(&"Waiting for the game to update the balance...")
        );
        title.press(VK_RETURN);
        title.run(|| {
            LEDGER.with_borrow_mut(|ledger| {
                assert_eq!(ledger.queued, [(POCKET, 1_000)]);
                ledger.queued.clear();
                ledger.amounts[POCKET] += 1_000;
            })
        });
        for _ in 0..SETTLE_TICKS {
            title.frame();
        }
        assert!(
            title
                .draw()
                .texts()
                .contains(&"Pocket Cash +$1000 | Now $2000")
        );
    }

    #[test]
    fn full_checking_slots_can_be_found_without_headroom_and_readback_stays_on_same_ped() {
        let title = title();
        title.run(|| {
            let host = title.host();
            LEDGER.with_borrow_mut(|ledger| {
                ledger.search_miss = true;
                ledger.amounts[CHECKING] = 1_750;
                ledger.amounts[CHECKING_TIER] = 2_250;
            });
            let withdraw = pending(host, Bucket::Bank, Edit::Remove(500));
            assert_eq!(
                settle(host, withdraw, true).unwrap(),
                "BuckMe -$500 | Now $3500"
            );
            let add = pending(host, Bucket::Bank, Edit::Add(500));
            LEDGER.with_borrow_mut(|ledger| ledger.id = 555);
            assert_eq!(
                settle(host, add, false),
                Err("Cash confirmation cancelled: active inventory changed")
            );
            assert_eq!(balances(host).unwrap().buckme, 3_500);
        });
    }
}
