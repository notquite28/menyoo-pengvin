use pengvin_kit::pengvin_mod::hooks::{Memory, Natives};
use pengvin_kit::prelude::{Host, Player};

// Verified by the PengVIn SDK's currency pathsets and stock attribute natives.
const INVENTORY_FROM_PED: u64 = 0x5C09_919C_EC2D_CB5D;
const ITEM_QUANTITY: u64 = 0xF130_826A_5222_E183;
const CURRENCY_CASH: u64 = 0x7C40_7083;
const PATHSETS: [u64; 2] = [0x96F2_DE61, 0x545A_A73A];
const GET_ATTRIBUTE_RANK: u64 = 0xD6FB_F21F_5B37_1DC1;
const SET_ATTRIBUTE_RANK: u64 = 0xA2B8_2B1A_A25E_D1FD;
const RESET_ATTRIBUTE_RANK: u64 = 0x89BD_C75B_E952_8797;
const LOCAL_PED_RVA: usize = 0x0AB5_6E38;
const ENTITY_ID_OFF: usize = 0x9C;
const PED_REPLENISH_ARMOR: usize = 0x00C6_5570;
const SCRIPT_HANDLE: usize = 0x002A_6520;
const GET_PED_METABOLISM_COMP: usize = 0x04E7_26B0;
const GET_PED_STAMINA_COMP: usize = 0x050D_BE50;
const PED_REPLENISH_STAMINA: usize = 0x02DB_1080;
const GET_PED_CORES_COMP: usize = 0x04ED_A700;
const REPLENISH_CORE_FULL: usize = 0x0186_A7B0;
const PED_REPLENISH_SPECIAL_CORES: usize = 0x0283_02C0;
const GET_LOCAL_TEMP_ENTRY: usize = 0x00BF_0840;
const SET_PROTAG_ATTR_RANK: usize = 0x04C0_3DC0;
const TITLE_TIMESTAMP: u32 = 1_794_606_036;
pub(crate) const ATTRIBUTES: [(u32, &str); 13] = [
    (0, "Health"),
    (1, "Stamina"),
    (3, "Focus"),
    (19, "Strength"),
    (20, "Grit"),
    (21, "Shooting"),
    (29, "Muscle"),
    (30, "Max Health"),
    (31, "Max Stamina"),
    (32, "Max Focus"),
    (33, "Max Special"),
    (35, "Survival"),
    (36, "Never Wounded"),
];

pub struct Cash {
    pub pocket: i64,
    pub buckme: i64,
}

pub fn cash(natives: Natives, player: Player) -> Result<Cash, &'static str> {
    let [raw_id] = unsafe { natives.call::<1>(INVENTORY_FROM_PED, &player.cells()) }
        .ok_or("Player inventory unavailable")?;
    let inventory = raw_id as u32;
    if inventory == 0 || inventory == u32::MAX {
        return Err("Player inventory unavailable");
    }
    let mut values = [0i64; 2];
    for (value, pathset) in values.iter_mut().zip(PATHSETS) {
        let [quantity] = unsafe {
            natives.call::<1>(
                ITEM_QUANTITY,
                &[u64::from(inventory), CURRENCY_CASH, pathset],
            )
        }
        .ok_or("Cash balance unavailable")?;
        *value = quantity as i64;
        if *value < 0 {
            return Err("Cash balance returned an invalid value");
        }
    }
    Ok(Cash {
        pocket: values[0],
        buckme: values[1],
    })
}

fn title_supported(host: Host, max_rva: usize) -> Result<usize, &'static str> {
    let base = host.title_base();
    if host.title_timestamp() != TITLE_TIMESTAMP
        || base == 0
        || host.title_image_size() as usize <= max_rva
    {
        return Err("Core controls are unavailable on this title build");
    }
    Ok(base)
}

fn read_u32(memory: Memory, address: usize) -> Option<u32> {
    let mut bytes = [0; 4];
    memory
        .read(address, &mut bytes)
        .then_some(u32::from_le_bytes(bytes))
}

fn read_u64(memory: Memory, address: usize) -> Option<u64> {
    let mut bytes = [0; 8];
    memory
        .read(address, &mut bytes)
        .then_some(u64::from_le_bytes(bytes))
}

