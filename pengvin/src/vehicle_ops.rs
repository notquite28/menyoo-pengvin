use pengvin_kit::pengvin_mod::hooks::{Memory, Natives};
use pengvin_kit::pengvin_mod::vehicles::VEHICLES;
use pengvin_kit::prelude::{Host, Player, Vec3};
use std::path::Path;

use crate::preset;
use crate::spawn_position::Placement;
use crate::spawn_seat;

const TITLE_TIMESTAMP: u32 = 1_794_606_036;
const GET_VEHICLE_DIRT: u64 = 0x08DE_C777_10F8_6AAA;
const CAN_BE_DAMAGED: u64 = 0x0D0F_FA02_8A20_618C;

// GTA VI 1.0.2.1 functions from the installed Menyoo DX12 RVA table.
const GET_VEH_MOD_COMP: usize = 0x04E6_8150;
const GET_VEH_VISUAL_COMP: usize = 0x04EC_8C40;
const GET_VEH_PLATE_DATA: usize = 0x0037_D880;
const VEH_PLATE_SET_STRING: usize = 0x038A_34B0;
const VEH_PLATE_REBUILD: usize = 0x014F_3860;
const VEH_PLATE_SYNC_ALL_CSE: usize = 0x03D3_B2B0;
const VEH_PLATE_GET_TEXT: usize = 0x0129_41F0;
const PLATE_ATTR_QUERY_INIT: usize = 0x0550_9850;
const MOD_COMP_FIND_ATTR: usize = 0x04E6_8240;
const MOD_COMP_REMOVE_ITEM: usize = 0x03D1_E200;
const PLATE_TEXT_OFF: u64 = 0x508;
const PLATE_DIRTY_OFF: u64 = 0x510;
const VIS_OWNER_OFF: u64 = 0x08;
const ENTITY_ID_OFF: u64 = 0x9C;
const SCRIPT_HANDLE_RVA: usize = 0x002A_6520;
const VEH_UNLOCK_RVA: usize = 0x04A9_D230;
const SET_INTO_VEHICLE_DIRECT: usize = 0x04C0_3280;
const GET_SEAT_MGR: usize = 0x04EB_3780;
const DRIVER_SEAT_OFF: u64 = 0x40;

const SET_PED_INTO_VEHICLE: u64 = 0x61E3_F9C2_08A4_F29D;
const GET_PED_IN_VEHICLE_SEAT: u64 = 0x8F49_AC99_44BF_22DD;
const CLEAR_PED_TASKS: u64 = 0x834C_DF67_555C_B075;
const SET_ENTITY_COORDS: u64 = 0x53E2_5C7A_DC65_CCAE;
const ENGINE_ON: u64 = 0x3465_D187_49B3_05EB;

#[repr(align(16))]
struct ScriptHandle([u64; 2]);

fn title_base(host: Host, max_rva: usize) -> Option<usize> {
    let base = host.title_base();
    (host.title_timestamp() == TITLE_TIMESTAMP
        && base != 0
        && host.title_image_size() as usize > max_rva)
        .then_some(base)
}

fn read_u32(memory: Memory, address: usize) -> Option<u32> {
    let mut bytes = [0; 4];
    memory.read(address, &mut bytes).then_some(u32::from_le_bytes(bytes))
}

fn read_u64(memory: Memory, address: usize) -> Option<u64> {
    let mut bytes = [0; 8];
    memory.read(address, &mut bytes).then_some(u64::from_le_bytes(bytes))
}

fn read_u8(memory: Memory, address: usize) -> Option<u8> {
    let mut byte = [0; 1];
    memory.read(address, &mut byte).then_some(byte[0])
}

fn call(memory: Memory, address: usize, args: &[u64]) -> Option<u64> {
    // SAFETY: callers use checked title RVAs with documented Win64 arguments.
    unsafe { memory.call_win64(address, args) }.ok()
}

fn write_plate_bytes(memory: Memory, address: usize, bytes: [u8; 8]) -> bool {
    // SAFETY: the address belongs to the live vehicle component resolved from the title pool.
    unsafe { memory.write(address, &bytes) }
}

pub(crate) fn sanitize_plate(text: &str) -> [u8; 8] {
    let mut chars = [0u8; 6];
    let mut count = 0;
    for ch in text.chars() {
        if count == chars.len() {
            break;
        }
        if ch.is_ascii_alphanumeric() {
            chars[count] = ch.to_ascii_uppercase() as u8;
            count += 1;
        }
    }
    if count == 0 {
        return [0; 8];
    }
    // GTA VI plates display six characters as three blocks separated by two spaces.
    let mut out = [0u8; 8];
    out[0..3].copy_from_slice(&chars[0..3]);
    out[3] = b' ';
    out[4] = b' ';
    out[5..8].copy_from_slice(&chars[3..6]);
    out
}

