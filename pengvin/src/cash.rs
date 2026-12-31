use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};

use pengvin_kit::pengvin_mod::hooks::Memory;
use pengvin_kit::prelude::Host;

const TITLE_TIMESTAMP: u32 = 1_794_606_036;
const CASH_ITEM: u32 = 0x7C40_7083;
const WALLET_BUCKET: u32 = 0x96F2_DE61;
const BANK_BUCKET: u32 = 0x545A_A73A;
const CASH_RVA: usize = 0x00B7_C9E0;
const BANK_RVA: usize = 0x00B7_C910;
const STASH_RVA: usize = 0x00B7_C990;
const TOTAL_RVA: usize = 0x00B7_CA30;
const HUD_RVA: usize = 0x00B7_CA60;
const INFO_RVA: usize = 0x0AB5_6E38;
const INFO_PED_HANDLE: usize = 0x9C;
const READY_RVA: usize = 0x0012_9270;
const CURRENCY_DEF_RVA: usize = 0x0333_8D40;
const ENTITY_FROM_HANDLE_RVA: usize = 0x050A_B0D0;
const INVENTORY_RVA: usize = 0x02ED_E700;
const FOR_EACH_RVA: usize = 0x02EB_7360;
const COPY16_RVA: usize = 0x008D_04C0;
const NOOP_RVA: usize = 0x0000_4380;
const GRANT_CASH_RVA: usize = 0x01BD_FAB0;
const INVALID_TX_RVA: usize = 0x0AB3_CD80;
const REWARD_TABLE_RVA: usize = 0x0670_ED20;
const REWARD_REASON: u32 = 0xBC94_03C8;
const PAY_REASON: u32 = 0xE945_8527;
const NO_ITEM_ID_RVA: usize = 0x0ABB_6900;
const NEW_TRANSACTION_RVA: usize = 0x02EC_2410;
const FIND_SLOTS_RVA: usize = 0x008F_8C70;
const MAKE_CHANGE_RVA: usize = 0x02EB_A520;
const ADD_CHANGE_RVA: usize = 0x015A_4F20;
const FREE_CHANGE_RVA: usize = 0x00BF_E920;
const COMMIT_RVA: usize = 0x00DA_ABA0;
const FREE_RVA: usize = 0x04D9_C130;
const TX_CHANGES_OFFSET: usize = 0x16C;