fn read_u8(memory: Memory, address: usize) -> Option<u8> {
    let mut byte = [0; 1];
    memory.read(address, &mut byte).then_some(byte[0])
}

fn read_f32(memory: Memory, address: usize) -> Option<f32> {
    let mut bytes = [0; 4];
    memory
        .read(address, &mut bytes)
        .then_some(f32::from_le_bytes(bytes))
}

fn call(memory: Memory, address: usize, args: &[u64]) -> Option<u64> {
    // SAFETY: callers use checked title RVAs with documented Win64 arguments.
    unsafe { memory.call_win64(address, args) }.ok()
}

fn protagonist_key(host: Host, base: usize) -> Result<u64, &'static str> {
    let memory = host.memory();
    let entry = call(memory, base + GET_LOCAL_TEMP_ENTRY, &[])
        .ok_or("Active protagonist data unavailable")? as usize;
    let key = entry
        .checked_add(4)
        .and_then(|addr| read_u32(memory, addr))
        .ok_or("Active protagonist data unavailable")?;
    if !matches!(key, 0x257E_5BAC | 0x2FE5_AF54) {
        return Err("Active protagonist data unavailable");
    }
    Ok(u64::from(key))
}

#[repr(align(16))]
struct ScriptHandle([u64; 2]);

pub(crate) fn exact_player_ped(host: Host, player: Player) -> Result<usize, &'static str> {
    let base = title_supported(host, LOCAL_PED_RVA)?;
    let memory = host.memory();
    let unavailable = "Could not resolve the current player ped";
    let ped = read_u64(memory, base + LOCAL_PED_RVA)
        .filter(|&ptr| ptr > 0x10000)
        .ok_or(unavailable)? as usize;
    player_entity_id(memory, ped).ok_or(unavailable)?;
    let mut handle = ScriptHandle([0; 2]);
    call(
        memory,
        base + SCRIPT_HANDLE,
        &[ped as u64, handle.0.as_mut_ptr() as u64, 2],
    )
    .ok_or(unavailable)?;
    if handle.0 != player.cells() {
        return Err(unavailable);
    }
    Ok(ped)
}

fn player_entity_id(memory: Memory, ped: usize) -> Option<u32> {
    read_u32(memory, ped + ENTITY_ID_OFF).filter(|&id| id != 0 && id & 0x1_FFFF != 0x1_FFFF)
}

fn component(memory: Memory, getter: usize, ent_id: u32) -> Option<usize> {
    call(memory, getter, &[u64::from(ent_id)])
        .filter(|&ptr| ptr > 0x10000)
        .map(|ptr| ptr as usize)
}

fn survival_core(memory: Memory, base: usize, ent_id: u32) -> Result<usize, &'static str> {
    component(memory, base + GET_PED_CORES_COMP, ent_id)
        .map(|comp| comp + 0x10d30)
        .filter(|&core| read_u64(memory, core).is_some())
        .ok_or("Survival core unavailable")
}

fn refill_survival_core(memory: Memory, base: usize, core: usize) -> Result<(), &'static str> {
    call(memory, base + REPLENISH_CORE_FULL, &[core as u64])
        .map(|_| ())
        .ok_or("The game refused to refill the survival core")
}

#[derive(Clone, Copy)]
pub(crate) enum MetabolismReset {
    Full,
    TimersOnly,
}

fn reset_metabolism(
    memory: Memory,
    base: usize,
    ent_id: u32,
    reset: MetabolismReset,
) -> Result<(), &'static str> {
    let unavailable = "Player metabolism unavailable";
    let comp = component(memory, base + GET_PED_METABOLISM_COMP, ent_id).ok_or(unavailable)?;
    let f1d8 = read_u8(memory, comp + 0x1d8).ok_or(unavailable)?;
    let f348 = read_u8(memory, comp + 0x348).ok_or(unavailable)?;
    let f290 = read_u8(memory, comp + 0x290).ok_or(unavailable)?;
    let f349 = read_u8(memory, comp + 0x349).ok_or(unavailable)?;
    // Keep the stock one-shot reset, but do not clear the scale field on periodic refills.
    let clear_scale = match reset {
        MetabolismReset::Full => {
            read_f32(memory, comp + 0x374)
                .filter(|value| value.is_finite())
                .ok_or(unavailable)?
                .abs()
                > 1e-4
        }
        MetabolismReset::TimersOnly => false,
    };
    let zero = |offset: usize| {
        // SAFETY: the address belongs to the live metabolism component resolved above.
        unsafe { memory.write(comp + offset, &0u32.to_le_bytes()) }
            .then_some(())
            .ok_or("The game refused to reset player metabolism")
    };
    if f1d8 == 0 && f348 == 0 {
        zero(0x154)?;
    }
    if f290 == 0 && f349 == 0 {
        zero(0x20c)?;
    }
    if f1d8 == 0 {
        zero(0x158)?;
    }
    if clear_scale {
        zero(0x374)?;
    }
    Ok(())
}