fn plate_sso(plate: [u8; 8]) -> [u8; 16] {
    let mut sso = [0u8; 16];
    sso[..8].copy_from_slice(&plate);
    sso[15] = 0x88;
    sso
}

fn read_plate_bytes(
    memory: Memory,
    mod_comp: usize,
    plate_data: usize,
    base: usize,
) -> Option<[u8; 8]> {
    let mut raw = [0; 8];
    if mod_comp > 0x10000 {
        if !memory.read(mod_comp + PLATE_TEXT_OFF as usize, &mut raw) {
            return None;
        }
        if let Some(end) = raw.iter().position(|&byte| byte == 0) {
            raw[end..].fill(0);
        }
        return Some(raw);
    }
    if plate_data <= 0x10000 {
        return None;
    }
    let ptr = call(memory, base + VEH_PLATE_GET_TEXT, &[plate_data as u64])? as usize;
    if ptr <= 0x10000 {
        return None;
    }
    for (index, byte) in raw.iter_mut().enumerate() {
        *byte = read_u8(memory, ptr + index)?;
        if *byte == 0 {
            break;
        }
    }
    Some(raw)
}

fn plate_components(host: Host, vehicle: usize) -> Option<(u32, usize, usize, usize)> {
    let base = title_base(host, PLATE_ATTR_QUERY_INIT)?;
    let memory = host.memory();
    let ent_id = read_u32(memory, vehicle + ENTITY_ID_OFF as usize)?;
    if ent_id == 0 {
        return None;
    }
    let mod_comp = call(memory, base + GET_VEH_MOD_COMP, &[u64::from(ent_id)])? as usize;
    let visual = call(memory, base + GET_VEH_VISUAL_COMP, &[u64::from(ent_id)])? as usize;
    let vis_owner = if visual > 0x10000 {
        read_u64(memory, visual + VIS_OWNER_OFF as usize).unwrap_or(0)
    } else {
        0
    };
    let plate_data = if (vis_owner & !0xF) != 0 {
        call(memory, base + GET_VEH_PLATE_DATA, &[vis_owner]).unwrap_or(0) as usize
    } else {
        0
    };
    Some((ent_id, mod_comp, vis_owner as usize, plate_data))
}

fn clear_plate_override(memory: Memory, base: usize, mod_comp: usize) {
    if mod_comp <= 0x10000 {
        return;
    }
    #[repr(C, align(8))]
    struct Query([u8; 0x38]);
    let mut query = Query([0; 0x38]);
    let Some(_) = call(memory, base + PLATE_ATTR_QUERY_INIT, &[query.0.as_mut_ptr() as u64]) else {
        return;
    };
    let found = call(
        memory,
        base + MOD_COMP_FIND_ATTR,
        &[mod_comp as u64, query.0.as_ptr() as u64],
    )
    .unwrap_or(0) as u8;
    if found == 0 {
        return;
    }
    let item = u64::from_le_bytes(query.0[0x18..0x20].try_into().unwrap()) as usize;
    if item <= 0x10000 {
        return;
    }
    if let Some(hash) = read_u32(memory, item + 0x20)
        && hash != 0
    {
        let _ = call(
            memory,
            base + MOD_COMP_REMOVE_ITEM,
            &[mod_comp as u64, u64::from(hash), 0],
        );
    }
}

pub(crate) fn apply_plate_to_vehicle(host: Host, vehicle: usize, plate: [u8; 8]) -> bool {
    let Some(base) = title_base(host, PLATE_ATTR_QUERY_INIT) else {
        return false;
    };
    let Some((ent_id, mod_comp, vis_owner, plate_data)) = plate_components(host, vehicle) else {
        return false;
    };
    let memory = host.memory();
    let has_mod_comp = mod_comp > 0x10000;
    let immediate = vis_owner > 0 && plate_data > 0x10000;
    if !has_mod_comp && !immediate {
        return false;
    }
    if has_mod_comp {
        clear_plate_override(memory, base, mod_comp);
        if !write_plate_bytes(memory, mod_comp + PLATE_TEXT_OFF as usize, plate) {
            return false;
        }
    }
    if immediate {
        let sso = plate_sso(plate);
        let seed = u64::from((ent_id ^ 0x517C_C1B7).max(1));
        if call(
            memory,
            base + VEH_PLATE_SET_STRING,
            &[plate_data as u64, sso.as_ptr() as u64],
        )
        .is_none()
            || call(memory, base + VEH_PLATE_REBUILD, &[plate_data as u64, seed]).is_none()
            || call(
                memory,
                base + VEH_PLATE_SYNC_ALL_CSE,
                &[vis_owner as u64, plate_data as u64],
            )
            .is_none()
        {
            return false;
        }
    }
    if has_mod_comp {
        let address = mod_comp + PLATE_DIRTY_OFF as usize;
        let Some(dirty) = read_u8(memory, address) else {
            return false;
        };
        let updated = if immediate { dirty & !1 } else { dirty | 1 };
        // SAFETY: live vehicle mod component byte.
        if !unsafe { memory.write(address, &[updated]) } {
            return false;
        }
    }
    read_plate_bytes(memory, mod_comp, plate_data, base) == Some(plate)
}