// The first twelve bytes of every game function this module calls. The title timestamp and
// these checks keep all paths off when the executable is not the 1.0.2.1 build.
const SIGNATURES: &[(usize, [u8; 12])] = &[
    (
        CASH_RVA,
        [
            0x48, 0x83, 0xEC, 0x28, 0x48, 0x8B, 0x05, 0x4D, 0xA4, 0xFD, 0x09, 0x48,
        ],
    ),
    (
        BANK_RVA,
        [
            0x48, 0x83, 0xEC, 0x28, 0x48, 0x8B, 0x05, 0x1D, 0xA5, 0xFD, 0x09, 0x48,
        ],
    ),
    (
        STASH_RVA,
        [
            0x48, 0x83, 0xEC, 0x28, 0x48, 0x8B, 0x05, 0x9D, 0xA4, 0xFD, 0x09, 0x48,
        ],
    ),
    (
        TOTAL_RVA,
        [
            0x48, 0x83, 0xEC, 0x28, 0x48, 0x8B, 0x05, 0xFD, 0xA3, 0xFD, 0x09, 0x48,
        ],
    ),
    (
        HUD_RVA,
        [
            0x48, 0x83, 0xEC, 0x48, 0x48, 0x8D, 0x44, 0x24, 0x40, 0x4C, 0x8D, 0x5C,
        ],
    ),
    (
        READY_RVA,
        [
            0x48, 0x89, 0xD0, 0x48, 0x85, 0xD2, 0x74, 0x0A, 0x89, 0xCA, 0x48, 0x89,
        ],
    ),
    (
        CURRENCY_DEF_RVA,
        [
            0x56, 0x48, 0x8B, 0x05, 0x58, 0xE8, 0x87, 0x07, 0x48, 0x85, 0xC0, 0x74,
        ],
    ),
    (
        FOR_EACH_RVA,
        [
            0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x81, 0xEC, 0xF8, 0x00, 0x00, 0x00,
        ],
    ),
    (
        COPY16_RVA,
        [
            0x48, 0x85, 0xC9, 0x74, 0x08, 0xC5, 0xF8, 0x10, 0x02, 0xC5, 0xF8, 0x11,
        ],
    ),
    (
        NOOP_RVA,
        [
            0xC3, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC,
        ],
    ),
    (
        ENTITY_FROM_HANDLE_RVA,
        [
            0x48, 0x83, 0xEC, 0x28, 0xE8, 0x17, 0x00, 0x00, 0x00, 0x48, 0x85, 0xC0,
        ],
    ),
    (
        0x0005_1993,
        [
            0x48, 0x8B, 0x05, 0x9E, 0x54, 0xB0, 0x0A, 0x48, 0x85, 0xC0, 0x74, 0x4A,
        ],
    ),
    (
        0x02EB_6CED,
        [
            0x4A, 0x8B, 0x04, 0x19, 0x48, 0x8B, 0x70, 0x38, 0x48, 0x8D, 0x7E, 0x08,
        ],
    ),
    (
        0x02EB_6D00,
        [
            0x44, 0x39, 0x07, 0x75, 0x06, 0x44, 0x39, 0x48, 0x40, 0x74, 0x0B, 0x49,
        ],
    ),
    (
        0x0526_E340,
        [
            0x56, 0x48, 0x83, 0xEC, 0x20, 0xE8, 0x86, 0x8F, 0x1C, 0xFB, 0x48, 0x85,
        ],
    ),
    (
        NEW_TRANSACTION_RVA,
        [
            0x48, 0x83, 0xEC, 0x28, 0x89, 0xD0, 0x48, 0x8D, 0x54, 0x24, 0x27, 0x44,
        ],
    ),
    (
        FIND_SLOTS_RVA,
        [
            0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81,
        ],
    ),
    (
        MAKE_CHANGE_RVA,
        [
            0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xEC, 0x48,
        ],
    ),
    (
        ADD_CHANGE_RVA,
        [
            0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x81, 0xEC, 0x18, 0x02, 0x00, 0x00,
        ],
    ),
    (
        FREE_CHANGE_RVA,
        [
            0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x48,
        ],
    ),
    (
        COMMIT_RVA,
        [
            0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x89, 0xD6, 0x49, 0x8B,
        ],
    ),
    (
        FREE_RVA,
        [
            0xE9, 0x1B, 0x00, 0x00, 0x00, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC,
        ],
    ),
    (
        0x02EC_48AE,
        [
            0xC5, 0xF8, 0x28, 0x05, 0x4A, 0x20, 0xCF, 0x07, 0x48, 0x8D, 0x4C, 0x24,
        ],
    ),
];

static FAULTED: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Bucket {
    Wallet,
    Bank,
}

pub struct Cash {
    pub pocket: i64,
    pub buckme: i64,
    pub stash: i64,
}

fn read_u32(memory: Memory, addr: usize) -> Option<u32> {
    let mut bytes = [0; 4];
    memory
        .read(addr, &mut bytes)
        .then_some(u32::from_le_bytes(bytes))
}

fn read_u64(memory: Memory, addr: usize) -> Option<u64> {
    let mut bytes = [0; 8];
    memory
        .read(addr, &mut bytes)
        .then_some(u64::from_le_bytes(bytes))
}

fn read_i64(memory: Memory, addr: usize) -> Option<i64> {
    read_u64(memory, addr).map(|value| value as i64)
}

fn write_i64(memory: Memory, addr: usize, value: i64) -> bool {
    // SAFETY: the address and width were read and checked by the inventory walk before writing.
    unsafe { memory.write(addr, &value.to_le_bytes()) }
}