pub(crate) fn disable_hunger_tiredness(
    host: Host,
    natives: Natives,
    player: Player,
    reset: MetabolismReset,
) -> Result<(), &'static str> {
    let ped = exact_player_ped(host, player)?;
    let base = host.title_base();
    let memory = host.memory();
    let ent_id = player_entity_id(memory, ped).ok_or("Player entity ID unavailable")?;
    let core = survival_core(memory, base, ent_id)?;
    let key = protagonist_key(host, base)?;
    reset_metabolism(memory, base, ent_id, reset)?;
    let [a, b] = player.cells();
    for (attribute, target) in [(9u64, 50u64), (10, 0), (15, 50)] {
        let current = unsafe { natives.call::<1>(GET_ATTRIBUTE_RANK, &[a, b, attribute]) }
            .ok_or("Hunger attributes unavailable")?[0] as i32;
        if current == target as i32 {
            continue;
        }
        let _ = call(
            memory,
            base + SET_PROTAG_ATTR_RANK,
            &[key, attribute, target],
        )
        .ok_or("The game refused the protagonist hunger update")?;
        if !unsafe { natives.call_void(SET_ATTRIBUTE_RANK, &[a, b, attribute, target]) }
            || unsafe { natives.call::<1>(GET_ATTRIBUTE_RANK, &[a, b, attribute]) }
                .map(|[rank]| rank as i32)
                != Some(target as i32)
        {
            return Err("The game refused the hunger attribute update");
        }
    }
    refill_survival_core(memory, base, core)
}

#[derive(Clone, Copy)]
#[repr(usize)]
pub(crate) enum Core {
    Armor,
    Survival,
}

pub(crate) fn replenish_core(host: Host, player: Player, core: Core) -> Result<(), &'static str> {
    let ped = exact_player_ped(host, player)?;
    let memory = host.memory();
    let base = host.title_base();
    match core {
        Core::Armor => call(memory, base + PED_REPLENISH_ARMOR, &[ped as u64])
            .map(|_| ())
            .ok_or("The game refused to refill armor"),
        Core::Survival => {
            let id = player_entity_id(memory, ped).ok_or("Player entity ID unavailable")?;
            refill_survival_core(memory, base, survival_core(memory, base, id)?)
        }
    }
}

pub(crate) fn replenish_all_cores(
    host: Host,
    natives: Natives,
    player: Player,
    reset: MetabolismReset,
) -> Result<(), &'static str> {
    let ped = exact_player_ped(host, player)?;
    let base = host.title_base();
    let memory = host.memory();
    let ent_id = player_entity_id(memory, ped).ok_or("Player entity ID unavailable")?;
    let core = survival_core(memory, base, ent_id)?;
    let stamina = component(memory, base + GET_PED_STAMINA_COMP, ent_id)
        .ok_or("Stamina component unavailable")?;
    reset_metabolism(memory, base, ent_id, reset)?;
    call(memory, base + PED_REPLENISH_STAMINA, &[stamina as u64])
        .ok_or("The game refused to refill stamina")?;
    refill_survival_core(memory, base, core)?;
    call(memory, base + PED_REPLENISH_SPECIAL_CORES, &[ped as u64])
        .ok_or("The game refused to refill the special cores")?;
    replenish_health_and_armor(natives, player)?;
    crate::native_actions::refill_focus(natives, player)?;
    Ok(())
}

