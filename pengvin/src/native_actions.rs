use pengvin_kit::pengvin_mod::hooks::Natives;
use pengvin_kit::prelude::{Player, Vec3, Vehicle};

pub const NO_HIT_REACTIONS_FLAGS: &[(u32, bool)] = &[
    (26, true),
    (47, true),
    (59, true),
    (198, false),
    (209, true),
    (210, true),
    (227, true),
    (242, true),
    (272, true),
    (273, true),
    (310, false),
    (317, true),
];

pub fn heal_and_refill(natives: Natives, player: Player) -> Result<&'static str, &'static str> {
    player.set_health(player.max_health().filter(|&hp| hp > 0).unwrap_or(200));
    let [a, b] = player.cells();
    let stamina = refill_stamina(natives, player);
    let mut armor = true;
    for zone in 0..6 {
        // SAFETY: live ped reference and documented body-part index, returning f32.
        let Some([maximum]) = (unsafe { natives.call::<1>(0x9B2B_5774_6024_69A3, &[a, b, zone]) })
        else {
            armor = false;
            continue;
        };
        let max = f32::from_bits(maximum as u32);
        if max > 0.0 && max.is_finite() {
            // SAFETY: live ped reference, the zone's returned health value, then the zone index.
            armor &= unsafe {
                natives.call_void(
                    0xC335_7AF4_A6E5_DEC9,
                    &[a, b, maximum & u64::from(u32::MAX), zone],
                )
            };
        }
    }
    Ok(match (armor, stamina) {
        (true, true) => "Health, armor and stamina refilled",
        (true, false) => "Health and armor refilled; stamina unavailable",
        (false, true) => "Health and stamina refilled; armor not fully refilled",
        (false, false) => "Health restored; armor and stamina unavailable",
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(usize)]
pub(crate) enum Buff {
    Health,
    Stamina,
    Focus,
}

impl Buff {
    pub(crate) const ALL: [Self; 3] = [Self::Health, Self::Stamina, Self::Focus];

    fn native(self) -> u64 {
        match self {
            Self::Health => 0xB47A_FE1F_79A7_F3AB,
            Self::Stamina => 0x5C73_00FD_B87C_96D6,
            Self::Focus => 0x2156_8C71_16B0_B85B,
        }
    }
}

pub(crate) fn set_buff_cells(natives: Natives, [a, b]: [u64; 2], buff: Buff, active: bool) -> bool {
    // SAFETY: the three 1.0.2.1 PLAYER boost natives take the live ped cells, an active
    // BOOL and a silent BOOL. Keep the game's notification silent; the trainer reports it.
    unsafe { natives.call_void(buff.native(), &[a, b, active.into(), 1]) }
}

pub(crate) fn set_all_buffs(natives: Natives, player: Player, active: bool) -> bool {
    set_all_buff_cells(natives, player.cells(), active)
}

pub(crate) fn set_all_buff_cells(natives: Natives, cells: [u64; 2], active: bool) -> bool {
    let mut changed = [false; 3];
    let mut ok = true;
    for buff in Buff::ALL {
        if set_buff_cells(natives, cells, buff, active) {
            changed[buff as usize] = true;
        } else {
            ok = false;
        }
    }
    if !ok {
        for buff in Buff::ALL {
            if changed[buff as usize] {
                let _ = set_buff_cells(natives, cells, buff, !active);
            }
        }
    }
    ok
}

pub fn refill_stamina(natives: Natives, player: Player) -> bool {
    let [a, b] = player.cells();
    // SAFETY: live ped and float amount; Kerosene verified a charge of 100 in 1.0.2.1.
    unsafe {
        natives.call_void(
            0x7640_5DE0_98A9_7F2F,
            &[a, b, u64::from(100.0_f32.to_bits())],
        )
    }
}

pub fn entity_exists_cells(natives: Natives, cells: [u64; 2]) -> Option<bool> {
    // SAFETY: DOES_ENTITY_EXIST takes the two stored entity reference cells.
    unsafe { natives.call::<1>(0xD1F0_E988_2BD4_2914, &cells) }.map(|[alive]| alive as u8 != 0)
}

pub fn ped_flag_cells(natives: Natives, [a, b]: [u64; 2], flag: u32) -> Option<bool> {
    // SAFETY: GET_PED_CONFIG_FLAG takes the live ped cells and a documented flag index.
    unsafe { natives.call::<1>(0x376D_4AEC_811A_CEE7, &[a, b, flag.into()]) }
        .map(|[on]| on as u8 != 0)
}

pub fn set_ped_flag_cells(natives: Natives, [a, b]: [u64; 2], flag: u32, on: bool) -> bool {
    // SAFETY: SET_PED_CONFIG_FLAG takes the live ped cells, a documented flag index and BOOL.
    unsafe { natives.call_void(0x40BE_3B9C_E6EC_01B3, &[a, b, flag.into(), on.into()]) }
}

pub fn ped_flag(natives: Natives, player: Player, flag: u32) -> Option<bool> {
    ped_flag_cells(natives, player.cells(), flag)
}

pub fn set_ped_flag(natives: Natives, player: Player, flag: u32, on: bool) -> bool {
    set_ped_flag_cells(natives, player.cells(), flag, on)
}

pub fn snapshot_ped_flags_cells(
    natives: Natives,
    cells: [u64; 2],
    flags: &[(u32, bool)],
) -> Option<Vec<(u32, bool)>> {
    flags
        .iter()
        .map(|&(flag, _)| ped_flag_cells(natives, cells, flag).map(|on| (flag, on)))
        .collect()
}

pub fn restore_ped_flags_cells(natives: Natives, cells: [u64; 2], flags: &[(u32, bool)]) -> bool {
    let mut ok = true;
    for &(flag, on) in flags {
        ok &= set_ped_flag_cells(natives, cells, flag, on);
    }
    ok
}

pub fn use_scenario(natives: Natives, player: Player) -> bool {
    if !player.is_on_foot() || player.is_swimming() {
        return false;
    }
    let Some(at) = player.position() else {
        return false;
    };
    let [a, b] = player.cells();
    let [xy, z] = [
        u64::from(at.x.to_bits()) | (u64::from(at.y.to_bits()) << 32),
        u64::from(at.z.to_bits()),
    ];
    // SAFETY: the verified 1.0.2.1 scenario task takes ped and position cells, a radius,
    // duration, and four BOOLs. Menyoo uses radius 35, duration -1, then 1/0/0/0.
    unsafe {
        natives.call_void(
            0x9991_D4F1_CDD4_0215,
            &[
                a,
                b,
                xy,
                z,
                u64::from(35.0_f32.to_bits()),
                u64::from(u32::MAX),
                1,
                0,
                0,
                0,
            ],
        )
    }
}

pub fn fix_world_prompts(natives: Natives, player: Player) -> bool {
    let [a, b] = player.cells();
    // SAFETY: verified clear-task native, followed by the two stuck prompt flags Menyoo clears.
    let cleared = unsafe { natives.call_void(0x834C_DF67_555C_B075, &[a, b, 1, 1]) };
    let prompt = set_ped_flag(natives, player, 380, false);
    let ignored = set_ped_flag(natives, player, 113, false);
    cleared && prompt && ignored
}

pub fn unstick(natives: Natives, player: Player) -> bool {
    let [a, b] = player.cells();
    // SAFETY: CLEAR_PED_TASKS_IMMEDIATELY takes ped cells plus clear-secondary and reset-motion BOOLs.
    unsafe { natives.call_void(0x834C_DF67_555C_B075, &[a, b, 1, 1]) }
}

pub fn focus_unlocked(natives: Natives, player: Player) -> bool {
    let [a, b] = player.cells();
    // SAFETY: live story ped cells and special-ability slot zero (Focus).
    unsafe { natives.call::<1>(0xA062_B76B_2193_7A68, &[a, b, 0]) }
        .is_some_and(|[unlocked]| unlocked as u8 != 0)
}

pub fn charge_focus(natives: Natives, player: Player) -> bool {
    let [a, b] = player.cells();
    // SAFETY: verified Focus charge layout: ped, slot, float delta, and two BOOLs.
    unsafe {
        natives.call_void(
            0x8C63_A232_9E25_363C,
            &[a, b, 0, u64::from(100.0_f32.to_bits()), 1, 0],
        )
    }
}

pub fn refill_focus(natives: Natives, player: Player) -> Result<&'static str, &'static str> {
    if !focus_unlocked(natives, player) {
        return Err("Focus is unavailable or not unlocked");
    }
    let [a, b] = player.cells();
    let meter = || {
        // SAFETY: verified live ped and slot, returning the meter as f32.
        unsafe { natives.call::<1>(0xCB46_5154_10D6_6217, &[a, b, 0]) }
            .map(|[value]| f32::from_bits(value as u32))
            .filter(|value| value.is_finite())
            .ok_or("Could not read Focus")
    };
    let mut before = meter()?;
    for _ in 0..12 {
        if !charge_focus(natives, player) {
            return Err("The game refused to charge Focus");
        }
        let after = meter()?;
        if after < before {
            return Err("Focus drained during the refill");
        }
        if after == before {
            return Ok("Focus charge complete");
        }
        before = after;
    }
    Ok("Focus charged")
}

pub const INFINITE_STAMINA: u32 = 540;
pub const DROWNS_IN_WATER: u32 = 211;
pub const DROWNS_IN_SINKING_VEHICLE: u32 = 213;

pub fn force_ragdoll(natives: Natives, player: Player) -> bool {
    #[repr(align(8))]
    struct RagdollParams([u8; 0x80]);
    let mut params = RagdollParams([0; 0x80]);
    // SDK RagdollParams: type hash, minimum and maximum duration, then zero script mode,
    // optional source reference, and unused fields. Match Menyoo's relaxed 4–6 s collapse.
    for (slot, value) in params
        .0
        .chunks_exact_mut(4)
        .zip([0x4349_E22B_u32, 4_000, 6_000])
    {
        slot.copy_from_slice(&value.to_le_bytes());
    }
    let [a, b] = player.cells();
    // SAFETY: the verified 1.0.2.1 native takes the live ped and this aligned request by pointer.
    unsafe { natives.call::<1>(0x54B6_2956_7F80_CD9A, &[a, b, params.0.as_ptr() as u64]) }
        .is_some_and(|[accepted]| accepted as u8 != 0)
}

pub fn set_wanted(natives: Natives, player: Player, level: u8) -> bool {
    let [a, b] = player.cells();
    // SAFETY: verified wanted native takes a live ped reference and a level from 0 to 6.
    level <= 6 && unsafe { natives.call_void(0x88C9_7E5E_37D8_2C5F, &[a, b, level.into()]) }
}

pub fn invisible(natives: Natives, player: Player) -> Option<bool> {
    // SAFETY: IS_ENTITY_VISIBLE takes the live player's two reference cells.
    unsafe { natives.call::<1>(0x805B_FB35_0036_9134, &player.cells()) }
        .map(|[visible]| visible as u8 == 0)
}

pub fn set_invisible(natives: Natives, player: Player, enabled: bool) -> bool {
    let [a, b] = player.cells();
    // SAFETY: SET_ENTITY_VISIBLE takes the player's two reference cells and visibility.
    unsafe { natives.call_void(0x37B2_7ED0_E86B_4B03, &[a, b, (!enabled).into()]) }
}

pub fn speed_vector(natives: Natives, player: Player) -> Option<Vec3> {
    let [a, b] = player.cells();
    // SAFETY: GET_ENTITY_SPEED_VECTOR takes the live ped and a BOOL, returning a vector.
    let [xy, z] = unsafe { natives.call::<2>(0x95BE_623A_0D24_F67E, &[a, b, 0]) }?;
    let x = f32::from_bits(xy as u32);
    let y = f32::from_bits((xy >> 32) as u32);
    let z = f32::from_bits(z as u32);
    (x.is_finite() && y.is_finite() && z.is_finite()).then_some(Vec3::new(x, y, z))
}

pub fn forward_vector(natives: Natives, player: Player) -> Option<Vec3> {
    let [a, b] = player.cells();
    // SAFETY: GET_ENTITY_FORWARD_VECTOR takes the live ped and returns a vector.
    let [xy, z] = unsafe { natives.call::<2>(0xA44F_6468_DBED_263F, &[a, b]) }?;
    let x = f32::from_bits(xy as u32);
    let y = f32::from_bits((xy >> 32) as u32);
    let z = f32::from_bits(z as u32);
    (x.is_finite() && y.is_finite() && z.is_finite()).then_some(Vec3::new(x, y, z))
}

pub(crate) fn camera_forward(natives: Natives) -> Option<Vec3> {
    // GET_GAMEPLAY_CAM_ROT takes a rotation order and returns radians on 1.0.2.1.
    let [xy, z] = unsafe { natives.call::<2>(0xA7D6_A859_FDAD_2D4A, &[2]) }?;
    let pitch = f32::from_bits(xy as u32);
    let yaw = f32::from_bits(z as u32);
    if !pitch.is_finite() || !yaw.is_finite() {
        return None;
    }
    let (sin_pitch, cos_pitch) = pitch.sin_cos();
    let (sin_yaw, cos_yaw) = yaw.sin_cos();
    Some(Vec3::new(
        -sin_yaw * cos_pitch,
        cos_yaw * cos_pitch,
        sin_pitch,
    ))
}

pub fn query_bool(natives: Natives, player: Player, native: u64) -> Option<bool> {
    let [a, b] = player.cells();
    // SAFETY: all callers use verified one-ped BOOL query natives.
    unsafe { natives.call::<1>(native, &[a, b]) }.map(|[value]| value as u8 != 0)
}

pub(crate) fn vec3_cells(value: Vec3) -> [u64; 2] {
    [
        u64::from(value.x.to_bits()) | (u64::from(value.y.to_bits()) << 32),
        u64::from(value.z.to_bits()),
    ]
}

pub fn apply_relative_force(natives: Natives, player: Player, force: Vec3) -> bool {
    let [a, b] = player.cells();
    let force = vec3_cells(force);
    let zero = vec3_cells(Vec3::default());
    // SAFETY: APPLY_FORCE_TO_ENTITY takes the live entity, force type 1, relative force
    // and rotation vectors, bone index, and five BOOL flags (Kerosene's measured layout).
    unsafe {
        natives.call_void(
            0xCCC0_F63B_0EA1_70A2,
            &[
                a, b, 1, force[0], force[1], zero[0], zero[1], 0, 1, 1, 1, 0, 1,
            ],
        )
    }
}

pub fn set_velocity_override(natives: Natives, player: Player, velocity: Vec3) -> bool {
    let [a, b] = player.cells();
    if !velocity.x.is_finite() || !velocity.y.is_finite() || !velocity.z.is_finite() {
        return false;
    }
    let velocity = vec3_cells(velocity);
    // SAFETY: SET_ENTITY_VELOCITY takes the live ped and a finite vector.
    unsafe { natives.call_void(0x9169_2E90_E366_4484, &[a, b, velocity[0], velocity[1]]) }
}

pub fn set_move_rate(natives: Natives, player: Player, rate: f32) -> bool {
    if !rate.is_finite() {
        return false;
    }
    let [a, b] = player.cells();
    // SAFETY: SET_PED_MOVE_RATE_OVERRIDE takes the ped handle and a finite float.
    unsafe { natives.call_void(0x5AF5_C62E_F7A4_07F0, &[a, b, u64::from(rate.to_bits())]) }
}

pub fn clear_move_rate_cells(natives: Natives, [a, b]: [u64; 2]) -> bool {
    // SAFETY: _CLEAR_PED_MOVE_RATE_OVERRIDE takes only the ped handle.
    unsafe { natives.call_void(0xA61F_8F08_4BE6_748A, &[a, b]) }
}

pub fn clear_move_rate(natives: Natives, player: Player) -> bool {
    clear_move_rate_cells(natives, player.cells())
}

pub fn set_ragdoll_cells(natives: Natives, [a, b]: [u64; 2], enabled: bool) -> bool {
    let value = u64::from(enabled);
    // SAFETY: both verified natives take a live ped handle and a BOOL.
    let first = unsafe { natives.call_void(0xA95A_B1D5_4ED7_C88F, &[a, b, value]) };
    let second = unsafe { natives.call_void(0x16F5_45DA_2066_C11A, &[a, b, value]) };
    first && second
}

pub fn set_ragdoll(natives: Natives, player: Player, enabled: bool) -> bool {
    set_ragdoll_cells(natives, player.cells(), enabled)
}

pub fn apply_unflinchable_cells(natives: Natives, cells: [u64; 2], enabled: bool) -> bool {
    let mut ok = true;
    for &(flag, when_on) in NO_HIT_REACTIONS_FLAGS {
        let value = if enabled { when_on } else { !when_on };
        ok &= set_ped_flag_cells(natives, cells, flag, value);
    }
    ok
}

pub fn drunk_level(natives: Natives, player: Player) -> Option<i32> {
    let [a, b] = player.cells();
    // SAFETY: _GET_PED_DRUNK_LEVEL takes the ped handle and returns an int.
    unsafe { natives.call::<1>(0xBC40_8BA0_1CA9_B0AA, &[a, b]) }.map(|[value]| value as i32)
}

pub fn set_drunk_cells(natives: Natives, [a, b]: [u64; 2], enabled: bool) -> bool {
    if enabled {
        // SAFETY: _SET_PED_DRUNKNESS takes the ped handle, BOOL and float level.
        unsafe {
            natives.call_void(
                0xA4FB_052C_BF93_30AA,
                &[a, b, 1, u64::from(2.0_f32.to_bits())],
            )
        }
    } else {
        // SAFETY: _RESET_PED_DRUNKNESS takes only the ped handle.
        unsafe { natives.call_void(0x11F9_F41C_1A1C_8E20, &[a, b]) }
    }
}

pub fn set_drunk(natives: Natives, player: Player, enabled: bool) -> bool {
    set_drunk_cells(natives, player.cells(), enabled)
}

pub fn clean_player(natives: Natives, player: Player) {
    let [a, b] = player.cells();
    // Zone 17 is the whole-body zone game scripts pass to _CLEAR_PED_WEAR_DECALS_BY_ZONE
    // with ClearPedBloodDamage and ClearPedEnvDirt when resetting the player's look
    // (vi-natives PED/_ClearPedWearDecalsByZone.md).
    // SAFETY: each verified native takes the live player handle, with no other arguments
    // except the body zone for the decal sweep.
    unsafe {
        let _ = natives.call_void(0x5A5B_A7E8_701D_D98A, &[a, b]);
        let _ = natives.call_void(0x597B_AD5A_9A7A_26AA, &[a, b]);
        let _ = natives.call_void(0x255B_C181_638D_F889, &[a, b]);
        let _ = natives.call_void(0xEBD9_4156_96AC_CF5C, &[a, b]);
        let _ = natives.call_void(0xFDF5_C228_1251_A7EC, &[a, b, 17]);
    }
}

pub fn script_time_scale(natives: Natives) -> Option<f32> {
    // SAFETY: zero-argument script-thread query returning one float.
    unsafe { natives.call::<1>(0xAC6F_A543_38A2_1472, &[]) }
        .map(|[bits]| f32::from_bits(bits as u32))
        .filter(|value| value.is_finite())
}

pub fn set_time_scale(natives: Natives, scale: f32) -> bool {
    if !scale.is_finite() {
        return false;
    }
    // SAFETY: SET_TIME_SCALE takes one finite float cell.
    unsafe { natives.call_void(0xAF7A_B7A9_697D_509F, &[u64::from(scale.to_bits())]) }
}

pub fn doors_locked(natives: Natives, vehicle: Vehicle) -> Option<bool> {
    // SAFETY: GET_VEHICLE_DOOR_LOCK_STATUS takes only the two vehicle reference cells.
    let [state] = unsafe { natives.call::<1>(0xB0DB_962C_3798_02EB, &vehicle.cells()) }?;
    // Do not overwrite special lock modes (e.g. mission and partially locked).
    match state as u32 {
        0 | 1 => Some(false),
        2 => Some(true),
        _ => None,
    }
}

pub fn set_doors_locked(natives: Natives, vehicle: Vehicle, locked: bool) -> bool {
    let [a, b] = vehicle.cells();
    // SAFETY: SET_VEHICLE_DOORS_LOCKED takes the live vehicle and a documented lock state (1 or 2).
    unsafe { natives.call_void(0xF8A2_AA26_6908_7595, &[a, b, if locked { 2 } else { 1 }]) }
}

pub fn upright(natives: Natives, vehicle: Vehicle) -> bool {
    let [a, b] = vehicle.cells();
    // SAFETY: verified 1.0.2.1 signature: vehicle, ground-align BOOL, mode i32, trailing BOOL.
    unsafe { natives.call::<1>(0xFE1F_80AD_8D9C_CCDA, &[a, b, 1, 0, 0]) }
        .is_some_and(|[placed]| placed as u8 != 0)
}

pub fn clock_paused(natives: Natives) -> Option<bool> {
    // SAFETY: _IS_CLOCK_PAUSED takes no arguments and returns a BOOL.
    unsafe { natives.call::<1>(0xE140_157F_368C_1995, &[]) }.map(|[paused]| paused as u8 != 0)
}

pub fn pause_clock(natives: Natives, paused: bool) -> bool {
    // SAFETY: PAUSE_CLOCK requires a script thread and one BOOL.
    natives.on_script_thread()
        && unsafe { natives.call_void(0x6D40_C881_B2E5_A6F3, &[paused.into()]) }
}

// GTA VI 1.0.2.1. The SDK's vise_game.hpp verifies the ammo calls.
const REFILL_AMMO: u64 = 0x543F_AA0B_F5D5_4848;
const AMMO_TYPE: u64 = 0xCD94_608B_8015_2C74;
const MAX_AMMO: u64 = 0x85DF_36CC_23E9_EDD3;
const SET_AMMO_TYPE: u64 = 0xEE18_9281_A02E_1E0F;
const GET_INFINITE_AMMO: u64 = 0xBA8D_5AFA_8221_D032;
const SET_INFINITE_AMMO: u64 = 0xB974_9640_0434_A90C;
const GET_INFINITE_CLIP: u64 = 0xA4B3_40BD_B025_5DE6;
const SET_INFINITE_CLIP: u64 = 0x4943_58BE_0455_E1F9;

pub fn refill(natives: Natives, player: Player) -> Result<&'static str, &'static str> {
    let weapon = u64::from(
        player
            .weapon()
            .filter(|&hash| hash != 0)
            .ok_or("Equip a weapon first")?,
    );
    let [a, b] = player.cells();
    // SAFETY: live ped plus a weapon hash, called synchronously on the script thread.
    let [ammo_type] = unsafe { natives.call::<1>(AMMO_TYPE, &[a, b, weapon]) }
        .filter(|[ammo]| *ammo as u32 != 0)
        .ok_or("Current weapon has no known ammo type")?;
    let mut cap = 0u64;
    // SAFETY: the native takes a writable int pointer BEFORE the weapon hash. cap lives
    // across the synchronous call and is aligned for the native argument.
    let max_ok = unsafe { natives.call::<1>(MAX_AMMO, &[a, b, (&raw mut cap) as u64, weapon]) }
        .is_some_and(|[result]| result as u8 != 0);
    let cap = cap as i32;
    if !max_ok || cap <= 0 {
        return Err("Could not read the current weapon's ammo capacity");
    }
    // SAFETY: live ped, 32-bit ammo type and count, and the documented trailing zero.
    if !unsafe {
        natives.call_void(
            SET_AMMO_TYPE,
            &[a, b, u64::from(ammo_type as u32), cap as u64, 0],
        )
    } {
        return Err("Game refused the ammo reserve update");
    }
    // SAFETY: the clip refill takes only the two cells of the live ped and returns a BOOL.
    Ok(
        if unsafe { natives.call::<1>(REFILL_AMMO, &[a, b]) }
            .is_some_and(|[value]| value as u8 != 0)
        {
            "Ammo refilled"
        } else {
            "Reserve refill requested; reload if the magazine is empty"
        },
    )
}

pub fn ammo_enabled(natives: Natives, player: Player, clip: bool) -> Option<bool> {
    let get = if clip {
        GET_INFINITE_CLIP
    } else {
        GET_INFINITE_AMMO
    };
    // SAFETY: script-thread caller, two cells for the live ped and a BOOL result.
    unsafe { natives.call::<1>(get, &player.cells()) }.map(|[current]| current as u8 != 0)
}

pub fn toggle_ammo(
    natives: Natives,
    player: Player,
    clip: bool,
) -> Result<&'static str, &'static str> {
    let set = if clip {
        SET_INFINITE_CLIP
    } else {
        SET_INFINITE_AMMO
    };
    let [a, b] = player.cells();
    let enabled = !ammo_enabled(natives, player, clip).ok_or("Ammo state unavailable")?;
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

fn tracker(natives: Natives, [a, b]: [u64; 2]) -> Result<Option<u64>, &'static str> {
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
    vehicle: [u64; 2],
    remaining: f64,
}

impl TrackerCheck {
    pub fn start(natives: Natives, vehicle: Vehicle) -> Result<Option<Self>, &'static str> {
        Self::start_for(natives, vehicle.cells())
    }

    pub fn start_for(natives: Natives, vehicle: [u64; 2]) -> Result<Option<Self>, &'static str> {
        let Some(item) = tracker(natives, vehicle)? else {
            return Ok(None);
        };
        let [a, b] = vehicle;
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
        if entity_exists_cells(natives, self.vehicle) != Some(true) {
            return Some("Vehicle despawned before tracker check");
        }
        Some(match tracker(natives, self.vehicle) {
            Ok(None) => "Tracker slot is now empty",
            Ok(Some(_)) => "The tracker is still fitted",
            Err(why) => why,
        })
    }
}