fn checked_base(host: Host) -> Result<usize, &'static str> {
    if FAULTED.load(Ordering::Relaxed)
        || host.title_timestamp() != TITLE_TIMESTAMP
        || host.title_base() == 0
    {
        return Err("Cash editing is unavailable on this title build");
    }
    let base = host.title_base();
    let memory = host.memory();
    for &(offset, expected) in SIGNATURES {
        // Keep only the title-verified signatures. The older inventory/copy helper entries
        // in this table did not match the current executable and blocked every cash action.
        if matches!(
            offset,
            FOR_EACH_RVA
                | COPY16_RVA
                | NOOP_RVA
                | 0x0005_1993
                | 0x02EB_6CED
                | 0x02EB_6D00
                | 0x0526_E340
                | 0x02EC_48AE
        ) {
            continue;
        }
        let Some(address) = base.checked_add(offset) else {
            return Err("Cash editing is unavailable on this title build");
        };
        let mut actual = [0; 12];
        if !memory.read(address, &mut actual) || actual != expected {
            return Err("Cash editing is unavailable on this title build");
        }
    }
    Ok(base)
}

fn call(host: Host, addr: usize, args: &[u64]) -> Result<u64, &'static str> {
    // SAFETY: the caller supplies the checked function address and its documented Win64 arguments.
    match unsafe { host.memory().call_win64(addr, args) } {
        Ok(value) => Ok(value),
        Err(_) => {
            FAULTED.store(true, Ordering::Relaxed);
            Err("The game code faulted; cash editing is off until restart")
        }
    }
}

fn balance(host: Host, base: usize, rva: usize) -> Result<i64, &'static str> {
    call(host, base + rva, &[]).map(|value| value as i64)
}

pub fn balances(host: Host) -> Result<Cash, &'static str> {
    let base = checked_base(host)?;
    Ok(Cash {
        pocket: balance(host, base, CASH_RVA)?.max(0),
        buckme: balance(host, base, BANK_RVA)?.max(0),
        stash: balance(host, base, STASH_RVA)?.max(0),
    })
}

fn inventory(host: Host, base: usize) -> Result<u64, &'static str> {
    let memory = host.memory();
    let info = read_u64(memory, base + INFO_RVA).ok_or("The local player is unavailable")?;
    if info <= 0x10000 {
        return Err("The local player is unavailable");
    }
    let handle = read_u32(memory, info as usize + INFO_PED_HANDLE)
        .ok_or("The local player is unavailable")?;
    if handle == 0 {
        return Err("The local player is unavailable");
    }
    let value = call(host, base + ENTITY_FROM_HANDLE_RVA, &[u64::from(handle)])?;
    if value <= 0x10000 {
        return Err("The player inventory is unavailable");
    }
    Ok(value)
}

#[repr(C)]
struct CashReward {
    hash: u32,
    amount: f32,
    flags: u32,
}

#[repr(C)]
struct RewardRequest {
    vtable: u64,
    context: u64,
    kind: u32,
    flags: u32,
    reason: u32,
    reserved: u32,
    capacity: u32,
    count: u32,
    rewards: *mut CashReward,
    extra_capacity: u32,
    extra_count: u32,
    extra: *mut u8,
}

pub fn add_wallet(host: Host, requested: i64) -> Result<i64, &'static str> {
    let base = checked_base(host)?;
    if requested <= 0 {
        return Err("Enter an amount greater than zero");
    }
    let owner = call(host, base + INVENTORY_RVA, &[])?;
    if owner <= 0x10000 {
        return Err("The player inventory is unavailable");
    }
    let before = call(
        host,
        base + 0x00B1_EF00,
        &[owner, u64::from(CASH_ITEM), u64::from(WALLET_BUCKET)],
    )? as i64;
    if before < 0 {
        return Err("The wallet balance is unavailable");
    }
    let amount = requested.min(20_000 - before);
    if amount <= 0 {
        return Err("The wallet is full ($20,000 limit)");
    }
    let mut reward = CashReward {
        hash: 0x64C3_5A35,
        amount: amount as f32,
        flags: 0,
    };
    let mut request = RewardRequest {
        vtable: (base + REWARD_TABLE_RVA) as u64,
        context: 0,
        kind: REWARD_REASON,
        flags: 0,
        reason: PAY_REASON,
        reserved: 0,
        capacity: 1,
        count: 1,
        rewards: &mut reward,
        extra_capacity: 0,
        extra_count: 0,
        extra: std::ptr::null_mut(),
    };
    let mut transaction = 0u32;
    let args = [
        owner,
        (&mut transaction as *mut u32) as u64,
        (&mut request as *mut RewardRequest) as u64,
        2,
    ];
    call(host, base + GRANT_CASH_RVA, &args)?;
    let invalid = read_u32(host.memory(), base + INVALID_TX_RVA).unwrap_or(0);
    if transaction != 0 && transaction != invalid {
        Ok(amount)
    } else {
        Err("The game refused the cash payment")
    }
}