fn replenish_health_and_armor(natives: Natives, player: Player) -> Result<(), &'static str> {
    let [a, b] = player.cells();
    let max = player
        .max_health()
        .filter(|&hp| hp > 0)
        .ok_or("Max health unavailable")?;
    // SAFETY: same ped cells and arguments as the SDK's Entity::set_health.
    if !unsafe { natives.call_void(0x7420_54EA_53D8_9812, &[a, b, max as u64, 0, 0, 0, 0]) } {
        return Err("The game refused to refill health");
    }
    for zone in 0..6 {
        // SAFETY: verified live ped and body-zone index. The getters return f32 bits.
        let [max] = unsafe { natives.call::<1>(0x9B2B_5774_6024_69A3, &[a, b, zone]) }
            .ok_or("Max armor unavailable")?;
        let amount = f32::from_bits(max as u32);
        if !amount.is_finite() {
            return Err("Max armor unavailable");
        }
        if amount > 0.0
            && !unsafe {
                natives.call_void(0xC335_7AF4_A6E5_DEC9, &[a, b, u64::from(max as u32), zone])
            }
        {
            return Err("The game refused to refill armor");
        }
    }
    Ok(())
}

pub(crate) fn clear_fatigue(
    host: Host,
    natives: Natives,
    player: Player,
    fresh_face: bool,
) -> Result<(), &'static str> {
    let base = title_supported(host, SET_PROTAG_ATTR_RANK.max(GET_LOCAL_TEMP_ENTRY))
        .map_err(|_| "Fatigue controls are unavailable on this title build")?;
    let key = protagonist_key(host, base).map_err(|_| "Active protagonist data unavailable")?;
    let memory = host.memory();

    let [a, b] = player.cells();
    let attributes: &[u64] = if fresh_face { &[10, 17, 23] } else { &[10] };
    for &id in attributes {
        // SAFETY: the two calls take the live protagonist key or ped and the attribute/rank pair.
        call(memory, base + SET_PROTAG_ATTR_RANK, &[key, id, 0])
            .ok_or("The game refused the protagonist fatigue reset")?;
        let updated = unsafe { natives.call_void(SET_ATTRIBUTE_RANK, &[a, b, id, 0]) };
        if !updated || unsafe { natives.call::<1>(GET_ATTRIBUTE_RANK, &[a, b, id]) } != Some([0]) {
            return Err("The game did not clear the player's fatigue attribute");
        }
    }
    Ok(())
}

pub fn attribute_ranks(natives: Natives, player: Player) -> Result<[(u32, i32); 13], &'static str> {
    let [a, b] = player.cells();
    let mut ranks = [(0u32, 0i32); 13];
    for (slot, (attribute, _)) in ranks.iter_mut().zip(ATTRIBUTES) {
        let [rank] =
            unsafe { natives.call::<1>(GET_ATTRIBUTE_RANK, &[a, b, u64::from(attribute)]) }
                .ok_or("Attribute ranks unavailable")?;
        let rank = rank as i32;
        if !(0..=100).contains(&rank) {
            return Err("Attribute rank was out of range");
        }
        *slot = (attribute, rank);
    }
    Ok(ranks)
}

pub fn max_attributes(natives: Natives, player: Player) -> Result<usize, &'static str> {
    let [a, b] = player.cells();
    let before = attribute_ranks(natives, player)?;
    let mut changed = 0;
    for &(attribute, rank) in &before {
        if rank < 100 {
            unsafe { natives.call_void(SET_ATTRIBUTE_RANK, &[a, b, u64::from(attribute), 100]) };
            changed += 1;
        }
    }
    if changed == 0 {
        return Err("Attributes are already at their maximum");
    }
    let after = attribute_ranks(natives, player)?;
    if after.iter().any(|&(_, rank)| rank != 100) {
        return Err("The game refused the attribute changes");
    }
    Ok(changed)
}

pub fn reset_attributes(natives: Natives, player: Player) -> Result<(), &'static str> {
    let [a, b] = player.cells();
    let mut ok = true;
    for (attribute, _) in ATTRIBUTES {
        ok &= unsafe { natives.call_void(RESET_ATTRIBUTE_RANK, &[a, b, u64::from(attribute)]) };
    }
    if !ok {
        return Err("The game refused to reset the attribute ranks");
    }
    attribute_ranks(natives, player)?;
    Ok(())
}

pub fn format_attributes(ranks: &[(u32, i32); 13]) -> String {
    ATTRIBUTES
        .iter()
        .zip(ranks)
        .map(|((_, label), (_, rank))| format!("{label} {rank}"))
        .collect::<Vec<_>>()
        .join(", ")
}