pub(crate) fn set_plate_text(
    host: Host,
    player: Player,
    plate: [u8; 8],
) -> Result<&'static str, &'static str> {
    if plate.iter().all(|&byte| byte == 0) {
        return Err("Enter a license plate with letters or numbers");
    }
    let vehicle = player.vehicle().ok_or("Get in a vehicle first")?;
    let vehicle = spawn_seat::vehicle_entity_for_cells(host, vehicle.cells())
        .ok_or("Could not locate the occupied vehicle")?;
    if !apply_plate_to_vehicle(host, vehicle, plate) {
        return Err("The game refused the license plate change");
    }
    Ok("License plate set")
}

// Saved preset plate restoration is handled by the plate prompt in the Vehicle menu.

fn unlock_vehicle(host: Host, vehicle: usize) {
    let Some(base) = title_base(host, SCRIPT_HANDLE_RVA.max(VEH_UNLOCK_RVA)) else {
        return;
    };
    let memory = host.memory();
    let mut handle = ScriptHandle([0; 2]);
    // SAFETY: the script handle constructor writes the aligned two-cell handle.
    if unsafe {
        memory.call_win64(
            base + SCRIPT_HANDLE_RVA,
            &[
                vehicle as u64,
                handle.0.as_mut_ptr() as u64,
                2,
            ],
        )
    }
    .is_err()
        || handle.0 == [0; 2]
    {
        return;
    }
    let _ = call(
        memory,
        base + VEH_UNLOCK_RVA,
        &[handle.0.as_ptr() as u64, 1],
    );
}

fn driver_cells(natives: Natives, vehicle: [u64; 2]) -> Option<[u64; 2]> {
    // SAFETY: live vehicle cells and the driver-seat index -1.
    unsafe {
        natives.call::<2>(
            GET_PED_IN_VEHICLE_SEAT,
            &[vehicle[0], vehicle[1], u64::from(u32::MAX)],
        )
    }
}

fn seat_player_native(natives: Natives, player: Player, vehicle: [u64; 2]) {
    let [a, b] = player.cells();
    // SAFETY: live player and vehicle cells, with -1 for the driver seat.
    unsafe {
        natives.call_void(
            SET_PED_INTO_VEHICLE,
            &[a, b, vehicle[0], vehicle[1], u64::from(u32::MAX)],
        );
    }
}

fn player_is_in(player: Player, vehicle: [u64; 2]) -> bool {
    player.vehicle().is_some_and(|current| current.cells() == vehicle)
}

fn internal_driver_seat(host: Host, entity: usize) -> Option<u8> {
    let base = title_base(host, GET_SEAT_MGR)?;
    let memory = host.memory();
    let ent_id = read_u32(memory, entity + ENTITY_ID_OFF as usize)?;
    if ent_id == 0 {
        return None;
    }
    let seat_mgr = call(memory, base + GET_SEAT_MGR, &[u64::from(ent_id)])? as usize;
    if seat_mgr <= 0x10000 {
        return None;
    }
    let seat = read_u8(memory, seat_mgr + DRIVER_SEAT_OFF as usize)?;
    (seat < 16).then_some(seat)
}

fn warp_with_internal(host: Host, player: Player, target: spawn_seat::NearbyVehicle) -> bool {
    let Some(base) = title_base(host, SET_INTO_VEHICLE_DIRECT) else {
        return false;
    };
    let Ok(ped) = crate::stock_stats::exact_player_ped(host, player) else {
        return false;
    };
    if !target.is_current(host) {
        return false;
    }
    let Some(seat) = internal_driver_seat(host, target.entity) else {
        return false;
    };
    call(
        host.memory(),
        base + SET_INTO_VEHICLE_DIRECT,
        &[ped as u64, target.entity as u64, 0, u64::from(seat)],
    )
    .is_some()
        && player_is_in(player, target.cells)
}