#[repr(C, align(16))]
struct SlotList {
    capacity: u32,
    count: u32,
    data: *mut u8,
    own: [u8; 4 * 0x38],
}

#[repr(C, align(16))]
struct Change([u8; 0x200]);

pub fn add_bank(host: Host, requested: i64) -> Result<i64, &'static str> {
    let base = checked_base(host)?;
    if requested <= 0 {
        return Err("Enter an amount greater than zero");
    }
    let inventory = inventory(host, base)?;
    let memory = host.memory();
    let id =
        read_u32(memory, inventory as usize + 0x0C).ok_or("The player inventory is not ready")?;
    let storage =
        read_u64(memory, inventory as usize + 0x10).ok_or("The player inventory is not ready")?;
    let query = read_u64(memory, inventory as usize + 0x198)
        .filter(|&value| value > 0x10000)
        .ok_or("The player inventory is not ready")?;
    let _ = call(host, base + READY_RVA, &[u64::from(id), storage])?;
    let definition = call(host, base + CURRENCY_DEF_RVA, &[u64::from(BANK_BUCKET)])?;
    if definition <= 0x10000 {
        return Err("BuckMe is not available");
    }
    let before = balance(host, base, BANK_RVA)?;
    if before >= 999_999_999 {
        return Err("BuckMe is full for the current story limit");
    }
    let amount = requested.min(999_999_999 - before);
    let tx = call(
        host,
        base + NEW_TRANSACTION_RVA,
        &[query, u64::from(REWARD_REASON), 0, 0],
    )?;
    if tx <= 0x10000 {
        return Err("The game refused the BuckMe transaction");
    }
    let mut slots = SlotList {
        capacity: 4,
        count: 0,
        data: std::ptr::null_mut(),
        own: [0; 4 * 0x38],
    };
    slots.data = slots.own.as_mut_ptr();
    let found = call(
        host,
        base + FIND_SLOTS_RVA,
        &[
            query,
            u64::from(CASH_ITEM),
            amount as u64,
            (&mut slots as *mut SlotList) as u64,
            definition,
            0,
        ],
    )?;
    let mut paid = 0i64;
    let mut change = Change([0; 0x200]);
    let mut no_item_id = [0u8; 16];
    if !memory.read(base + NO_ITEM_ID_RVA, &mut no_item_id) {
        return Err("The game inventory data is unavailable");
    }
    let count = slots.count.min(64) as usize;
    for index in 0..count {
        let slot = unsafe { slots.data.add(index * 0x38) } as u64;
        let Some(slot_id) = read_u32(memory, slot as usize + 0x30) else {
            continue;
        };
        let Some(part) = read_i64(memory, slot as usize + 0x20) else {
            continue;
        };
        if found == 0 || slot_id == 0 || part <= 0 {
            continue;
        }
        change.0.fill(0);
        let change_ptr = change.0.as_mut_ptr() as u64;
        let make_args = [
            change_ptr,
            u64::from(CASH_ITEM),
            part as u64,
            slot,
            u64::from(slot_id),
            0,
            u64::from(REWARD_REASON),
            no_item_id.as_ptr() as u64,
            0,
            1,
        ];
        call(host, base + MAKE_CHANGE_RVA, &make_args)?;
        call(host, base + ADD_CHANGE_RVA, &[tx, change_ptr, 0])?;
        call(host, base + FREE_CHANGE_RVA, &[change_ptr])?;
        paid += part;
    }
    let invalid = read_u32(memory, base + INVALID_TX_RVA).unwrap_or(0);
    let mut transaction = invalid;
    let changes = read_u32(memory, tx as usize + TX_CHANGES_OFFSET).unwrap_or(0);
    if changes > 0 {
        let mut tx_value = tx;
        call(
            host,
            base + COMMIT_RVA,
            &[
                query,
                (&mut transaction as *mut u32) as u64,
                (&mut tx_value as *mut u64) as u64,
            ],
        )?;
    } else {
        let vtable = read_u64(memory, tx as usize).unwrap_or(0);
        if vtable > 0x10000
            && let Some(destructor) = read_u64(memory, vtable as usize + 3 * 8)
            && destructor > 0x10000
        {
            let _ = call(host, destructor as usize, &[tx, 1]);
        }
    }
    let inline = slots.own.as_mut_ptr();
    if !slots.data.is_null() && slots.data != inline {
        let _ = call(host, base + FREE_RVA, &[slots.data as u64]);
    }
    if transaction != invalid && paid > 0 {
        Ok(paid)
    } else if paid == 0 {
        Err("BuckMe is full for the current story limit")
    } else {
        Err("The game refused the BuckMe deposit")
    }
}