// Cash balances are shown as Pocket and BuckMe in the Cash menu.

#[cfg(test)]
mod tests_hunger {
    use super::*;
    use pengvin_kit::prelude::Kit;
    use pengvin_test::Title;
    use std::cell::{Cell, RefCell};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    use crate::gameplay::{Action, ActionSource, Trainer};

    const PLAYER: [u64; 2] = [0x1565_C0E7_07BB_E903, 1];

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Case {
        Supported,
        Unsupported,
        CachedPedMismatch,
        MissingSurvival,
        RefusedSurvivalRefill,
        RefusedMetabolismWrite,
    }

    thread_local! {
        static CASE: Cell<Case> = const { Cell::new(Case::Supported) };
        static STORY: RefCell<Vec<[u64; 3]>> = const { RefCell::new(Vec::new()) };
        static TIMER: Cell<u32> = const { Cell::new(9) };
        static SCALE: Cell<f32> = const { Cell::new(0.5) };
        static CORE_CALLS: Cell<usize> = const { Cell::new(0) };
    }

    fn fixture(case: Case) -> Title {
        const BASE: usize = 0x0001_4000_0000;
        const ENTRY: usize = 0x2400_0000;
        const PED: usize = 0x2500_0000;
        const METAB: usize = 0x2600_0000;
        const CORES: usize = 0x2700_0000;
        CASE.set(case);

        unsafe extern "C" fn read(address: usize, out: *mut u8, len: usize) -> bool {
            let out = unsafe { std::slice::from_raw_parts_mut(out, len) };
            match address {
                a if a == ENTRY + 4 && len == 4 => {
                    out.copy_from_slice(&0x257E_5BACu32.to_le_bytes());
                }
                a if a == BASE + LOCAL_PED_RVA && len == 8 => {
                    out.copy_from_slice(&(PED as u64).to_le_bytes());
                }
                a if a == PED + 0x9C && len == 4 => out.copy_from_slice(&1u32.to_le_bytes()),
                a if a == METAB + 0x1d8 && len == 1 => out[0] = 0,
                a if a == METAB + 0x348 && len == 1 => out[0] = 0,
                a if a == METAB + 0x290 && len == 1 => out[0] = 1,
                a if a == METAB + 0x349 && len == 1 => out[0] = 1,
                a if a == METAB + 0x154 && len == 4 => {
                    out.copy_from_slice(&TIMER.with(Cell::get).to_le_bytes());
                }
                a if a == METAB + 0x374 && len == 4 => {
                    out.copy_from_slice(&SCALE.get().to_le_bytes());
                }
                a if a == CORES + 0x10d30 && len == 8 => out.copy_from_slice(&0u64.to_le_bytes()),
                _ => return false,
            }
            true
        }

        unsafe extern "C" fn write(address: usize, data: *const u8, len: usize) -> bool {
            let data = unsafe { std::slice::from_raw_parts(data, len) };
            if address == METAB + 0x154 && len == 4 {
                TIMER.set(u32::from_le_bytes(data.try_into().unwrap()));
                return true;
            }
            if address == METAB + 0x374 && len == 4 && CASE.get() != Case::RefusedMetabolismWrite {
                SCALE.set(f32::from_le_bytes(data.try_into().unwrap()));
                return true;
            }
            address == METAB + 0x158 && len == 4
        }

        unsafe extern "C" fn call(
            address: usize,
            args: *const u64,
            len: usize,
            result: *mut u64,
            _: *mut u32,
        ) -> bool {
            let args = unsafe { std::slice::from_raw_parts(args, len) };
            let value = match address.checked_sub(BASE) {
                Some(PED_REPLENISH_ARMOR) if args == [PED as u64] => 0,
                Some(SCRIPT_HANDLE) if len == 3 && args[0] == PED as u64 && args[2] == 2 => {
                    let mut cells = PLAYER;
                    if CASE.get() == Case::CachedPedMismatch {
                        cells[1] += 1;
                    }
                    // SAFETY: the resolver passed a live aligned two-cell output.
                    unsafe { (args[1] as *mut [u64; 2]).write(cells) };
                    0
                }
                Some(GET_LOCAL_TEMP_ENTRY) if len == 0 => ENTRY as u64,
                Some(GET_PED_METABOLISM_COMP) if args == [1] => METAB as u64,
                Some(GET_PED_STAMINA_COMP) if args == [1] => 0x2800_0000,
                Some(PED_REPLENISH_STAMINA) if args == [0x2800_0000] => 0,
                Some(PED_REPLENISH_SPECIAL_CORES) if args == [PED as u64] => 0,
                Some(GET_PED_CORES_COMP) if args == [1] => {
                    if CASE.get() == Case::MissingSurvival {
                        0
                    } else {
                        CORES as u64
                    }
                }
                Some(REPLENISH_CORE_FULL) if args == [(CORES + 0x10d30) as u64] => {
                    if CASE.get() == Case::RefusedSurvivalRefill {
                        return false;
                    }
                    CORE_CALLS.with(|calls| calls.set(calls.get() + 1));
                    0
                }
                Some(SET_PROTAG_ATTR_RANK) if len == 3 => {
                    STORY.with_borrow_mut(|updates| updates.push(args.try_into().unwrap()));
                    0
                }
                _ => return false,
            };
            unsafe { result.write(value) };
            true
        }

        Title::builder()
            .host(move |host| {
                host.title_timestamp = if case == Case::Unsupported {
                    0
                } else {
                    TITLE_TIMESTAMP
                };
                host.title_base = BASE;
                host.title_image_size = 0x0ABC_0000;
                host.memory.read = read;
                host.memory.write = write;
                host.memory.call_win64 = call;
            })
            .start::<crate::Menyoo>()
    }