pub(crate) fn steal_nearest_car(
    host: Host,
    natives: Natives,
    player: Player,
) -> Result<&'static str, &'static str> {
    let center = player.position().ok_or("Player position unavailable")?;
    let current = player.vehicle().map(|vehicle| vehicle.cells());
    let candidates = spawn_seat::nearby_vehicles(host, center, 220.0, current.as_slice());
    if candidates.is_empty() {
        return Err("No vehicle within 220 m");
    }
    let mut last_error = "No drivable vehicle found";
    for target in candidates {
        if !target.has_seats(host) || internal_driver_seat(host, target.entity).is_none() {
            continue;
        }
        let Some(driver) = driver_cells(natives, target.cells) else {
            continue;
        };
        if !target.is_current(host) {
            continue;
        }
        let distance = target.position.distance(center);
        unlock_vehicle(host, target.entity);
        if driver != [0, 0] {
            // Clear only the actual driver's tasks; do not disturb nearby bystanders.
            unsafe {
                natives.call_void(CLEAR_PED_TASKS, &[driver[0], driver[1], 1, 1]);
            }
            // Move the driver out of the way if the seat warp needs a clear seat.
            let forward = unsafe {
                natives.call::<2>(0xA44F_6468_DBED_263F, &[target.cells[0], target.cells[1]])
            }
            .map(|[xy, z]| {
                Vec3::new(
                    f32::from_bits(xy as u32),
                    f32::from_bits((xy >> 32) as u32),
                    f32::from_bits(z as u32),
                )
            })
            .unwrap_or(Vec3::new(1.0, 0.0, 0.0));
            let side = Vec3::new(-forward.y, forward.x, 0.0);
            let length = (side.x * side.x + side.y * side.y).sqrt().max(1.0);
            let eject = Vec3::new(
                target.position.x + side.x / length * 2.8,
                target.position.y + side.y / length * 2.8,
                target.position.z + 0.6,
            );
            let [xy, z] = [
                u64::from(eject.x.to_bits()) | (u64::from(eject.y.to_bits()) << 32),
                u64::from(eject.z.to_bits()),
            ];
            unsafe {
                natives.call_void(
                    SET_ENTITY_COORDS,
                    &[driver[0], driver[1], xy, z, 0, 0, 0, 0],
                );
            }
        }
        if distance > 18.0 {
            player.set_position(Vec3::new(
                target.position.x,
                target.position.y,
                target.position.z + 1.4,
            ));
        }
        seat_player_native(natives, player, target.cells);
        if player_is_in(player, target.cells) || warp_with_internal(host, player, target) {
            unsafe {
                natives.call_void(
                    ENGINE_ON,
                    &[target.cells[0], target.cells[1], 1, 1, 0],
                );
            }
            return Ok("Stole nearest vehicle");
        }
        last_error = "Could not enter the nearest vehicle";
    }
    Err(last_error)
}

fn safe_stem(name: &str) -> Result<String, &'static str> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 48 {
        return Err("Enter a preset name (1-48 characters)");
    }
    if !name
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, ' ' | '-' | '_'))
    {
        return Err("Use letters, numbers, spaces, hyphens or underscores");
    }
    Ok(name.to_owned())
}