struct ScanContext {
    memory: Memory,
    items: [u64; 8],
    count: usize,
}

#[repr(C, align(16))]
struct Callback {
    payload: [u64; 10],
    invoke: usize,
    copy: usize,
    destroy: usize,
}

unsafe extern "win64" fn collect_cash(payload: *mut c_void, element: u64, _variant: u32) -> u32 {
    // SAFETY: the game calls this through the callback object built on the stack for this
    // synchronous inventory walk. payload points at that object's first cell.
    let context = unsafe { *(payload as *const *mut ScanContext) };
    if context.is_null() {
        return 1;
    }
    let context = unsafe { &mut *context };
    let memory = context.memory;
    let Some(list) = read_u64(memory, element as usize + 8) else {
        return 1;
    };
    let mut count_bytes = [0u8; 2];
    if !memory.read(element as usize + 0x10, &mut count_bytes) {
        return 1;
    }
    let count = u16::from_le_bytes(count_bytes).min(64) as usize;
    for index in 0..count {
        let Some(item) = read_u64(memory, (list as usize).wrapping_add(index * 8)) else {
            continue;
        };
        if item <= 0x10000 {
            continue;
        }
        let Some(definition) = read_u64(memory, item as usize + 0x38) else {
            continue;
        };
        if definition <= 0x10000 {
            continue;
        }
        if read_u32(memory, definition as usize + 0x08) == Some(CASH_ITEM)
            && context.count < context.items.len()
        {
            context.items[context.count] = item;
            context.count += 1;
        }
    }
    1
}

fn collect_items(
    host: Host,
    base: usize,
    inventory: u64,
    bucket: u32,
) -> Result<Vec<u64>, &'static str> {
    let memory = host.memory();
    let id =
        read_u32(memory, inventory as usize + 0x0C).ok_or("The player inventory is not ready")?;
    let storage =
        read_u64(memory, inventory as usize + 0x10).ok_or("The player inventory is not ready")?;
    let _ = call(host, base + READY_RVA, &[u64::from(id), storage])?;
    let definition = call(host, base + CURRENCY_DEF_RVA, &[u64::from(bucket)])?;
    if definition <= 0x10000 {
        return Err("That cash account is not available");
    }
    let mut context = ScanContext {
        memory,
        items: [0; 8],
        count: 0,
    };
    let mut callback = Callback {
        payload: [0; 10],
        invoke: collect_cash as *const () as usize,
        copy: base + COPY16_RVA,
        destroy: base + NOOP_RVA,
    };
    callback.payload[0] = (&mut context as *mut ScanContext) as u64;
    call(
        host,
        base + FOR_EACH_RVA,
        &[
            inventory,
            definition,
            (&mut callback as *mut Callback) as u64,
        ],
    )?;
    Ok(context.items[..context.count].to_vec())
}