    fn hunger_ranks(title: &Title) -> Arc<std::sync::Mutex<[i32; 3]>> {
        let ranks = Arc::new(std::sync::Mutex::new([85i32, 40, 70]));
        let current = std::sync::Arc::clone(&ranks);
        title.answer("0xD6FBF21F5B371DC1", move |args| {
            let index = match args[2] {
                9 => 0,
                10 => 1,
                15 => 2,
                _ => 3,
            };
            [current.lock().unwrap()[index] as u64]
        });
        let updated = std::sync::Arc::clone(&ranks);
        title.answer("0xA2B82B1AA25ED1FD", move |args| {
            let index = match args[2] {
                9 => 0,
                10 => 1,
                15 => 2,
                _ => return [],
            };
            updated.lock().unwrap()[index] = args[3] as i32;
            []
        });
        ranks
    }

    fn run_action(
        title: &Title,
        trainer: &mut Trainer,
        action: Action,
    ) -> Result<&'static str, &'static str> {
        title.run(|| {
            let host = title.host();
            let game = host.game();
            trainer.run(
                host,
                game,
                game.player().unwrap(),
                action,
                ActionSource::Menu,
            )
        })
    }

    #[test]
    fn disable_hunger_resets_story_and_live_ranks_and_timers() {
        let title = fixture(Case::Supported);
        let ranks = hunger_ranks(&title);
        let mut trainer = Trainer::default();
        assert!(run_action(&title, &mut trainer, Action::DisableHunger).is_ok());
        assert!(trainer.disable_hunger());
        assert_eq!(*ranks.lock().unwrap(), [50, 0, 50]);
        assert_eq!(TIMER.with(Cell::get), 0);
        assert_eq!(CORE_CALLS.with(Cell::get), 1);
        assert_eq!(
            STORY.with_borrow(|updates| updates.clone()),
            [
                [0x257E_5BAC, 9, 50],
                [0x257E_5BAC, 10, 0],
                [0x257E_5BAC, 15, 50]
            ]
        );
    }