pub(crate) fn save_current_vehicle(
    host: Host,
    natives: Natives,
    player: Player,
    name: &str,
) -> Result<String, &'static str> {
    let name = safe_stem(name)?;
    let vehicle = player.vehicle().ok_or("Get in a vehicle first")?;
    let cells = vehicle.cells();
    let model = vehicle.model().ok_or("Vehicle model unavailable")?;
    let catalog_vehicle = VEHICLES
        .iter()
        .find(|entry| entry.key as u32 == model)
        .ok_or("This vehicle model is not in the catalog")?;
    let road = Placement::for_vehicle(catalog_vehicle) == Placement::Road;
    let dirt = unsafe { natives.call::<1>(GET_VEHICLE_DIRT, &cells) }
        .map(|[bits]| f32::from_bits(bits as u32))
        .filter(|dirt| dirt.is_finite())
        .map(|dirt| dirt.clamp(0.0, 1.0));
    let invincible = unsafe { natives.call::<1>(CAN_BE_DAMAGED, &cells) }
        .map(|[damaged]| damaged as u8 == 0);
    let bulletproof = road
        .then(|| preset::bulletproof_tires(natives, cells))
        .flatten();
    let mut map = serde_json::Map::new();
    map.insert("name".into(), name.clone().into());
    map.insert(
        "hash64".into(),
        format!("0x{:016x}", catalog_vehicle.key).into(),
    );
    map.insert("model_name".into(), catalog_vehicle.model.into());
    if let Some(dirt) = dirt {
        map.insert("dirt_level".into(), dirt.into());
    }
    if let Some(invincible) = invincible {
        map.insert("invincible".into(), invincible.into());
    }
    if let Some(bulletproof) = bulletproof {
        map.insert("bulletproof_tires".into(), bulletproof.into());
    }
    // Windows Menyoo applies a replacement plate and enables all neon channels if omitted.
    map.insert("plate_text".into(), "".into());
    map.insert("neon_channels".into(), 0.into());
    if road {
        // Unknown state must not cause either loader to remove a tracker.
        let disabled = matches!(crate::native_actions::tracker(natives, cells), Ok(None));
        map.insert("disable_tracker".into(), disabled.into());
    }
    let dir = Path::new(host.data_dir()).join("Vehicles");
    std::fs::create_dir_all(&dir).map_err(|_| "Could not create the Vehicles folder")?;
    let path = dir.join(format!("{name}.json"));
    if path.exists() {
        return Err("A saved vehicle with that name already exists");
    }
    let text = serde_json::to_string_pretty(&serde_json::Value::Object(map))
        .map_err(|_| "Could not encode the vehicle preset")?;
    std::fs::write(&path, text).map_err(|_| "Could not write the vehicle preset")?;
    Ok(format!("Saved {name} (restart to list it in Saved Vehicles)"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spawn_seat::HANDLE_CODE;
    use pengvin_kit::prelude::Kit;

    #[test]
    fn license_plate_sanitizes_uppercase_and_pads() {
        assert_eq!(sanitize_plate("ab-123 c"), *b"AB1  23C");
        assert_eq!(sanitize_plate("123  456"), *b"123  456");
        assert_eq!(sanitize_plate("abcdefghijk"), *b"ABC  DEF");
        assert_eq!(sanitize_plate("--"), [0; 8]);
        let sso = plate_sso(*b"ABC  XYZ");
        assert_eq!(&sso[..8], b"ABC  XYZ");
        assert_eq!(sso[15], 0x88);
    }

    #[test]
    fn saved_vehicle_names_reject_paths_and_blank_names() {
        assert_eq!(safe_stem("  Night Run  "), Ok("Night Run".into()));
        assert!(safe_stem("../bad").is_err());
        assert!(safe_stem(" + ").is_err());
        assert!(safe_stem(" ").is_err());
    }

    #[test]
    fn steal_nearest_car_checks_the_driver_seat_before_mutating() {
        use pengvin_test::{PLAYER, Title};
        use std::cell::Cell;

        const BASE: usize = 0x1400_0000_0;
        const POOL_OBJ: usize = 0x2400_0000;
        const STORAGE: usize = 0x2500_0000;
        const FLAGS: usize = 0x2600_0000;
        const ENTITY: usize = STORAGE;
        const ARCHETYPE: usize = 0x2700_0000;
        const SEAT_MGR: usize = 0x2800_0000;
        const PED: usize = 0x2900_0000;
        const HANDLE: [u64; 2] = [0x1111_2222, 0x3333_4444];
        const MODEL: u64 = 0x4892_BE1F_9E76_DE37;
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        enum Candidate {
            SeatlessModel,
            MissingManager,
            UnreadableSeat,
            InvalidSeat,
            Recycled,
            Drivable,
            DirectSeat,
            SeatDisappears,
        }
        thread_local! {
            static CANDIDATE: Cell<Candidate> = const { Cell::new(Candidate::Drivable) };
            static GENERATION: Cell<u32> = const { Cell::new(0x1FFFF) };
            static SEATED: Cell<bool> = const { Cell::new(false) };
            static UNLOCKED: Cell<bool> = const { Cell::new(false) };
            static NATIVE_WARP: Cell<bool> = const { Cell::new(false) };
            static DIRECT_WARP: Cell<Option<u64>> = const { Cell::new(None) };
        }

        unsafe extern "C" fn read(address: usize, out: *mut u8, len: usize) -> bool {
            let out = unsafe { std::slice::from_raw_parts_mut(out, len) };
            match address {
                a if a == BASE + 0x0ABB_E8C8 && len == 8 => out
                    .copy_from_slice(&(POOL_OBJ as u64).to_le_bytes()),
                a if a == POOL_OBJ && len == 0x38 => {
                    out[0..8].copy_from_slice(&(STORAGE as u64).to_le_bytes());
                    out[8..12].copy_from_slice(&0x100u32.to_le_bytes());
                    out[0x0c..0x10].copy_from_slice(&4u32.to_le_bytes());
                    out[0x28..0x30].copy_from_slice(&(FLAGS as u64).to_le_bytes());
                    out[0x30..0x34].copy_from_slice(&0x1FFFFu32.to_le_bytes());
                }
                a if a == BASE + SCRIPT_HANDLE_RVA && len == 35 => out.copy_from_slice(&HANDLE_CODE),
                a if a == BASE + 0x0AB5_6E38 && len == 8 => {
                    out.copy_from_slice(&(PED as u64).to_le_bytes());
                }
                a if a == PED + ENTITY_ID_OFF as usize && len == 4 => {
                    out.copy_from_slice(&2u32.to_le_bytes());
                }
                a if a == FLAGS && matches!(len, 4 | 16) => {
                    out[0..4].copy_from_slice(&GENERATION.with(Cell::get).to_le_bytes());
                }
                a if a == ENTITY + 0x30 && len == 1 => out[0] = 2,
                a if a == ENTITY + 0x20 && len == 8 => {
                    out.copy_from_slice(&(ARCHETYPE as u64).to_le_bytes());
                }
                a if a == ARCHETYPE + 0x60 && len == 8 => {
                    out.copy_from_slice(&MODEL.to_le_bytes());
                }
                a if a == ENTITY + ENTITY_ID_OFF as usize && len == 4 => {
                    out.copy_from_slice(&1u32.to_le_bytes());
                }
                a if a == SEAT_MGR + DRIVER_SEAT_OFF as usize && len == 1 => {
                    out[0] = match CANDIDATE.with(Cell::get) {
                        Candidate::UnreadableSeat => return false,
                        Candidate::InvalidSeat => u8::MAX,
                        Candidate::SeatDisappears if NATIVE_WARP.get() => u8::MAX,
                        Candidate::SeatDisappears | Candidate::DirectSeat => 3,
                        _ => 0,
                    };
                }
                _ => return false,
            }
            true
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
                Some(SCRIPT_HANDLE_RVA) if len == 3 => {
                    let [a, b] = if args[0] == PED as u64 { PLAYER } else { HANDLE };
                    let out = args[1] as *mut u64;
                    unsafe {
                        out.write(a);
                        out.add(1).write(b);
                    }
                    0
                }
                Some(0x050A_B0D0) if args == [2] => PED as u64,
                Some(VEH_UNLOCK_RVA) if len == 2 => {
                    UNLOCKED.set(true);
                    0
                }
                Some(GET_SEAT_MGR) if CANDIDATE.get() == Candidate::MissingManager => 0,
                Some(GET_SEAT_MGR) => SEAT_MGR as u64,
                Some(SET_INTO_VEHICLE_DIRECT)
                    if len == 4 && args[..3] == [PED as u64, ENTITY as u64, 0] =>
                {
                    DIRECT_WARP.set(Some(args[3]));
                    SEATED.set(true);
                    0
                }
                _ => return false,
            };
            unsafe { result.write(value) };
            true
        }

        let title = Title::builder()
            .host(|host| {
                host.title_timestamp = TITLE_TIMESTAMP;
                host.title_base = BASE;
                host.title_image_size = 0x0AC0_0000;
                host.memory.read = read;
                host.memory.call_win64 = call;
            })
            .start::<crate::Menyoo>();
        title.world().player.position = [0.0; 3];
        title.answer("0xD1F0E9882BD42914", |_| [1]);
        title.answer("0x6C660BB25792A0F9", |args| {
            if args[..2] != HANDLE {
                return [0, 0];
            }
            if CANDIDATE.get() == Candidate::Recycled {
                GENERATION.set(0x3FFFF);
            }
            [u64::from(25.0f32.to_bits()), 0]
        });
        title.answer("0x00C5E83C65A878C9", |args| {
            assert_eq!(args, [MODEL]);
            [if CANDIDATE.get() == Candidate::SeatlessModel { 0 } else { 4 }]
        });
        title.answer("0x8F49AC9944BF22DD", |_| [0, 0]);
        title.answer("0x61E3F9C208A4F29D", |_| {
            NATIVE_WARP.set(true);
            SEATED.set(CANDIDATE.get() == Candidate::Drivable);
            []
        });
        title.answer("0xE5D157829F6B52FE", |_| {
            if SEATED.get() { HANDLE } else { [0, 0] }
        });
        title.answer("0x3465D18749B305EB", |_| []);
        let steal = || {
            title.run(|| {
                let host = title.host();
                let player = host.game().player().unwrap();
                assert_eq!(player.cells(), PLAYER);
                steal_nearest_car(host, host.natives(), player)
            })
        };
        for candidate in [
            Candidate::SeatlessModel,
            Candidate::MissingManager,
            Candidate::UnreadableSeat,
            Candidate::InvalidSeat,
            Candidate::Recycled,
        ] {
            CANDIDATE.set(candidate);
            GENERATION.set(0x1FFFF);
            assert_eq!(steal(), Err("No drivable vehicle found"), "{candidate:?}");
            assert_eq!(title.world().player.position, [0.0; 3]);
            assert!(!UNLOCKED.get());
            assert!(!SEATED.get());
            assert_eq!(DIRECT_WARP.get(), None);
            assert!(title.calls("0x8F49AC9944BF22DD").is_empty());
        }
        CANDIDATE.set(Candidate::Drivable);
        GENERATION.set(0x1FFFF);
        assert_eq!(steal(), Ok("Stole nearest vehicle"));
        assert!(UNLOCKED.get());
        assert_eq!(title.calls("0x61E3F9C208A4F29D").len(), 1);

        for (candidate, expected, direct_seat) in [
            (
                Candidate::SeatDisappears,
                Err("Could not enter the nearest vehicle"),
                None,
            ),
            (Candidate::DirectSeat, Ok("Stole nearest vehicle"), Some(3)),
        ] {
            CANDIDATE.set(candidate);
            SEATED.set(false);
            NATIVE_WARP.set(false);
            assert_eq!(steal(), expected);
            assert_eq!(DIRECT_WARP.get(), direct_seat);
        }
    }

    #[test]
    fn set_plate_text_targets_the_occupied_vehicle_and_checks_writes() {
        use pengvin_test::{Title, VEHICLE, Vehicle};
        use std::cell::Cell;

        const BASE: usize = 0x1400_0000_0;
        const STORAGE: usize = 0x2400_0000;
        const MOD: usize = 0x2500_0000;
        const VIS: usize = 0x2600_0000;
        const PLATE: usize = 0x2700_0000;
        const POOL: usize = 0x2800_0000;
        const FLAGS: usize = 0x2900_0000;
        const STALE: usize = STORAGE + 0x200;
        const VEH: usize = STORAGE + 0x300;
        const REQUEST: [u8; 8] = *b"ABC  XYZ";
        #[derive(Clone, Copy, PartialEq, Eq)]
        enum Update {
            Immediate,
            Deferred,
            NoTextWrite,
            NoDirtyRead,
            NoDirtyWrite,
            NoReadback,
            WrongReadback,
            NoRebuild,
        }
        thread_local! {
            static UPDATE: Cell<Update> = const { Cell::new(Update::Immediate) };
            static PLATE_BUF: Cell<[u8; 8]> = const { Cell::new([0; 8]) };
            static DIRTY: Cell<u8> = const { Cell::new(0) };
            static SYNCED: Cell<bool> = const { Cell::new(false) };
        }

        unsafe extern "C" fn read(address: usize, out: *mut u8, len: usize) -> bool {
            let out = unsafe { std::slice::from_raw_parts_mut(out, len) };
            match address {
                a if a == BASE + 0x0AB7_60C8 && len == 8 => {
                    out.copy_from_slice(&(STALE as u64).to_le_bytes());
                }
                a if a == BASE + 0x0ABB_E8C8 && len == 8 => {
                    out.copy_from_slice(&(POOL as u64).to_le_bytes());
                }
                a if a == POOL && len == 0x38 => {
                    out[0..8].copy_from_slice(&(STORAGE as u64).to_le_bytes());
                    out[8..12].copy_from_slice(&0x100u32.to_le_bytes());
                    out[0x0c..0x10].copy_from_slice(&4u32.to_le_bytes());
                    out[0x28..0x30].copy_from_slice(&(FLAGS as u64).to_le_bytes());
                    out[0x30..0x34].copy_from_slice(&0x1FFFFu32.to_le_bytes());
                }
                a if a == BASE + SCRIPT_HANDLE_RVA && len == 35 => out.copy_from_slice(&HANDLE_CODE),
                // The bulk flags read and slot 1's flag are unreadable. Slot 0's kind is also unreadable.
                a if [FLAGS, FLAGS + 8, FLAGS + 12].contains(&a) && len == 4 => {
                    out.copy_from_slice(&0x1FFFFu32.to_le_bytes());
                }
                a if [STALE + 0x30, VEH + 0x30].contains(&a) && len == 1 => out[0] = 2,
                a if a == STALE + 0x9C && len == 4 => out.copy_from_slice(&2u32.to_le_bytes()),
                a if a == VEH + 0x9C && len == 4 => out.copy_from_slice(&1u32.to_le_bytes()),
                a if a == VIS + 8 && len == 8 => out.copy_from_slice(&0x10000u64.to_le_bytes()),
                a if a == MOD + 0x508 && len == 8 && UPDATE.get() != Update::NoReadback => {
                    let mut plate = PLATE_BUF.get();
                    if UPDATE.get() == Update::WrongReadback {
                        plate[3] = 0;
                    }
                    out.copy_from_slice(&plate);
                }
                a if a == MOD + 0x510 && len == 1 && UPDATE.get() != Update::NoDirtyRead => {
                    out[0] = DIRTY.get();
                }
                _ => return false,
            }
            true
        }

        unsafe extern "C" fn write(address: usize, data: *const u8, len: usize) -> bool {
            let data = unsafe { std::slice::from_raw_parts(data, len) };
            if address == MOD + 0x508 && len == 8 && UPDATE.get() != Update::NoTextWrite {
                PLATE_BUF.set(data.try_into().unwrap());
                return true;
            }
            if address == MOD + 0x510 && len == 1 && UPDATE.get() != Update::NoDirtyWrite {
                DIRTY.set(data[0]);
                return true;
            }
            false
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
                Some(SCRIPT_HANDLE_RVA) if len == 3 => {
                    let cells = if args[0] == VEH as u64 {
                        VEHICLE
                    } else {
                        [VEHICLE[0], VEHICLE[1] ^ 1]
                    };
                    let out = args[1] as *mut u64;
                    unsafe {
                        out.write(cells[0]);
                        out.add(1).write(cells[1]);
                    }
                    0
                }
                Some(GET_VEH_MOD_COMP) if args == [1] => MOD as u64,
                Some(GET_VEH_VISUAL_COMP) => match UPDATE.get() {
                    Update::Immediate | Update::NoRebuild => VIS as u64,
                    _ => 0,
                },
                Some(GET_VEH_PLATE_DATA) => PLATE as u64,
                Some(PLATE_ATTR_QUERY_INIT) => 0,
                Some(MOD_COMP_FIND_ATTR) => 0,
                Some(VEH_PLATE_SET_STRING) if len == 2 => {
                    assert_eq!(args[0], PLATE as u64);
                    let bytes = unsafe { std::slice::from_raw_parts(args[1] as *const u8, 8) };
                    assert_eq!(bytes, &REQUEST);
                    0
                }
                Some(VEH_PLATE_REBUILD) if UPDATE.get() != Update::NoRebuild => 0,
                Some(VEH_PLATE_SYNC_ALL_CSE) => {
                    SYNCED.set(true);
                    0
                }
                _ => return false,
            };
            unsafe { result.write(value) };
            true
        }

        let title = Title::builder()
            .host(|host| {
                host.title_timestamp = TITLE_TIMESTAMP;
                host.title_base = BASE;
                host.title_image_size = 0x0AC0_0000;
                host.memory.read = read;
                host.memory.write = write;
                host.memory.call_win64 = call;
            })
            .start::<crate::Menyoo>();
        title.world().vehicle = Some(Vehicle::default());
        let set_plate = || {
            title.run(|| {
                let host = title.host();
                let player = host.game().player().unwrap();
                set_plate_text(host, player, REQUEST)
            })
        };
        for (update, dirty, synced) in [(Update::Immediate, 0, true), (Update::Deferred, 1, false)] {
            UPDATE.set(update);
            DIRTY.set(1 - dirty);
            SYNCED.set(false);
            assert_eq!(set_plate(), Ok("License plate set"));
            assert_eq!(PLATE_BUF.get(), REQUEST);
            assert_eq!(DIRTY.get(), dirty);
            assert_eq!(SYNCED.get(), synced);
        }
        for update in [
            Update::NoTextWrite,
            Update::NoDirtyRead,
            Update::NoDirtyWrite,
            Update::NoReadback,
            Update::WrongReadback,
            Update::NoRebuild,
        ] {
            UPDATE.set(update);
            SYNCED.set(false);
            assert_eq!(set_plate(), Err("The game refused the license plate change"));
            assert!(!SYNCED.get());
        }
    }

    #[test]
    fn save_current_vehicle_writes_a_loadable_preset() {
        use pengvin_kit::prelude::Kit;
        use pengvin_test::{Title, VEHICLE, Vehicle};
        use std::cell::Cell;
        thread_local! {
            static TRACKER: Cell<u64> = const { Cell::new(0x8BC8_BE8D) };
        }
        let title = Title::start::<crate::Menyoo>();
        title.world().vehicle = Some(Vehicle {
            dirt: 0.25,
            ..Vehicle::default()
        });
        title.world().vehicle.as_mut().unwrap().body.model = 0x9E76_DE37;
        title.answer("0x08DEC77710F86AAA", |_| [u64::from(0.25_f32.to_bits())]);
        title.answer("0x0D0FFA028A20618C", |_| [1]);
        title.answer("0x04A118052839F2CC", |_| [1]);
        title.answer("0x5F92584040AFFA8B", |args| {
            assert_eq!(args, [VEHICLE[0], VEHICLE[1], 0x8C57_0222]);
            [TRACKER.get()]
        });
        let save = |name| {
            title.run(|| {
                let host = title.host();
                let player = host.game().player().unwrap();
                save_current_vehicle(host, host.natives(), player, name)
            })
        };
        let result = save("Night Run");
        assert_eq!(
            result.unwrap(),
            "Saved Night Run (restart to list it in Saved Vehicles)"
        );
        let path = title.data_dir().join("Vehicles/Night Run.json");
        let entry = preset::load(path.parent().unwrap(), |err| panic!("{err}"))
            .unwrap()
            .into_iter()
            .next()
            .unwrap();
        assert_eq!(entry.label, "Night Run [Bravado Banshee]");
        assert_eq!(entry.vehicle.key, 0x4892_BE1F_9E76_DE37);
        assert_eq!(entry.options.disable_tracker, Some(false));
        let load_json = |path| {
            serde_json::from_slice::<serde_json::Value>(&std::fs::read(path).unwrap()).unwrap()
        };
        let saved = load_json(path);
        assert_eq!(saved["dirt_level"], serde_json::json!(0.25));
        assert_eq!(saved["plate_text"], "");
        assert_eq!(saved["neon_channels"], 0);

        TRACKER.set(0);
        save("Tracker Removed").unwrap();
        let removed = load_json(title.data_dir().join("Vehicles/Tracker Removed.json"));
        assert_eq!(removed["disable_tracker"], true);

        TRACKER.set(u64::from(u32::MAX));
        save("Tracker Unreadable").unwrap();
        let unknown = load_json(title.data_dir().join("Vehicles/Tracker Unreadable.json"));
        assert_eq!(unknown["disable_tracker"], false);
    }
}