fn bucket_balance(host: Host, base: usize, bucket: Bucket) -> Result<i64, &'static str> {
    balance(
        host,
        base,
        match bucket {
            Bucket::Wallet => CASH_RVA,
            Bucket::Bank => BANK_RVA,
        },
    )
}

fn post_wallet_hud(host: Host, base: usize) -> Result<(), &'static str> {
    let total = balance(host, base, TOTAL_RVA)?;
    let cash = balance(host, base, CASH_RVA)?;
    let stash = balance(host, base, STASH_RVA)?;
    let bank = balance(host, base, BANK_RVA)?;
    let _ = call(
        host,
        base + HUD_RVA,
        &[total as u64, cash as u64, stash as u64, bank as u64],
    )?;
    Ok(())
}

pub fn set_bucket(host: Host, bucket: Bucket, target: i64) -> Result<(), &'static str> {
    let base = checked_base(host)?;
    if target < 0 {
        return Err("The balance cannot be negative");
    }
    let inventory = inventory(host, base)?;
    let items = collect_items(
        host,
        base,
        inventory,
        match bucket {
            Bucket::Wallet => WALLET_BUCKET,
            Bucket::Bank => BANK_BUCKET,
        },
    )?;
    if items.is_empty() {
        return Err("No cash item exists for that account");
    }
    let memory = host.memory();
    let mut quantities = [0i64; 8];
    for (index, &item) in items.iter().enumerate() {
        let definition =
            read_u64(memory, item as usize + 0x38).ok_or("A cash item failed its checks")?;
        if definition <= 0x10000 || read_u32(memory, definition as usize + 0x08) != Some(CASH_ITEM)
        {
            return Err("A cash item failed its checks");
        }
        let quantity = read_i64(memory, item as usize + 0x18)
            .filter(|&value| (0..=1_000_000_000_000).contains(&value))
            .ok_or("A cash item failed its checks")?;
        quantities[index] = quantity;
    }
    let now = bucket_balance(host, base, bucket)?.max(0);
    if target > now {
        return Err("Use an Add action to increase a balance");
    }
    let sum: i64 = quantities.iter().sum();
    reduce_stacks(&mut quantities, now.saturating_sub(target));
    for (index, &item) in items.iter().enumerate() {
        // Re-read the old quantity before writing; the item address came from the game's walk.
        let old = read_i64(memory, item as usize + 0x18).unwrap_or(quantities[index]);
        if old != quantities[index] && !write_i64(memory, item as usize + 0x18, quantities[index]) {
            return Err("The game refused the balance update");
        }
    }
    let after = bucket_balance(host, base, bucket)?.max(0);
    if after > target || (target == 0 && after != 0 && sum > 0) {
        return Err("The balance could not be reduced to the requested amount");
    }
    if bucket == Bucket::Wallet {
        let _ = post_wallet_hud(host, base);
    }
    Ok(())
}

fn reduce_stacks(quantities: &mut [i64; 8], mut cut: i64) {
    for quantity in quantities.iter_mut().rev() {
        let take = (*quantity).min(cut);
        *quantity -= take;
        cut -= take;
    }
}

pub fn remove(host: Host, bucket: Bucket, amount: i64) -> Result<(), &'static str> {
    if amount <= 0 {
        return Err("Enter an amount greater than zero");
    }
    let current = balances(host)?;
    let now = match bucket {
        Bucket::Wallet => current.pocket,
        Bucket::Bank => current.buckme,
    };
    set_bucket(host, bucket, now.saturating_sub(amount))
}

pub fn zero(host: Host, bucket: Bucket) -> Result<(), &'static str> {
    set_bucket(host, bucket, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reduction_drains_later_stacks_first_and_never_goes_negative() {
        let mut stacks = [80, 120, 500, 0, 0, 0, 0, 0];
        reduce_stacks(&mut stacks, 150);
        assert_eq!(&stacks[..3], &[80, 120, 350]);
        reduce_stacks(&mut stacks, 5_000);
        assert_eq!(stacks, [0; 8]);
    }
}