    #[test]
    fn recurring_hunger_and_core_effects_leave_scale_alone() {
        let title = fixture(Case::Supported);
        let ranks = hunger_ranks(&title);
        title.answer("0x9B2B5774602469A3", |_| [0]);
        title.answer("0xA062B76B21937A68", |_| [1]);
        title.answer("0xCB46515410D66217", |_| [100.0f32.to_bits().into()]);
        title.answer("0x8C63A2329E25363C", |_| []);
        let mut trainer = Trainer::default();
        assert!(run_action(&title, &mut trainer, Action::DisableHunger).is_ok());
        assert!(run_action(&title, &mut trainer, Action::InfiniteCores).is_ok());
        for keep_hunger in [true, false] {
            if !keep_hunger {
                assert!(run_action(&title, &mut trainer, Action::DisableHunger).is_ok());
            }
            SCALE.set(1.25);
            TIMER.set(12);
            if keep_hunger {
                *ranks.lock().unwrap() = [85, 40, 70];
            }
            title.run(|| {
                let host = title.host();
                trainer.maintain(host, host.natives(), host.game().player(), 0.25);
            });
            assert_eq!(SCALE.get(), 1.25);
            assert_eq!(TIMER.get(), 0);
            assert_eq!(*ranks.lock().unwrap(), [50, 0, 50]);
        }
    }

    #[test]
    fn cached_ped_mismatch_blocks_core_and_hunger_changes() {
        let title = fixture(Case::CachedPedMismatch);
        let mut trainer = Trainer::default();
        for action in [Action::RefillAllCores, Action::DisableHunger] {
            assert_eq!(
                run_action(&title, &mut trainer, action),
                Err("Could not resolve the current player ped")
            );
        }
        assert_eq!(TIMER.get(), 9);
        assert!(!trainer.disable_hunger());
    }

    #[test]
    fn unsupported_build_leaves_core_and_hunger_toggles_off() {
        let title = fixture(Case::Unsupported);
        let mut trainer = Trainer::default();
        for action in [Action::InfiniteCores, Action::DisableHunger] {
            assert_eq!(
                run_action(&title, &mut trainer, action),
                Err("Core controls are unavailable on this title build")
            );
        }
        assert!(!trainer.infinite_cores());
        assert!(!trainer.disable_hunger());
    }

    #[test]
    fn missing_survival_core_blocks_both_controls() {
        let title = fixture(Case::MissingSurvival);
        let mut trainer = Trainer::default();
        for action in [Action::RefillAllCores, Action::DisableHunger] {
            assert_eq!(
                run_action(&title, &mut trainer, action),
                Err("Survival core unavailable")
            );
        }
        assert_eq!(TIMER.get(), 9);
        assert!(!trainer.disable_hunger());
    }

    #[test]
    fn failed_metabolism_write_leaves_toggles_off_after_partial_enable() {
        let title = fixture(Case::RefusedMetabolismWrite);
        let mut trainer = Trainer::default();
        for action in [Action::InfiniteCores, Action::DisableHunger] {
            assert_eq!(
                run_action(&title, &mut trainer, action),
                Err("The game refused to reset player metabolism")
            );
        }
        assert_eq!(TIMER.get(), 0);
        assert_eq!(CORE_CALLS.get(), 0);
        assert!(!trainer.infinite_cores());
        assert!(!trainer.disable_hunger());
    }

    #[test]
    fn refused_survival_refill_leaves_both_toggles_off() {
        let title = fixture(Case::RefusedSurvivalRefill);
        let ranks = hunger_ranks(&title);
        let mut trainer = Trainer::default();
        for action in [Action::InfiniteCores, Action::DisableHunger] {
            assert_eq!(
                run_action(&title, &mut trainer, action),
                Err("The game refused to refill the survival core")
            );
        }
        assert_eq!(*ranks.lock().unwrap(), [50, 0, 50]);
        assert!(!trainer.infinite_cores());
        assert!(!trainer.disable_hunger());
    }

    #[test]
    fn one_shot_refill_all_cores_fills_focus_to_its_cap() {
        let title = fixture(Case::Supported);
        let focus = Arc::new(AtomicU64::new(0));
        let meter = Arc::clone(&focus);
        title.answer("0x9B2B5774602469A3", |_| [0]);
        title.answer("0xA062B76B21937A68", |_| [1]);
        title.answer("0xCB46515410D66217", move |_| {
            [u64::from((meter.load(Relaxed) as f32).to_bits())]
        });
        let charge = Arc::clone(&focus);
        title.answer("0x8C63A2329E25363C", move |_| {
            let value = charge.load(Relaxed);
            charge.store((value + 25).min(100), Relaxed);
            []
        });
        let mut trainer = Trainer::default();
        assert_eq!(
            run_action(&title, &mut trainer, Action::RefillAllCores),
            Ok("All cores refilled")
        );
        assert_eq!(focus.load(Relaxed), 100);
    }
}
