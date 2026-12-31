use pengvin_kit::pengvin_mod::hooks::Natives;
use pengvin_kit::prelude::Player;

// Verified by the PengVIn SDK's currency pathsets and stock attribute natives.
const INVENTORY_FROM_PED: u64 = 0x5C09_919C_EC2D_CB5D;
const ITEM_QUANTITY: u64 = 0xF130_826A_5222_E183;
const CURRENCY_CASH: u64 = 0x7C40_7083;
const PATHSETS: [u64; 3] = [0x96F2_DE61, 0x545A_A73A, 0xA176_8710];
const GET_ATTRIBUTE_RANK: u64 = 0xD6FB_F21F_5B37_1DC1;
const SET_ATTRIBUTE_RANK: u64 = 0xA2B8_2B1A_A25E_D1FD;
const RESET_ATTRIBUTE_RANK: u64 = 0x89BD_C75B_E952_8797;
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
    pub stash: i64,
}

pub fn cash(natives: Natives, player: Player) -> Result<Cash, &'static str> {
    let [raw_id] = unsafe { natives.call::<1>(INVENTORY_FROM_PED, &player.cells()) }
        .ok_or("Player inventory unavailable")?;
    let inventory = raw_id as u32;
    if inventory == 0 || inventory == u32::MAX {
        return Err("Player inventory unavailable");
    }
    let mut values = [0i64; 3];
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
        stash: values[2],
    })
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

pub fn format_cash(cash: &Cash) -> String {
    format!(
        "Pocket ${} | BuckMe ${} | Stash ${}",
        cash.pocket, cash.buckme, cash.stash
    )
}
